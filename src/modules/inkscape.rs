//! Le module `cli` : un processus par requête, démarré avec la liste d'arguments de la description
//! du moteur.
//!
//! Pourquoi ce module existe
//! Un moteur en processus ne garde aucune session de script à rejoindre : chaque script s'exécute
//! donc dans un processus à lui. Ce processus ne doit hériter ni de l'environnement ni du jeton du
//! Hub, ne doit pas passer par un interpréteur de commandes, tourne dans le bac de `sandbox.rs` et
//! doit finir avec tous ses enfants quand son temps est écoulé. Les programmes, les arguments, l'environnement, le document, le
//! script d'état et l'aperçu viennent de `engines/<nom>.toml`. Le fichier, le type et les fonctions
//! qui portent le nom d'Inkscape sont l'interface que ses appelants emploient : le module sert tout
//! moteur `cli`, et ces fonctions donnent les commandes de la description d'Inkscape.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, Read};
#[cfg(unix)]
use std::os::unix::process::{CommandExt, ExitStatusExt};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver};
use std::thread;
use std::time::{Duration, Instant};

#[cfg(unix)]
use rustix::io::Errno;
#[cfg(unix)]
use rustix::process::{
    Pid, Signal, WaitId, WaitIdOptions, kill_process_group, test_kill_process_group, waitid,
};
use serde_json::{Map, Value, json};

use crate::artifacts;
#[cfg(windows)]
use crate::config;
use crate::config::Limits;
use crate::engines::{Argument, Catalog, CliSpec, CommandSpec, Connection, Language, Piece};
pub use crate::modules::ProcessSpec;
use crate::modules::{BackgroundRun, ExecReply, Health, Module, ModuleError, StateReply};
use crate::sandbox::{Access, OperatorRoots, Sandbox};
#[cfg(windows)]
use crate::windows_api::Job;

/// Le début du nom du fichier où un script est écrit, dans le répertoire de travail : il distingue les
/// fichiers du Hub de ceux qu'un script crée. La suite est propre à l'appel, puis vient le nom que
/// donne la description.
const SCRIPT_PREFIX: &str = "lmm-call-";
/// Les seules variables qu'un processus démarré hérite du Hub.
#[cfg(unix)]
pub const INHERITED_VARIABLES: [&str; 4] = ["PATH", "HOME", "LANG", "LC_ALL"];
/// Sous Windows Python et Inkscape ne démarrent pas sans la racine du système, le profil et les
/// dossiers temporaires.
#[cfg(windows)]
pub const INHERITED_VARIABLES: [&str; 10] = [
    "PATH",
    "HOME",
    "LANG",
    "LC_ALL",
    "SYSTEMROOT",
    "TEMP",
    "TMP",
    "USERPROFILE",
    "LOCALAPPDATA",
    "APPDATA",
];

/// Dit si `name` est l'une des variables héritées ; sous Windows la casse ne compte pas.
fn is_inherited(name: &OsString) -> bool {
    INHERITED_VARIABLES.iter().any(|allowed| {
        if cfg!(windows) {
            name.to_str()
                .is_some_and(|text| text.eq_ignore_ascii_case(allowed))
        } else {
            name == allowed
        }
    })
}

/// L'espace d'adressage d'un processus de script, par défaut.
pub const DEFAULT_MEMORY_BYTES: u64 = 2 * 1024 * 1024 * 1024;
/// Les fichiers ouverts qu'un processus de script peut tenir.
pub const OPEN_FILES_LIMIT: u64 = 256;
/// Combien de temps une capture peut prendre.
pub const CAPTURE_TIMEOUT: Duration = Duration::from_secs(30);
/// Combien de temps `inkscape --version` peut prendre.
pub const VERSION_TIMEOUT: Duration = Duration::from_secs(5);
/// Combien de temps le bac peut mettre à se monter pour son épreuve.
#[cfg(unix)]
const SANDBOX_TIMEOUT: Duration = Duration::from_secs(10);
/// Ce qu'une raison d'indisponibilité du bac peut citer de ce que bubblewrap a écrit.
#[cfg(unix)]
const SANDBOX_REASON_BYTES: usize = 4096;
/// Le préfixe de la ligne qu'un script affiche en dernier pour rendre une valeur.
pub const RESULT_PREFIX: &str = "LMM_RESULT: ";
/// Le préfixe de la ligne que l'amorce écrit en dernier sur le flux d'erreur.
pub const ERROR_PREFIX: &str = "LMM_ERROR: ";

/// La fin de la sortie d'erreur qui tient lieu de trace quand le langage n'en donne pas une que le
/// Hub sait isoler.
pub const TRACEBACK_BYTES: usize = 16 * 1024;

const POLL_INTERVAL: Duration = Duration::from_millis(10);
/// Combien de temps un groupe de processus tué peut mettre à disparaître avant que `run` rende quand même la main.
#[cfg(unix)]
const GROUP_GRACE: Duration = Duration::from_secs(2);
/// Combien de temps les lecteurs de sortie peuvent prendre une fois le groupe de processus disparu.
const OUTPUT_GRACE: Duration = Duration::from_secs(2);
const READ_CHUNK: usize = 64 * 1024;

/// Le document de travail d'Inkscape à sa création.
pub const EMPTY_DOCUMENT: &str = include_str!("../../engines/inkscape.document.svg");
/// L'amorce qui exécute un script Python : elle applique les limites, compile le script sous le nom
/// `<libremodular>` et signale une exception sur la dernière ligne du flux d'erreur.
/// Arguments : fichier du script, secondes de processeur, octets d'espace d'adressage, fichiers ouverts.
pub const SCRIPT_BOOTSTRAP: &str = concat!(
    include_str!("../../engines/limits.py"),
    include_str!("../../engines/python.run.py")
);
/// Le script d'état d'Inkscape : il applique les limites, refuse toute déclaration d'entité, ne
/// résout ni ne récupère jamais rien, et affiche l'état.
/// Arguments : document, secondes de processeur, octets d'espace d'adressage, fichiers ouverts.
pub const STATE_BOOTSTRAP: &str = concat!(
    include_str!("../../engines/limits.py"),
    include_str!("../../engines/inkscape.state.py")
);
/// L'amorce qui pose les mêmes limites que pour un script puis remplace le processus par un
/// programme : le document rendu vient d'un script, son rendu ne doit pas épuiser la machine.
/// Arguments : programme, secondes de processeur, octets d'espace d'adressage, fichiers ouverts,
/// puis les arguments du programme.
#[cfg(unix)]
pub const CAPTURE_BOOTSTRAP: &str = concat!(
    include_str!("../../engines/limits.py"),
    include_str!("../../engines/python.exec.py")
);

/// Les chemins nommés d'un moteur, tels que ses commandes les désignent.
pub type ProgramPaths = BTreeMap<String, PathBuf>;

/// Le nom des chemins qu'une description donne à son interpréteur, à ses extensions et à son
/// application, tels que [`InkscapePaths`] les remplace.
const INTERPRETER: &str = "interpreter";
const EXTENSIONS: &str = "extensions";
const APPLICATION: &str = "application";

/// Le dossier d'installation que la description fait chercher : le premier qui contient le repère,
/// sinon le premier, sinon le repli, même absent (le module le dira).
#[cfg(windows)]
fn windows_install_dir(windows: &crate::engines::WindowsSpec) -> PathBuf {
    let candidates: Vec<PathBuf> = windows
        .install_dirs
        .iter()
        .filter_map(|dir| {
            config::environment_values(&[dir.variable.as_str()])
                .pop()
                .map(|(_, value)| PathBuf::from(value))
                .filter(|base| base.is_absolute())
                .map(|base| base.join(&dir.tail))
        })
        .collect();
    let marker = windows.paths.get(&windows.marker);
    candidates
        .iter()
        .find(|dir| marker.is_some_and(|marker| dir.join(marker).is_file()))
        .or(candidates.first())
        .cloned()
        .unwrap_or_else(|| PathBuf::from(&windows.fallback_dir))
}

/// Les chemins de la description sur ce système. Ni un script ni la configuration ne les changent.
#[cfg(unix)]
#[must_use]
pub fn default_paths(cli: &CliSpec) -> ProgramPaths {
    cli.paths
        .iter()
        .map(|(name, path)| (name.clone(), PathBuf::from(path)))
        .collect()
}

/// Les chemins de la description sur ce système. Ni un script ni la configuration ne les changent.
/// Un moteur sans section Windows garde des chemins absents : il se dira injoignable.
#[cfg(windows)]
#[must_use]
pub fn default_paths(cli: &CliSpec) -> ProgramPaths {
    let Some(windows) = &cli.windows else {
        return ProgramPaths::new();
    };
    let root = windows_install_dir(windows);
    windows
        .paths
        .iter()
        .map(|(name, tail)| (name.clone(), root.join(tail)))
        .collect()
}

/// La description d'Inkscape, que le binaire porte toujours.
#[allow(clippy::panic)]
fn inkscape_spec() -> &'static CliSpec {
    match Catalog::embedded()
        .get("inkscape")
        .map(|engine| &engine.connection)
    {
        Some(Connection::Cli(cli)) => cli,
        // `engines.rs` lit les descriptions à chaque test : leur absence est un binaire mal construit.
        _ => panic!("engines/inkscape.toml does not describe a cli engine"),
    }
}

/// Où le module trouve les programmes qu'il démarre. Fixé à la construction : ni un script ni la
/// configuration ne peuvent les changer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InkscapePaths {
    pub python: PathBuf,
    pub extensions: PathBuf,
    pub inkscape: PathBuf,
}

impl Default for InkscapePaths {
    fn default() -> Self {
        let mut paths = default_paths(inkscape_spec());
        let mut take = |name: &str| paths.remove(name).unwrap_or_default();
        InkscapePaths {
            python: take(INTERPRETER),
            extensions: take(EXTENSIONS),
            inkscape: take(APPLICATION),
        }
    }
}

impl InkscapePaths {
    fn named(&self) -> ProgramPaths {
        ProgramPaths::from([
            (INTERPRETER.to_owned(), self.python.clone()),
            (EXTENSIONS.to_owned(), self.extensions.clone()),
            (APPLICATION.to_owned(), self.inkscape.clone()),
        ])
    }
}

/// Les opérations sur les fichiers dont le module a besoin. Le Hub les fournit, avec ses propres
/// contrôles : le module n'ouvre jamais un fichier lui-même.
pub trait WorkFiles: Send + Sync {
    /// Crée le document contenant `initial` quand il n'existe pas ; refuse tout sauf un fichier ordinaire
    /// privé de l'utilisateur.
    ///
    /// # Erreurs
    /// Pourquoi le document ne peut pas être utilisé.
    fn ensure_document(&self, path: &Path, initial: &[u8]) -> Result<(), String>;

    /// Après un script, rend le document à l'utilisateur seul ; ses droits ne font que se resserrer.
    ///
    /// # Erreurs
    /// Pourquoi le document ne peut pas être repris.
    fn reclaim_document(&self, path: &Path) -> Result<(), String>;

    /// Écrit le script dans un fichier privé créé pour lui.
    ///
    /// # Erreurs
    /// Pourquoi le script ne peut pas être écrit.
    fn write_script(&self, path: &Path, text: &[u8]) -> Result<(), String>;
}

/// Ce qu'un processus terminé a laissé.
#[derive(Debug)]
pub struct Finished {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// Les derniers [`TRACEBACK_BYTES`] de la sortie d'erreur, même quand `stderr` a été borné
    /// avant eux.
    pub stderr_tail: Vec<u8>,
}

/// Pourquoi un processus n'a produit aucun résultat.
#[derive(Debug)]
pub enum RunError {
    /// Le programme n'a pas pu être démarré.
    Start(io::Error),
    /// Le processus n'a pas pu être attendu.
    Wait(io::Error),
    /// Le temps s'est écoulé ; tout le groupe de processus a été tué.
    TimedOut,
}

impl fmt::Display for RunError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RunError::Start(error) => write!(f, "cannot start the process: {error}"),
            RunError::Wait(error) => write!(f, "cannot wait for the process: {error}"),
            RunError::TimedOut => f.write_str("the process did not finish in time and was killed"),
        }
    }
}

impl std::error::Error for RunError {}

/// Les valeurs qu'une commande peut recevoir ; une absente donne un texte vide, que la lecture de la
/// description a déjà exclu.
#[derive(Default, Clone, Copy)]
struct Values<'a> {
    script: Option<&'a Path>,
    document: Option<&'a Path>,
    work_dir: Option<&'a Path>,
    shared_dir: Option<&'a Path>,
    output: Option<&'a Path>,
    cpu_seconds: u32,
    memory_bytes: u64,
}

fn expand(argument: &Argument, paths: &ProgramPaths, values: &Values<'_>) -> OsString {
    let mut text = OsString::new();
    let path = |text: &mut OsString, value: Option<&Path>| {
        if let Some(value) = value {
            text.push(value);
        }
    };
    for piece in argument {
        match piece {
            Piece::Text(literal) => text.push(literal),
            Piece::Script => path(&mut text, values.script),
            Piece::Document => path(&mut text, values.document),
            Piece::WorkDir => path(&mut text, values.work_dir),
            Piece::SharedDir => path(&mut text, values.shared_dir),
            Piece::Output => path(&mut text, values.output),
            Piece::CpuSeconds => text.push(values.cpu_seconds.max(1).to_string()),
            Piece::MemoryBytes => text.push(values.memory_bytes.to_string()),
            Piece::OpenFiles => text.push(OPEN_FILES_LIMIT.to_string()),
            Piece::File(content) => text.push(content),
            Piece::Path(name) => path(&mut text, paths.get(name).map(PathBuf::as_path)),
        }
    }
    text
}

/// Le processus d'une commande de la description, depuis le répertoire de travail ou, sans lui, la
/// racine.
fn spec_of(
    command: &CommandSpec,
    paths: &ProgramPaths,
    env: Vec<(OsString, OsString)>,
    values: &Values<'_>,
) -> ProcessSpec {
    ProcessSpec {
        program: paths.get(&command.program).cloned().unwrap_or_default(),
        args: command
            .args
            .iter()
            .map(|argument| expand(argument, paths, values))
            .collect(),
        current_dir: values
            .work_dir
            .map_or_else(|| PathBuf::from("/"), Path::to_path_buf),
        env,
    }
}

/// L'environnement d'un processus : les variables héritées qui appartiennent à
/// [`INHERITED_VARIABLES`], un fil pour OpenBLAS, celles de la description, puis le document et le
/// répertoire de travail.
fn environment_of(
    cli: &CliSpec,
    paths: &ProgramPaths,
    inherited: &[(OsString, OsString)],
    document: Option<&Path>,
    work_dir: Option<&Path>,
) -> Vec<(OsString, OsString)> {
    let mut env: Vec<(OsString, OsString)> = inherited
        .iter()
        .filter(|(name, _)| is_inherited(name))
        .cloned()
        .collect();
    // OpenBLAS, que numpy charge, réserve des adresses par processeur : sous la limite d'espace
    // d'adressage, l'import ne finit pas.
    env.push(("OPENBLAS_NUM_THREADS".into(), "1".into()));
    for (name, value) in &cli.env {
        env.push((name.into(), expand(value, paths, &Values::default())));
    }
    if let Some(document) = document {
        env.push(("LMM_DOCUMENT".into(), document.as_os_str().to_owned()));
    }
    if let Some(work_dir) = work_dir {
        env.push(("LMM_WORK_DIR".into(), work_dir.as_os_str().to_owned()));
    }
    env
}

/// L'environnement des processus d'Inkscape ; `document` donne le document de travail et son
/// répertoire.
#[must_use]
pub fn process_environment(
    inherited: &[(OsString, OsString)],
    extensions: &Path,
    document: Option<(&Path, &Path)>,
) -> Vec<(OsString, OsString)> {
    let paths = ProgramPaths::from([(EXTENSIONS.to_owned(), extensions.to_path_buf())]);
    environment_of(
        inkscape_spec(),
        &paths,
        inherited,
        document.map(|(document, _)| document),
        document.map(|(_, work_dir)| work_dir),
    )
}

/// La commande qui exécute un script d'Inkscape : le texte du script n'est jamais sur la ligne de
/// commande.
#[must_use]
pub fn script_command(
    paths: &InkscapePaths,
    env: Vec<(OsString, OsString)>,
    work_dir: &Path,
    script_file: &Path,
    cpu_seconds: u32,
    memory_bytes: u64,
) -> ProcessSpec {
    let values = Values {
        script: Some(script_file),
        work_dir: Some(work_dir),
        cpu_seconds,
        memory_bytes,
        ..Values::default()
    };
    spec_of(&inkscape_spec().run, &paths.named(), env, &values)
}

/// La commande qui lit le document de travail d'Inkscape.
#[must_use]
pub fn state_command(
    paths: &InkscapePaths,
    env: Vec<(OsString, OsString)>,
    work_dir: &Path,
    document: &Path,
    cpu_seconds: u32,
    memory_bytes: u64,
) -> ProcessSpec {
    let values = Values {
        document: Some(document),
        work_dir: Some(work_dir),
        cpu_seconds,
        memory_bytes,
        ..Values::default()
    };
    spec_of(
        required(inkscape_spec().state.as_ref()),
        &paths.named(),
        env,
        &values,
    )
}

/// Une commande que la description d'Inkscape porte.
#[allow(clippy::panic)]
fn required(command: Option<&'static CommandSpec>) -> &'static CommandSpec {
    // Même raison que pour [`inkscape_spec`].
    command.unwrap_or_else(|| panic!("engines/inkscape.toml misses a command"))
}

/// La commande d'aperçu d'un moteur sur ce système.
fn preview_of(cli: &'static CliSpec) -> Option<&'static CommandSpec> {
    #[cfg(windows)]
    if let Some(preview) = cli.windows.as_ref().and_then(|w| w.preview.as_ref()) {
        return Some(preview);
    }
    cli.preview.as_ref()
}

/// La commande d'aperçu d'Inkscape, sous les limites d'un script : sous Unix par
/// [`CAPTURE_BOOTSTRAP`], sous Windows par l'objet de tâche de [`run`].
#[must_use]
pub fn capture_command(
    paths: &InkscapePaths,
    env: Vec<(OsString, OsString)>,
    work_dir: &Path,
    document: &Path,
    capture: &Path,
    cpu_seconds: u32,
    memory_bytes: u64,
) -> ProcessSpec {
    let values = Values {
        document: Some(document),
        work_dir: Some(work_dir),
        output: Some(capture),
        cpu_seconds,
        memory_bytes,
        ..Values::default()
    };
    spec_of(
        required(preview_of(inkscape_spec())),
        &paths.named(),
        env,
        &values,
    )
}

/// Les secondes de processeur d'une capture : son délai, sur chaque processeur à la fois, pour
/// qu'un rendu à plusieurs fils ne soit pas coupé avant le délai.
#[must_use]
pub fn capture_cpu_seconds() -> u32 {
    on_every_processor(CAPTURE_TIMEOUT.as_secs())
}

/// Le temps processeur d'un programme à plusieurs fils qui occupe chaque processeur pendant
/// `seconds` : la limite du système ne le coupe pas avant son délai.
fn on_every_processor(seconds: u64) -> u32 {
    let processors = thread::available_parallelism().map_or(1, usize::from);
    u32::try_from(seconds.saturating_mul(processors as u64)).unwrap_or(u32::MAX)
}

/// Ce qu'un tube a donné : son début, borné, et sa fin.
#[derive(Default)]
struct Drained {
    head: Vec<u8>,
    tail: Vec<u8>,
}

/// Lit un tube jusqu'au bout, en gardant au plus `limit` octets et un de plus, et les derniers
/// `tail_bytes` : le reste est lu et jeté, pour qu'un processus bavard ne bloque jamais sur un tube
/// plein. L'octet en trop fait dépasser la borne au point de sortie du Hub, qui coupe alors avec son
/// marqueur et pose `truncated`.
fn drain(
    mut pipe: impl Read + Send + 'static,
    limit: usize,
    tail_bytes: usize,
) -> Receiver<Drained> {
    let (sender, receiver) = mpsc::channel();
    thread::spawn(move || {
        let mut kept = Drained::default();
        let mut chunk = vec![0_u8; READ_CHUNK];
        loop {
            match pipe.read(&mut chunk) {
                Ok(0) => break,
                Ok(count) => {
                    let read = chunk.get(..count).unwrap_or_default();
                    let room = limit.saturating_add(1).saturating_sub(kept.head.len());
                    kept.head
                        .extend_from_slice(read.get(..count.min(room)).unwrap_or_default());
                    kept.tail.extend_from_slice(read);
                    let excess = kept.tail.len().saturating_sub(tail_bytes);
                    kept.tail.drain(..excess);
                }
                Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
                Err(_) => break,
            }
        }
        let _ = sender.send(kept);
    });
    receiver
}

fn collected(reader: Option<Receiver<Drained>>) -> Drained {
    // Un processus qui a quitté le groupe peut encore tenir le tube : sa sortie n'est pas attendue.
    reader
        .and_then(|receiver| receiver.recv_timeout(OUTPUT_GRACE).ok())
        .unwrap_or_default()
}

/// Attend qu'aucun processus ne porte plus l'identifiant du groupe `group`. Un processus abattu passe par
/// l'état de zombie puis par celui de mort avant de disparaître : rendre la main avant la disparition
/// laisse un observateur le voir encore, tantôt vivant, tantôt mort.
#[cfg(unix)]
fn wait_for_group_to_vanish(group: Pid) {
    let deadline = Instant::now() + GROUP_GRACE;
    while Instant::now() < deadline {
        if test_kill_process_group(group) == Err(Errno::SRCH) {
            return;
        }
        thread::sleep(Duration::from_millis(1));
    }
}

/// Démarre `spec` dans un nouveau groupe de processus, sans interpréteur de commandes et avec
/// exactement son environnement, et attend au plus `timeout`. Quoi qu'il arrive, tout processus
/// encore dans le groupe est tué, et a disparu, avant que l'appel ne rende.
///
/// # Erreurs
/// [`RunError`] quand le programme ne peut pas démarrer ou que le temps s'écoule.
#[cfg(unix)]
pub fn run(spec: &ProcessSpec, timeout: Duration, max_output: usize) -> Result<Finished, RunError> {
    run_with_input(spec, Stdio::null(), timeout, max_output)
}

/// `input` : l'entrée du processus ; un tube reste ouvert, vide, tant que l'appel dure.
#[cfg(unix)]
fn run_with_input(
    spec: &ProcessSpec,
    input: Stdio,
    timeout: Duration,
    max_output: usize,
) -> Result<Finished, RunError> {
    let mut child = Command::new(&spec.program)
        .args(&spec.args)
        .current_dir(&spec.current_dir)
        .env_clear()
        .envs(spec.env.iter().map(|(name, value)| (name, value)))
        .stdin(input)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .spawn()
        .map_err(RunError::Start)?;
    let group = Pid::from_child(&child);
    let stdout = child.stdout.take().map(|pipe| drain(pipe, max_output, 0));
    let stderr = child
        .stderr
        .take()
        .map(|pipe| drain(pipe, max_output, TRACEBACK_BYTES));
    let deadline = Instant::now() + timeout;
    let finished = loop {
        // NOWAIT laisse le chef non récolté : l'identifiant de son groupe de processus ne peut pas être
        // donné à un autre processus avant que le groupe soit tué plus bas.
        let options = WaitIdOptions::EXITED | WaitIdOptions::NOHANG | WaitIdOptions::NOWAIT;
        match waitid(WaitId::Pid(group), options) {
            Ok(Some(_)) => break true,
            Ok(None) | Err(Errno::INTR) => {}
            Err(_) => break true,
        }
        if Instant::now() >= deadline {
            break false;
        }
        thread::sleep(POLL_INTERVAL);
    };
    let _ = kill_process_group(group, Signal::KILL);
    let status = child.wait().map_err(RunError::Wait)?;
    wait_for_group_to_vanish(group);
    let stdout = collected(stdout);
    let stderr = collected(stderr);
    if !finished {
        return Err(RunError::TimedOut);
    }
    Ok(Finished {
        status,
        stdout: stdout.head,
        stderr: stderr.head,
        stderr_tail: stderr.tail,
    })
}

/// Démarre `spec` dans un objet de tâche, sans interpréteur de commandes et avec exactement son
/// environnement, et attend au plus `timeout`. Quoi qu'il arrive, tout processus encore dans l'objet est
/// tué avant que l'appel ne rende : le processus, ses descendants, et ce qui a quitté son parent.
///
/// # Erreurs
/// [`RunError`] quand le programme ne peut pas démarrer ou que le temps s'écoule.
#[cfg(windows)]
pub fn run(spec: &ProcessSpec, timeout: Duration, max_output: usize) -> Result<Finished, RunError> {
    let job = Job::new(
        DEFAULT_MEMORY_BYTES,
        u32::try_from(timeout.as_secs()).unwrap_or(u32::MAX),
    )
    .map_err(RunError::Start)?;
    let mut child = Command::new(&spec.program)
        .args(&spec.args)
        .current_dir(&spec.current_dir)
        .env_clear()
        .envs(spec.env.iter().map(|(name, value)| (name, value)))
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(RunError::Start)?;
    if let Err(error) = job.assign(&child) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(RunError::Start(error));
    }
    let stdout = child.stdout.take().map(|pipe| drain(pipe, max_output, 0));
    let stderr = child
        .stderr
        .take()
        .map(|pipe| drain(pipe, max_output, TRACEBACK_BYTES));
    let deadline = Instant::now() + timeout;
    let finished = loop {
        match child.try_wait() {
            Ok(Some(_)) => break true,
            Ok(None) => {}
            Err(_) => break true,
        }
        if Instant::now() >= deadline {
            break false;
        }
        thread::sleep(POLL_INTERVAL);
    };
    job.terminate();
    let status = child.wait().map_err(RunError::Wait)?;
    let stdout = collected(stdout);
    let stderr = collected(stderr);
    if !finished {
        return Err(RunError::TimedOut);
    }
    Ok(Finished {
        status,
        stdout: stdout.head,
        stderr: stderr.head,
        stderr_tail: stderr.tail,
    })
}

/// bubblewrap rend la fin par un signal comme le fait un interpréteur de commandes, 128 plus son
/// numéro : le statut redevient celui du signal, pour que la réponse le nomme.
#[cfg(unix)]
fn status_through_the_sandbox(mut finished: Finished) -> Finished {
    if let Some(number) = finished
        .status
        .code()
        .and_then(|code| code.checked_sub(128))
        .filter(|number| (1..=64).contains(number))
    {
        finished.status = ExitStatus::from_raw(number);
    }
    finished
}

fn signal_name(number: i32) -> &'static str {
    match number {
        6 => " (SIGABRT)",
        9 => " (SIGKILL)",
        11 => " (SIGSEGV)",
        13 => " (SIGPIPE)",
        15 => " (SIGTERM)",
        24 => " (SIGXCPU)",
        25 => " (SIGXFSZ)",
        _ => "",
    }
}

#[cfg(unix)]
fn signal_of(status: ExitStatus) -> Option<i32> {
    status.signal()
}

/// Windows n'a pas de signal : un processus tué a un code de sortie.
#[cfg(windows)]
fn signal_of(_status: ExitStatus) -> Option<i32> {
    None
}

/// Comment un processus s'est terminé, sans inventer de trace d'appels.
#[must_use]
pub fn describe_status(status: ExitStatus) -> String {
    if let Some(code) = status.code() {
        format!("the process exited with code {code}")
    } else if let Some(number) = signal_of(status) {
        format!(
            "the process was ended by signal {number}{}",
            signal_name(number)
        )
    } else {
        "the process ended without an exit code".to_owned()
    }
}

/// Détache la dernière ligne de `text` quand elle commence par `prefix` : le texte sans cette ligne,
/// et ce qui suit le préfixe.
fn take_last_line<'a>(text: &'a str, prefix: &str) -> Option<(&'a str, &'a str)> {
    let body = text.strip_suffix('\n').unwrap_or(text);
    let (before, last) = match body.rfind('\n') {
        Some(at) => (body.get(..=at)?, body.get(at + 1..)?),
        None => ("", body),
    };
    last.strip_prefix(prefix).map(|rest| (before, rest))
}

/// `stdout` sans sa ligne `LMM_RESULT`, et la valeur qu'elle portait.
#[must_use]
pub fn split_result(stdout: &str) -> (String, Value) {
    if let Some((before, rest)) = take_last_line(stdout, RESULT_PREFIX)
        && let Ok(value) = serde_json::from_str::<Value>(rest)
    {
        return (before.to_owned(), value);
    }
    (stdout.to_owned(), Value::Null)
}

fn text_of(object: &Map<String, Value>, key: &str) -> String {
    object
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// `stderr` sans la ligne `LMM_ERROR` de l'amorce (et le saut de ligne que l'amorce a mis avant
/// elle), et l'erreur qu'elle portait.
#[must_use]
pub fn split_error(stderr: &str) -> (String, Option<Value>) {
    if let Some((before, rest)) = take_last_line(stderr, ERROR_PREFIX)
        && let Ok(Value::Object(error)) = serde_json::from_str::<Value>(rest)
    {
        let before = before.strip_suffix('\n').unwrap_or(before);
        let error = json!({
            "type": text_of(&error, "type"),
            "message": text_of(&error, "message"),
            "traceback": text_of(&error, "traceback"),
        });
        return (before.to_owned(), Some(error));
    }
    (stderr.to_owned(), None)
}

/// La réponse à un script, d'après ce que son processus a laissé.
#[must_use]
pub fn script_reply(finished: &Finished) -> ExecReply {
    let (stdout, result) = split_result(&String::from_utf8_lossy(&finished.stdout));
    let (stderr, error) = split_error(&String::from_utf8_lossy(&finished.stderr));
    let error = match error {
        Some(error) => Some(error),
        None if !finished.status.success() => Some(json!({
            "type": "ProcessError",
            "message": describe_status(finished.status),
            "traceback": "",
        })),
        None => None,
    };
    ExecReply {
        ok: error.is_none(),
        stdout,
        stderr,
        result: if error.is_none() { result } else { Value::Null },
        error: error.unwrap_or(Value::Null),
    }
}

/// La fin d'une sortie d'erreur, depuis le début d'une ligne quand la coupe en tombe au milieu.
fn traceback_of(finished: &Finished) -> String {
    let tail = &finished.stderr_tail;
    let text = String::from_utf8_lossy(tail);
    if tail.len() < TRACEBACK_BYTES {
        return text.into_owned();
    }
    match text.split_once('\n') {
        Some((_, whole)) if !whole.is_empty() => whole.to_owned(),
        _ => text.into_owned(),
    }
}

/// La réponse à un script d'un langage que le Hub ne lit pas : l'échec est celui du processus, et sa
/// trace est la fin de ce qu'il a écrit sur sa sortie d'erreur.
#[must_use]
pub fn process_reply(finished: &Finished) -> ExecReply {
    let (stdout, result) = split_result(&String::from_utf8_lossy(&finished.stdout));
    let ok = finished.status.success();
    ExecReply {
        ok,
        stdout,
        stderr: String::from_utf8_lossy(&finished.stderr).into_owned(),
        result: if ok { result } else { Value::Null },
        error: if ok {
            Value::Null
        } else {
            json!({
                "type": "ProcessError",
                "message": describe_status(finished.status),
                "traceback": traceback_of(finished),
            })
        },
    }
}

/// La réponse d'un moteur de rendu qui s'est terminé sans erreur et sans rien rendre : ce que le
/// programme a écrit sur sa sortie d'erreur dit pourquoi.
fn nothing_rendered(answer: ExecReply, finished: &Finished) -> ExecReply {
    ExecReply {
        ok: false,
        result: Value::Null,
        error: json!({
            "type": "NoOutput",
            "message": "the process ended without an error and wrote no file, or only empty ones, \
                        in the work and exchange directories",
            "traceback": traceback_of(finished),
        }),
        ..answer
    }
}

/// La version que la commande de version a affichée : le mot qui suit `prefix` en tête de ligne.
fn parse_version(output: &str, prefix: &str) -> Option<String> {
    output.lines().find_map(|line| {
        let mut words = line.split_whitespace();
        (words.next() == Some(prefix))
            .then(|| words.next().map(str::to_owned))
            .flatten()
    })
}

/// La place unique d'un moteur dans un atelier, libre ou prise. Contrairement à un verrou, la prise
/// passe d'un fil à un autre : un travail en arrière-plan la garde jusqu'à sa fin.
struct Held(Arc<AtomicBool>);

impl Held {
    fn take(busy: &Arc<AtomicBool>) -> Result<Held, ModuleError> {
        if busy.swap(true, Ordering::Acquire) {
            Err(ModuleError::Busy)
        } else {
            Ok(Held(Arc::clone(busy)))
        }
    }
}

impl Drop for Held {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Release);
    }
}

/// Un script écrit dans l'atelier, prêt à partir, sur un moteur pris pour lui.
struct Prepared {
    _held: Held,
    script_file: PathBuf,
    document: Option<PathBuf>,
    access: Access,
    spec: ProcessSpec,
    /// Les répertoires où un moteur de rendu doit avoir écrit, et ce qu'ils contenaient.
    rendered: Option<(Vec<PathBuf>, artifacts::Snapshot)>,
    timeout: Duration,
}

/// La borne d'adresses d'un script qui reçoit la carte graphique : sous 4 Gio le pilote de NVIDIA ne
/// compile plus ses programmes (mesure), et une grande scène demande de la marge.
const GPU_MEMORY_BYTES: u64 = 8 << 30;

/// Le module d'un moteur en processus : aucun processus persistant, un processus par requête.
pub struct InkscapeModule {
    name: &'static str,
    cli: &'static CliSpec,
    paths: ProgramPaths,
    limits: Limits,
    memory_bytes: u64,
    inherited: Vec<(OsString, OsString)>,
    files: Arc<dyn WorkFiles>,
    busy: Arc<AtomicBool>,
    calls: AtomicU64,
    exchange_dir: Option<PathBuf>,
    gpu: bool,
    sandbox: Option<Arc<Sandbox>>,
}

impl InkscapeModule {
    /// Le module d'Inkscape. `inherited` contient les valeurs du Hub pour [`INHERITED_VARIABLES`] ;
    /// tout le reste y est ignoré. `files` effectue les opérations sur les fichiers.
    #[must_use]
    pub fn new(
        paths: InkscapePaths,
        limits: Limits,
        inherited: Vec<(OsString, OsString)>,
        files: Arc<dyn WorkFiles>,
    ) -> Self {
        InkscapeModule::from_engine(
            "inkscape",
            inkscape_spec(),
            paths.named(),
            limits,
            inherited,
            files,
        )
    }

    /// Le module du moteur `name` décrit par `cli`, avec les chemins `paths`.
    #[must_use]
    pub fn from_engine(
        name: &'static str,
        cli: &'static CliSpec,
        paths: ProgramPaths,
        limits: Limits,
        inherited: Vec<(OsString, OsString)>,
        files: Arc<dyn WorkFiles>,
    ) -> Self {
        InkscapeModule {
            name,
            cli,
            paths,
            limits,
            memory_bytes: cli
                .memory_gib
                .map_or(DEFAULT_MEMORY_BYTES, |gib| u64::from(gib) << 30),
            inherited,
            files,
            busy: Arc::default(),
            calls: AtomicU64::new(0),
            exchange_dir: None,
            gpu: false,
            sandbox: None,
        }
    }

    /// Le même module, dont les processus tournent dans ce bac. Sans bac, il est injoignable.
    #[must_use]
    pub fn with_sandbox(mut self, sandbox: Arc<Sandbox>) -> Self {
        self.sandbox = Some(sandbox);
        self
    }

    /// Le même module, dont les scripts reçoivent ce répertoire dans `LMM_SHARED_DIR`.
    #[must_use]
    pub fn with_exchange_dir(mut self, dir: Option<PathBuf>) -> Self {
        self.exchange_dir = dir;
        self
    }

    /// Le même module, dont les scripts reçoivent la carte graphique : elle s'ajoute au bac de leur
    /// seul processus, qui l'apprend par `LMM_GPU`.
    #[must_use]
    pub fn with_gpu(mut self, gpu: bool) -> Self {
        self.gpu = gpu;
        self
    }

    /// Le même module avec une autre limite d'espace d'adressage pour ses processus.
    #[must_use]
    pub fn with_memory_limit(mut self, bytes: u64) -> Self {
        self.memory_bytes = bytes;
        self
    }

    /// Le processus d'une commande qui touche le répertoire de travail.
    fn process(&self, command: &CommandSpec, values: &Values<'_>) -> ProcessSpec {
        let mut env = environment_of(
            self.cli,
            &self.paths,
            &self.inherited,
            values.document,
            values.work_dir,
        );
        if let Some(dir) = &self.exchange_dir {
            env.push(("LMM_SHARED_DIR".into(), dir.as_os_str().to_owned()));
        }
        spec_of(command, &self.paths, env, values)
    }

    fn values<'a>(&self, work_dir: &'a Path, document: Option<&'a Path>) -> Values<'a> {
        Values {
            document,
            work_dir: Some(work_dir),
            cpu_seconds: self.limits.default_timeout_s,
            memory_bytes: self.memory_bytes,
            ..Values::default()
        }
    }

    /// Ce qu'une commande de ce moteur voit : les chemins de sa description et ses programmes, et
    /// selon la commande l'atelier et les répertoires de l'opérateur.
    fn access(&self, work_dir: Option<&Path>, operator: OperatorRoots) -> Access {
        let mut system: Vec<PathBuf> = self.cli.sandbox.read.iter().map(PathBuf::from).collect();
        system.extend(self.paths.values().cloned());
        Access {
            system,
            work_dir: work_dir.map(Path::to_path_buf),
            exchange_dir: work_dir.and(self.exchange_dir.clone()),
            exchange_writable: operator == OperatorRoots::AsDeclared,
            output: None,
            operator,
            processes: self.cli.sandbox.processes,
            gpu: false,
        }
    }

    /// La commande telle qu'elle s'exécute : dans le bac, sans autre voie.
    #[cfg(unix)]
    fn confined(&self, spec: &ProcessSpec, access: &Access) -> Result<ProcessSpec, ModuleError> {
        let unavailable = |why: String| {
            ModuleError::Unavailable(format!(
                "{} runs only inside its sandbox, which cannot be set up: {why}",
                self.name
            ))
        };
        self.sandbox
            .as_deref()
            .ok_or_else(|| unavailable("this Hub was given none".to_owned()))?
            .wrap(spec, access)
            .map_err(unavailable)
    }

    #[cfg(unix)]
    fn launch(
        &self,
        spec: &ProcessSpec,
        access: &Access,
        timeout: Duration,
    ) -> Result<Finished, ModuleError> {
        let confined = self.confined(spec, access)?;
        // Le lanceur lit ce tube pour savoir que le Hub vit encore avant de lancer le programme.
        run_with_input(
            &confined,
            Stdio::piped(),
            timeout,
            self.limits.max_output_bytes,
        )
        .map(status_through_the_sandbox)
        .map_err(run_error)
    }

    /// Windows n'a pas ce bac : seul un moteur dont la description porte une table `windows` y
    /// tourne, sous les limites de son objet de tâche et la garde de scripts du Hub.
    #[cfg(windows)]
    fn launch(
        &self,
        spec: &ProcessSpec,
        _: &Access,
        timeout: Duration,
    ) -> Result<Finished, ModuleError> {
        self.ready_for_windows()?;
        run(spec, timeout, self.limits.max_output_bytes).map_err(run_error)
    }

    #[cfg(windows)]
    fn ready_for_windows(&self) -> Result<(), ModuleError> {
        if self.cli.windows.is_some() {
            Ok(())
        } else {
            Err(ModuleError::Unavailable(format!(
                "{} runs only inside its sandbox, which Windows does not have",
                self.name
            )))
        }
    }

    /// Monte le bac avec ces accès sans rien y exécuter : un bac impossible se dit comme tel, et
    /// jamais comme l'échec d'un script.
    #[cfg(unix)]
    fn ready(&self, access: &Access, current_dir: &Path) -> Result<(), ModuleError> {
        let nothing = ProcessSpec {
            program: PathBuf::new(),
            args: Vec::new(),
            current_dir: current_dir.to_path_buf(),
            env: environment_of(self.cli, &self.paths, &self.inherited, None, None),
        };
        let finished = self.launch(&nothing, access, SANDBOX_TIMEOUT)?;
        if finished.status.success() {
            return Ok(());
        }
        let said = &finished.stderr;
        let said = String::from_utf8_lossy(said.get(..SANDBOX_REASON_BYTES).unwrap_or(said));
        Err(ModuleError::Unavailable(format!(
            "{} runs only inside its sandbox, which cannot be set up: {}",
            self.name,
            said.lines().next().unwrap_or("bubblewrap gave no reason")
        )))
    }

    #[cfg(windows)]
    fn ready(&self, _: &Access, _: &Path) -> Result<(), ModuleError> {
        self.ready_for_windows()
    }

    fn version(&self) -> Option<String> {
        let version = &self.cli.version;
        let env = environment_of(self.cli, &self.paths, &self.inherited, None, None);
        let spec = spec_of(&version.command, &self.paths, env, &Values::default());
        // Un programme que l'opérateur installe lui-même (`operator_paths`) peut avoir son interpréteur et
        // ses bibliothèques dans un répertoire déclaré : sans le lire, sa version ne se lit pas.
        let operator = if self.cli.operator_paths.is_empty() {
            OperatorRoots::Hidden
        } else {
            OperatorRoots::Readable
        };
        let access = self.access(None, operator);
        let finished = self.launch(&spec, &access, VERSION_TIMEOUT).ok()?;
        if !finished.status.success() {
            return None;
        }
        parse_version(&String::from_utf8_lossy(&finished.stdout), &version.prefix)
            .or_else(|| parse_version(&String::from_utf8_lossy(&finished.stderr), &version.prefix))
    }

    /// Le premier programme ou fichier que la commande d'exécution nomme et qui manque : sans lui,
    /// aucun script ne peut partir.
    fn missing_program(&self) -> Option<&Path> {
        let run = &self.cli.run;
        let named = run.args.iter().flatten().filter_map(|piece| match piece {
            Piece::Path(name) => Some(name),
            _ => None,
        });
        std::iter::once(&run.program)
            .chain(named)
            .filter_map(|name| self.paths.get(name))
            .map(PathBuf::as_path)
            .find(|path| !path.exists())
    }

    /// Le premier chemin que l'opérateur devait déclarer et qui ne l'est pas.
    fn undeclared_path(&self) -> Option<&str> {
        self.cli
            .operator_paths
            .iter()
            .map(String::as_str)
            .find(|name| !self.paths.contains_key(*name))
    }

    /// Ce que l'opérateur lit quand le programme d'un moteur qu'il installe lui-même manque.
    fn install_hint(&self) -> String {
        self.cli
            .install_hint
            .as_ref()
            .map_or_else(String::new, |hint| format!(" To install it: {hint}"))
    }

    fn installed(&self) -> Result<(), ModuleError> {
        if let Some(name) = self.undeclared_path() {
            return Err(ModuleError::Unavailable(format!(
                "{0} needs `{1}` declared in the configuration of the Hub, in [apps.{0}.paths].{2}",
                self.name,
                name,
                self.install_hint()
            )));
        }
        self.missing_program().map_or(Ok(()), |missing| {
            Err(ModuleError::Unavailable(if self.cli.install_hint.is_some() {
                format!(
                    "{} is not installed: {} is missing.{}",
                    self.name,
                    missing.display(),
                    self.install_hint()
                )
            } else {
                format!(
                    "{} is not installed: {} is missing; `libremodular-mcp engines` names the package",
                    self.name,
                    missing.display()
                )
            }))
        })
    }

    /// Prend le moteur, monte son bac à l'épreuve et écrit le script : tout ce qui peut refuser un
    /// script avant qu'il parte.
    fn prepare(
        &self,
        script: &str,
        timeout_s: u32,
        cpu_seconds: u32,
        work_dir: &Path,
    ) -> Result<Prepared, ModuleError> {
        let held = Held::take(&self.busy)?;
        let mut access = self.access(Some(work_dir), OperatorRoots::AsDeclared);
        access.gpu = self.gpu;
        self.ready(&access, work_dir)?;
        self.installed()?;
        let document = self.document(work_dir)?;
        remove_leftover_scripts(work_dir, &self.cli.script_name);
        let script_file = work_dir.join(format!(
            "{SCRIPT_PREFIX}{}-{}-{}",
            std::process::id(),
            self.calls.fetch_add(1, Ordering::Relaxed),
            self.cli.script_name
        ));
        self.files
            .write_script(&script_file, script.as_bytes())
            .map_err(|why| {
                ModuleError::Unavailable(format!("the script cannot be written: {why}"))
            })?;
        let mut values = Values {
            script: Some(&script_file),
            shared_dir: self.exchange_dir.as_deref(),
            cpu_seconds,
            ..self.values(work_dir, document.as_deref())
        };
        if self.gpu {
            values.memory_bytes = values.memory_bytes.max(GPU_MEMORY_BYTES);
        }
        let mut spec = self.process(&self.cli.run, &values);
        if self.gpu {
            spec.env.push(("LMM_GPU".into(), "1".into()));
        }
        // Pris après l'écriture du script, qui ne compte pas comme un fichier produit.
        let rendered = self.cli.renderer.then(|| {
            let produced_in: Vec<PathBuf> = std::iter::once(work_dir.to_path_buf())
                .chain(self.exchange_dir.clone())
                .collect();
            let before = snapshot_of(&produced_in);
            (produced_in, before)
        });
        Ok(Prepared {
            _held: held,
            script_file,
            document,
            access,
            spec,
            rendered,
            timeout: Duration::from_secs(u64::from(timeout_s)),
        })
    }

    /// Exécute le script préparé et lit sa réponse ; le moteur est libre au retour.
    fn complete(&self, prepared: Prepared) -> Result<ExecReply, ModuleError> {
        let outcome = self.launch(&prepared.spec, &prepared.access, prepared.timeout);
        // Le script ne reste sur le disque que pendant son exécution.
        let _ = std::fs::remove_file(&prepared.script_file);
        // Que le script ait réussi ou non. Un document qui ne peut pas être repris (lien, autre
        // type) est refusé avec sa raison au script ou à l'état suivant.
        if let Some(document) = &prepared.document {
            let _ = self.files.reclaim_document(document);
        }
        let reply = if self.cli.language == Language::Python {
            script_reply
        } else {
            process_reply
        };
        outcome.map(|finished| {
            let answer = reply(&finished);
            match &prepared.rendered {
                Some((produced_in, before))
                    if answer.ok && !snapshot_of(produced_in).wrote_since(before) =>
                {
                    nothing_rendered(answer, &finished)
                }
                _ => answer,
            }
        })
    }

    /// Le document de travail, créé s'il n'existe pas ; `None` pour un moteur qui n'en garde pas.
    fn document(&self, work_dir: &Path) -> Result<Option<PathBuf>, ModuleError> {
        let Some(described) = &self.cli.document else {
            return Ok(None);
        };
        let document = work_dir.join(&described.name);
        self.files
            .ensure_document(&document, described.initial.as_bytes())
            .map_err(|why| {
                ModuleError::Unavailable(format!("the working document cannot be used: {why}"))
            })?;
        Ok(Some(document))
    }

    fn read_state(
        &self,
        command: &CommandSpec,
        values: &Values<'_>,
        warnings: &mut Vec<String>,
    ) -> Result<Value, ModuleError> {
        let spec = self.process(command, values);
        let timeout = Duration::from_secs(u64::from(self.limits.default_timeout_s));
        let access = self.access(values.work_dir, OperatorRoots::Readable);
        let finished = self.launch(&spec, &access, timeout)?;
        let (_, error) = split_error(&String::from_utf8_lossy(&finished.stderr));
        let parsed = serde_json::from_slice::<Value>(&finished.stdout).ok();
        let state = match (finished.status.success(), parsed, error) {
            (true, Some(state @ Value::Object(_)), _) => state,
            (_, _, Some(error)) => {
                let field = |key: &str| {
                    error
                        .get(key)
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned()
                };
                warnings.push(format!(
                    "the document was not read: {}: {}",
                    field("type"),
                    field("message")
                ));
                json!({})
            }
            _ => {
                warnings.push(format!(
                    "the document was not read: {}",
                    describe_status(finished.status)
                ));
                json!({})
            }
        };
        Ok(state)
    }

    fn capture(
        &self,
        command: &CommandSpec,
        values: &Values<'_>,
        capture: &Path,
        warnings: &mut Vec<String>,
    ) -> Option<PathBuf> {
        let values = Values {
            output: Some(capture),
            cpu_seconds: capture_cpu_seconds(),
            ..*values
        };
        let spec = self.process(command, &values);
        // Le bac ne montre que ce fichier du répertoire des captures : il existe avant d'être monté.
        // Sans bac, sous Windows, le moteur le crée lui-même.
        if cfg!(unix)
            && let Err(why) = self.files.write_script(capture, b"")
        {
            warnings.push(format!("no capture: the file cannot be created: {why}"));
            return None;
        }
        let mut access = self.access(values.work_dir, OperatorRoots::Readable);
        access.output = Some(capture.to_path_buf());
        let failure = match self.launch(&spec, &access, CAPTURE_TIMEOUT) {
            Ok(finished) if !finished.status.success() => {
                format!("{} failed, {}", self.name, describe_status(finished.status))
            }
            Ok(_)
                if cfg!(windows) || std::fs::metadata(capture).is_ok_and(|made| made.len() > 0) =>
            {
                return Some(capture.to_path_buf());
            }
            Ok(_) => format!("{} wrote nothing", self.name),
            Err(ModuleError::Timeout) => RunError::TimedOut.to_string(),
            Err(error) => error.to_string(),
        };
        if cfg!(unix) {
            let _ = std::fs::remove_file(capture);
        }
        warnings.push(format!("no capture: {failure}"));
        None
    }
}

fn snapshot_of(directories: &[PathBuf]) -> artifacts::Snapshot {
    let roots: Vec<&Path> = directories.iter().map(PathBuf::as_path).collect();
    artifacts::snapshot(&roots)
}

/// Dit si quelque chose, un lien compris, porte le nom du document de travail. Un simple `stat` :
/// ce qui s'y trouve est contrôlé par les opérations sur les fichiers du Hub.
fn document_exists(path: &Path) -> bool {
    !matches!(
        std::fs::symlink_metadata(path),
        Err(error) if error.kind() == io::ErrorKind::NotFound
    )
}

/// Retire les scripts qu'un Hub arrêté en plein appel a laissés dans ce répertoire : il appartient
/// à un seul Hub, qui n'exécute qu'un script à la fois.
fn remove_leftover_scripts(work_dir: &Path, script_name: &str) {
    let Ok(entries) = std::fs::read_dir(work_dir) else {
        return;
    };
    let suffix = format!("-{script_name}");
    for entry in entries.flatten() {
        let name = entry.file_name();
        let left = name
            .to_str()
            .is_some_and(|name| name.starts_with(SCRIPT_PREFIX) && name.ends_with(&suffix));
        if left {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

fn run_error(error: RunError) -> ModuleError {
    match error {
        RunError::TimedOut => ModuleError::Timeout,
        other => ModuleError::Unavailable(other.to_string()),
    }
}

impl Module for InkscapeModule {
    /// Sous Windows un moteur décrit pour Windows n'a pas de bac : la garde de scripts reste.
    fn isolated(&self) -> bool {
        !cfg!(windows) || self.cli.windows.is_none()
    }

    fn health(&self) -> Health {
        if self.paths.is_empty()
            || self.undeclared_path().is_some()
            || self.missing_program().is_some()
        {
            return Health::default();
        }
        match self.version() {
            Some(version) => Health {
                connected: true,
                app_version: Some(version),
                bridge_version: None,
            },
            None => Health::default(),
        }
    }

    fn execute(
        &self,
        script: &str,
        timeout_s: u32,
        work_dir: &Path,
    ) -> Result<ExecReply, ModuleError> {
        let cpu_seconds = if self.cli.every_processor {
            on_every_processor(u64::from(timeout_s))
        } else {
            timeout_s
        };
        let prepared = self.prepare(script, timeout_s, cpu_seconds, work_dir)?;
        self.complete(prepared)
    }

    fn background(
        self: Arc<Self>,
        script: &str,
        timeout_s: u32,
        work_dir: &Path,
    ) -> Option<Result<BackgroundRun, ModuleError>> {
        let cpu_seconds = on_every_processor(u64::from(timeout_s));
        Some(
            self.prepare(script, timeout_s, cpu_seconds, work_dir)
                .map(|prepared| -> BackgroundRun { Box::new(move || self.complete(prepared)) }),
        )
    }

    fn state(&self, capture_path: &Path, work_dir: &Path) -> Result<StateReply, ModuleError> {
        let _running = Held::take(&self.busy)?;
        self.ready(
            &self.access(Some(work_dir), OperatorRoots::Readable),
            work_dir,
        )?;
        self.installed()?;
        let app_version = self.version();
        let reply = |state: Value, screenshot: Option<PathBuf>, warnings: Vec<String>| StateReply {
            state,
            screenshot,
            warnings,
            app_version,
            bridge_version: None,
        };
        // Regarder n'est pas créer : le document est fait par le premier script, et un document absent
        // est signalé comme tel plutôt qu'inventé.
        if let Some(described) = &self.cli.document
            && !document_exists(&work_dir.join(&described.name))
        {
            let warning = "no document yet: the working document is created by the first script";
            return Ok(reply(json!({}), None, vec![warning.to_owned()]));
        }
        let document = self.document(work_dir)?;
        let values = self.values(work_dir, document.as_deref());
        let mut warnings = Vec::new();
        let state = match &self.cli.state {
            Some(command) => self.read_state(command, &values, &mut warnings)?,
            None => json!({}),
        };
        let screenshot = preview_of(self.cli)
            .and_then(|command| self.capture(command, &values, capture_path, &mut warnings));
        Ok(reply(state, screenshot, warnings))
    }

    /// Aucun processus ne survit à une requête : il n'y a rien à libérer, et une application que
    /// l'opérateur a ouverte n'est jamais touchée.
    fn close(&self) {}
}
