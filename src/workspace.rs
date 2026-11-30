//! L'atelier d'un Hub : ses répertoires de travail, d'échange et de captures.
//!
//! Pourquoi ce module existe
//! En transport stdio chaque client lance son propre Hub, sur le même répertoire d'exécution. Sans
//! séparation, le script ou le document d'un client est écrasé par un autre. Chaque Hub prend donc
//! un atelier sous un verrou qu'il garde tant qu'il vit. Le premier atelier est le répertoire
//! d'exécution lui-même, pour qu'un client seul retrouve toujours ses documents ; les autres sont
//! sous `workspaces/`.

use std::fmt;
use std::fs::{self, File};
use std::path::{Path, PathBuf};

use crate::security::{SecurityError, ensure_private_dir, try_lock_private_file};

/// Le nom du premier atelier.
pub const FIRST: &str = "1";
/// Le répertoire des verrous et des ateliers autres que le premier.
pub const WORKSPACES_DIR: &str = "workspaces";
/// Le nombre d'ateliers qu'un Hub essaie avant de renoncer.
const MAX_WORKSPACES: u32 = 256;

/// Pourquoi aucun atelier n'a été pris.
#[derive(Debug)]
pub enum WorkspaceError {
    /// L'atelier nommé appartient à un Hub vivant.
    Held(String),
    /// Tous les ateliers sont pris.
    NoneFree,
    Unsafe(SecurityError),
}

impl fmt::Display for WorkspaceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WorkspaceError::Held(name) => write!(
                f,
                "the workspace \"{name}\" is held by another running Hub; give this client \
                 another LIBREMODULAR_WORKSPACE, or none"
            ),
            WorkspaceError::NoneFree => write!(f, "the {MAX_WORKSPACES} workspaces are all held"),
            WorkspaceError::Unsafe(error) => error.fmt(f),
        }
    }
}

impl std::error::Error for WorkspaceError {}

impl From<SecurityError> for WorkspaceError {
    fn from(error: SecurityError) -> Self {
        WorkspaceError::Unsafe(error)
    }
}

/// Un atelier tenu : le verrou est libéré quand la valeur disparaît, ou à la mort du processus.
#[derive(Debug)]
pub struct Workspace {
    dir: PathBuf,
    _lock: File,
}

impl Workspace {
    /// Prend l'atelier `requested`, ou sans nom le premier atelier libre, sous `runtime_dir`, et
    /// prépare ses répertoires privés.
    ///
    /// # Erreurs
    /// [`WorkspaceError::Held`] quand l'atelier nommé est pris : le partager mêlerait deux clients.
    pub fn claim(runtime_dir: &Path, requested: Option<&str>) -> Result<Workspace, WorkspaceError> {
        let root = runtime_dir.join(WORKSPACES_DIR);
        ensure_private_dir(runtime_dir)?;
        ensure_private_dir(&root)?;
        let claimed = match requested {
            Some(name) => Workspace::try_claim(runtime_dir, &root, name)?
                .ok_or_else(|| WorkspaceError::Held(name.to_owned()))?,
            None => Workspace::first_free(runtime_dir, &root)?,
        };
        ensure_private_dir(&claimed.dir)?;
        ensure_private_dir(&claimed.work_root())?;
        ensure_private_dir(&claimed.captures_dir())?;
        ensure_private_dir(&claimed.exchange_dir())?;
        Ok(claimed)
    }

    fn first_free(runtime_dir: &Path, root: &Path) -> Result<Workspace, WorkspaceError> {
        for number in 1..=MAX_WORKSPACES {
            if let Some(claimed) = Workspace::try_claim(runtime_dir, root, &number.to_string())? {
                return Ok(claimed);
            }
        }
        Err(WorkspaceError::NoneFree)
    }

    fn try_claim(
        runtime_dir: &Path,
        root: &Path,
        name: &str,
    ) -> Result<Option<Workspace>, WorkspaceError> {
        let lock = try_lock_private_file(&root.join(format!("{name}.lock")))?;
        Ok(lock.map(|lock| Workspace {
            dir: if name == FIRST {
                runtime_dir.to_path_buf()
            } else {
                root.join(name)
            },
            _lock: lock,
        }))
    }

    #[must_use]
    pub fn work_root(&self) -> PathBuf {
        self.dir.join("work")
    }

    #[must_use]
    pub fn captures_dir(&self) -> PathBuf {
        self.dir.join("captures")
    }

    /// Les fichiers qu'une application passe à une autre : `LMM_SHARED_DIR` dans un script.
    #[must_use]
    pub fn exchange_dir(&self) -> PathBuf {
        self.dir.join("shared")
    }
}

/// Les répertoires de captures de tous les ateliers sous `runtime_dir`, tenus ou non : une capture
/// laissée par un Hub disparu doit être purgée comme les autres.
#[must_use]
pub fn every_captures_dir(runtime_dir: &Path) -> Vec<PathBuf> {
    let mut found = vec![runtime_dir.join("captures")];
    if let Ok(entries) = fs::read_dir(runtime_dir.join(WORKSPACES_DIR)) {
        found.extend(
            entries
                .flatten()
                .filter(|entry| entry.file_type().is_ok_and(|kind| kind.is_dir()))
                .map(|entry| entry.path().join("captures")),
        );
    }
    found
}
