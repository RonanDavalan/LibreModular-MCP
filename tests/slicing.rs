//! Le moteur `prusaslicer` contre un faux programme.
//!
//! Pourquoi ce module existe
//! PrusaSlicer sort à zéro sans écrire de fichier pour une pièce hors du plateau ou une couche plus haute que la
//! buse. Le faux programme fait de même, selon le mode que le test écrit dans le fichier `mode` du répertoire de
//! travail ; la contre-preuve le montre sortir à zéro, et les tests disent que le moteur refuse avec la raison et
//! laisse le fichier précédent. Aucun programme réel n'est requis ; le moteur réel est essayé par le pilote du
//! projet.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use common::binary::BINARY;
use libremodular_mcp::config::Limits;
use libremodular_mcp::engines::{Catalog, CliSpec, Connection};
use libremodular_mcp::modules::inkscape::{InkscapeModule, default_paths};
use libremodular_mcp::modules::{ExecReply, Module};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

const FAKE_SLICER: &str = r##"#!/usr/bin/python3
import json, os, sys

args = sys.argv[1:]
work = os.environ.get("LMM_WORK_DIR", os.getcwd())
mode_file = os.path.join(work, "mode")
mode = open(mode_file, encoding="utf-8").read().strip() if os.path.isfile(mode_file) else "ok"
if args[0] == "--info":
    if mode == "unreadable":
        sys.stderr.write("junk.stl: Loading of a model file failed.\n")
        sys.exit(1)
    print("[part.stl]")
    for axis in "xyz":
        print("size_%s = 10.000000" % axis)
    print("number_of_facets = 12")
    print("manifold = %s" % ("no" if mode == "open" else "yes"))
    if mode == "open":
        print("open_edges = 3")
    print("number_of_parts =  1")
    print("volume = 1000.000000")
    sys.exit(0)
open(os.path.join(work, "words.json"), "w").write(json.dumps(args))
if mode == "unknown":
    print("Unknown option --no-such\n\nUsage: prusa-slicer [ ACTIONS ]\n" + "  --help\n" * 400)
    sys.exit(1)
if mode == "outside":
    sys.stderr.write("All objects are outside of the print volume.\n")
    sys.exit(0)
out = [a for a in args if a.startswith("--output=")][0][len("--output="):]
density = [a.split("=", 1)[1] for a in args if a.startswith("--filament-density=")]
print("90 => Exporting G-code to " + out)
if mode == "floating":
    print("print warning: Detected print stability issues:\n\npart.stl\nFloating object part\n")
    print("Consider enabling supports.")
lines = ["G90", "M82", "G92 E0", ";LAYER_CHANGE", ";Z:0.35", ";TYPE:Perimeter", "G1 X10 Y10 F7800",
         "G1 X20 Y10 E1", "G1 X20 Y20 E2", ";LAYER_CHANGE", ";Z:0.65", ";TYPE:Overhang perimeter",
         "G92 E0", "G1 X10 Y20 E1", "; filament used [mm] = 100.0", "; filament used [cm3] = 0.24",
         "; total filament used [g] = 0.30", "; estimated printing time (normal mode) = 1h 2m 3s",
         "; filament_density = %s" % (density[0] if density else "0"), "; layer_height = 0.3"]
if mode != "cut":
    lines.append("; prusaslicer_config = end")
open(out, "w").write("\n".join(lines) + "\n")
print("Slicing result exported to " + out)
"##;

fn cli() -> &'static CliSpec {
    match &Catalog::embedded()
        .get("prusaslicer")
        .expect("engine")
        .connection
    {
        Connection::Cli(cli) => cli,
        other => panic!("prusaslicer is not a cli engine: {other:?}"),
    }
}

struct Fixture {
    base: tempfile::TempDir,
    work: PathBuf,
    shared: PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let base = common::private_tempdir();
        let root = base.path();
        for name in ["work", "shared", "home"] {
            fs::create_dir(root.join(name)).expect("directory");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        fs::write(root.join("prusa-slicer"), FAKE_SLICER).expect("fake");
        fs::set_permissions(root.join("prusa-slicer"), fs::Permissions::from_mode(0o700))
            .expect("mode");
        fs::write(root.join("shared/part.stl"), "solid").expect("model");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self) -> InkscapeModule {
        let root = self.base.path();
        let mut paths = default_paths(cli());
        paths.insert("application".to_owned(), root.join("prusa-slicer"));
        InkscapeModule::from_engine(
            "prusaslicer",
            cli(),
            paths,
            Limits::default(),
            vec![("HOME".into(), root.join("home").into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
    }

    fn run(&self, source: &str) -> ExecReply {
        self.module()
            .execute(source, 30, &self.work)
            .expect("execute")
    }

    fn value(&self, call: &str) -> Value {
        let reply = self.run(&returned(call));
        assert!(reply.ok, "{call}: {reply:?}");
        reply.result
    }

    fn refusal(&self, call: &str, kind: &str) -> String {
        let reply = self.run(&returned(call));
        assert!(!reply.ok, "{call}: {reply:?}");
        assert_eq!(reply.error["type"], kind, "{call}: {reply:?}");
        reply.error["message"].as_str().expect("message").to_owned()
    }

    fn state(&self) -> Value {
        self.module()
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
            .state
    }

    fn mode(&self, mode: &str) {
        fs::write(self.work.join("mode"), mode).expect("mode");
    }

    fn words(&self) -> String {
        fs::read_to_string(self.work.join("words.json")).expect("words")
    }

    fn names(directory: &Path) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .expect("directory")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .collect();
        names.sort();
        names
    }
}

fn returned(call: &str) -> String {
    format!("import json\nprint('LMM_RESULT: ' + json.dumps({call}))\n")
}

const SLICE: &str = "slice('part.stl', settings={'rotate_x': -90, 'support_material': True})";

#[test]
fn a_slice_is_counted_warned_and_kept_for_the_state() {
    let fixture = Fixture::new();
    assert_eq!(fixture.state(), json!({"render": null, "slice": null}));
    let made = fixture.value(SLICE);
    assert_eq!(made["seconds"], 3723, "{made}");
    assert_eq!(made["layers"], 2);
    assert_eq!(made["height_mm"], json!(0.65));
    assert_eq!(made["filament_g"], json!(0.3));
    assert_eq!(made["assumed"], json!({"filament_density": 1.24}));
    assert_eq!(made["warnings"], json!([]));
    let words = fixture.words();
    assert!(words.contains("\"--rotate-x=-90\""), "{words}");
    assert!(words.contains("\"--support-material=1\""), "{words}");
    assert_eq!(fixture.state()["slice"]["layers"], 2);
    assert_eq!(fixture.state()["render"]["changed"], false);

    fixture.mode("floating");
    let warned = fixture.value(SLICE);
    assert!(
        warned["warnings"][0]
            .as_str()
            .is_some_and(|text| text.contains("Floating object part")),
        "{warned}"
    );
    fixture.mode("open");
    let holed = fixture.value(SLICE);
    assert!(
        holed["warnings"][0]
            .as_str()
            .is_some_and(|text| text.contains("3 open edges")),
        "{holed}"
    );
}

#[test]
fn a_part_that_gives_no_whole_gcode_is_refused_and_the_previous_file_stays() {
    let fixture = Fixture::new();
    fixture.value(SLICE);
    let before = fs::read(fixture.shared.join("part.gcode")).expect("gcode");
    fixture.mode("outside");
    // Contre-preuve : le faux programme sort à zéro sans avoir rien écrit.
    let status = Command::new(fixture.base.path().join("prusa-slicer"))
        .args(["--export-gcode", "--output=x.gcode", "part.stl"])
        .current_dir(&fixture.work)
        .env("LMM_WORK_DIR", &fixture.work)
        .status()
        .expect("fake");
    assert!(status.success());
    for (mode, reason) in [
        ("outside", "outside of the print volume"),
        ("cut", "not a complete G-code"),
        ("unknown", "Unknown option --no-such"),
        ("unreadable", "Loading of a model file failed"),
    ] {
        fixture.mode(mode);
        let why = fixture.refusal(SLICE, "RenderError");
        assert!(why.contains(reason), "{mode}: {why}");
        assert_eq!(
            fs::read(fixture.shared.join("part.gcode")).expect("gcode"),
            before
        );
    }
    assert_eq!(Fixture::names(&fixture.shared), ["part.gcode", "part.stl"]);
}

#[test]
fn the_toolpaths_are_drawn_and_what_is_not_a_request_is_refused() {
    let fixture = Fixture::new();
    fixture.value(SLICE);
    let drawn = fixture.value("preview('part.gcode', 'view.png', width=320, height=240)");
    assert_eq!(drawn["width"], 320, "{drawn}");
    assert_eq!(drawn["segments"], 3);
    assert!(drawn["colours"]["Overhang perimeter"].is_array());
    let top = fixture.value("preview('part.gcode', 'layer.png', layer=2)");
    assert_eq!(top["segments"], 1, "{top}");

    for (call, kind, reason) in [
        (
            "prusa_slicer('--export-stl', shared('part.stl'))",
            "ValueError",
            "would replace the model",
        ),
        (
            "prusa_slicer('--export-stl', '-o', shared('part.stl'), shared('part.stl'))",
            "ValueError",
            "a file that is read",
        ),
        (
            "prusa_slicer('--delete-after-load=1', shared('part.stl'))",
            "ValueError",
            "deletes a file",
        ),
        ("slice('none.stl')", "RenderError", "does not exist"),
        ("slice('part.gcode')", "ValueError", "a model is one of"),
        ("slice('part.stl', 'x.txt')", "ValueError", "a .gcode file"),
        (
            "slice('part.stl', settings={'output': '/tmp/x'})",
            "ValueError",
            "not a setting",
        ),
        (
            "slice('part.stl', settings={'--load': 'x'})",
            "ValueError",
            "a name of PrusaSlicer",
        ),
        (
            "slice('part.stl', config='none.ini')",
            "RenderError",
            "none.ini does not exist",
        ),
        (
            "preview('part.gcode', layer=9)",
            "RenderError",
            "no extrusion in layer 9",
        ),
        (
            "preview('part.gcode', 'a.jpg')",
            "ValueError",
            "a .png file",
        ),
        (
            "preview('part.gcode', width=1e9)",
            "ValueError",
            "width is a whole",
        ),
    ] {
        let why = fixture.refusal(call, kind);
        assert!(why.contains(reason), "{call}: {why}");
    }
}
