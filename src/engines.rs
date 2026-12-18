//! Les descriptions de moteurs : leur format, leur lecture et le catalogue embarqué.
//!
//! Pourquoi ce module existe
//! Une cible est un fichier `engines/<nom>.toml` ; le registre, la configuration et le serveur ne
//! connaissent que ce qu'il dit. Une description est lue avec la sévérité de la configuration : une
//! clé inconnue, un repère sans valeur ou une commande sans limites la font refuser en entier.

use std::collections::BTreeMap;
use std::fmt;
use std::sync::LazyLock;

use serde::Deserialize;

use crate::config::Mode;

include!(concat!(env!("OUT_DIR"), "/engines_embedded.rs"));

/// La version du format que ce Hub lit.
pub const SCHEMA: i64 = 1;
/// La cible que le Hub réserve pour lui-même.
const RESERVED_NAME: &str = "hub";
const NAME_MAX: usize = 32;
const SUFFIX: &str = ".toml";
/// Les familles de documents que le pont de LibreOffice sert.
const DOCUMENT_FAMILIES: [&str; 3] = ["writer", "calc", "impress"];
/// Ce qu'une description peut demander de mémoire : jamais moins que la borne ordinaire.
const MEMORY_GIB_RANGE: std::ops::RangeInclusive<u32> = 2..=16;
/// Les trois limites qu'une amorce reçoit, dans cet ordre.
const LIMIT_PIECES: [Piece; 3] = [Piece::CpuSeconds, Piece::MemoryBytes, Piece::OpenFiles];

/// Pourquoi une description n'est pas acceptée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineError {
    pub file: String,
    pub reason: String,
}

impl fmt::Display for EngineError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "engines/{}: {}", self.file, self.reason)
    }
}

impl std::error::Error for EngineError {}

/// Comment un moteur existe : un programme qui exécute, un programme qui rend, ou une application
/// qui reste ouverte et qu'un pont joint.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Family {
    Interpreter,
    Renderer,
    Application,
}

impl Family {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Family::Interpreter => "interpreter",
            Family::Renderer => "renderer",
            Family::Application => "application",
        }
    }
}

/// Ce à quoi un moteur sert.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Domain {
    Script,
    #[serde(rename = "3d")]
    ThreeD,
    #[serde(rename = "2d")]
    TwoD,
    Image,
    Sound,
    Document,
    Data,
    Video,
    Electronics,
}

impl Domain {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Domain::Script => "script",
            Domain::ThreeD => "3d",
            Domain::TwoD => "2d",
            Domain::Image => "image",
            Domain::Sound => "sound",
            Domain::Document => "document",
            Domain::Data => "data",
            Domain::Video => "video",
            Domain::Electronics => "electronics",
        }
    }
}

/// Le langage des scripts. La garde de scripts n'analyse que Python : un autre langage n'est admis
/// que pour un moteur que son seul bac protège.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    Python,
    Bash,
    Lua,
    Javascript,
    Ruby,
    Povray,
    Openscad,
    Dot,
    Lilypond,
    Gnuplot,
    Asymptote,
    Gdscript,
    Latex,
    Drawio,
    Dia,
}

impl Language {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Language::Python => "python",
            Language::Bash => "bash",
            Language::Lua => "lua",
            Language::Javascript => "javascript",
            Language::Ruby => "ruby",
            Language::Povray => "povray",
            Language::Openscad => "openscad",
            Language::Dot => "dot",
            Language::Lilypond => "lilypond",
            Language::Gnuplot => "gnuplot",
            Language::Asymptote => "asymptote",
            Language::Gdscript => "gdscript",
            Language::Latex => "latex",
            Language::Drawio => "drawio",
            Language::Dia => "dia",
        }
    }
}

/// Un morceau d'un argument : du texte, ou un repère de l'ensemble fermé.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    Text(String),
    /// Le fichier où le script de l'appel est écrit.
    Script,
    /// Le document de travail.
    Document,
    /// Le répertoire de travail.
    WorkDir,
    /// Le répertoire d'échange.
    SharedDir,
    /// Le fichier que l'aperçu doit écrire.
    Output,
    CpuSeconds,
    MemoryBytes,
    OpenFiles,
    /// Le contenu d'un fichier embarqué.
    File(&'static str),
    /// Un chemin nommé dans `[cli.paths]`.
    Path(String),
}

/// Un argument d'une commande.
pub type Argument = Vec<Piece>;

/// Un programme, désigné par le nom d'un chemin, et ses arguments.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommandSpec {
    pub program: String,
    pub args: Vec<Argument>,
}

/// Le document qu'un moteur garde d'un script à l'autre.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Document {
    pub name: String,
    /// Le contenu avec lequel le premier script le crée.
    pub initial: &'static str,
}

/// La commande qui relève la version : la ligne de sa sortie dont le premier mot est `prefix`
/// donne la version en second mot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VersionSpec {
    pub command: CommandSpec,
    pub prefix: String,
}

/// Une variable et le dossier sous lequel chercher une installation.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstallDir {
    pub variable: String,
    pub tail: String,
}

/// Ce qui change sous Windows : l'installation se cherche, les chemins lui sont relatifs, et
/// l'aperçu se lance sans amorce.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WindowsSpec {
    pub install_dirs: Vec<InstallDir>,
    pub fallback_dir: String,
    /// Le chemin dont la présence désigne une installation.
    pub marker: String,
    pub paths: BTreeMap<String, String>,
    pub preview: Option<CommandSpec>,
}

/// Un moteur en processus : un processus par requête.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliSpec {
    /// Le langage des scripts : il dit comment une erreur se lit.
    pub language: Language,
    /// Un moteur de rendu : un script qui ne laisse aucun fichier n'a pas réussi.
    pub renderer: bool,
    /// La note d'usage que `get_state` donne au modèle.
    pub usage: Option<String>,
    /// La fin du nom du fichier où un script est écrit.
    pub script_name: String,
    /// Le délai d'un travail en arrière-plan de ce moteur, quand il est plus court que celui de la
    /// configuration.
    pub background_timeout_s: Option<u32>,
    /// Un programme qui occupe tous les processeurs : le temps processeur d'un script vaut son délai
    /// sur chacun d'eux.
    pub every_processor: bool,
    /// Un script qui porte des données personnelles : son texte n'entre jamais au journal.
    pub private_script: bool,
    /// La borne d'espace d'adressage des processus du moteur, quand celle de tous les moteurs ne lui
    /// suffit pas.
    pub memory_gib: Option<u32>,
    pub paths: BTreeMap<String, String>,
    /// Les chemins que l'opérateur déclare dans `[apps.<nom>.paths]` : le dépôt ne porte ni le programme
    /// ni les données d'un projet tiers que l'opérateur installe lui-même.
    pub operator_paths: Vec<String>,
    /// La commande d'installation que `get_state` dit quand un chemin déclaré manque.
    pub install_hint: Option<String>,
    pub env: Vec<(String, Argument)>,
    pub document: Option<Document>,
    pub run: CommandSpec,
    pub state: Option<CommandSpec>,
    pub preview: Option<CommandSpec>,
    pub version: VersionSpec,
    pub windows: Option<WindowsSpec>,
    pub sandbox: SandboxSpec,
}

/// Ce que le bac d'un moteur reçoit en plus de l'atelier et des répertoires de l'opérateur.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SandboxSpec {
    /// Les chemins du système montés en lecture ; un chemin absent est laissé de côté.
    pub read: Vec<String>,
    /// Le nombre de processus et de fils que le bac peut tenir à la fois.
    pub processes: u32,
    /// L'opérateur peut ouvrir la carte graphique à ce moteur ; fermée tant qu'il ne le demande pas.
    #[serde(default)]
    pub gpu: bool,
}

/// Comment le Hub joint un moteur, avec ses réglages par défaut.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Connection {
    Tcp {
        port: u16,
    },
    Uno {
        uno_port: u16,
        bridge_port: u16,
        document_family: String,
    },
    Cli(Box<CliSpec>),
}

/// Une description lue et contrôlée.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Engine {
    pub name: String,
    /// Le rang de la cible dans les listes.
    pub order: u32,
    pub family: Family,
    pub domain: Domain,
    pub language: Language,
    pub description: String,
    /// Le paquet de Debian qui fournit le programme.
    pub package: String,
    /// Les versions sur lesquelles le moteur a été essayé.
    pub tried: Vec<String>,
    /// Le programme d'une application jointe par un pont, pour dire si elle est installée.
    pub program: Option<String>,
    pub connection: Connection,
}

impl Engine {
    /// La note d'usage d'un moteur en processus.
    #[must_use]
    pub fn usage(&self) -> Option<&str> {
        match &self.connection {
            Connection::Cli(cli) => cli.usage.as_deref(),
            Connection::Tcp { .. } | Connection::Uno { .. } => None,
        }
    }

    /// Dit si le texte d'un script de ce moteur est interdit au journal.
    #[must_use]
    pub fn private_script(&self) -> bool {
        matches!(&self.connection, Connection::Cli(cli) if cli.private_script)
    }

    #[must_use]
    pub fn mode(&self) -> Mode {
        match self.connection {
            Connection::Tcp { .. } => Mode::Tcp,
            Connection::Uno { .. } => Mode::Uno,
            Connection::Cli(_) => Mode::Cli,
        }
    }
}

// --------------------------------------------------------------------------
// Le fichier tel qu'il est écrit
// --------------------------------------------------------------------------

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEngine {
    schema: i64,
    name: String,
    order: u32,
    family: Family,
    domain: Domain,
    language: Language,
    description: String,
    package: String,
    tried: Vec<String>,
    program: Option<String>,
    mode: String,
    tcp: Option<RawTcp>,
    uno: Option<RawUno>,
    cli: Option<RawCli>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTcp {
    port: u16,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawUno {
    uno_port: u16,
    bridge_port: u16,
    document_family: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCli {
    script_name: String,
    usage: Option<String>,
    background_timeout_s: Option<u32>,
    #[serde(default)]
    every_processor: bool,
    #[serde(default)]
    private_script: bool,
    memory_gib: Option<u32>,
    paths: BTreeMap<String, String>,
    #[serde(default)]
    operator_paths: Vec<String>,
    install_hint: Option<String>,
    #[serde(default)]
    env: BTreeMap<String, String>,
    document: Option<RawDocument>,
    run: RawCommand,
    state: Option<RawCommand>,
    preview: Option<RawCommand>,
    version: RawVersion,
    windows: Option<RawWindows>,
    sandbox: SandboxSpec,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawDocument {
    name: String,
    initial: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCommand {
    program: String,
    args: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawVersion {
    program: String,
    args: Vec<String>,
    prefix: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawWindows {
    install_dirs: Vec<InstallDir>,
    fallback_dir: String,
    marker: String,
    paths: BTreeMap<String, String>,
    preview: Option<RawCommand>,
}

// --------------------------------------------------------------------------
// Contrôles
// --------------------------------------------------------------------------

type Files = [(&'static str, &'static str)];
type Checked<T> = Result<T, String>;

fn require(condition: bool, reason: impl Into<String>) -> Checked<()> {
    if condition {
        Ok(())
    } else {
        Err(reason.into())
    }
}

fn is_name(text: &str) -> bool {
    text.len() <= NAME_MAX
        && text != RESERVED_NAME
        && text.starts_with(|c: char| c.is_ascii_lowercase())
        && text
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Un nom de fichier seul, qui ne peut sortir d'aucun répertoire.
fn is_file_name(text: &str) -> bool {
    !text.is_empty() && !text.starts_with('.') && !text.contains(['/', '\\'])
}

fn embedded(files: &Files, name: &str) -> Checked<&'static str> {
    files
        .iter()
        .find(|(known, _)| *known == name)
        .map(|(_, text)| *text)
        .ok_or_else(|| format!("no embedded file {name}"))
}

/// La tête commune des amorces qui exécutent ou lisent ce qui vient d'un script : le seul endroit
/// de `engines/` qui pose des limites.
pub const LIMITS_BOOTSTRAP: &str = "limits.py";
/// Les amorces que le Hub fait précéder de [`LIMITS_BOOTSTRAP`], quelle que soit la description.
pub const BOUNDED_BOOTSTRAPS: [&str; 10] = [
    "python.run.py",
    "python.exec.py",
    "inkscape.state.py",
    "pdf.state.py",
    "hydrogen.state.py",
    "puredata.state.py",
    "fluidsynth.state.py",
    "media.state.py",
    "csound.state.py",
    "abc.state.py",
];

/// Ce qu'une commande peut employer.
struct Context<'a> {
    files: &'a Files,
    paths: &'a BTreeMap<String, String>,
    allowed: &'a [Piece],
}

impl Context<'_> {
    fn placeholder(&self, name: &str) -> Checked<Piece> {
        if let Some(file) = name.strip_prefix("file:") {
            return Ok(Piece::File(embedded(self.files, file)?));
        }
        if let Some(path) = name.strip_prefix("path:") {
            require(self.paths.contains_key(path), format!("no path {path}"))?;
            return Ok(Piece::Path(path.to_owned()));
        }
        let piece = match name {
            "script" => Piece::Script,
            "document" => Piece::Document,
            "work_dir" => Piece::WorkDir,
            "shared_dir" => Piece::SharedDir,
            "output" => Piece::Output,
            "cpu_seconds" => Piece::CpuSeconds,
            "memory_bytes" => Piece::MemoryBytes,
            "open_files" => Piece::OpenFiles,
            _ => return Err(format!("unknown placeholder {{{name}}}")),
        };
        require(
            self.allowed.contains(&piece),
            format!("{{{name}}} has no value in this place"),
        )?;
        Ok(piece)
    }

    fn argument(&self, template: &str) -> Checked<Argument> {
        let mut pieces = Vec::new();
        let mut rest = template;
        while let Some((before, after)) = rest.split_once('{') {
            let (name, tail) = after
                .split_once('}')
                .ok_or_else(|| "a placeholder is not closed".to_owned())?;
            if !before.is_empty() {
                pieces.push(Piece::Text(before.to_owned()));
            }
            if name
                .strip_prefix("file:")
                .is_some_and(|file| BOUNDED_BOOTSTRAPS.contains(&file))
            {
                pieces.push(Piece::File(embedded(self.files, LIMITS_BOOTSTRAP)?));
            }
            pieces.push(self.placeholder(name)?);
            rest = tail;
        }
        if !rest.is_empty() || pieces.is_empty() {
            pieces.push(Piece::Text(rest.to_owned()));
        }
        Ok(pieces)
    }

    fn command(&self, program: String, args: &[String]) -> Checked<CommandSpec> {
        require(
            self.paths.contains_key(&program),
            format!("no path {program}"),
        )?;
        let args = args
            .iter()
            .map(|template| self.argument(template))
            .collect::<Checked<_>>()?;
        Ok(CommandSpec { program, args })
    }
}

/// Une commande qui touche un contenu venu d'un script doit passer les trois limites à son amorce.
fn limited(command: CommandSpec, key: &str) -> Checked<CommandSpec> {
    let carries = command.args.windows(LIMIT_PIECES.len()).any(|window| {
        window
            .iter()
            .zip(&LIMIT_PIECES)
            .all(|(argument, limit)| argument.as_slice() == std::slice::from_ref(limit))
    });
    require(
        carries,
        format!("{key} does not pass {{cpu_seconds}} {{memory_bytes}} {{open_files}}"),
    )?;
    Ok(command)
}

fn windows_spec(
    raw: RawWindows,
    files: &Files,
    paths: &BTreeMap<String, String>,
    allowed: &[Piece],
) -> Checked<WindowsSpec> {
    require(
        paths.keys().eq(raw.paths.keys()),
        "cli.windows.paths does not name the paths of cli.paths",
    )?;
    require(
        raw.paths.contains_key(&raw.marker),
        "cli.windows.marker is not a path",
    )?;
    let context = Context {
        files,
        paths: &raw.paths,
        allowed,
    };
    let preview = raw
        .preview
        .map(|command| context.command(command.program, &command.args))
        .transpose()?;
    Ok(WindowsSpec {
        install_dirs: raw.install_dirs,
        fallback_dir: raw.fallback_dir,
        marker: raw.marker,
        preview,
        paths: raw.paths,
    })
}

fn cli_spec(raw: RawCli, family: Family, language: Language, files: &Files) -> Checked<CliSpec> {
    require(
        language == Language::Python || raw.windows.is_none(),
        "cli.windows needs the language python, which the script guard reads",
    )?;
    require(
        raw.usage.as_deref().is_none_or(|usage| !usage.is_empty()),
        "cli.usage is empty",
    )?;
    require(
        raw.background_timeout_s != Some(0),
        "cli.background_timeout_s is zero",
    )?;
    require(
        raw.memory_gib
            .is_none_or(|gib| MEMORY_GIB_RANGE.contains(&gib)),
        "cli.memory_gib is not between 2 and 16",
    )?;
    require(
        is_file_name(&raw.script_name),
        "cli.script_name is not a file name",
    )?;
    require(
        raw.paths.values().all(|path| path.starts_with('/')),
        "cli.paths must be absolute",
    )?;
    require(
        raw.operator_paths.iter().all(|name| {
            !name.is_empty()
                && name.chars().all(|c| c.is_ascii_lowercase() || c == '_')
                && !raw.paths.contains_key(name)
        }),
        "cli.operator_paths names a path that is not a plain name or is already in cli.paths",
    )?;
    require(
        raw.operator_paths
            .iter()
            .collect::<std::collections::BTreeSet<_>>()
            .len()
            == raw.operator_paths.len(),
        "cli.operator_paths names a path twice",
    )?;
    require(
        raw.operator_paths.is_empty() || raw.windows.is_none(),
        "cli.operator_paths and cli.windows cannot be used together",
    )?;
    require(
        raw.install_hint
            .as_deref()
            .is_none_or(|hint| !hint.is_empty()),
        "cli.install_hint is empty",
    )?;
    // Les noms que les commandes peuvent employer : les chemins de la description et ceux de l'opérateur.
    let named_paths: BTreeMap<String, String> = raw
        .paths
        .iter()
        .map(|(name, path)| (name.clone(), path.clone()))
        .chain(
            raw.operator_paths
                .iter()
                .map(|name| (name.clone(), String::new())),
        )
        .collect();
    let document = raw
        .document
        .map(|document| {
            require(
                is_file_name(&document.name),
                "cli.document.name is not a file name",
            )?;
            Ok::<_, String>(Document {
                initial: embedded(files, &document.initial)?,
                name: document.name,
            })
        })
        .transpose()?;
    let with_document = |mut allowed: Vec<Piece>| {
        if document.is_some() {
            allowed.push(Piece::Document);
        }
        allowed
    };
    let limits = |extra: &[Piece]| [LIMIT_PIECES.as_slice(), extra].concat();
    let run_pieces = with_document(limits(&[Piece::Script, Piece::WorkDir, Piece::SharedDir]));
    let state_pieces = with_document(limits(&[Piece::WorkDir]));
    let preview_pieces = with_document(limits(&[Piece::WorkDir, Piece::Output]));
    let command = |command: RawCommand, allowed: &[Piece]| {
        Context {
            files,
            paths: &named_paths,
            allowed,
        }
        .command(command.program, &command.args)
    };
    let run = limited(command(raw.run, &run_pieces)?, "cli.run")?;
    let state = raw
        .state
        .map(|state| limited(command(state, &state_pieces)?, "cli.state"))
        .transpose()?;
    let preview = raw
        .preview
        .map(|preview| limited(command(preview, &preview_pieces)?, "cli.preview"))
        .transpose()?;
    require(
        !raw.version.prefix.is_empty(),
        "cli.version.prefix is empty",
    )?;
    let version = VersionSpec {
        command: command(
            RawCommand {
                program: raw.version.program,
                args: raw.version.args,
            },
            &[],
        )?,
        prefix: raw.version.prefix,
    };
    let env_context = Context {
        files,
        paths: &named_paths,
        allowed: &[],
    };
    let env = raw
        .env
        .into_iter()
        .map(|(name, value)| {
            require(
                !name.is_empty() && !name.contains('=') && !name.starts_with("LMM_"),
                format!("cli.env cannot set {name}"),
            )?;
            Ok((name, env_context.argument(&value)?))
        })
        .collect::<Checked<_>>()?;
    let windows = raw
        .windows
        .map(|windows| windows_spec(windows, files, &raw.paths, &preview_pieces))
        .transpose()?;
    require(
        raw.sandbox
            .read
            .iter()
            .all(|path| path.starts_with('/') && path != "/"),
        "cli.sandbox.read must be absolute paths below the root",
    )?;
    require(raw.sandbox.processes > 0, "cli.sandbox.processes is zero")?;
    Ok(CliSpec {
        language,
        renderer: family == Family::Renderer,
        usage: raw.usage,
        background_timeout_s: raw.background_timeout_s,
        every_processor: raw.every_processor,
        private_script: raw.private_script,
        memory_gib: raw.memory_gib,
        sandbox: raw.sandbox,
        script_name: raw.script_name,
        env,
        document,
        run,
        state,
        preview,
        version,
        windows,
        paths: raw.paths,
        operator_paths: raw.operator_paths,
        install_hint: raw.install_hint,
    })
}

fn connection(
    mode: &str,
    tcp: Option<RawTcp>,
    uno: Option<RawUno>,
    cli: Option<RawCli>,
    family: Family,
    language: Language,
    files: &Files,
) -> Checked<Connection> {
    match (mode, tcp, uno, cli) {
        ("tcp", Some(tcp), None, None) => Ok(Connection::Tcp { port: tcp.port }),
        ("uno", None, Some(uno), None) => {
            require(
                DOCUMENT_FAMILIES.contains(&uno.document_family.as_str()),
                "uno.document_family is not one the bridge serves",
            )?;
            Ok(Connection::Uno {
                uno_port: uno.uno_port,
                bridge_port: uno.bridge_port,
                document_family: uno.document_family,
            })
        }
        ("cli", None, None, Some(cli)) => Ok(Connection::Cli(Box::new(cli_spec(
            cli, family, language, files,
        )?))),
        _ => Err("mode must be tcp, uno or cli, with its table and no other".to_owned()),
    }
}

fn parse(file: &str, text: &str, files: &Files) -> Checked<Engine> {
    let raw: RawEngine = toml::from_str(text).map_err(|error| error.message().to_owned())?;
    require(
        raw.schema == SCHEMA,
        format!("schema {} is not {SCHEMA}", raw.schema),
    )?;
    require(is_name(&raw.name), "name is not a target name")?;
    require(
        file.strip_suffix(SUFFIX) == Some(raw.name.as_str()),
        "the file is not named after the engine",
    )?;
    require(!raw.description.is_empty(), "description is empty")?;
    require(!raw.package.is_empty(), "package is empty")?;
    require(
        raw.language == Language::Python || raw.mode == "cli",
        "a language other than python needs the mode cli",
    )?;
    require(
        raw.family != Family::Renderer || raw.mode == "cli",
        "a renderer needs the mode cli",
    )?;
    require(
        raw.program
            .as_deref()
            .is_none_or(|program| raw.mode != "cli" && program.starts_with('/')),
        "program is an absolute path, for an engine joined by a bridge",
    )?;
    Ok(Engine {
        connection: connection(
            &raw.mode,
            raw.tcp,
            raw.uno,
            raw.cli,
            raw.family,
            raw.language,
            files,
        )?,
        program: raw.program,
        name: raw.name,
        order: raw.order,
        family: raw.family,
        domain: raw.domain,
        language: raw.language,
        description: raw.description,
        package: raw.package,
        tried: raw.tried,
    })
}

// --------------------------------------------------------------------------
// Le catalogue
// --------------------------------------------------------------------------

/// Les moteurs d'un Hub, dans l'ordre de leur rang. Un catalogue vit autant que le processus.
#[derive(Debug, PartialEq, Eq)]
pub struct Catalog {
    engines: Vec<Engine>,
}

static EMBEDDED: LazyLock<Catalog> = LazyLock::new(|| match Catalog::read(EMBEDDED_FILES) {
    Ok(catalog) => catalog,
    // Une description embarquée est une partie du programme : `engines.rs` les lit toutes à chaque
    // test, et un Hub qui ne peut pas les lire ne démarre pas.
    #[allow(clippy::panic)]
    Err(error) => panic!("{error}"),
});

impl Catalog {
    /// Lit chaque fichier `.toml` ; les autres fichiers sont ceux que les descriptions nomment.
    ///
    /// # Erreurs
    /// La première description refusée, ou deux moteurs de même nom ou de même rang.
    pub fn read(files: &[(&'static str, &'static str)]) -> Result<Catalog, EngineError> {
        let mut engines: Vec<Engine> = Vec::new();
        for (file, text) in files.iter().filter(|(file, _)| file.ends_with(SUFFIX)) {
            let refuse = |reason: String| EngineError {
                file: (*file).to_owned(),
                reason,
            };
            let engine = parse(file, text, files).map_err(refuse)?;
            if let Some(other) = engines
                .iter()
                .find(|other| other.name == engine.name || other.order == engine.order)
            {
                return Err(refuse(format!(
                    "same name or order as the engine {}",
                    other.name
                )));
            }
            engines.push(engine);
        }
        engines.sort_by_key(|engine| engine.order);
        Ok(Catalog { engines })
    }

    /// Les moteurs du binaire.
    #[must_use]
    pub fn embedded() -> &'static Catalog {
        &EMBEDDED
    }

    /// Les moteurs du binaire et ceux que `extra` ajoute, pour un Hub construit avec eux. La mémoire
    /// du catalogue n'est jamais rendue : on en construit un au démarrage.
    ///
    /// # Erreurs
    /// Voir [`Catalog::read`].
    pub fn extended(
        extra: &[(&'static str, &'static str)],
    ) -> Result<&'static Catalog, EngineError> {
        let files = [EMBEDDED_FILES, extra].concat();
        Ok(Box::leak(Box::new(Catalog::read(&files)?)))
    }

    #[must_use]
    pub fn engines(&self) -> &[Engine] {
        &self.engines
    }

    #[must_use]
    pub fn get(&self, name: &str) -> Option<&Engine> {
        self.engines.iter().find(|engine| engine.name == name)
    }
}
