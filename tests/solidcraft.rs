//! Le moteur `solidcraft` contre un faux programme.
//!
//! Pourquoi ce module existe
//! `solidcraft-cli run` accepte sans rien dire une clé inconnue et réussit une coupe qui ne touche
//! rien. Le faux fait de même ; la description, les amorces et le bac sont les vrais.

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

const FAKE: &str = include_str!("fixtures/solidcraft/solidcraft-cli");

fn cli() -> &'static CliSpec {
    match &Catalog::embedded()
        .get("solidcraft")
        .expect("solidcraft")
        .connection
    {
        Connection::Cli(cli) => cli,
        other => panic!("solidcraft is not a cli engine: {other:?}"),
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
        for name in ["work", "shared", "home", "install"] {
            fs::create_dir(root.join(name)).expect("directory");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        let program = root.join("install/solidcraft-cli");
        fs::write(&program, FAKE).expect("fake");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).expect("mode");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self, declared: bool) -> InkscapeModule {
        let root = self.base.path();
        let mut paths = default_paths(cli());
        if declared {
            paths.insert(
                "application".to_owned(),
                root.join("install/solidcraft-cli"),
            );
        }
        let read = [root.join("install").display().to_string()];
        InkscapeModule::from_engine(
            "solidcraft",
            cli(),
            paths,
            Limits::default(),
            vec![("HOME".into(), root.join("home").into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into()).with_roots(&read, &[])))
    }

    fn run(&self, script: &str) -> ExecReply {
        self.module(true)
            .execute(script, 30, &self.work)
            .expect("execute")
    }

    fn state(&self) -> Value {
        self.module(true)
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
            .state
    }

    fn hidden_files(&self) -> usize {
        fs::read_dir(&self.shared)
            .expect("shared")
            .map(|entry| entry.expect("entry").file_name())
            .filter(|name| name.to_string_lossy().starts_with(".lmm-"))
            .count()
    }
}

const PRINT: &str = "import json\nprint('LMM_RESULT: ' + json.dumps(r))";

#[test]
fn a_design_is_built_measured_exported_drawn_and_taken_up_again() {
    let fixture = Fixture::new();
    let state = fixture.state();
    assert_eq!(state["design"], Value::Null, "{state}");
    let reply = fixture.run(&format!(
        "r = build([('solid.box', {{'length': 10}})], save='part.sc', out=['part.step', 'part.stl'])\n{PRINT}"
    ));
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        reply.result["total"]["volume_mm3"],
        json!(100.0),
        "{reply:?}"
    );
    assert_eq!(
        reply.result["bodies"][0],
        json!({"name": "Body1", "closed": true, "volume_mm3": 100.0, "faces": 6,
               "bbox": {"min": [0, 0, 0], "max": [10, 5, 2]}}),
        "{reply:?}"
    );
    assert_eq!(reply.result["warnings"], json!([]), "{reply:?}");
    // Le nom inscrit dans le fichier est celui demandé, pas le nom caché sous lequel il est écrit.
    assert_eq!(
        fs::read_to_string(fixture.shared.join("part.step")).expect("step"),
        "PRODUCT part.step"
    );
    assert!(fixture.shared.join("part.stl").is_file());
    let state = fixture.state();
    assert_eq!(state["design"]["bodies"][0]["name"], "Body1", "{state}");

    let again = fixture.run(&format!(
        "build([('solid.box', {{}})], design='part.sc', save='part2.sc')\n\
         r = snapshot('part2.sc', 'part.png', width=800, height=600)\n{PRINT}"
    ));
    assert!(again.ok, "{again:?}");
    assert_eq!(
        (&again.result["width"], &again.result["height"]),
        (&json!(800), &json!(600))
    );
    let state = fixture.state();
    assert_eq!(state["render"]["width"], 800, "{state}");
    assert_eq!(
        state["design"]["bodies"].as_array().map(Vec::len),
        Some(2),
        "{state}"
    );
    assert_eq!(fixture.hidden_files(), 0);
}

#[test]
fn what_solidcraft_keeps_silent_is_said() {
    let fixture = Fixture::new();
    let reply = fixture.run(&format!(
        "r = build([('fake.open', {{}}), ('fake.miss', {{}})])['warnings']\n{PRINT}"
    ));
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        reply.result,
        json!([
            "step 2 (fake.miss) changed no body",
            "Body1 is not a closed solid"
        ]),
        "{reply:?}"
    );
}

#[test]
fn a_refused_build_says_why_and_the_previous_file_stays() {
    let fixture = Fixture::new();
    fs::write(fixture.shared.join("part.step"), "earlier").expect("earlier");
    for (script, reason) in [
        (
            "build([('solid.box', {'lengthh': 1})], out='part.step')",
            "unknown key `lengthh`",
        ),
        (
            "build([('solid.boxx', {})], out='part.step')",
            "unknown command",
        ),
        (
            "build([('fake.nofile', {})], out='part.step')",
            "did not write",
        ),
        ("build([])", "give steps"),
        (
            "build([('solid.box', {})], out='part.png')",
            "out is one of",
        ),
        (
            "build([('solid.box', {})], save='part.step')",
            "a .sc design",
        ),
        (
            "build([('solid.box', {})], out=['a.step', 'a.step'])",
            "same name",
        ),
        (
            "build([('solid.box', {})], params={'L': 1})",
            "give design=",
        ),
        ("build([], design='nothing.sc')", "does not exist"),
        ("snapshot('nothing.sc')", "does not exist"),
    ] {
        let reply = fixture.run(script);
        assert!(!reply.ok, "{script}: {reply:?}");
        assert!(
            format!("{} {}", reply.error, reply.stderr).contains(reason),
            "{script}: {reply:?}"
        );
        assert_eq!(fixture.hidden_files(), 0, "{script}");
    }
    assert_eq!(
        fs::read_to_string(fixture.shared.join("part.step")).expect("step"),
        "earlier"
    );
}

#[test]
fn the_catalogue_and_the_guides_of_the_program_are_read_through_it() {
    let fixture = Fixture::new();
    let reply = fixture.run(&format!(
        "r = [commands(), commands('box'), describe('solid.box')['id'], skill(file='reference.md').strip()]\n{PRINT}"
    ));
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        reply.result,
        json!([
            ["solid.box"],
            [{"id": "solid.box", "label": "Box", "params": "length"}],
            "solid.box",
            "guide solidcraft-modeling reference.md"
        ]),
        "{reply:?}"
    );
}

#[test]
fn the_program_is_the_one_the_operator_declares() {
    let fixture = Fixture::new();
    let health = fixture.module(true).health();
    assert_eq!(health.app_version.as_deref(), Some("9.12.0"), "{health:?}");
    match fixture
        .module(false)
        .execute("result = 1", 30, &fixture.work)
    {
        Err(ModuleError::Unavailable(reason)) => {
            assert!(reason.contains("`application` declared"), "{reason}");
            assert!(reason.contains("solidcraft"), "{reason}");
        }
        other => panic!("the script ran: {other:?}"),
    }
}
