//! Le moteur `godot` contre un faux Godot et un faux Xvfb.
//!
//! Pourquoi ce module existe
//! Le bac refuse les prises locales d'un serveur d'affichage, et la bibliothèque `display.shim.c` relie les
//! deux programmes par des paires de prises : la description, l'amorce, la bibliothèque compilée et le bac
//! sont les vrais, seuls Godot et Xvfb sont remplacés par des programmes qui ouvrent de vraies prises.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::binary::BINARY;
use libremodular_mcp::config::Limits;
use libremodular_mcp::engines::{Catalog, CliSpec, Connection};
use libremodular_mcp::modules::inkscape::{InkscapeModule, default_paths};
use libremodular_mcp::modules::{ExecReply, Module};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::json;

/// Le faux Xvfb écoute comme le vrai sur une prise locale et salue chaque client.
const FAKE_XVFB: &str = r##"#!/usr/bin/python3
import os, socket, sys

told = int(sys.argv[sys.argv.index("-displayfd") + 1])
if os.path.exists(os.path.join(os.environ["LMM_WORK_DIR"], "no-display")):
    sys.stderr.write("Fatal server error: no screen\n")
    sys.exit(1)
server = socket.socket(socket.AF_UNIX)
server.bind("/tmp/.X11-unix/X7")
server.listen()
os.write(told, b"7\n")
while True:
    client, _ = server.accept()
    client.sendall(b"hello from the display")
    client.close()
"##;

/// Le faux Godot se connecte à l'écran comme le vrai, puis fait ce que la première ligne du script demande.
const FAKE_GODOT: &str = r##"#!/usr/bin/python3
import os, socket, sys, time

if "--version" in sys.argv:
    print("4.9.stable.official.0123456789")
    sys.exit(0)
project = sys.argv[sys.argv.index("--path") + 1]
mode = open(os.path.join(project, "script.gd")).readline().strip()
if mode == "# drivers":
    driver = sys.argv[sys.argv.index("--rendering-driver") + 1]
    open(os.environ["LMM_CAPTURE"], "wb").write(b"\x89PNG\r\n\x1a\n")
    print('LMM_RESULT: "%s %s"' % (driver, os.environ.get("LMM_GPU", "-")))
    sys.exit(0)
assert "func _play():" in open(os.path.join(project, "main.gd")).read()
client = socket.socket(socket.AF_UNIX)
client.connect("/tmp/.X11-unix/X" + os.environ["DISPLAY"][1:])
said = client.recv(100).decode()
sys.stderr.write("WARNING: Could not set V-Sync mode, as changing V-Sync mode is not supported.\n")
sys.stderr.write("     at: set_use_vsync (gl_manager_x11.cpp:372)\n")
if mode == "# broken":
    sys.stderr.write("SCRIPT ERROR: Invalid assignment of index '3'\n          at: run (res://script.gd:4)\n")
    sys.stderr.flush()
    time.sleep(60)
if mode == "# limps":
    # Une erreur juste avant la fin : Godot sort à zéro avec son image avant d'être arrêté.
    sys.stderr.write("SCRIPT ERROR: Invalid call\n          at: _process (res://script.gd:6)\n")
if mode == "# silent":
    sys.exit(0)
head = b"\x89PNG\r\n\x1a\n\x00\x00\x00\rIHDR" + (1280).to_bytes(4, "big") + (720).to_bytes(4, "big")
open(os.environ["LMM_CAPTURE"], "wb").write(head)
if mode == "# fails":
    sys.stderr.write("the image could not be saved\n")
    sys.exit(1)
print('LMM_RESULT: "%s"' % said)
"##;

fn cli() -> &'static CliSpec {
    match &Catalog::embedded().get("godot").expect("engine").connection {
        Connection::Cli(cli) => cli,
        other => panic!("godot is not a cli engine: {other:?}"),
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
        for (name, text) in [("godot", FAKE_GODOT), ("Xvfb", FAKE_XVFB)] {
            fs::write(root.join(name), text).expect("fake");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self) -> InkscapeModule {
        self.module_with(None)
    }

    fn module_with(&self, compiler: Option<&Path>) -> InkscapeModule {
        let mut paths = default_paths(cli());
        if let Some(compiler) = compiler {
            paths.insert("compiler".to_owned(), compiler.to_path_buf());
        }
        paths.insert("application".to_owned(), self.base.path().join("godot"));
        paths.insert("display".to_owned(), self.base.path().join("Xvfb"));
        InkscapeModule::from_engine(
            "godot",
            cli(),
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

    fn run(&self, script: &str) -> ExecReply {
        self.module()
            .execute(script, 30, &self.work)
            .expect("execute")
    }

    fn image(&self) -> PathBuf {
        self.shared.join("godot.png")
    }
}

#[test]
fn the_window_reaches_the_display_and_its_image_is_published() {
    let fixture = Fixture::new();
    let reply = fixture.run("# draws\n");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.result, json!("hello from the display"), "{reply:?}");
    assert!(fixture.image().is_file());
    assert!(!fixture.shared.join(".lmm-godot.png").exists());
    assert!(!reply.stderr.contains("V-Sync"), "{reply:?}");
    assert!(!reply.stderr.contains("set_use_vsync"), "{reply:?}");
    let health = fixture.module().health();
    assert_eq!(health.app_version.as_deref(), Some("4.9"), "{health:?}");
    let state = fixture
        .module()
        .state(&fixture.base.path().join("capture.png"), &fixture.work)
        .expect("state")
        .state;
    assert_eq!(state["render"]["width"], 1280, "{state}");
    assert_eq!(state["render"]["height"], 720, "{state}");
}

#[test]
fn a_script_error_stops_godot_and_leaves_the_previous_image() {
    let fixture = Fixture::new();
    fs::write(fixture.image(), "earlier").expect("earlier");
    let started = std::time::Instant::now();
    let reply = fixture.run("# broken\n");
    assert!(!reply.ok, "{reply:?}");
    assert!(started.elapsed().as_secs() < 20, "{reply:?}");
    assert!(reply.stderr.contains("res://script.gd:4"), "{reply:?}");
    assert_eq!(fs::read(fixture.image()).expect("image"), b"earlier");
}

#[test]
fn a_script_error_is_a_failure_even_when_godot_ends_at_zero() {
    let fixture = Fixture::new();
    let reply = fixture.run("# limps\n");
    assert!(!reply.ok, "{reply:?}");
    assert!(!fixture.image().exists());
}

#[test]
fn an_image_of_a_failed_run_is_not_published_and_no_image_is_no_output() {
    let fixture = Fixture::new();
    let failed = fixture.run("# fails\n");
    assert!(!failed.ok, "{failed:?}");
    assert!(!fixture.image().exists());
    assert!(!fixture.shared.join(".lmm-godot.png").exists());
    let silent = fixture.run("# silent\n");
    assert!(!silent.ok, "{silent:?}");
    assert_eq!(silent.error["type"], "NoOutput", "{silent:?}");
}

#[test]
fn an_image_left_by_a_stopped_call_is_never_published() {
    let fixture = Fixture::new();
    fs::write(fixture.shared.join(".lmm-godot.png"), "stale").expect("stale");
    let reply = fixture.run("# silent\n");
    assert!(!reply.ok, "{reply:?}");
    assert!(!fixture.image().exists());
}

#[test]
fn a_library_that_does_not_compile_is_said_with_the_compiler_error() {
    let fixture = Fixture::new();
    let compiler = fixture.base.path().join("gcc");
    fs::write(&compiler, "#!/bin/sh\necho 'no headers here' >&2\nexit 1\n").expect("fake");
    fs::set_permissions(&compiler, fs::Permissions::from_mode(0o700)).expect("mode");
    let reply = fixture
        .module_with(Some(&compiler))
        .execute("# draws\n", 30, &fixture.work)
        .expect("execute");
    assert!(!reply.ok, "{reply:?}");
    assert!(reply.stderr.contains("could not be compiled"), "{reply:?}");
    assert!(reply.stderr.contains("no headers here"), "{reply:?}");
}

#[test]
fn a_display_that_does_not_start_is_said_with_its_reason() {
    let fixture = Fixture::new();
    fs::write(fixture.work.join("no-display"), "").expect("mode");
    let reply = fixture.run("# draws\n");
    assert!(!reply.ok, "{reply:?}");
    assert!(
        reply.stderr.contains("the virtual display did not start"),
        "{reply:?}"
    );
    assert!(reply.stderr.contains("no screen"), "{reply:?}");
}

#[test]
fn the_card_changes_the_renderer_and_without_it_nothing_changes() {
    let fixture = Fixture::new();
    let reply = fixture.run("# drivers\n");
    assert_eq!(reply.result, json!("opengl3 -"), "{reply:?}");
    let card = Path::new("/dev/dri").exists() || Path::new("/dev/nvidiactl").exists();
    let asked = fixture
        .module()
        .with_gpu(true)
        .execute("# drivers\n", 30, &fixture.work);
    match asked {
        Ok(reply) => {
            assert!(card);
            assert_eq!(reply.result, json!("vulkan 1"), "{reply:?}");
        }
        Err(why) => {
            assert!(!card, "{why:?}");
            assert!(format!("{why:?}").contains("no graphics device"), "{why:?}");
        }
    }
}
