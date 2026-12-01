//! La liste des fichiers d'un appel : ce qui y entre, ce qui n'y entre pas, et ses bornes.
//!
//! Pourquoi ce module existe
//! Une liste qui suivrait un lien nommerait un fichier hors des répertoires de l'appel, et une
//! liste sans borne laisserait un script remplir la réponse.

mod common;

use std::fs;

use libremodular_mcp::artifacts::{MAX_ARTIFACTS, MAX_LATEST, media_type, snapshot};

fn names(files: &[serde_json::Value]) -> Vec<String> {
    files
        .iter()
        .map(|file| {
            let path = file["path"].as_str().expect("path");
            path.rsplit(['/', '\\']).next().expect("name").to_owned()
        })
        .collect()
}

#[test]
fn only_new_and_written_files_are_listed() {
    let base = common::private_tempdir();
    let root = base.path();
    fs::write(root.join("kept.txt"), "same").expect("write");
    fs::write(root.join("changed.txt"), "before").expect("write");
    fs::write(root.join("removed.txt"), "gone").expect("write");
    let before = snapshot(&[root]);
    // Une écriture dans le même instant garderait la même date : la taille change aussi.
    fs::write(root.join("changed.txt"), "after, longer").expect("write");
    fs::write(root.join("new.png"), "x").expect("write");
    fs::remove_file(root.join("removed.txt")).expect("remove");
    let produced = snapshot(&[root]).produced_since(&before);
    assert_eq!(names(&produced.files), ["changed.txt", "new.png"]);
    assert_eq!(produced.files[1]["size"], 1);
    assert_eq!(produced.files[1]["type"], "image/png");
    assert!(!produced.truncated);
    let nothing = snapshot(&[root]).produced_since(&snapshot(&[root]));
    assert!(nothing.files.is_empty() && !nothing.truncated);
}

#[cfg(unix)]
#[test]
fn a_link_is_neither_listed_nor_followed() {
    use std::os::unix::fs::symlink;
    let base = common::private_tempdir();
    let outside = common::private_tempdir();
    fs::write(outside.path().join("secret.txt"), "x").expect("write");
    let before = snapshot(&[base.path()]);
    symlink(outside.path(), base.path().join("directory")).expect("link");
    symlink(
        outside.path().join("secret.txt"),
        base.path().join("file.txt"),
    )
    .expect("link");
    let produced = snapshot(&[base.path()]).produced_since(&before);
    assert!(produced.files.is_empty(), "{:?}", produced.files);
}

#[test]
fn a_list_that_leaves_files_out_says_so() {
    let base = common::private_tempdir();
    let before = snapshot(&[base.path()]);
    for index in 0..=MAX_ARTIFACTS {
        fs::write(base.path().join(format!("{index:04}")), "x").expect("write");
    }
    let produced = snapshot(&[base.path()]).produced_since(&before);
    assert_eq!(produced.files.len(), MAX_ARTIFACTS);
    assert!(produced.truncated);
    let latest = snapshot(&[base.path()]).latest();
    assert_eq!(latest.files.len(), MAX_LATEST);
    assert!(latest.truncated);
}

#[test]
fn a_tree_too_deep_is_said_to_be_cut() {
    let base = common::private_tempdir();
    let mut path = base.path().to_path_buf();
    for _ in 0..12 {
        path.push("d");
    }
    fs::create_dir_all(&path).expect("directories");
    fs::write(path.join("far.txt"), "x").expect("write");
    let found = snapshot(&[base.path()]).latest();
    assert!(found.files.is_empty());
    assert!(found.truncated);
}

#[test]
fn an_absent_directory_brings_nothing() {
    let base = common::private_tempdir();
    let found = snapshot(&[&base.path().join("absent")]).latest();
    assert!(found.files.is_empty() && !found.truncated);
}

#[test]
fn the_type_comes_from_the_extension_alone() {
    for (name, media) in [
        ("a.PNG", "image/png"),
        ("a.csv", "text/csv"),
        ("archive.tar.gz", "application/gzip"),
        ("a", "application/octet-stream"),
        ("a.unknown", "application/octet-stream"),
    ] {
        assert_eq!(media_type(std::path::Path::new(name)), media, "{name}");
    }
}
