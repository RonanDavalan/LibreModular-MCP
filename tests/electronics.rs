//! Les moteurs `kicad` et `ngspice` contre de faux programmes.
//!
//! Pourquoi ce module existe
//! `kicad-cli` sort à zéro sans image quand le chemin de sortie n'est pas inscriptible, et `ngspice` sort à zéro
//! sans rien calculer pour une netliste sans source. Les faux programmes font de même, selon le mode que le test
//! écrit dans le fichier `mode` du répertoire de travail ; les contre-preuves les montrent sortir à zéro, et les
//! tests disent que le moteur refuse avec la raison et laisse le fichier précédent. Aucun programme réel n'est
//! requis ; les moteurs réels sont essayés par le pilote du projet.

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

const FAKE_HEAD: &str = r##"#!/usr/bin/python3
import array, json, os, signal, sys

args = sys.argv[1:]
work = os.environ.get("LMM_WORK_DIR", os.getcwd())
mode_file = os.path.join(work, "mode")
mode = open(mode_file, encoding="utf-8").read().strip() if os.path.isfile(mode_file) else "ok"
PNG = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + (800).to_bytes(4, "big") + (600).to_bytes(4, "big")
"##;

const FAKE_KICAD: &str = r##"
if args[:2] == ["pcb", "drc"]:
    if mode == "unreadable":
        sys.stderr.write("Failed to load board\n")
        sys.exit(3)
    if mode != "no-report":
        track = {"description": "Track on F.Cu", "pos": {"x": 1.5, "y": 2}}
        short = {"severity": "error", "type": "shorting_items", "description": "Items shorting two nets",
                 "items": [track]}
        silk = {"severity": "warning", "type": "silk_overlap", "description": "Silkscreen overlap", "items": []}
        open_net = {"severity": "error", "type": "unconnected_items", "description": "Missing connection",
                    "items": [track]}
        report = {"violations": [short, silk], "unconnected_items": [open_net]}
        json.dump(report, open(args[args.index("-o") + 1], "w"))
    sys.exit(0)
if args[:2] == ["pcb", "render"]:
    open(os.path.join(work, "words.json"), "w").write(json.dumps(args))
    if mode == "nothing":
        sys.stderr.write("Error: can't open file\n")
    else:
        open(args[args.index("-o") + 1], "wb").write(PNG)
    print("Successfully created 3D render image")
"##;

const FAKE_NGSPICE: &str = r##"
raw, source = args[args.index("-r") + 1], args[args.index("-r") + 2]


def plot(name, flags, vectors):
    head = "Title: t\nPlotname: %s\nFlags: %s\nNo. Variables: %d\nNo. Points: %d \nVariables:\n" % (
        name, flags, len(vectors), len(vectors[0][1]))
    head += "".join("\t%d\t%s\tvoltage\n" % (rank, vector) for rank, (vector, _) in enumerate(vectors))
    values = array.array("d")
    for row in zip(*(column for _, column in vectors)):
        for value in row:
            values.extend([value.real, value.imag] if flags == "complex" else [value])
    return head.encode() + b"Binary:\n" + values.tobytes()


if mode == "nothing":
    sys.exit(0)
if mode == "error":
    sys.stderr.write("Error on line 3 or its substitute:\n  %s: unknown subckt\n" % source)
    sys.exit(1)
if mode == "huge":
    # Python ignore le signal de la borne de taille ; le vrai programme en meurt.
    signal.signal(signal.SIGXFSZ, signal.SIG_DFL)
    with open(raw, "wb") as out:
        for _ in range(80):
            out.write(bytes(1 << 20))
    sys.exit(0)
if mode == "axis-only":
    open(raw, "wb").write(plot("Transient Analysis", "real", [("time", [0.0, 1.0])]))
    sys.exit(0)
data = plot("Transient Analysis", "real", [("time", [0.0, 1.0, 2.0]), ("v(out)", [0.0, 2.5, 5.0])])
data += plot("AC Analysis", "complex", [("frequency", [1 + 0j, 10 + 0j]), ("v(out)", [1 + 0j, 0 - 0.5j])])
if mode == "cut":
    data = data[:-8]
if mode == "warned":
    sys.stderr.write("Warning: singular matrix: check node out\n")
open(raw, "wb").write(data)
"##;

const FAKE_GNUPLOT: &str = r##"
script = open(args[0], encoding="utf-8").read()
open(os.path.join(work, "plot.gp"), "w").write(script)
if mode != "no-curve":
    target = script.split("set output '", 1)[1].split("'\n", 1)[0]
    open(target, "wb").write(PNG)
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
        for name in [
            "work",
            "shared",
            "home",
            "footprints",
            "footprints/Resistor_SMD.pretty",
        ] {
            fs::create_dir(root.join(name)).expect("directory");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        fs::write(
            root.join("footprints/Resistor_SMD.pretty/R_0805_2012Metric.kicad_mod"),
            "",
        )
        .expect("footprint");
        for (name, text) in [
            ("kicad-cli", FAKE_KICAD),
            ("ngspice", FAKE_NGSPICE),
            ("gnuplot", FAKE_GNUPLOT),
        ] {
            fs::write(root.join(name), format!("{FAKE_HEAD}{text}")).expect("fake");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self, engine: &str) -> InkscapeModule {
        let root = self.base.path();
        let mut paths = default_paths(cli(engine));
        if engine == "kicad" {
            paths.insert("application".to_owned(), root.join("kicad-cli"));
            paths.insert("footprints".to_owned(), root.join("footprints"));
            paths.insert("models".to_owned(), root.join("models"));
        } else {
            paths.insert("application".to_owned(), root.join("ngspice"));
            paths.insert("gnuplot".to_owned(), root.join("gnuplot"));
        }
        let name: &'static str = &Catalog::embedded().get(engine).expect("engine").name;
        InkscapeModule::from_engine(
            name,
            cli(engine),
            paths,
            Limits::default(),
            vec![("HOME".into(), root.join("home").into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
    }

    fn run(&self, module: &InkscapeModule, source: &str) -> ExecReply {
        module.execute(source, 30, &self.work).expect("execute")
    }

    fn value(&self, module: &InkscapeModule, source: &str) -> Value {
        let reply = self.run(module, source);
        assert!(reply.ok, "{source}: {reply:?}");
        reply.result
    }

    fn refusal(&self, module: &InkscapeModule, source: &str, kind: &str) -> String {
        let reply = self.run(module, source);
        assert!(!reply.ok, "{source}: {reply:?}");
        assert_eq!(reply.error["type"], kind, "{source}: {reply:?}");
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

    fn board(&self) {
        fs::write(self.shared.join("a.kicad_pcb"), "(kicad_pcb)").expect("board");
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

const DRC: &str = "drc(shared('a.kicad_pcb'))";
const RENDER: &str = "render(shared('a.kicad_pcb'), 'a.png', rotate=(-35, 0, 20))";

#[test]
fn the_check_of_the_rules_is_counted_and_kept_for_the_state() {
    let fixture = Fixture::new();
    fixture.board();
    let module = fixture.module("kicad");
    assert_eq!(fixture.state(&module), json!({"render": null, "drc": null}));
    let found = fixture.value(&module, &returned(DRC));
    assert_eq!(found["errors"], 2, "{found}");
    assert_eq!(found["warnings"], 1);
    assert_eq!(found["unconnected"], 1);
    assert_eq!(found["violations"][0]["items"][0]["x"], json!(1.5));
    assert_eq!(fixture.state(&module)["drc"]["errors"], 2);
    for (mode, reason) in [
        ("unreadable", "Failed to load board"),
        ("no-report", "no readable report"),
    ] {
        fixture.mode(mode);
        let why = fixture.refusal(&module, DRC, "RenderError");
        assert!(why.contains(reason), "{mode}: {why}");
    }
}

#[test]
fn an_image_is_read_back_and_a_negative_angle_is_not_taken_for_an_option() {
    let fixture = Fixture::new();
    fixture.board();
    let module = fixture.module("kicad");
    let made = fixture.value(&module, &returned(RENDER));
    assert_eq!(made["width"], 800, "{made}");
    assert!(
        made["warnings"][0]
            .as_str()
            .is_some_and(|text| text.contains("kicad-packages3d")),
        "{made}"
    );
    let words = fs::read_to_string(fixture.work.join("words.json")).expect("words");
    assert!(words.contains("--rotate=325,0,20"), "{words}");
    assert_eq!(fixture.state(&module)["render"]["changed"], false);

    let before = fs::read(fixture.shared.join("a.png")).expect("image");
    fixture.mode("nothing");
    // Contre-preuve : le faux programme sort à zéro sans avoir rien écrit.
    let status = Command::new(fixture.base.path().join("kicad-cli"))
        .args(["pcb", "render", "-o", "x.png", "a"])
        .current_dir(&fixture.work)
        .env("LMM_WORK_DIR", &fixture.work)
        .status()
        .expect("fake");
    assert!(status.success());
    let why = fixture.refusal(&module, RENDER, "RenderError");
    assert!(
        why.contains("wrote no image: Error: can't open file"),
        "{why}"
    );
    assert_eq!(
        fs::read(fixture.shared.join("a.png")).expect("image"),
        before
    );
    assert_eq!(Fixture::names(&fixture.shared), ["a.kicad_pcb", "a.png"]);
}

#[test]
fn what_is_not_a_board_an_image_or_a_footprint_is_refused_with_its_reason() {
    let fixture = Fixture::new();
    fixture.board();
    let module = fixture.module("kicad");
    for (call, kind, reason) in [
        ("drc('none.kicad_pcb')", "RenderError", "not a saved"),
        ("drc(3)", "ValueError", "path of a saved board"),
        (
            "render(shared('a.kicad_pcb'), 'a.gif')",
            "ValueError",
            "png or a .jpg",
        ),
        (
            "render(shared('a.kicad_pcb'), side='up')",
            "ValueError",
            "side is one of",
        ),
        (
            "render(shared('a.kicad_pcb'), width=1e9)",
            "ValueError",
            "width is a whole",
        ),
        (
            "footprint('Resistor_SM', 'x')",
            "RenderError",
            "closest: Resistor_SMD",
        ),
        (
            "footprint('Resistor_SMD', 'R_0805')",
            "RenderError",
            "closest: R_0805_2012Metric",
        ),
        ("footprint('../x', 'y')", "ValueError", "plain names"),
    ] {
        let why = fixture.refusal(&module, call, kind);
        assert!(why.contains(reason), "{call}: {why}");
    }
}

const NETLIST: &str =
    "net = 'RC\\nV1 in 0 PULSE(0 5 0 1u 1u 5m)\\nR1 in out 1k\\nC1 out 0 1u\\n.tran 10u 5m\\n'\n";

#[test]
fn a_simulation_gives_its_vectors_and_its_curve() {
    let fixture = Fixture::new();
    let module = fixture.module("ngspice");
    fixture.mode("warned");
    let made = fixture.value(
        &module,
        &format!(
            "import json\n{NETLIST}r = simulate(net)\np = curve(r['ac'], 'v(out)', 'ac.png', title=\"it's\")\n\
             print('LMM_RESULT: ' + json.dumps([r['tran']['v(out)'], abs(r['ac']['v(out)'][1]), \
             r['ac']['frequency'], r['warnings'], p['width']]))\n"
        ),
    );
    assert_eq!(made[0], json!([0.0, 2.5, 5.0]), "{made}");
    assert_eq!(made[1], json!(0.5));
    assert_eq!(made[2], json!([1.0, 10.0]));
    assert!(
        made[3][0]
            .as_str()
            .is_some_and(|text| text.contains("singular"))
    );
    assert_eq!(made[4], 800);
    let plot = fs::read_to_string(fixture.work.join("plot.gp")).expect("plot");
    assert!(plot.contains("set logscale x"), "{plot}");
    assert!(plot.contains("set ylabel 'dB'"), "{plot}");
    assert!(plot.contains("set title 'it''s'"), "{plot}");
    assert_eq!(Fixture::names(&fixture.shared), ["ac.png"]);
    assert_eq!(fixture.state(&module)["render"]["changed"], false);
}

#[test]
fn a_netlist_that_would_compute_nothing_in_silence_is_refused() {
    let fixture = Fixture::new();
    let module = fixture.module("ngspice");
    for (call, kind, reason) in [
        (
            "simulate('t\\nR1 a 0 1k\\n')",
            "RenderError",
            "asks for no analysis",
        ),
        (
            "simulate('t\\n.control\\nrun\\n.endc\\n')",
            "ValueError",
            "no .control block",
        ),
        (
            "simulate('t\\n.meas tran x max v(a)\\n.tran 1u 1m\\n')",
            "ValueError",
            ".measure",
        ),
        ("simulate('')", "ValueError", "a netlist is a text"),
    ] {
        let why = fixture.refusal(&module, call, kind);
        assert!(why.contains(reason), "{call}: {why}");
    }
    let simulate = format!("{NETLIST}simulate(net)\n");
    for (mode, reason) in [
        ("nothing", "computed nothing"),
        ("axis-only", "computed nothing"),
        ("error", "unknown subckt"),
        ("huge", "pass 64 MiB"),
        ("cut", "cut short"),
    ] {
        fixture.mode(mode);
        let why = fixture.refusal(&module, &simulate, "RenderError");
        assert!(why.contains(reason), "{mode}: {why}");
    }
    fixture.mode("nothing");
    // Contre-preuve : le faux programme sort à zéro sans résultats.
    let status = Command::new(fixture.base.path().join("ngspice"))
        .args(["-b", "-r", "x.raw", "x.cir"])
        .current_dir(&fixture.work)
        .env("LMM_WORK_DIR", &fixture.work)
        .status()
        .expect("fake");
    assert!(status.success());
    assert_eq!(Fixture::names(&fixture.work), ["mode"]);

    let first = "simulate('R1 in out 1k\\nV1 in 0 1\\n.op\\n')['warnings']";
    fixture.mode("ok");
    let warned = fixture.value(&module, &returned(first));
    assert!(
        warned[0]
            .as_str()
            .is_some_and(|text| text.contains("title")),
        "{warned}"
    );

    fixture.mode("no-curve");
    let why = fixture.refusal(
        &module,
        &format!("{NETLIST}curve(simulate(net)['tran'], 'v(out)')\n"),
        "RenderError",
    );
    assert!(why.contains("drew no curve"), "{why}");
}
