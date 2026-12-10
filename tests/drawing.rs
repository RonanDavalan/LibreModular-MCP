//! Les moteurs `gmic` et `asymptote` contre de faux programmes.
//!
//! Pourquoi ce module existe
//! `gmic` sort à zéro sans écrire, écrit plusieurs fichiers numérotés au lieu d'un, perd les tranches d'un
//! volume et écrit en noir des valeurs entre 0 et 1 ; Asymptote sort à zéro sans rien dessiner et dit l'erreur de
//! LaTeX sur sa sortie standard. Les descriptions et les amorces sont les vraies, seuls les programmes sont
//! remplacés ; les contre-preuves montrent le faux sortir à zéro, les essais que le moteur refuse ou le dit.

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

/// Le faux `gmic` : une « image » est la signature d'un PNG suivie de ses sept chiffres en JSON.
const FAKE_GMIC: &str = r##"#!/usr/bin/python3
import json, os, sys

args = sys.argv[1:]
work = os.environ.get("LMM_WORK_DIR", os.getcwd())
mode_file = os.path.join(work, "mode")
mode = open(mode_file).read().strip() if os.path.isfile(mode_file) else "ok"
PNG = b"\x89PNG\r\n\x1a\n"


def signature(path):
    return b"II*\x00" if path.endswith(".tif") else PNG


def image(path, values):
    with open(path, "wb") as handle:
        handle.write(signature(path) + json.dumps(values).encode())


if args[:2] == ["v", "-"]:
    try:
        data = open(args[2], "rb").read()
        width, height, depth, channels, low, high, mean = json.loads(data[len(signature(args[2])):])
    except (OSError, ValueError):
        sys.stderr.write("gmic: invalid file\n")
        sys.exit(1)
    print("lmm:1,%d,%d,%d,%d,%s,%s,%s" % (width, height, depth, channels, low, high, mean))
    sys.exit(0)
if mode == "fail":
    sys.stderr.write("\x1b[31m*** Error *** Unknown command or filename 'frob'.\x1b[0m\n")
    sys.exit(255)
if mode == "quit":
    sys.exit(0)
out = args[-1]
if out == "endif":
    out = next(a for a in args if a.endswith(",uchar"))[:-len(",uchar")]
stem, extension = os.path.splitext(out)
count = {"none": 0, "several": 2}.get(mode, 1)
depth = 5 if mode == "volume" else 1
values = [640, 360, depth, 3, 0, 255, 100]
if mode == "black":
    values = [640, 360, 1, 3, 0, 0, 0]
if mode == "warned":
    sys.stderr.write("[gmic]-1./ *** Warning *** Command 'x' : check.\n")
print("said by the pipeline")
print("lmm:%d,%d" % (count, depth if count else 0))
if mode == "several":
    for number in range(2):
        image("%s_%06d%s" % (stem, number, extension), values)
elif mode == "wrong":
    open(out, "wb").write(b"JUNK")
elif mode not in ("nofile", "none"):
    image(out, values)
"##;

/// Le faux `asy` écrit le « PDF » qu'Asymptote écrirait dans le répertoire courant.
const FAKE_ASY: &str = r##"#!/usr/bin/python3
import os, sys

work = os.environ["LMM_WORK_DIR"]
mode_file = os.path.join(work, "mode")
mode = open(mode_file).read().strip() if os.path.isfile(mode_file) else "ok"
if mode == "ok":
    # Un fichier de plus compterait comme une sortie : seul l'essai qui le lit l'écrit.
    open(os.path.join(work, "wrapper"), "w").write(open(sys.argv[-1]).read())
open("asymptote_.log", "w").write("log")
if mode == "latex":
    print("! LaTeX Error: File `nexistepas.sty' not found.")
    print("Type X to quit")
    sys.stderr.write("runtime: shipout failed\n")
    sys.exit(1)
if mode == "nothing":
    sys.exit(0)
if mode == "own-format":
    open("asymptote.svg", "w").write("<svg/>")
    sys.exit(0)
open("asymptote.pdf", "w").write("pages=2" if mode == "pages" else "pages=1")
"##;

/// Le faux Ghostscript : un en-tête de PNG par page, de la taille d'une image de 800x600.
const FAKE_GS: &str = r##"#!/usr/bin/python3
import os, sys

if os.path.isfile(os.path.join(os.environ["LMM_WORK_DIR"], "gs-fails")):
    sys.stderr.write("Unrecoverable error\n")
    sys.exit(1)
pattern = next(a for a in sys.argv if a.startswith("-sOutputFile="))[len("-sOutputFile="):]
pages = 2 if open(sys.argv[-1]).read() == "pages=2" else 1
for number in range(1, pages + 1):
    head = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + (800).to_bytes(4, "big") + (600 + number).to_bytes(4, "big")
    open(pattern % number, "wb").write(head)
"##;

fn cli(name: &str) -> &'static CliSpec {
    match &Catalog::embedded().get(name).expect("engine").connection {
        Connection::Cli(cli) => cli,
        other => panic!("{name} is not a cli engine: {other:?}"),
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
        for (name, text) in [("gmic", FAKE_GMIC), ("asy", FAKE_ASY), ("gs", FAKE_GS)] {
            fs::write(root.join(name), text).expect("fake");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self, engine: &str) -> InkscapeModule {
        let mut paths = default_paths(cli(engine));
        if engine == "gmic" {
            paths.insert("application".to_owned(), self.base.path().join("gmic"));
        } else {
            paths.insert("application".to_owned(), self.base.path().join("asy"));
            paths.insert("ghostscript".to_owned(), self.base.path().join("gs"));
        }
        let name: &'static str = &Catalog::embedded().get(engine).expect("engine").name;
        InkscapeModule::from_engine(
            name,
            cli(engine),
            paths,
            Limits::default(),
            vec![(
                "HOME".into(),
                self.base.path().join("home").into_os_string(),
            )],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
    }

    fn run(&self, module: &InkscapeModule, source: &str) -> ExecReply {
        module.execute(source, 30, &self.work).expect("execute")
    }

    fn call(&self, module: &InkscapeModule, call: &str) -> ExecReply {
        self.run(
            module,
            &format!("import json\nprint('LMM_RESULT: ' + json.dumps({call}))\n"),
        )
    }

    fn value(&self, module: &InkscapeModule, call: &str) -> Value {
        let reply = self.call(module, call);
        assert!(reply.ok, "{reply:?}");
        reply.result
    }

    fn refusal(&self, module: &InkscapeModule, call: &str, kind: &str) -> String {
        let reply = self.call(module, call);
        assert!(!reply.ok, "{call}: {reply:?}");
        assert_eq!(reply.error["type"], kind, "{call}: {reply:?}");
        reply.error["message"].as_str().expect("message").to_owned()
    }

    fn state(&self, module: &InkscapeModule) -> Value {
        module
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
            .state
    }

    fn mode(&self, mode: &str) {
        fs::write(self.work.join("mode"), mode).expect("mode");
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

const GMIC: &str = "gmic('64,64', 'plasma', output='a.png')";

#[test]
fn gmic_writes_one_image_that_is_read_back() {
    let fixture = Fixture::new();
    let module = fixture.module("gmic");
    assert_eq!(fixture.state(&module), json!({"render": null}));
    let made = fixture.value(&module, GMIC);
    assert_eq!(made["width"], 640, "{made}");
    assert_eq!(made["height"], 360);
    assert_eq!(made["max"], json!(255.0));
    assert_eq!(made["uniform"], false);
    assert_eq!(made["warnings"], json!([]));
    assert_eq!(made["printed"], json!(["said by the pipeline"]));
    assert_eq!(Fixture::names(&fixture.shared), ["a.png"]);
    let state = fixture.state(&module);
    assert_eq!(state["render"]["changed"], false, "{state}");
    assert_eq!(state["render"]["channels"], 3);
    fixture.value(&module, "gmic('1', output='a.png', width=640, height=360)");
    let why = fixture.refusal(&module, "gmic('1', output='a.png', width=1)", "RenderError");
    assert!(why.contains("width 1 asked, 640 produced"), "{why}");
}

#[test]
fn a_tiff_is_written_with_the_depth_its_values_allow() {
    let fixture = Fixture::new();
    let module = fixture.module("gmic");
    let made = fixture.value(&module, "gmic('1', output='a.tif')");
    assert_eq!(made["warnings"], json!([]), "{made}");
    assert_eq!(Fixture::names(&fixture.shared), ["a.tif"]);
}

#[test]
fn gmic_says_that_an_image_is_uniform_and_passes_its_warnings() {
    let fixture = Fixture::new();
    let module = fixture.module("gmic");
    fixture.mode("black");
    let made = fixture.value(&module, GMIC);
    assert_eq!(made["uniform"], true, "{made}");
    assert!(
        made["warnings"][0]
            .as_str()
            .is_some_and(|text| text.contains("uniform")),
        "{made}"
    );
    fixture.mode("warned");
    let made = fixture.value(&module, GMIC);
    assert!(
        made["warnings"][0]
            .as_str()
            .is_some_and(|text| text.contains("Warning")),
        "{made}"
    );
}

const GMIC_FAILURES: [(&str, &str); 7] = [
    ("none", "no image is left"),
    ("several", "2 images are left"),
    ("volume", "a volume of 5 slices"),
    ("quit", "stopped before the output"),
    ("nofile", "wrote no file"),
    ("wrong", "did not write a .png file"),
    ("fail", "ended with code 255: *** Error ***"),
];

#[test]
fn counter_proof_gmic_ends_with_code_0_for_each_silent_failure() {
    let fixture = Fixture::new();
    for (mode, _) in &GMIC_FAILURES[..6] {
        fixture.mode(mode);
        let status = Command::new(fixture.base.path().join("gmic"))
            .args(["x", "output"])
            .arg(fixture.work.join(format!("{mode}.png")))
            .env("LMM_WORK_DIR", &fixture.work)
            .output()
            .expect("the fake")
            .status;
        assert_eq!(status.code(), Some(0), "{mode}");
    }
}

#[test]
fn what_gmic_leaves_undone_is_an_error_and_the_last_file_stays() {
    let fixture = Fixture::new();
    let module = fixture.module("gmic");
    fixture.value(&module, GMIC);
    let first = fs::read(fixture.shared.join("a.png")).expect("image");
    for (mode, expected) in GMIC_FAILURES {
        fixture.mode(mode);
        let why = fixture.refusal(&module, GMIC, "RenderError");
        assert!(why.contains(expected), "{mode}: {why}");
        assert!(!why.contains(".lmm-"), "{mode}: {why}");
        assert_eq!(Fixture::names(&fixture.shared), ["a.png"], "{mode}");
        assert_eq!(
            fs::read(fixture.shared.join("a.png")).expect("image"),
            first
        );
    }
}

#[test]
fn an_output_gmic_would_read_as_options_is_refused_before_it_runs() {
    let fixture = Fixture::new();
    let module = fixture.module("gmic");
    fixture.mode("fail");
    for (call, said) in [
        (
            "gmic('1', output='a.gif')",
            "not one this engine writes: bmp",
        ),
        ("gmic('1', output='a,b.png')", "one plain file name"),
        ("gmic('1', output='png:a.png')", "one plain file name"),
        ("gmic(['1'], output='a.png')", "a text, a number or a path"),
    ] {
        let why = fixture.refusal(&module, call, "ValueError");
        assert!(why.contains(said), "{call}: {why}");
    }
}

#[test]
fn asymptote_draws_its_pdf_into_the_exchange_directory_without_its_scratch_files() {
    let fixture = Fixture::new();
    let module = fixture.module("asymptote");
    assert_eq!(fixture.state(&module), json!({"render": null}));
    let reply = fixture.run(&module, "draw(unitcircle);\n");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        Fixture::names(&fixture.shared),
        ["asymptote.pdf", "asymptote.png"]
    );
    let wrapper = fs::read_to_string(fixture.work.join("wrapper")).expect("wrapper");
    let shared = fixture.shared.to_str().expect("path");
    assert!(
        wrapper.starts_with(&format!("string LMM_SHARED_DIR=\"{shared}\";\n")),
        "{wrapper}"
    );
    assert!(wrapper.contains("\ninclude \""), "{wrapper}");
    let left = Fixture::names(&fixture.work);
    assert!(
        !left.iter().any(|name| name.starts_with("asymptote")),
        "{left:?}"
    );
    let state = fixture.state(&module);
    assert_eq!(state["render"]["width"], 800, "{state}");
    assert_eq!(state["render"]["height"], 601);
    assert_eq!(state["render"]["changed"], false);
}

#[test]
fn asymptote_gives_each_page_its_image_and_reads_back_the_first() {
    let fixture = Fixture::new();
    let module = fixture.module("asymptote");
    fixture.mode("pages");
    let reply = fixture.run(&module, "x\n");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        Fixture::names(&fixture.shared),
        ["asymptote-1.png", "asymptote-2.png", "asymptote.pdf"]
    );
    assert_eq!(fixture.state(&module)["render"]["height"], 601);
}

#[test]
fn a_drawing_asymptote_does_not_write_is_no_output_even_after_one_it_wrote() {
    let fixture = Fixture::new();
    let module = fixture.module("asymptote");
    assert!(fixture.run(&module, "x\n").ok);
    // Le PDF qu'un appel interrompu laisse dans l'atelier ne se redessine pas.
    fs::write(fixture.work.join("asymptote.pdf"), "pages=1").expect("leftover");
    fixture.mode("nothing");
    let reply = fixture.run(&module, "int x;\n");
    assert!(!reply.ok, "{reply:?}");
    assert_eq!(reply.error["type"], "NoOutput", "{reply:?}");
}

#[test]
fn a_format_the_script_chooses_reaches_the_exchange_directory() {
    let fixture = Fixture::new();
    let module = fixture.module("asymptote");
    fixture.mode("own-format");
    assert!(fixture.run(&module, "x\n").ok);
    assert_eq!(Fixture::names(&fixture.shared), ["asymptote.svg"]);
}

#[test]
fn the_error_of_latex_is_given_with_that_of_asymptote() {
    let fixture = Fixture::new();
    let module = fixture.module("asymptote");
    fixture.mode("latex");
    let reply = fixture.run(&module, "x\n");
    assert_eq!(reply.error["type"], "ProcessError", "{reply:?}");
    let trace = reply.error["traceback"].as_str().expect("trace");
    assert!(
        trace.contains("shipout failed") && trace.contains("LaTeX: ! LaTeX Error: File"),
        "{trace}"
    );
    assert!(Fixture::names(&fixture.shared).is_empty());
}

#[test]
fn a_ghostscript_that_fails_is_an_error() {
    let fixture = Fixture::new();
    let module = fixture.module("asymptote");
    fs::write(fixture.work.join("gs-fails"), "").expect("switch");
    let reply = fixture.run(&module, "x\n");
    assert!(!reply.ok, "{reply:?}");
    let trace = reply.error["traceback"].as_str().expect("trace");
    assert!(
        trace.contains("Ghostscript could not draw") && trace.contains("Unrecoverable"),
        "{trace}"
    );
}
