//! Les moteurs `pymol` et `stellarium` contre de faux programmes.
//!
//! Pourquoi ce module existe
//! PyMOL charge en objet sans atome un fichier qui n'est pas une structure et ne lève rien quand l'image ne
//! s'écrit pas ; Stellarium tourne sans fin après un script fautif et remplace une date fausse par
//! « maintenant ». Les faux font de même ; les descriptions, les amorces, la bibliothèque d'affichage et le
//! bac sont les vrais.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;

use common::binary::BINARY;
use libremodular_mcp::config::Limits;
use libremodular_mcp::engines::{Catalog, CliSpec, Connection};
use libremodular_mcp::modules::inkscape::{InkscapeModule, default_paths};
use libremodular_mcp::modules::{ExecReply, Module};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

/// Un faux interpréteur qui pose de faux modules `pymol` et `pymol2`, puis joue l'amorce reçue.
const FAKE_PYTHON: &str = r##"#!/usr/bin/python3
import sys, types, zlib

objects, view = {}, [640, 480]
picture = {"kind": "drawn", "filter": 0}


def chunk(name, data):
    return len(data).to_bytes(4, "big") + name + data + zlib.crc32(name + data).to_bytes(4, "big")


def write_png(path, width, height):
    pixel = bytes((200, 101, 33))
    rows, above = b"", bytes(width * 3)
    for row in range(height):
        line = bytearray(pixel * width)
        if picture["kind"] == "drawn" and row == height - 1:
            line[-1] ^= 255
        kind = picture["filter"]
        out = bytearray()
        for at in range(len(line)):
            left = line[at - 3] if at >= 3 else 0
            up = above[at]
            corner = above[at - 3] if at >= 3 else 0
            guess = left + up - corner
            paeth = min((left, up, corner), key=lambda value: abs(guess - value))
            out.append((line[at] - (0, left, up, (left + up) // 2, paeth)[kind]) % 256)
        rows += bytes((kind,)) + bytes(out)
        above = bytes(line)
    head = width.to_bytes(4, "big") + height.to_bytes(4, "big") + bytes((8, 2, 0, 0, 0))
    open(path, "wb").write(b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", head) + chunk(b"IDAT", zlib.compress(rows))
                           + chunk(b"IEND", b""))


class Command:
    def set(self, *arguments):
        pass

    def viewport(self, width, height):
        view[:] = [width, height]

    def get_viewport(self):
        return tuple(view)

    def load(self, name):
        objects[name] = 0 if name.startswith("junk") else 12

    def picture(self, kind, filter_type=0):
        picture.update(kind=kind, filter=filter_type)

    def get_names(self, what):
        return list(objects)

    def get_type(self, name):
        return "object:molecule"

    def count_atoms(self, selection):
        return objects[selection[1:]]

    def png(self, path, width, height, ray=0, quiet=0):
        if picture["kind"] != "nothing":
            write_png(path, width, height)

    def sync(self):
        pass


class SingletonPyMOL:
    def start(self):
        pass


module, module2 = types.ModuleType("pymol"), types.ModuleType("pymol2")
module.cmd, module2.SingletonPyMOL = Command(), SingletonPyMOL
sys.modules.update(pymol=module, pymol2=module2)
code, sys.argv = sys.argv[2], ["-c"] + sys.argv[3:]
exec(compile(code, "<bootstrap>", "exec"), {"__name__": "__main__"})
"##;

const FAKE_XVFB: &str = r##"#!/usr/bin/python3
import os, socket, sys

told = int(sys.argv[sys.argv.index("-displayfd") + 1])
server = socket.socket(socket.AF_UNIX)
server.bind("/tmp/.X11-unix/X7")
server.listen()
os.write(told, b"7\n")
while True:
    client, _ = server.accept()
    client.sendall(b"display")
    client.close()
"##;

/// Le faux Stellarium joint l'écran, puis fait ce que le commentaire `// mode:` du script demande.
const FAKE_STELLARIUM: &str = r##"#!/usr/bin/python3
import configparser, json, os, re, signal, socket, sys, time

if "--version" in sys.argv:
    print("Stellarium 24.9")
    sys.exit(0)
value = lambda name: sys.argv[sys.argv.index(name) + 1]
user, shots = value("--user-dir"), value("--screenshot-dir")
script = open(value("--startup-script"), encoding="utf-8").read()
mode = (re.findall(r"// mode: (\w+)", script) or ["draws"])[0]
config = configparser.ConfigParser(interpolation=None)
config.read(os.path.join(user, "config.ini"))
assert config["plugins_load_at_startup"]["MeteorShowers"] == "false"
assert config["search"]["flag_search_online"] == "false"
client = socket.socket(socket.AF_UNIX)
client.connect("/tmp/.X11-unix/X" + os.environ["DISPLAY"][1:])
assert client.recv(100) == b"display"
if mode in ("broken", "date"):
    said = 'script error: "ReferenceError" @ line 2' if mode == "broken" else "jdFromDateString error: not recognised"
    print(said, flush=True)
    time.sleep(60)
if mode == "crash":
    print("last words", flush=True)
    os.kill(os.getpid(), signal.SIGSEGV)
if mode == "quits":
    sys.exit(0)
size = b"".join(int(config["main"]["screenshot_custom_" + side]).to_bytes(4, "big") for side in ("width", "height"))
head = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + size
open(os.path.join(shots, "lmm-sky.png"), "wb").write(head)
if mode == "extra":
    open(os.path.join(shots, "before001.png"), "wb").write(head)
with open(os.path.join(user, "output.txt"), "w") as out:
    out.write("a line of the script\n")
    out.write("LMM_SKY " + json.dumps({"location": "Paris", "date_utc": "2026-12-21T22:00:00"}) + "\n")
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
        for (name, text) in [
            ("python", FAKE_PYTHON),
            ("Xvfb", FAKE_XVFB),
            ("stellarium", FAKE_STELLARIUM),
        ] {
            fs::write(root.join(name), text).expect("fake");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        fs::write(
            root.join("default_cfg.ini"),
            "[plugins_load_at_startup]\nMeteorShowers = true\n[video]\nfullscreen = true\n",
        )
        .expect("defaults");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self, engine: &'static str) -> InkscapeModule {
        let mut paths = default_paths(cli(engine));
        let root = self.base.path();
        if engine == "pymol" {
            paths.insert("interpreter".to_owned(), root.join("python"));
        } else {
            paths.insert("application".to_owned(), root.join("stellarium"));
            paths.insert("display".to_owned(), root.join("Xvfb"));
            paths.insert("defaults".to_owned(), root.join("default_cfg.ini"));
        }
        InkscapeModule::from_engine(
            engine,
            cli(engine),
            paths,
            Limits::default(),
            vec![("HOME".into(), root.join("home").into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
    }

    fn run(&self, engine: &'static str, script: &str) -> ExecReply {
        self.module(engine)
            .execute(script, 30, &self.work)
            .expect("execute")
    }

    fn state(&self, engine: &'static str) -> Value {
        self.module(engine)
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
            .state
    }
}

#[test]
fn a_structure_is_drawn_with_its_objects_and_the_state_says_them() {
    let fixture = Fixture::new();
    let reply = fixture.run(
        "pymol",
        "cmd.load('protein')\nimport json\nprint('LMM_RESULT: ' + json.dumps(render('view.png')['width']))",
    );
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.result, json!(1600), "{reply:?}");
    assert!(fixture.shared.join("view.png").is_file());
    let state = fixture.state("pymol");
    assert_eq!(state["render"]["height"], 1200, "{state}");
    assert_eq!(state["objects"][0]["atoms"], 12, "{state}");
}

#[test]
fn an_empty_object_a_missing_image_or_a_blank_one_is_refused() {
    let fixture = Fixture::new();
    fs::write(fixture.shared.join("pymol.png"), "earlier").expect("earlier");
    let mut cases = vec![
        ("render()".to_owned(), "nothing is loaded"),
        ("cmd.load('junk')\nrender()".to_owned(), "no atom in junk"),
        (
            "cmd.load('p')\ncmd.picture('nothing')\nrender()".to_owned(),
            "wrote no image",
        ),
        (
            "cmd.load('p')\nrender(output='view.jpg')".to_owned(),
            "an image is a .png",
        ),
        (
            "cmd.load('p')\nrender(width=100000)".to_owned(),
            "width and height",
        ),
    ];
    for filter_type in 0..5 {
        cases.push((
            format!(
                "cmd.load('p')\ncmd.picture('blank', {filter_type})\nrender(width=32, height=16)"
            ),
            "single colour",
        ));
    }
    for (script, reason) in cases {
        let reply = fixture.run("pymol", &script);
        assert!(!reply.ok, "{script}: {reply:?}");
        let said = reply.error["message"].as_str().unwrap_or_default();
        assert!(said.contains(reason), "{script}: {reply:?}");
    }
    assert_eq!(
        fs::read(fixture.shared.join("pymol.png")).expect("image"),
        b"earlier"
    );
    for filter_type in 0..5 {
        let script = format!(
            "cmd.load('p')\ncmd.picture('drawn', {filter_type})\nrender(width=32, height=16)"
        );
        let reply = fixture.run("pymol", &script);
        assert!(reply.ok, "{filter_type}: {reply:?}");
    }
}

#[test]
fn the_sky_is_drawn_at_the_asked_size_and_its_place_is_returned() {
    let fixture = Fixture::new();
    let reply = fixture.run("stellarium", "// mode: extra\n// size: 800x600\n");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.result["location"], "Paris", "{reply:?}");
    assert!(reply.stdout.contains("a line of the script"), "{reply:?}");
    assert!(fixture.shared.join("stellarium-before001.png").is_file());
    let state = fixture.state("stellarium");
    assert_eq!(state["render"]["width"], 800, "{state}");
    assert_eq!(state["render"]["height"], 600, "{state}");
    assert_eq!(state["sky"]["location"], "Paris", "{state}");
}

#[test]
fn a_script_error_or_a_wrong_date_stops_stellarium_and_keeps_the_previous_image() {
    let fixture = Fixture::new();
    let image = fixture.shared.join("stellarium.png");
    fs::write(&image, "earlier").expect("earlier");
    for (mode, reason) in [
        ("broken", "script error"),
        ("date", "jdFromDateString"),
        ("quits", "no picture was taken"),
        ("crash", "last words"),
    ] {
        let started = std::time::Instant::now();
        let reply = fixture.run("stellarium", &format!("// mode: {mode}\n"));
        assert!(!reply.ok, "{mode}: {reply:?}");
        assert!(reply.stderr.contains(reason), "{mode}: {reply:?}");
        assert!(started.elapsed().as_secs() < 20, "{mode}: {reply:?}");
    }
    let reply = fixture.run("stellarium", "core.quitStellarium();\n");
    assert!(
        reply.stderr.contains("do not call core.quitStellarium"),
        "{reply:?}"
    );
    let reply = fixture.run("stellarium", "// size: 9000x10\n");
    assert!(reply.stderr.contains("size is WIDTHxHEIGHT"), "{reply:?}");
    assert_eq!(fs::read(&image).expect("image"), b"earlier");
}
