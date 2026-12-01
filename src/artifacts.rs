//! Les fichiers qu'un appel produit et les derniers fichiers d'un atelier.
//!
//! Pourquoi ce module existe
//! Le modèle ne peut regarder un fichier que si une réponse le nomme. Le Hub ne l'ouvre ni ne le
//! lit : il liste les répertoires de l'appel et lit les métadonnées sans suivre aucun lien, pour
//! qu'un lien posé par un script ne désigne rien hors de ces répertoires.

use std::collections::BTreeMap;
use std::fs::{self, Metadata};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use serde_json::{Value, json};

/// Les fichiers qu'une réponse de `execute_script` nomme au plus.
pub const MAX_ARTIFACTS: usize = 100;
/// Les fichiers que `get_state` nomme au plus.
pub const MAX_LATEST: usize = 20;
/// Les entrées lues au plus, tous répertoires ensemble.
const MAX_ENTRIES: usize = 10_000;
/// La profondeur de répertoires parcourue sous une racine.
const MAX_DEPTH: usize = 8;
const UNKNOWN_TYPE: &str = "application/octet-stream";
/// Le type d'un fichier se déduit de son extension : le contenu n'est jamais lu.
const TYPES: [(&str, &str); 39] = [
    ("blend", "application/x-blender"),
    ("bmp", "image/bmp"),
    ("csv", "text/csv"),
    ("flac", "audio/flac"),
    ("gif", "image/gif"),
    ("gz", "application/gzip"),
    ("html", "text/html"),
    ("jpeg", "image/jpeg"),
    ("jpg", "image/jpeg"),
    ("js", "text/javascript"),
    ("json", "application/json"),
    ("kra", "application/x-krita"),
    ("lua", "text/x-lua"),
    ("md", "text/markdown"),
    ("mid", "audio/midi"),
    ("midi", "audio/midi"),
    ("mp3", "audio/mpeg"),
    ("mp4", "video/mp4"),
    ("obj", "model/obj"),
    ("odp", "application/vnd.oasis.opendocument.presentation"),
    ("ods", "application/vnd.oasis.opendocument.spreadsheet"),
    ("odt", "application/vnd.oasis.opendocument.text"),
    ("ogg", "audio/ogg"),
    ("pdf", "application/pdf"),
    ("png", "image/png"),
    ("py", "text/x-python"),
    ("rb", "text/x-ruby"),
    ("sh", "text/x-shellscript"),
    ("stl", "model/stl"),
    ("svg", "image/svg+xml"),
    ("tar", "application/x-tar"),
    ("tif", "image/tiff"),
    ("tiff", "image/tiff"),
    ("txt", "text/plain"),
    ("wav", "audio/wav"),
    ("webm", "video/webm"),
    ("webp", "image/webp"),
    ("xml", "application/xml"),
    ("zip", "application/zip"),
];

/// Le type d'un fichier d'après son nom.
#[must_use]
pub fn media_type(path: &Path) -> &'static str {
    let Some(extension) = path.extension().and_then(|extension| extension.to_str()) else {
        return UNKNOWN_TYPE;
    };
    TYPES
        .iter()
        .find(|(known, _)| extension.eq_ignore_ascii_case(known))
        .map_or(UNKNOWN_TYPE, |(_, media)| media)
}

/// Ce qui change quand un fichier est écrit, remplacé ou renommé sur un autre.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Stamp {
    size: u64,
    modified: Option<SystemTime>,
    /// Sous Unix, le périphérique, l'inode et la date du changement d'état, qu'un script ne peut
    /// pas reculer comme la date de modification.
    identity: (u64, u64, i64, i64),
}

impl Stamp {
    fn of(metadata: &Metadata) -> Stamp {
        #[cfg(unix)]
        let identity = {
            use std::os::unix::fs::MetadataExt;
            (
                metadata.dev(),
                metadata.ino(),
                metadata.ctime(),
                metadata.ctime_nsec(),
            )
        };
        #[cfg(not(unix))]
        let identity = (0, 0, 0, 0);
        Stamp {
            size: metadata.len(),
            modified: metadata.modified().ok(),
            identity,
        }
    }
}

/// Les fichiers ordinaires de quelques répertoires à un instant.
#[derive(Debug, Clone, Default)]
pub struct Snapshot {
    files: BTreeMap<PathBuf, Stamp>,
    /// Faux quand une borne a arrêté le parcours.
    complete: bool,
}

/// Des fichiers tels qu'une réponse les nomme : `path`, `size`, `type`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Listing {
    pub files: Vec<Value>,
    /// Des fichiers peuvent manquer à la liste.
    pub truncated: bool,
}

/// Les fichiers sous `roots`. Un répertoire absent ou illisible n'apporte rien ; un lien n'est ni
/// suivi ni listé, ni un fichier dont le chemin n'est pas du texte.
#[must_use]
pub fn snapshot(roots: &[&Path]) -> Snapshot {
    let mut found = Snapshot {
        files: BTreeMap::new(),
        complete: true,
    };
    let mut left = MAX_ENTRIES;
    let mut pending: Vec<(PathBuf, usize)> =
        roots.iter().map(|root| (root.to_path_buf(), 0)).collect();
    while let Some((directory, depth)) = pending.pop() {
        let Ok(entries) = fs::read_dir(&directory) else {
            continue;
        };
        for entry in entries.flatten() {
            if left == 0 {
                found.complete = false;
                return found;
            }
            left -= 1;
            // `metadata` d'une entrée ne suit pas un lien.
            let Ok(metadata) = entry.metadata() else {
                continue;
            };
            let path = entry.path();
            if metadata.is_dir() {
                if depth < MAX_DEPTH {
                    pending.push((path, depth + 1));
                } else {
                    found.complete = false;
                }
            } else if metadata.is_file() && path.to_str().is_some() {
                found.files.insert(path, Stamp::of(&metadata));
            }
        }
    }
    found
}

fn described(path: &Path, stamp: &Stamp) -> Value {
    json!({
        "path": path.to_string_lossy(),
        "size": stamp.size,
        "type": media_type(path),
    })
}

fn listing<'a>(
    files: impl Iterator<Item = (&'a PathBuf, &'a Stamp)>,
    limit: usize,
    complete: bool,
) -> Listing {
    let mut files = files.map(|(path, stamp)| described(path, stamp));
    let kept: Vec<Value> = files.by_ref().take(limit).collect();
    Listing {
        truncated: !complete || files.next().is_some(),
        files: kept,
    }
}

impl Snapshot {
    /// Les fichiers absents de `before` ou écrits depuis, dans l'ordre de leurs chemins.
    #[must_use]
    pub fn produced_since(&self, before: &Snapshot) -> Listing {
        let changed = self
            .files
            .iter()
            .filter(|(path, stamp)| before.files.get(*path) != Some(*stamp));
        listing(changed, MAX_ARTIFACTS, self.complete && before.complete)
    }

    /// Dit si un fichier non vide a été écrit depuis `before`. Un parcours arrêté par une borne ne
    /// permet pas de dire que non.
    #[must_use]
    pub fn wrote_since(&self, before: &Snapshot) -> bool {
        !self.complete
            || self
                .files
                .iter()
                .any(|(path, stamp)| stamp.size > 0 && before.files.get(path) != Some(stamp))
    }

    /// Les derniers fichiers écrits, le plus récent d'abord.
    #[must_use]
    pub fn latest(&self) -> Listing {
        let mut newest: Vec<_> = self.files.iter().collect();
        newest.sort_by(|(a, first), (b, second)| {
            (second.modified, second.identity.2, second.identity.3)
                .cmp(&(first.modified, first.identity.2, first.identity.3))
                .then_with(|| a.cmp(b))
        });
        listing(newest.into_iter(), MAX_LATEST, self.complete)
    }
}
