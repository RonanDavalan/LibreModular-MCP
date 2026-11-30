//! Embarque chaque fichier de `engines/` dans le binaire.
//!
//! Pourquoi ce script existe
//! Ajouter un moteur doit se faire par un fichier : la liste des fichiers embarqués est lue du
//! répertoire à la compilation et n'est écrite nulle part ailleurs.

use std::path::PathBuf;
use std::{env, fs};

fn main() {
    println!("cargo:rerun-if-changed=engines");
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR"));
    let mut names: Vec<String> = fs::read_dir(root.join("engines"))
        .expect("the engines directory")
        .map(|entry| entry.expect("an entry of engines"))
        .filter(|entry| entry.path().is_file())
        .map(|entry| entry.file_name().into_string().expect("a UTF-8 file name"))
        .collect();
    names.sort();
    let mut table = String::from(
        "/// Les fichiers de `engines/`, nom et contenu.\n\
         pub const EMBEDDED_FILES: &[(&str, &str)] = &[\n",
    );
    for name in names {
        let tail = format!("/engines/{name}");
        table.push_str(&format!(
            "    ({name:?}, include_str!(concat!(env!(\"CARGO_MANIFEST_DIR\"), {tail:?}))),\n"
        ));
    }
    table.push_str("];\n");
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("OUT_DIR"));
    fs::write(out.join("engines_embedded.rs"), table).expect("the table of embedded files");
}
