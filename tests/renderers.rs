//! Les moteurs `povray`, `openscad`, `graphviz`, `lilypond` et `gnuplot` contre un faux programme.
//!
//! Pourquoi ce module existe
//! Aucun de ces programmes n'est requis pour vérifier ce que le Hub fait d'eux : la description et
//! ses amorces sont les vraies, seul le programme est remplacé par un interpréteur de commandes qui
//! joue le sien. Le bac, les limites, la ligne de commande et la règle « un rendu laisse un fichier »
//! sont ceux du Hub.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::binary::BINARY;
use libremodular_mcp::config::Limits;
use libremodular_mcp::engines::{Catalog, CliSpec, Connection, Engine};
use libremodular_mcp::modules::inkscape::{InkscapeModule, default_paths};
use libremodular_mcp::modules::{ExecReply, Module, ModuleError};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

const RENDERERS: [(&str, &str); 5] = [
    ("povray", "povray"),
    ("openscad", "openscad"),
    ("graphviz", "dot"),
    ("lilypond", "lilypond"),
    ("gnuplot", "gnuplot"),
];

fn engine(name: &str) -> (&'static Engine, &'static CliSpec) {
    let engine = Catalog::embedded().get(name).expect(name);
    match &engine.connection {
        Connection::Cli(cli) => (engine, cli),
        other => panic!("{name} is not a cli engine: {other:?}"),
    }
}

struct Setup {
    base: tempfile::TempDir,
    work: PathBuf,
    shared: PathBuf,
    fake: PathBuf,
}

/// Note les arguments du faux programme dans l'atelier : un fichier de plus, qu'un essai de la règle
/// du rendu ne doit pas écrire.
const NOTE_ARGUMENTS: &str = "printf '%s\\n' \"$@\" > \"$LMM_WORK_DIR/arguments\"";

/// Un faux programme : appelé pour sa version, il la donne sous la forme du vrai ; sinon il exécute
/// `body`.
fn setup(body: &str) -> Setup {
    let base = common::private_tempdir();
    let work = base.path().join("work");
    let shared = base.path().join("shared");
    for directory in [&work, &shared] {
        fs::create_dir(directory).expect("directory");
        fs::set_permissions(directory, fs::Permissions::from_mode(0o700)).expect("mode");
    }
    let fake = base.path().join("fake-renderer");
    let text = format!(
        "#!/bin/sh\n\
         case \"$1\" in\n\
         --version) echo 'POV-Ray 9.8.7'; echo 'gnuplot 9.8.7' >&2; exit 0 ;;\n\
         -V) echo 'dot - graphviz version 9.8.7 (0)' >&2; exit 0 ;;\n\
         esac\n\
         {body}\n"
    );
    fs::write(&fake, text).expect("fake renderer");
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).expect("mode");
    Setup {
        base,
        work,
        shared,
        fake,
    }
}

fn module_with(name: &'static str, application: &Path, shared: &Path) -> InkscapeModule {
    let (_, cli) = engine(name);
    let mut paths = default_paths(cli);
    paths.insert("application".to_owned(), application.to_path_buf());
    InkscapeModule::from_engine(
        name,
        cli,
        paths,
        Limits::default(),
        vec![("HOME".into(), "/home/alice".into())],
        Arc::new(HubWorkFiles),
    )
    .with_exchange_dir(Some(shared.to_path_buf()))
    .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
}

fn run(name: &'static str, setup: &Setup, script: &str) -> ExecReply {
    module_with(name, &setup.fake, &setup.shared)
        .execute(script, 30, &setup.work)
        .unwrap_or_else(|error| panic!("{name}: {error}"))
}

fn arguments(setup: &Setup) -> Vec<String> {
    fs::read_to_string(setup.work.join("arguments"))
        .expect("arguments")
        .lines()
        .map(str::to_owned)
        .collect()
}

#[test]
fn each_description_is_a_renderer_of_its_language_whose_run_needs_a_file() {
    for (name, language) in RENDERERS {
        let (engine, cli) = engine(name);
        assert_eq!(engine.family.as_str(), "renderer", "{name}");
        assert_eq!(engine.language.as_str(), language, "{name}");
        assert!(cli.renderer, "{name}");
        assert!(cli.windows.is_none(), "{name}");
    }
    for engine in Catalog::embedded().engines() {
        if let Connection::Cli(cli) = &engine.connection {
            assert_eq!(cli.renderer, engine.family.as_str() == "renderer");
        }
    }
}

#[test]
fn the_version_is_read_from_the_program_of_the_description() {
    for (name, _) in RENDERERS {
        // Pour OpenSCAD, Graphviz et LilyPond, une amorce prend le premier numéro du programme.
        let setup = setup("");
        let health = module_with(name, &setup.fake, &setup.shared).health();
        assert!(health.connected, "{name}");
        assert_eq!(health.app_version.as_deref(), Some("9.8.7"), "{name}");
    }
}

#[test]
fn the_source_reaches_the_program_with_its_outputs_in_the_exchange_directory() {
    for (name, _) in RENDERERS {
        let setup = setup(&format!(
            "{NOTE_ARGUMENTS}\nprintf image > \"$LMM_SHARED_DIR/made.png\""
        ));
        // L'amorce d'OpenSCAD trace ce que le programme exporte : voir son essai propre.
        if name == "openscad" {
            continue;
        }
        let reply = run(name, &setup, "the source\n");
        assert!(reply.ok, "{name}: {reply:?}");
        let seen = arguments(&setup);
        let shared = setup.shared.to_str().expect("path");
        let script = seen
            .iter()
            .find(|argument| argument.ends_with(&engine(name).1.script_name))
            .unwrap_or_else(|| panic!("{name}: {seen:?}"));
        assert!(
            !Path::new(script.trim_start_matches("+I")).exists(),
            "{name}: the script stayed"
        );
        let wanted: &[String] = &match name {
            "povray" => vec![
                format!("+O{shared}/povray.png"),
                format!("+L{shared}"),
                "+W800".to_owned(),
                "+H600".to_owned(),
                "-D".to_owned(),
            ],
            "graphviz" => vec![
                format!("-Gimagepath={shared}"),
                "-Tpng".to_owned(),
                format!("-o{shared}/graphviz.png"),
            ],
            "lilypond" => vec![
                "--png".to_owned(),
                shared.to_owned(),
                format!("{shared}/lilypond"),
            ],
            _ => vec!["-d".to_owned(), "-e".to_owned()],
        };
        for argument in wanted {
            assert!(seen.contains(argument), "{name}: {argument} in {seen:?}");
        }
    }
}

#[test]
fn a_renderer_that_writes_nothing_or_only_empty_files_has_failed() {
    for (name, _) in RENDERERS {
        if name == "openscad" {
            continue;
        }
        for body in [
            "echo 'nothing to draw' >&2",
            ": > \"$LMM_SHARED_DIR/empty.png\"; echo 'nothing to draw' >&2",
        ] {
            let setup = setup(body);
            // Un fichier déjà là, que l'appel ne touche pas, ne compte pas.
            fs::write(setup.shared.join("earlier.png"), "image").expect("earlier");
            let reply = run(name, &setup, "x\n");
            assert!(!reply.ok, "{name}: {reply:?}");
            assert_eq!(reply.error["type"], "NoOutput", "{name}: {reply:?}");
            assert_eq!(reply.result, Value::Null, "{name}");
            let trace = reply.error["traceback"].as_str().expect("trace");
            assert!(trace.contains("nothing to draw"), "{name}: {trace}");
        }
    }
}

#[test]
fn a_file_in_either_directory_makes_the_render_succeed() {
    for directory in ["LMM_WORK_DIR", "LMM_SHARED_DIR"] {
        let setup = setup(&format!("printf image > \"${directory}/made.png\""));
        let reply = run("graphviz", &setup, "digraph {}\n");
        assert!(reply.ok, "{directory}: {reply:?}");
    }
}

#[test]
fn a_failed_render_keeps_the_error_of_the_process() {
    let setup = setup("printf image > \"$LMM_SHARED_DIR/made.png\"; echo 'line 1' >&2; exit 1");
    let reply = run("povray", &setup, "x\n");
    assert_eq!(reply.error["type"], "ProcessError", "{reply:?}");
    assert_eq!(reply.error["traceback"], "line 1\n", "{reply:?}");
}

// --- l'amorce de Gnuplot --------------------------------------------------------------------

/// Le faux Gnuplot écrit dans la sortie préréglée ce que le script lui donne.
const PRESET: &str = "$LMM_SHARED_DIR/.lmm-gnuplot.png";

#[test]
fn the_preset_output_of_gnuplot_takes_its_name_only_when_it_was_plotted_into() {
    let drawn = setup(&format!("printf image > \"{PRESET}\""));
    let reply = run("gnuplot", &drawn, "plot x\n");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        fs::read_to_string(drawn.shared.join("gnuplot.png")).expect("image"),
        "image"
    );

    let elsewhere = setup(&format!(
        ": > \"{PRESET}\"; printf other > \"$LMM_SHARED_DIR/other.svg\""
    ));
    fs::write(elsewhere.shared.join("gnuplot.png"), "earlier").expect("earlier");
    let reply = run("gnuplot", &elsewhere, "set output 'x'\n");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        fs::read_to_string(elsewhere.shared.join("gnuplot.png")).expect("image"),
        "earlier"
    );
    assert_eq!(fs::read_dir(&elsewhere.shared).expect("list").count(), 2);
}

#[test]
fn a_signal_of_gnuplot_is_still_named() {
    let setup = setup("kill -TERM $$");
    let reply = run("gnuplot", &setup, "plot x\n");
    assert_eq!(
        reply.error["message"], "the process was ended by signal 15 (SIGTERM)",
        "{reply:?}"
    );
}

// --- l'amorce d'OpenSCAD ---------------------------------------------------------------------

/// Un tétraèdre, tel qu'OpenSCAD écrit un STL en texte.
const SOLID: &str = r#"cat > "$2" <<'EOF'
solid OpenSCAD_Model
  facet normal 0 0 -1
    outer loop
      vertex 0 0 0
      vertex 0 20 0
      vertex 10 0 0
    endloop
  endfacet
  facet normal 0 -1 0
    outer loop
      vertex 0 0 0
      vertex 10 0 0
      vertex 0 0 30
    endloop
  endfacet
  facet normal -1 0 0
    outer loop
      vertex 0 0 0
      vertex 0 0 30
      vertex 0 20 0
    endloop
  endfacet
  facet normal 1 1 1
    outer loop
      vertex 10 0 0
      vertex 0 20 0
      vertex 0 0 30
    endloop
  endfacet
endsolid OpenSCAD_Model
EOF"#;

fn png_size(path: &Path) -> (u32, u32) {
    let data = fs::read(path).expect("image");
    assert_eq!(&data[..8], b"\x89PNG\r\n\x1a\n");
    let number = |at: usize| u32::from_be_bytes(data[at..at + 4].try_into().expect("four"));
    (number(16), number(20))
}

#[test]
fn a_solid_of_openscad_is_exported_drawn_and_measured() {
    let setup = setup(&format!("{NOTE_ARGUMENTS}\n{SOLID}"));
    let reply = run("openscad", &setup, "cube(1);\n");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        reply.result,
        json!({"size": [10.0, 20.0, 30.0], "triangles": 4}),
        "{reply:?}"
    );
    assert!(setup.shared.join("openscad.stl").is_file());
    assert_eq!(png_size(&setup.shared.join("openscad.png")), (800, 600));
    let seen = arguments(&setup);
    let defined = format!(
        "LMM_SHARED_DIR=\"{}\"",
        setup.shared.to_str().expect("path")
    );
    assert!(seen.contains(&defined), "{seen:?}");
}

#[test]
fn a_flat_model_of_openscad_is_exported_to_svg_and_drawn() {
    let body = r#"case "$2" in
*.stl) echo 'Current top level object is not a 3D object.' >&2; exit 1 ;;
esac
printf '<svg>\n<path d="\nM 0,0 L 40,0 L 40,-20 L 0,-20 z\nM 10,-5 L 20,-5 L 20,-15 z\n" fill="lightgray"/>\n</svg>\n' > "$2""#;
    let setup = setup(body);
    let reply = run("openscad", &setup, "square(1);\n");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        reply.result,
        json!({"size": [40.0, 20.0], "paths": 2}),
        "{reply:?}"
    );
    assert!(
        !reply.stderr.contains("not a 3D object"),
        "the first export is not an error of the script: {reply:?}"
    );
    assert_eq!(png_size(&setup.shared.join("openscad.png")), (800, 600));
}

#[test]
fn a_refused_model_of_openscad_gives_the_error_of_the_program() {
    let setup = setup("echo 'ERROR: Parser error in line 1' >&2; exit 1");
    let reply = run("openscad", &setup, "cube(\n");
    assert_eq!(reply.error["type"], "ProcessError", "{reply:?}");
    assert_eq!(
        reply.error["traceback"], "ERROR: Parser error in line 1\n",
        "{reply:?}"
    );
    assert!(!setup.shared.join("openscad.png").exists());
}

/// Sans le programme installé, un moteur de rendu est injoignable et rien ne part.
#[test]
fn a_missing_program_makes_the_renderer_unavailable_and_runs_nothing() {
    for (name, _) in RENDERERS {
        let setup = setup("");
        let absent = setup.base.path().join("absent");
        let module = module_with(name, &absent, &setup.shared);
        assert!(!module.health().connected, "{name}");
        match module.execute("x\n", 10, &setup.work) {
            Err(ModuleError::Unavailable(reason)) => {
                assert!(reason.contains("is not installed"), "{name}: {reason}");
            }
            other => panic!("{name} answered: {other:?}"),
        }
        assert_eq!(fs::read_dir(&setup.shared).expect("list").count(), 0);
    }
}
