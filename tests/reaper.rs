//! Le moteur `reaper` contre un faux programme.
//!
//! Pourquoi ce module existe
//! REAPER attend sans fin devant une boîte pour un projet vide ou un dossier fermé, charge sans rien dire un
//! fichier absent et ne pose pas un effet inconnu. Le faux fait de même et joue la vraie amorce Lua ; la
//! description, les amorces, la bibliothèque d'affichage et le bac sont les vrais.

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
use libremodular_mcp::modules::{ExecReply, Module, ModuleError};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

const FAKE_XVFB: &str = r##"#!/usr/bin/python3
import os, sys, time

os.write(int(sys.argv[sys.argv.index("-displayfd") + 1]), b"7\n")
time.sleep(60)
"##;

const FAKE_REAPER: &str = include_str!("fixtures/reaper/reaper.lua");

fn cli() -> &'static CliSpec {
    match &Catalog::embedded()
        .get("reaper")
        .expect("reaper")
        .connection
    {
        Connection::Cli(cli) => cli,
        other => panic!("reaper is not a cli engine: {other:?}"),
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
        for name in ["work", "shared", "home", "install", "resources"] {
            fs::create_dir(root.join(name)).expect("directory");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        for (name, text) in [("Xvfb", FAKE_XVFB), ("install/reaper", FAKE_REAPER)] {
            fs::write(root.join(name), text).expect("fake");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        fs::write(root.join("install/whatsnew.txt"), "v9.12 - May 1 2027\n").expect("notes");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module_with(&self, resources: Option<PathBuf>, writable: bool) -> InkscapeModule {
        let root = self.base.path();
        let mut paths = default_paths(cli());
        paths.insert("display".to_owned(), root.join("Xvfb"));
        paths.insert("application".to_owned(), root.join("install/reaper"));
        if let Some(resources) = &resources {
            paths.insert("resources".to_owned(), resources.clone());
        }
        let write: Vec<String> = resources
            .filter(|_| writable)
            .map(|path| path.display().to_string())
            .into_iter()
            .collect();
        let read = [root.join("install").display().to_string()];
        InkscapeModule::from_engine(
            "reaper",
            cli(),
            paths,
            Limits::default(),
            vec![("HOME".into(), root.join("home").into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(
            Sandbox::new(BINARY.into()).with_roots(&read, &write),
        ))
    }

    fn module(&self) -> InkscapeModule {
        self.module_with(Some(self.base.path().join("resources")), true)
    }

    fn run(&self, script: &str) -> ExecReply {
        self.module()
            .execute(script, 30, &self.work)
            .expect("execute")
    }

    fn state(&self) -> Value {
        self.module()
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
            .state
    }

    /// Un faux son de `seconds` secondes, stéréo à 48 kHz sur 24 bits.
    fn sound(&self, name: &str, seconds: usize) {
        let data = vec![0x20_u8; seconds * 48_000 * 6];
        let mut file = b"RIFF".to_vec();
        file.extend(u32::try_from(36 + data.len()).expect("size").to_le_bytes());
        file.extend(b"WAVEfmt ");
        file.extend(16_u32.to_le_bytes());
        for half in [1_u16, 2] {
            file.extend(half.to_le_bytes());
        }
        file.extend(48_000_u32.to_le_bytes());
        file.extend(288_000_u32.to_le_bytes());
        for half in [6_u16, 24] {
            file.extend(half.to_le_bytes());
        }
        file.extend(b"data");
        file.extend(u32::try_from(data.len()).expect("size").to_le_bytes());
        file.extend(data);
        fs::write(self.shared.join(name), file).expect("sound");
    }

    fn hidden_files(&self) -> Vec<PathBuf> {
        fs::read_dir(&self.shared)
            .expect("shared")
            .map(|entry| entry.expect("entry").path())
            .filter(|path| {
                path.file_name()
                    .is_some_and(|name| name.to_string_lossy().starts_with(".lmm-"))
            })
            .collect()
    }
}

fn said(reply: &ExecReply) -> String {
    format!("{} {}", reply.error, reply.stderr)
}

#[test]
fn an_edit_is_rendered_measured_saved_and_taken_up_again() {
    let fixture = Fixture::new();
    fixture.sound("music.wav", 4);
    let reply = fixture.run(
        "add_audio{file='music.wav', track='music'}\nfx('music', 'ReaEQ')\nprint('a line')\n\
         render('mix.wav')\nsave('edit.rpp')\nresult = {made = 1}",
    );
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.result["value"], json!({"made": 1}), "{reply:?}");
    assert_eq!(reply.result["renders"][0]["duration_s"], 4.0, "{reply:?}");
    assert_eq!(reply.result["renders"][0]["bits"], 24, "{reply:?}");
    assert_eq!(reply.result["warnings"], json!([]), "{reply:?}");
    assert!(reply.stdout.contains("a line"), "{reply:?}");
    let state = fixture.state();
    assert_eq!(state["render"]["changed"], false, "{state}");
    assert_eq!(state["project"]["tracks"][0]["name"], "music", "{state}");
    assert_eq!(state["project"]["tracks"][0]["fx"][0], "ReaEQ", "{state}");

    let again = fixture.run(
        "open('edit.rpp')\nrender('part.wav', {start=1, stop=3})\nprint('LMM_RESULT: {\"mine\": 2}')",
    );
    assert!(again.ok, "{again:?}");
    assert_eq!(again.result["renders"][0]["duration_s"], 2.0, "{again:?}");
    assert_eq!(again.result["value"], json!({"mine": 2}), "{again:?}");
    assert!(fixture.hidden_files().is_empty());
}

#[test]
fn a_silent_or_a_saturated_render_is_said() {
    let fixture = Fixture::new();
    fixture.sound("music.wav", 1);
    for (volume, warning) in [(-200, "completely silent"), (30, "full scale")] {
        let reply = fixture.run(&format!(
            "add_audio{{file='music.wav', volume_db={volume}}}\nrender('mix.wav')"
        ));
        assert!(reply.ok, "{reply:?}");
        let warnings = reply.result["warnings"].to_string();
        assert!(warnings.contains(warning), "{reply:?}");
    }
}

#[test]
fn what_reaper_would_keep_silent_or_wait_for_is_refused_and_the_previous_file_stays() {
    let fixture = Fixture::new();
    fixture.sound("music.wav", 2);
    fs::write(fixture.shared.join("mix.wav"), "earlier").expect("earlier");
    fs::write(fixture.shared.join("bad.wav"), "not a sound").expect("bad");
    let lost = "add_audio{file='music.wav'}\nsave('lost.rpp')\n\
                local text = io.open(shared('lost.rpp')):read('a'):gsub('music%.wav', 'gone.wav')\n\
                io.open(shared('lost.rpp'), 'w'):write(text):close()\nopen('lost.rpp')\nrender('mix.wav')";
    for (script, reason) in [
        ("add_audio{file='nothing.wav'}", "no such file"),
        ("add_audio{file='bad.wav'}", "not an audio file"),
        ("add_audio{file='music.wav', offset=5}", "do not fit"),
        ("fx('a', 'NoSuch')", "no effect is named"),
        ("render('mix.wav')", "nothing to render"),
        (
            "add_audio{file='music.wav'}\nrender('mix.mp3')",
            "name of a .wav",
        ),
        (
            "add_audio{file='music.wav'}\nrender('a.wav')\nrender('a.wav')",
            "already rendered",
        ),
        (
            "add_audio{file='music.wav'}\nrender('mix.wav', {start=1, stop=1})",
            "stop after start",
        ),
        (
            "add_audio{file='music.wav'}\nrender('/nowhere/mix.wav')",
            "cannot be written",
        ),
        (lost, "missing or unreadable"),
        ("open('nothing.rpp')", "no such project"),
        ("save('edit.txt')", "name of a .rpp"),
        ("reaper.MB('a', 'b', 0)", "no operator"),
        ("local a = 1\nerror('boom')", "script.lua:2"),
        ("result = print", "JSON cannot represent"),
        ("reaper.fake_crash()", "before the script did"),
    ] {
        let started = std::time::Instant::now();
        let reply = fixture.run(script);
        assert!(!reply.ok, "{script}: {reply:?}");
        assert!(said(&reply).contains(reason), "{script}: {reply:?}");
        assert!(started.elapsed().as_secs() < 20, "{script}");
        assert!(fixture.hidden_files().is_empty(), "{script}");
    }
    assert_eq!(
        fs::read(fixture.shared.join("mix.wav")).expect("mix"),
        b"earlier"
    );
}

#[test]
fn the_settings_directory_is_one_the_operator_gave_to_this_engine() {
    let fixture = Fixture::new();
    let root = fixture.base.path();
    let personal = root.join("home/.config/REAPER");
    fs::create_dir_all(&personal).expect("personal");
    for (module, reason) in [
        (
            fixture.module_with(Some(root.join("resources")), false),
            "security.extra_write_roots",
        ),
        (fixture.module_with(Some(personal), true), "your own REAPER"),
    ] {
        let reply = module
            .execute("result = 1", 30, &fixture.work)
            .expect("execute");
        assert!(!reply.ok, "{reply:?}");
        assert!(said(&reply).contains(reason), "{reason}: {reply:?}");
    }
    match fixture
        .module_with(None, false)
        .execute("result = 1", 30, &fixture.work)
    {
        Err(ModuleError::Unavailable(reason)) => {
            assert!(reason.contains("`resources` declared"), "{reason}");
            assert!(reason.contains("reaper.fm"), "{reason}");
        }
        other => panic!("the script ran: {other:?}"),
    }
}

#[test]
fn a_startup_script_or_an_extension_left_in_the_settings_stops_the_engine() {
    for planted in ["Scripts/__startup.lua", "UserPlugins/reaper_x.so"] {
        let fixture = Fixture::new();
        let path = fixture.base.path().join("resources").join(planted);
        fs::create_dir_all(path.parent().expect("parent")).expect("directory");
        fs::write(&path, "planted").expect("planted");
        let reply = fixture.run("result = 1");
        assert!(!reply.ok, "{planted}: {reply:?}");
        assert!(said(&reply).contains(planted), "{planted}: {reply:?}");
    }
}

#[test]
fn the_version_is_read_beside_the_program() {
    let health = Fixture::new().module().health();
    assert_eq!(health.app_version.as_deref(), Some("9.12"), "{health:?}");
}
