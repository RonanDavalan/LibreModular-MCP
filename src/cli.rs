//! Points d'entrée en ligne de commande : `libremodular-mcp` et `libremodular-launch`.
//!
//! Pourquoi ce module existe
//! L'opérateur a besoin d'un moyen explicite et sûr de créer la configuration et le jeton
//! du pont avec les bonnes permissions, d'un serveur qui refuse de démarrer quand une
//! condition de sécurité ne peut pas être vérifiée, et d'un lanceur dont la liste
//! d'arguments est fixée par le code et jamais construite à partir d'un texte écrit par
//! le modèle. C'est aussi le seul module qui écrit sur la sortie standard, hors le
//! protocole MCP lui-même.

use std::ffi::OsString;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{CommandFactory, Parser, Subcommand};

use std::future::{Future, poll_fn};
use std::pin::pin;
use std::sync::Arc;
use std::task::Poll;
use std::time::{Duration, SystemTime};

use rmcp::ServiceExt;
#[cfg(unix)]
use tokio::signal::unix::{SignalKind, signal};
#[cfg(windows)]
use tokio::signal::windows::{ctrl_break, ctrl_c};

use crate::apps::{AppsAction, run_apps};
use crate::audit::{AuditLog, AuditUnavailable};
use crate::config::{self, APP_DEFAULTS, Background, ConfigError, Limits, Paths};
use crate::engines::{Catalog, Connection, Engine};
use crate::registry::{self, Registry};
use crate::sandbox::{self, Sandbox};
use crate::security::{
    ControlAccess, SecurityError, create_token, ensure_private_dir, harden_process, load_token,
    open_control_file,
};
use crate::server::{HubContext, HubServer, build_server};
use crate::workspace::{Workspace, WorkspaceError};

#[derive(Parser)]
#[command(
    name = "libremodular-mcp",
    version,
    about = "LibreModular-MCP: let a language model drive desktop applications."
)]
struct Cli {
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
enum Command {
    #[command(about = "Serve MCP on standard input and output (the default)")]
    Serve,
    #[command(about = "Create the configuration directory, an example configuration and the token")]
    Init {
        #[arg(long, help = "Replace the existing token")]
        rotate: bool,
    },
    #[command(about = "List the engines, those installed here and the lines that enable them")]
    Engines,
    #[command(about = "Choose what the model can touch: list, enable or disable a target")]
    Apps {
        #[command(subcommand)]
        action: AppsAction,
    },
    /// La commande que le Hub se donne à lui-même dans le bac ; elle n'est pas pour l'opérateur.
    #[command(name = sandbox::LAUNCHER_COMMAND, hide = true)]
    Sandbox {
        #[arg(long)]
        processes: u32,
        #[arg(long)]
        read: Vec<PathBuf>,
        #[arg(long)]
        write: Vec<PathBuf>,
        #[arg(last = true)]
        command: Vec<OsString>,
    },
}

/// Le code de sortie quand une restriction ou le programme du moteur ne peut pas démarrer.
const SANDBOX_FAILED: u8 = 126;

/// Pose les restrictions du bac puis remplace le processus par le programme. Sans programme,
/// l'épreuve s'arrête une fois les restrictions posées. Ne lit ni la configuration ni le jeton.
fn run_in_sandbox(
    processes: u32,
    read: &[PathBuf],
    write: &[PathBuf],
    command: &[OsString],
    err: &mut dyn Write,
) -> u8 {
    let mut fail = |why: String| {
        let _ = writeln!(err, "libremodular-mcp sandbox: {why}");
        SANDBOX_FAILED
    };
    if let Err(why) = sandbox::restrict(processes, read, write) {
        return fail(why);
    }
    let Some((program, arguments)) = command.split_first() else {
        return 0;
    };
    if sandbox::caller_is_gone() {
        return fail("the Hub is gone, the program is not started".to_owned());
    }
    #[cfg(unix)]
    let why = crate::launch::replace_process_without_input(program, arguments).to_string();
    #[cfg(not(unix))]
    let why = {
        let _ = (program, arguments);
        "no sandbox on this system".to_owned()
    };
    fail(format!("cannot start the program: {why}"))
}

/// Configuration d'exemple commentée ; chaque application démarre désactivée.
#[must_use]
pub fn example_config_text() -> String {
    let limits = Limits::default();
    let background = Background::default();
    let mut lines = vec![
        "# LibreModular-MCP configuration. Absent keys keep the strict defaults.".to_owned(),
        String::new(),
        "[hub]".to_owned(),
        format!("# max_script_bytes = {}", limits.max_script_bytes),
        format!("# max_output_bytes = {}", limits.max_output_bytes),
        format!("# max_line_bytes = {}", limits.max_line_bytes),
        format!("# default_timeout_s = {}", limits.default_timeout_s),
        format!("# max_timeout_s = {}", limits.max_timeout_s),
        "# Jobs a script may leave running in the background (mode cli); 0 refuses them all."
            .to_owned(),
        format!("# max_background_jobs = {}", background.max_jobs),
        "# How long such a job may run, in seconds.".to_owned(),
        format!("# background_timeout_s = {}", background.timeout_s),
        String::new(),
        "[security]".to_owned(),
        "# Lifts the script guard. The audit journal then records: guard: bypassed.".to_owned(),
        "# allow_dangerous_scripts = false".to_owned(),
        "# Write the script text into the audit journal; never for pdf, whose scripts carry personal data."
            .to_owned(),
        "# audit_script_text = false".to_owned(),
        "# Absolute directories scripts may write to, besides their own work directory.".to_owned(),
        "# extra_write_roots = []".to_owned(),
        "# Absolute directories a script of a process engine (mode cli) may read.".to_owned(),
        "# read_roots = []".to_owned(),
        String::new(),
    ];
    for defaults in APP_DEFAULTS.iter() {
        lines.push(format!("[apps.{}]", defaults.name));
        lines.push("enabled = false".to_owned());
        lines.push(format!("mode = \"{}\"", defaults.mode.as_str()));
        if let Some(port) = defaults.port {
            lines.push(format!("port = {port}"));
        }
        if let Some(port) = defaults.uno_port {
            lines.push(format!("uno_port = {port}"));
        }
        if let Some(port) = defaults.bridge_port {
            lines.push(format!("bridge_port = {port}"));
        }
        if defaults.gpu {
            lines.push(
                "# Lets the scripts reach the graphics card and its kernel driver.".to_owned(),
            );
            lines.push("# gpu = false".to_owned());
        }
        lines.push(String::new());
    }
    lines.join("\n")
}

/// La liste des moteurs embarqués et, pour ceux dont le programme est installé, les lignes qui les
/// activent. Ne lit ni n'écrit la configuration.
#[must_use]
pub fn engines_report(config_file: Option<&Path>) -> String {
    let engines = Catalog::embedded().engines();
    let mut lines = vec![
        format!("Engines embedded in this binary: {}", engines.len()),
        String::new(),
        format!(
            "{:<20} {:<12} {:<11} {:<5} {:<12} Debian package",
            "name", "family", "language", "mode", "installed"
        ),
    ];
    let mut present = Vec::new();
    for engine in engines {
        let installed = if registry::needs_the_sandbox(engine) {
            "unavailable"
        } else {
            match registry::installed(engine) {
                Some(true) => "yes",
                Some(false) => "no",
                None => "yours",
            }
        };
        lines.push(format!(
            "{:<20} {:<12} {:<11} {:<5} {:<12} {}",
            engine.name,
            engine.family.as_str(),
            engine.language.as_str(),
            engine.mode().as_str(),
            installed,
            engine.package
        ));
        if installed == "yes" {
            present.push(engine.name.as_str());
        }
    }
    lines.push(String::new());
    if engines.iter().any(registry::needs_the_sandbox) {
        lines.push(
            "`unavailable`: these engines run only inside their sandbox, which Windows does not have; \
             a script sent to one is refused with that reason, and enabling it changes nothing."
                .to_owned(),
        );
        lines.push(String::new());
    }
    let yours: Vec<&Engine> = engines
        .iter()
        .filter(|engine| match &engine.connection {
            Connection::Cli(cli) => {
                !cli.operator_paths.is_empty() && !registry::needs_the_sandbox(engine)
            }
            _ => false,
        })
        .collect();
    if !yours.is_empty() {
        lines.push(
            "`yours`: the program of these engines is installed by you, not by a package: declare its \
             paths in the configuration."
                .to_owned(),
        );
        for engine in yours {
            if let Connection::Cli(cli) = &engine.connection {
                lines.push(String::new());
                lines.push(format!("[apps.{}]", engine.name));
                lines.push("enabled = true".to_owned());
                lines.push(format!("[apps.{}.paths]", engine.name));
                for name in &cli.operator_paths {
                    lines.push(format!("{name} = \"<absolute path>\""));
                }
                if let Some(hint) = &cli.install_hint {
                    lines.push(format!("# To install it: {hint}"));
                }
            }
        }
        lines.push(String::new());
    }
    if present.is_empty() {
        lines.push("No program of these engines was found.".to_owned());
    } else {
        let file = config_file.map_or_else(
            || "the configuration file".to_owned(),
            |path| path.display().to_string(),
        );
        lines.push(format!(
            "To enable an installed target, run `libremodular-mcp apps enable <name>`, or write these lines in \
             {file}; when its section is already there, change its `enabled` line instead of adding a \
             second section."
        ));
        lines.push("This command changes nothing.".to_owned());
        for name in present {
            lines.push(String::new());
            lines.push(format!("[apps.{name}]"));
            lines.push("enabled = true".to_owned());
        }
    }
    lines.push(String::new());
    lines.join("\n")
}

/// Ce qui peut mal tourner dans `init`.
#[derive(Debug)]
enum InitError {
    Config(ConfigError),
    Security(SecurityError),
    Output(std::io::Error),
}

impl std::fmt::Display for InitError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InitError::Config(error) => error.fmt(f),
            InitError::Security(error) => error.fmt(f),
            InitError::Output(error) => write!(f, "cannot write the report: {error}"),
        }
    }
}

impl From<ConfigError> for InitError {
    fn from(error: ConfigError) -> Self {
        InitError::Config(error)
    }
}

impl From<SecurityError> for InitError {
    fn from(error: SecurityError) -> Self {
        InitError::Security(error)
    }
}

impl From<std::io::Error> for InitError {
    fn from(error: std::io::Error) -> Self {
        InitError::Output(error)
    }
}

fn exists(path: &Path) -> bool {
    std::fs::symlink_metadata(path).is_ok()
}

fn init_steps(paths: &Paths, rotate: bool, out: &mut dyn Write) -> Result<(), InitError> {
    harden_process()?;
    ensure_private_dir(&paths.config_dir)?;
    ensure_private_dir(&paths.state_dir)?;
    writeln!(out, "directory ready: {}", paths.config_dir.display())?;
    writeln!(out, "directory ready: {}", paths.state_dir.display())?;

    match open_control_file(&paths.config_file(), ControlAccess::CreateNew) {
        Ok(mut file) => {
            file.write_all(example_config_text().as_bytes())
                .map_err(|e| {
                    InitError::Security(SecurityError::Io {
                        action: "write",
                        path: paths.config_file(),
                        source: e,
                    })
                })?;
            writeln!(
                out,
                "configuration created: {}",
                paths.config_file().display()
            )?;
        }
        Err(SecurityError::AlreadyExists { .. }) => {
            writeln!(
                out,
                "configuration exists, unchanged: {}",
                paths.config_file().display()
            )?;
        }
        Err(error) => return Err(error.into()),
    }

    let token_file = paths.token_file();
    if exists(&token_file) {
        if rotate {
            create_token(&token_file, true)?;
            writeln!(out, "token rotated: {}", token_file.display())?;
            writeln!(
                out,
                "restart every bridge: they still hold the previous token"
            )?;
        } else {
            load_token(&token_file)?;
            writeln!(out, "token exists, unchanged: {}", token_file.display())?;
        }
    } else {
        create_token(&token_file, false)?;
        writeln!(out, "token created: {}", token_file.display())?;
    }
    Ok(())
}

/// Crée les répertoires, la configuration d'exemple et le jeton. N'affiche jamais le
/// jeton. Rend le code de sortie du processus.
pub fn run_init(paths: &Paths, rotate: bool, out: &mut dyn Write, err: &mut dyn Write) -> u8 {
    match init_steps(paths, rotate, out) {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            1
        }
    }
}

/// Exécute la ligne de commande de `libremodular-mcp` et rend son code de sortie.
///
/// `locate` fournit les répertoires de base ; le binaire passe les vrais, et les tests
/// des répertoires temporaires pour ne jamais toucher à la configuration de l'utilisateur.
pub fn run_with(
    args: impl IntoIterator<Item = OsString>,
    out: &mut dyn Write,
    err: &mut dyn Write,
    locate: &dyn Fn() -> Result<Paths, ConfigError>,
) -> u8 {
    let cli = match Cli::try_parse_from(args) {
        Ok(cli) => cli,
        Err(error) => {
            let rendered = error.render().to_string();
            if error.use_stderr() {
                let _ = write!(err, "{rendered}");
                return 2;
            }
            let _ = write!(out, "{rendered}");
            return 0;
        }
    };
    match cli.command {
        Some(Command::Sandbox {
            processes,
            read,
            write,
            command,
        }) => run_in_sandbox(processes, &read, &write, &command, err),
        Some(Command::Engines) => {
            let config_file = locate().ok().map(|paths| paths.config_file());
            match out.write_all(engines_report(config_file.as_deref()).as_bytes()) {
                Ok(()) => 0,
                Err(error) => {
                    let _ = writeln!(err, "error: cannot write the report: {error}");
                    1
                }
            }
        }
        Some(Command::Apps { action }) => match locate() {
            Ok(paths) => run_apps(&paths, &action, out, err),
            Err(error) => {
                let _ = writeln!(err, "error: {error}");
                1
            }
        },
        Some(Command::Init { rotate }) => match locate() {
            Ok(paths) => run_init(&paths, rotate, out, err),
            Err(error) => {
                let _ = writeln!(err, "error: {error}");
                1
            }
        },
        Some(Command::Serve) | None => match locate() {
            Ok(paths) => run_serve(&paths, err),
            Err(error) => {
                let _ = writeln!(err, "error: {error}");
                1
            }
        },
    }
}

/// Texte d'aide de la commande, tel que `--help` l'affiche.
#[must_use]
pub fn help_text() -> String {
    Cli::command().render_help().to_string()
}

/// Ce qui empêche le serveur de démarrer.
#[derive(Debug)]
pub enum ServeError {
    Config(ConfigError),
    Security(SecurityError),
    Audit(AuditUnavailable),
    Workspace(WorkspaceError),
    Runtime(std::io::Error),
    Protocol(String),
}

impl std::fmt::Display for ServeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ServeError::Config(error) => error.fmt(f),
            ServeError::Security(error) => error.fmt(f),
            ServeError::Audit(error) => error.fmt(f),
            ServeError::Workspace(error) => error.fmt(f),
            ServeError::Runtime(error) => write!(f, "cannot start the runtime: {error}"),
            ServeError::Protocol(message) => write!(f, "MCP session failed: {message}"),
        }
    }
}

impl std::error::Error for ServeError {}

impl From<ConfigError> for ServeError {
    fn from(error: ConfigError) -> Self {
        ServeError::Config(error)
    }
}

impl From<SecurityError> for ServeError {
    fn from(error: SecurityError) -> Self {
        ServeError::Security(error)
    }
}

impl From<AuditUnavailable> for ServeError {
    fn from(error: AuditUnavailable) -> Self {
        ServeError::Audit(error)
    }
}

impl From<WorkspaceError> for ServeError {
    fn from(error: WorkspaceError) -> Self {
        ServeError::Workspace(error)
    }
}

/// Construit le serveur dans l'ordre qui place chaque contrôle avant ce qu'il protège :
/// configuration, durcissement, jeton, journal, répertoire volatil, atelier, registre.
///
/// # Erreurs
/// Toute condition de sécurité qui ne peut pas être vérifiée.
pub fn prepare_server(paths: &Paths) -> Result<HubServer, ServeError> {
    let config = config::load(&paths.config_file())?;
    harden_process()?;
    let token = load_token(&paths.token_file())?;
    let audit = AuditLog::new(paths.audit_file(), token.clone(), *config.limits())
        .with_script_text(config.security().audit_script_text);
    audit.probe()?;
    let volatile_dir = paths.require_runtime_dir()?.to_path_buf();
    let requested = config::workspace_name_from_process()?;
    let workspace = Workspace::claim(&volatile_dir, requested.as_deref())?;
    // Le Hub se relance dans le bac ; le jeton, la configuration et le journal n'y entrent jamais.
    let launcher = std::env::current_exe().map_err(ServeError::Runtime)?;
    let sandbox = Sandbox::new(launcher)
        .with_protected(vec![paths.config_dir.clone(), paths.state_dir.clone()]);
    let registry =
        Registry::from_config_isolated(&config, &token, Some(workspace.exchange_dir()), sandbox);
    let server = build_server(HubContext {
        config,
        registry,
        audit,
        token,
        clock: Arc::new(SystemTime::now),
        volatile_dir,
        workspace,
        home_dir: config::home_dir_from_process(),
    });
    server.context().purge();
    Ok(server)
}

/// Comment la session MCP s'est terminée.
enum Ending {
    /// Le client a fermé la session, ou elle a échoué.
    Session(Result<(), ServeError>),
    /// Le processus a reçu l'ordre de s'arrêter ; le nom du signal.
    Signal(&'static str),
}

/// Sert MCP sur l'entrée et la sortie standard jusqu'à ce que le client la ferme ou que le
/// processus reçoive SIGTERM ou SIGINT. Dans les deux cas les captures sont purgées avant
/// la fin du processus.
fn serve_stdio(server: HubServer) -> Result<(), ServeError> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(ServeError::Runtime)?;
    let session = server.clone();
    let ending = runtime.block_on(async move {
        // On écoute avant le début de la session : une demande d'arrêt à n'importe quel moment
        // de la session emprunte la même sortie.
        #[cfg(unix)]
        let (mut terminate, mut interrupt) = (
            signal(SignalKind::terminate()).map_err(ServeError::Runtime)?,
            signal(SignalKind::interrupt()).map_err(ServeError::Runtime)?,
        );
        #[cfg(windows)]
        let (mut terminate, mut interrupt) = (
            ctrl_break().map_err(ServeError::Runtime)?,
            ctrl_c().map_err(ServeError::Runtime)?,
        );
        let mut session = pin!(async move {
            let running = session
                .serve(rmcp::transport::stdio())
                .await
                .map_err(|error| ServeError::Protocol(error.to_string()))?;
            running
                .waiting()
                .await
                .map(drop)
                .map_err(|error| ServeError::Protocol(error.to_string()))
        });
        Ok::<Ending, ServeError>(
            poll_fn(|context| {
                if terminate.poll_recv(context).is_ready() {
                    return Poll::Ready(Ending::Signal(if cfg!(windows) {
                        "CTRL_BREAK"
                    } else {
                        "SIGTERM"
                    }));
                }
                if interrupt.poll_recv(context).is_ready() {
                    return Poll::Ready(Ending::Signal(if cfg!(windows) {
                        "CTRL_C"
                    } else {
                        "SIGINT"
                    }));
                }
                session.as_mut().poll(context).map(Ending::Session)
            })
            .await,
        )
    });
    server.shutdown();
    // Une requête qui attend encore un pont ne doit pas garder le processus en vie.
    runtime.shutdown_timeout(Duration::from_secs(1));
    match ending? {
        Ending::Session(outcome) => outcome,
        Ending::Signal(name) => {
            eprintln!("libremodular-mcp: stopped on {name}");
            Ok(())
        }
    }
}

/// Un paquet installé d'un clic (`.mcpb`) lance `serve` sans que personne ait joué `init` : sans
/// jeton, le premier démarrage crée la configuration d'exemple et le jeton, avec les mêmes garde-fous
/// que `init`. Un jeton présent n'est jamais touché, même refusé ; l'affichage de `init` est écarté,
/// la sortie standard ne porte que le protocole.
fn first_start(paths: &Paths) -> Result<bool, ServeError> {
    if exists(&paths.token_file()) {
        return Ok(false);
    }
    init_steps(paths, false, &mut std::io::sink()).map_err(|error| match error {
        InitError::Config(error) => ServeError::Config(error),
        InitError::Security(error) => ServeError::Security(error),
        InitError::Output(error) => ServeError::Runtime(error),
    })?;
    Ok(true)
}

/// La ligne que dit le premier démarrage quand la configuration qu'il vient de poser n'active rien :
/// sans elle, l'opérateur ignore pourquoi le modèle ne voit aucune application et comment en allumer une.
fn first_start_notice(paths: &Paths) -> Option<String> {
    let config = config::load(&paths.config_file()).ok()?;
    config.active_names().is_empty().then(|| {
        format!(
            "libremodular-mcp: first start, nothing is enabled: the model can touch no application yet. \
             To enable one: libremodular-mcp apps enable <name> (the names: libremodular-mcp apps list); \
             configuration: {}",
            paths.config_file().display()
        )
    })
}

/// Démarre le serveur et rend le code de sortie. Un refus de démarrer est signalé sur le
/// flux d'erreur, jamais avec le jeton.
pub fn run_serve(paths: &Paths, err: &mut dyn Write) -> u8 {
    match first_start(paths)
        .and_then(|created| {
            if created && let Some(notice) = first_start_notice(paths) {
                let _ = writeln!(err, "{notice}");
            }
            prepare_server(paths)
        })
        .and_then(serve_stdio)
    {
        Ok(()) => 0,
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            1
        }
    }
}

/// Point d'entrée du binaire `libremodular-mcp`.
#[must_use = "the exit code of the program"]
pub fn main_entry() -> ExitCode {
    ExitCode::from(run_with(
        std::env::args_os(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
        &config::resolve_paths_from_process,
    ))
}

/// Point d'entrée du binaire `libremodular-launch`.
#[must_use = "the exit code of the program"]
pub fn launch_entry() -> ExitCode {
    ExitCode::from(crate::launch::run_in_process(
        std::env::args_os(),
        &mut std::io::stdout(),
        &mut std::io::stderr(),
    ))
}
