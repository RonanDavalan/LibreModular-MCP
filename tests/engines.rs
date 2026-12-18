//! Les descriptions de moteurs : tout est embarqué, tout se lit, et une description de plus suffit.
//!
//! Pourquoi ce module existe
//! Ajouter un moteur doit se faire par un fichier. Ces tests montrent qu'aucun fichier de
//! `engines/` ne reste hors du binaire, qu'une description fautive est refusée en entier, et qu'un
//! moteur que le code ne connaît pas s'exécute par le Hub avec sa seule description.

#[macro_use]
mod common;

use std::fs;
use std::path::Path;

use common::{Verdict, must_fail, must_pass};
use libremodular_mcp::config::Config;
use libremodular_mcp::engines::{Catalog, EMBEDDED_FILES};

fn root() -> &'static Path {
    Path::new(env!("CARGO_MANIFEST_DIR"))
}

// --- tout le répertoire est embarqué ----------------------------------------------------

/// Chaque entrée du répertoire est embarquée sous son nom, avec son contenu.
fn check_every_file_is_embedded(directory: &Path, embedded: &[(&str, &str)]) -> Verdict {
    let mut problems = Vec::new();
    for entry in fs::read_dir(directory).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let name = entry.file_name().to_string_lossy().into_owned();
        let content = fs::read_to_string(entry.path()).ok();
        let found = embedded.iter().find(|(known, _)| *known == name);
        if found.is_none_or(|(_, text)| Some(*text) != content.as_deref()) {
            problems.push(name);
        }
    }
    ensure!(problems.is_empty(), "not embedded as it is: {problems:?}");
    Ok(())
}

#[test]
fn every_file_of_the_engines_directory_is_embedded() {
    must_pass(check_every_file_is_embedded(
        &root().join("engines"),
        EMBEDDED_FILES,
    ));
}

#[test]
fn counter_proof_a_file_left_out_or_a_subdirectory_is_detected() {
    let without_the_first = &EMBEDDED_FILES[1..];
    must_fail(check_every_file_is_embedded(
        &root().join("engines"),
        without_the_first,
    ));
    let base = common::private_tempdir();
    fs::create_dir(base.path().join("nested")).expect("directory");
    must_fail(check_every_file_is_embedded(base.path(), EMBEDDED_FILES));
}

// --- les descriptions embarquées --------------------------------------------------------

#[test]
fn every_description_is_read_in_the_order_of_its_rank() {
    let catalog = Catalog::read(EMBEDDED_FILES).expect("the embedded descriptions");
    let seen: Vec<(&str, &str, &str, &str)> = catalog
        .engines()
        .iter()
        .map(|engine| {
            (
                engine.name.as_str(),
                engine.family.as_str(),
                engine.domain.as_str(),
                engine.language.as_str(),
            )
        })
        .collect();
    assert_eq!(
        seen,
        vec![
            ("gimp", "application", "image", "python"),
            ("krita", "application", "2d", "python"),
            ("blender", "application", "3d", "python"),
            ("inkscape", "interpreter", "2d", "python"),
            ("libreoffice-writer", "application", "document", "python"),
            ("libreoffice-calc", "application", "data", "python"),
            ("libreoffice-impress", "application", "document", "python"),
            ("python", "interpreter", "script", "python"),
            ("bash", "interpreter", "script", "bash"),
            ("lua", "interpreter", "script", "lua"),
            ("nodejs", "interpreter", "script", "javascript"),
            ("ruby", "interpreter", "script", "ruby"),
            ("povray", "renderer", "3d", "povray"),
            ("openscad", "renderer", "3d", "openscad"),
            ("graphviz", "renderer", "2d", "dot"),
            ("lilypond", "renderer", "sound", "lilypond"),
            ("gnuplot", "renderer", "data", "gnuplot"),
            ("pdf", "interpreter", "document", "python"),
            ("hydrogen", "interpreter", "sound", "python"),
            ("puredata", "interpreter", "sound", "python"),
            ("fluidsynth", "interpreter", "sound", "python"),
            ("jack", "application", "sound", "python"),
            ("ffmpeg", "interpreter", "video", "python"),
            ("imagemagick", "interpreter", "image", "python"),
            ("sox", "interpreter", "sound", "python"),
            ("lv2", "interpreter", "sound", "python"),
            ("csound", "interpreter", "sound", "python"),
            ("abc", "interpreter", "sound", "python"),
            ("espeak", "interpreter", "sound", "python"),
            ("festival", "interpreter", "sound", "python"),
            ("piper", "interpreter", "sound", "python"),
            ("gmic", "interpreter", "image", "python"),
            ("asymptote", "renderer", "2d", "asymptote"),
            ("rawtherapee", "interpreter", "image", "python"),
            ("darktable", "interpreter", "image", "python"),
            ("godot", "renderer", "3d", "gdscript"),
            ("kicad", "interpreter", "electronics", "python"),
            ("ngspice", "interpreter", "electronics", "python"),
            ("pymol", "interpreter", "3d", "python"),
            ("stellarium", "renderer", "2d", "javascript"),
            ("prusaslicer", "interpreter", "3d", "python"),
            ("reaper", "interpreter", "sound", "lua"),
            ("solidcraft", "interpreter", "3d", "python"),
            ("scribus", "renderer", "document", "python"),
            ("latex", "renderer", "document", "latex"),
            ("drawio", "renderer", "2d", "drawio"),
            ("dia", "renderer", "2d", "dia"),
        ]
    );
}

/// La phrase d'état du guide d'une cible nomme chaque version que sa description dit essayée.
#[test]
fn the_tried_versions_are_the_ones_the_guides_give() {
    for engine in Catalog::embedded().engines() {
        let guide_name = engine.name.split('-').next().expect("a name");
        let guide = fs::read_to_string(root().join(format!("docs/modules/{guide_name}.md")))
            .expect("guide");
        let status = guide
            .split_once("**Status:")
            .and_then(|(_, after)| after.split_once("**"))
            .map(|(status, _)| status)
            .expect("status sentence");
        assert!(!engine.tried.is_empty(), "{}", engine.name);
        for version in &engine.tried {
            assert!(
                status.contains(version.as_str()),
                "{}: {version}",
                engine.name
            );
        }
    }
}

// --- une description fautive est refusée ------------------------------------------------

/// Un moteur que rien dans le code ne connaît : un fichier, qui n'emploie que ce que le format offre.
const FAKE: &str = r#"schema = 1
name = "fake"
order = 1000
family = "interpreter"
domain = "script"
language = "python"
description = "A made-up engine that only exists in this test."
package = "python3"
tried = []
mode = "cli"

[cli]
script_name = "fake.py"

[cli.paths]
interpreter = "/usr/bin/python3"

[cli.env]
FAKE_GREETING = "made by a description"

[cli.document]
name = "fake.svg"
initial = "inkscape.document.svg"

[cli.run]
program = "interpreter"
args = ["-c", "{file:python.run.py}", "{script}", "{cpu_seconds}", "{memory_bytes}", "{open_files}"]

[cli.state]
program = "interpreter"
args = ["-c", "{file:inkscape.state.py}", "{document}", "{cpu_seconds}", "{memory_bytes}", "{open_files}"]

[cli.version]
program = "interpreter"
args = ["--version"]
prefix = "Python"

[cli.sandbox]
read = ["/usr", "/bin", "/lib", "/lib64"]
processes = 64
"#;

fn leaked(text: String) -> &'static str {
    Box::leak(text.into_boxed_str())
}

/// Lit la description factice après un remplacement ; le refus attendu contient `why`.
fn read_changed(old: &str, new: &str) -> Result<(), String> {
    assert!(FAKE.contains(old), "the change must change the description");
    Catalog::extended(&[("fake.toml", leaked(FAKE.replacen(old, new, 1)))])
        .map(|_| ())
        .map_err(|error| error.reason)
}

fn refused_for(old: &str, new: &str, why: &str) {
    let reason = read_changed(old, new).expect_err(new);
    assert!(reason.contains(why), "{new}: {reason}");
}

#[test]
fn the_unchanged_description_of_the_test_is_accepted() {
    assert_eq!(read_changed("schema = 1", "schema = 1"), Ok(()));
}

#[test]
fn a_key_the_schema_does_not_have_is_refused() {
    for (old, new) in [
        ("order = 1000", "order = 1000\nread_paths = [\"/usr\"]"),
        ("script_name", "shell = true\nscript_name"),
        ("prefix = \"Python\"", "prefix = \"Python\"\nretries = 2"),
        ("mode = \"cli\"", "mode = \"cli\"\n[network]\nopen = true"),
    ] {
        refused_for(old, new, "unknown field");
    }
}

#[test]
fn a_description_of_another_schema_or_mode_is_refused() {
    refused_for("schema = 1", "schema = 2", "schema 2");
    refused_for("mode = \"cli\"", "mode = \"tcp\"", "mode must be");
}

#[test]
fn a_description_of_another_language_is_refused() {
    refused_for(
        "language = \"python\"",
        "language = \"cobol\"",
        "unknown variant",
    );
}

/// Seul le bac protège un script d'un autre langage que Python : ni pont, ni Windows sans bac.
#[test]
fn another_language_needs_the_sandbox() {
    assert_eq!(
        read_changed("language = \"python\"", "language = \"lua\""),
        Ok(())
    );
    let bridged = FAKE
        .split_once("[cli]")
        .map(|(head, _)| {
            head.replace("language = \"python\"", "language = \"lua\"")
                .replace("mode = \"cli\"", "mode = \"tcp\"\n[tcp]\nport = 9400")
        })
        .expect("head");
    let reason = Catalog::extended(&[("fake.toml", leaked(bridged))])
        .expect_err("a bridge of another language")
        .reason;
    assert!(reason.contains("needs the mode cli"), "{reason}");
    let windows = FAKE.replace("language = \"python\"", "language = \"lua\"")
        + "\n[cli.windows]\ninstall_dirs = []\nfallback_dir = \"C:\\\\x\"\nmarker = \"interpreter\"\n\n\
           [cli.windows.paths]\ninterpreter = \"python.exe\"\n";
    let reason = Catalog::extended(&[("fake.toml", leaked(windows))])
        .expect_err("another language without a sandbox")
        .reason;
    assert!(
        reason.contains("cli.windows needs the language python"),
        "{reason}"
    );
}

#[test]
fn a_program_to_look_for_belongs_to_a_bridged_engine() {
    refused_for(
        "mode = \"cli\"",
        "program = \"/usr/bin/python3\"\nmode = \"cli\"",
        "joined by a bridge",
    );
    refused_for(
        "script_name",
        "usage = \"\"\nscript_name",
        "cli.usage is empty",
    );
}

#[test]
fn a_command_without_its_limits_is_refused() {
    refused_for(
        "\"{script}\", \"{cpu_seconds}\", \"{memory_bytes}\", \"{open_files}\"",
        "\"{script}\"",
        "cli.run does not pass",
    );
    refused_for(
        "\"{document}\", \"{cpu_seconds}\", \"{memory_bytes}\"",
        "\"{document}\", \"{memory_bytes}\", \"{cpu_seconds}\"",
        "cli.state does not pass",
    );
}

#[test]
fn a_placeholder_outside_the_closed_set_is_refused() {
    refused_for("{script}", "{model_text}", "unknown placeholder");
    refused_for("{script}", "{output}", "has no value");
    refused_for("{script}", "{file:absent.py}", "no embedded file");
    refused_for("{script}", "{path:absent}", "no path");
    refused_for("{script}", "{script", "not closed");
}

#[test]
fn a_path_or_a_name_that_could_stray_is_refused() {
    refused_for("\"/usr/bin/python3\"", "\"python3\"", "must be absolute");
    refused_for("\"fake.py\"", "\"../fake.py\"", "not a file name");
    refused_for("\"fake.svg\"", "\"/etc/fake.svg\"", "not a file name");
    refused_for("name = \"fake\"", "name = \"hub\"", "not a target name");
    refused_for("name = \"fake\"", "name = \"other\"", "not named after");
    refused_for("FAKE_GREETING", "LMM_WORK_DIR", "cannot set");
    refused_for("order = 1000", "order = 10", "same name or order");
}

#[test]
fn a_configuration_of_the_embedded_engines_does_not_know_an_added_one() {
    let error = Config::from_bytes(b"[apps.fake]\nenabled = true\n").expect_err("unknown");
    let message = error.to_string();
    assert!(message.contains("unknown application"), "{message}");
    assert!(!message.contains("fake,"), "{message}");
}

// --- le moteur factice, par le Hub ------------------------------------------------------

/// Les mêmes serveur, registre et module que pour les moteurs du binaire : seule la description
/// s'ajoute.
#[cfg(unix)]
#[test]
fn an_engine_added_by_its_description_alone_is_run_by_the_hub() {
    use serde_json::json;

    let catalog = Catalog::extended(&[("fake.toml", FAKE)]).expect("catalog");
    let config =
        Config::from_bytes_with(catalog, b"[apps.fake]\nenabled = true\n").expect("configuration");
    let base = common::private_tempdir();
    let hub = common::hub::build(base.path(), config, Vec::new());
    let mut session = common::hub::Session::start(hub.server.clone());

    let listing = session.state("hub");
    let modules = listing["state"]["modules"].as_array().expect("modules");
    assert_eq!(modules.len(), 1, "{listing}");
    for (key, value) in [
        ("name", "fake"),
        ("family", "interpreter"),
        ("domain", "script"),
        ("language", "python"),
        ("mode", "cli"),
    ] {
        assert_eq!(modules[0][key], value, "{listing}");
    }
    assert_eq!(modules[0]["connected"], true, "{listing}");
    assert!(
        modules[0]["app_version"]
            .as_str()
            .is_some_and(|version| version.starts_with('3')),
        "{listing}"
    );

    let answer = session.execute(
        "fake",
        "import json, os\n\
         print('LMM_RESULT: ' + json.dumps([os.environ['FAKE_GREETING'], os.environ['LMM_DOCUMENT']]))\n",
    );
    assert_eq!(answer["status"], "ok", "{answer}");
    let document = hub.volatile.join("work").join("fake").join("fake.svg");
    assert_eq!(
        answer["result"],
        json!(["made by a description", document.to_string_lossy()])
    );

    let state = session.state("fake");
    assert_eq!(state["connected"], true, "{state}");
    assert_eq!(
        state["state"]["layers"],
        json!([{"id": "layer1", "label": "Layer 1"}])
    );
    assert_eq!(state["screenshot"], serde_json::Value::Null, "{state}");
    assert_eq!(state["warnings"], json!([]), "{state}");
}

// --- la documentation des moteurs vient des descriptions ------------------------------

/// Le contrôle du script qui écrit `docs/ENGINES.md`, sur les descriptions d'un répertoire.
#[cfg(unix)]
fn check_engine_documentation(engines: &Path) -> Verdict {
    let output = std::process::Command::new("python3")
        .arg("-B")
        .arg(root().join("scripts/generate_engines_doc.py"))
        .arg("--check")
        .arg("--engines")
        .arg(engines)
        .output()
        .map_err(|e| e.to_string())?;
    ensure!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

#[cfg(unix)]
#[test]
fn the_engine_documentation_is_up_to_date() {
    must_pass(check_engine_documentation(&root().join("engines")));
}

#[cfg(unix)]
#[test]
fn counter_proof_a_changed_description_makes_the_documentation_stale() {
    let copy = common::private_tempdir();
    for entry in fs::read_dir(root().join("engines")).expect("engines") {
        let entry = entry.expect("entry");
        fs::copy(entry.path(), copy.path().join(entry.file_name())).expect("copy");
    }
    must_pass(check_engine_documentation(copy.path()));
    let changed = copy.path().join("python.toml");
    let text = fs::read_to_string(&changed).expect("python.toml");
    let newer = text.replacen("tried = [\"3.13.5\"]", "tried = [\"3.14.0\"]", 1);
    assert_ne!(text, newer, "the change must change the description");
    fs::write(&changed, newer).expect("write");
    must_fail(check_engine_documentation(copy.path()));
}
