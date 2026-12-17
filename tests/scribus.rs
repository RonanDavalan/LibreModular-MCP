//! Le moteur `scribus` contre un faux programme.
//!
//! Pourquoi ce module existe
//! Scribus jette ce qu'un script imprime, avale `sys.exit`, sort à 0 après une exception, ne dit rien d'une image
//! absente ni d'un texte qui déborde de son cadre, et lit `PAPER_A4` en millimètres sans protester. Le faux fait de
//! même et joue la vraie enveloppe ; la description, les amorces et le bac sont les vrais.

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

const FAKE_SCRIBUS: &str = include_str!("fixtures/scribus/scribus");

/// Un document de deux cadres sur une page, que les essais complètent.
const PAGE: &str = "import scribus\n\
scribus.newDocument((210, 297), (20, 20, 20, 20), scribus.PORTRAIT, 1, scribus.UNIT_MILLIMETERS, \
scribus.NOFACINGPAGES, scribus.FIRSTPAGERIGHT, 1)\n\
title = scribus.createText(20, 20, 170, 18, 'title')\nscribus.setText('A title', title)\n\
scribus.setFont('DejaVu Sans Bold', title)\n";

fn cli() -> &'static CliSpec {
    match &Catalog::embedded()
        .get("scribus")
        .expect("scribus")
        .connection
    {
        Connection::Cli(cli) => cli,
        other => panic!("scribus is not a cli engine: {other:?}"),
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
        fs::write(root.join("install/scribus"), FAKE_SCRIBUS).expect("fake");
        fs::set_permissions(
            root.join("install/scribus"),
            fs::Permissions::from_mode(0o700),
        )
        .expect("mode");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module_in(&self, mode: &str) -> InkscapeModule {
        let root = self.base.path();
        let mut paths = default_paths(cli());
        paths.insert("application".to_owned(), root.join("install/scribus"));
        let read = [root.join("install").display().to_string()];
        fs::write(root.join("install/mode"), mode).expect("mode");
        InkscapeModule::from_engine(
            "scribus",
            cli(),
            paths,
            Limits::default(),
            vec![("HOME".into(), root.join("home").into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into()).with_roots(&read, &[])))
    }

    fn run_in(&self, mode: &str, script: &str) -> ExecReply {
        self.module_in(mode)
            .execute(script, 30, &self.work)
            .expect("execute")
    }

    fn run(&self, script: &str) -> ExecReply {
        self.run_in("", script)
    }

    fn state(&self) -> Value {
        self.module_in("")
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
            .state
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

    fn log(&self) -> String {
        fs::read_to_string(self.work.join("fake.log")).unwrap_or_default()
    }
}

fn said(reply: &ExecReply) -> String {
    format!("{} {}", reply.error, reply.stderr)
}

#[test]
fn a_page_is_laid_out_exported_measured_and_what_the_script_printed_comes_back() {
    let fixture = Fixture::new();
    assert_eq!(
        fixture.state(),
        json!({"render": null, "document": null}),
        "state before any script"
    );
    let reply = fixture.run(&format!(
        "{PAGE}print('a line')\nresult = export_pdf('page.pdf')\n\
         import json\nprint('LMM_RESULT: ' + json.dumps(result))"
    ));
    assert!(reply.ok, "{reply:?}");
    assert!(reply.stdout.contains("a line"), "{reply:?}");
    assert_eq!(reply.result["pages"], 1, "{reply:?}");
    assert_eq!(reply.result["objects"], 1, "{reply:?}");
    assert_eq!(
        reply.result["fonts"],
        json!(["DejaVu Sans Bold"]),
        "{reply:?}"
    );
    assert!(
        !reply.stderr.contains("does not support"),
        "the noise of Scribus is dropped: {reply:?}"
    );
    let state = fixture.state();
    assert_eq!(state["render"]["pages"], 1, "{state}");
    assert_eq!(state["render"]["changed"], false, "{state}");
    assert_eq!(
        state["document"]["fonts"],
        json!(["DejaVu Sans Bold"]),
        "{state}"
    );
    assert!(fixture.hidden_files().is_empty());
}

#[test]
fn a_png_is_as_wide_as_asked_and_a_page_is_chosen() {
    let fixture = Fixture::new();
    let reply = fixture.run(&format!(
        "{PAGE}scribus.newPage(-1)\nimport json\n\
         print('LMM_RESULT: ' + json.dumps(export_png('p.png', width=1240, page=1)))"
    ));
    assert!(reply.ok, "{reply:?}");
    let width = reply.result["width"].as_i64().expect("width");
    assert!((width - 1240).abs() <= 2, "{reply:?}");
    assert_eq!(reply.result["page"], 1, "{reply:?}");
    let height = reply.result["height"].as_i64().expect("height");
    assert_eq!(
        height,
        (width as f64 * 1.414).round() as i64 + 1,
        "the page asked is the one exported: {reply:?}"
    );
    assert_eq!(reply.result["pages"], 2, "{reply:?}");
    let state = fixture.state();
    assert_eq!(state["render"]["width"], width, "{state}");
}

#[test]
fn a_script_that_fails_is_an_error_whatever_scribus_returns() {
    let fixture = Fixture::new();
    for (script, reason) in [
        (
            "import scribus\nx = 1\nraise ValueError('boom')",
            "script.py\", line 3",
        ),
        ("print(", "SyntaxError"),
        ("import sys\nsys.exit(3)", "exit(3)"),
        (
            "import scribus\nscribus.createText(1, 1, 1, 1)",
            "without an open document",
        ),
    ] {
        let reply = fixture.run(script);
        assert!(!reply.ok, "{script}: {reply:?}");
        assert!(said(&reply).contains(reason), "{script}: {reply:?}");
        assert!(
            !said(&reply).contains("wrapper.py"),
            "the trace starts at the script: {reply:?}"
        );
    }
    let calm = fixture.run("import sys\nprint('LMM_RESULT: 7')\nsys.exit(0)");
    assert!(calm.ok, "an exit with 0 ends the script: {calm:?}");
    assert_eq!(calm.result, json!(7));
}

#[test]
fn what_scribus_would_keep_silent_is_refused_and_the_previous_file_stays() {
    let fixture = Fixture::new();
    fs::write(fixture.shared.join("page.pdf"), "earlier").expect("earlier");
    fs::write(fixture.shared.join("junk.png"), "not a picture").expect("junk");
    let image = "figure = scribus.createImage(20, 60, 100, 60, 'figure')\n";
    let long = "body = scribus.createText(20, 30, 40, 10, 'body')\nscribus.setText('words ' * 100, body)\n";
    for (script, reason) in [
        (
            "import scribus\nexport_pdf('page.pdf')".to_owned(),
            "no document is open",
        ),
        (
            "import scribus\nscribus.newDocument((210, 297), (1, 1, 1, 1), scribus.PORTRAIT, 1, \
             scribus.UNIT_MILLIMETERS, scribus.NOFACINGPAGES, scribus.FIRSTPAGERIGHT, 1)\n\
             export_pdf('page.pdf')"
                .to_owned(),
            "holds no object",
        ),
        (
            format!(
                "{PAGE}{image}scribus.loadImage('/nonexistent.png', figure)\nexport_pdf('page.pdf')"
            ),
            "no picture was loaded in figure",
        ),
        (
            format!(
                "{PAGE}{image}scribus.loadImage(shared('junk.png'), figure)\nexport_pdf('page.pdf')"
            ),
            "not SVG",
        ),
        (
            format!("{PAGE}{long}export_pdf('page.pdf')"),
            "does not fit in its frame",
        ),
        (
            format!("{PAGE}scribus.setFont('NoSuchFont', title)"),
            "Font not found",
        ),
        (
            format!("{PAGE}export_pdf('/usr/page.pdf')"),
            "could not write the PDF",
        ),
        (format!("{PAGE}export_pdf('page.png')"), "named .pdf"),
        (
            format!("{PAGE}export_png('page.pdf')"),
            "an image is a .png",
        ),
        (
            format!("{PAGE}export_png('p.png', width=50)"),
            "integer of pixels",
        ),
        (
            format!("{PAGE}export_png('p.png', page=2)"),
            "page is an integer from 1 to 1",
        ),
        (
            format!("{PAGE}export_png('/nowhere/p.png')"),
            "directory of output",
        ),
    ] {
        let reply = fixture.run(&script);
        assert!(!reply.ok, "{script}: {reply:?}");
        assert!(said(&reply).contains(reason), "{script}: {reply:?}");
        assert!(fixture.hidden_files().is_empty(), "{script}");
    }
    assert_eq!(
        fs::read(fixture.shared.join("page.pdf")).expect("pdf"),
        b"earlier"
    );
    let kept = fixture.run(&format!(
        "{PAGE}{long}export_pdf('long.pdf', allow_overflow=True)"
    ));
    assert!(kept.ok, "allow_overflow keeps the cut text: {kept:?}");
}

#[test]
fn a_size_in_points_given_with_millimetres_is_refused_where_it_is_written() {
    let fixture = Fixture::new();
    let wrong = "import scribus\nscribus.newDocument(scribus.PAPER_A4, (20, 20, 20, 20), scribus.PORTRAIT, 1, \
                 scribus.UNIT_MILLIMETERS, scribus.NOFACINGPAGES, scribus.FIRSTPAGERIGHT, 1)";
    let reply = fixture.run(wrong);
    assert!(!reply.ok, "{reply:?}");
    assert!(
        said(&reply).contains("PAPER_A4 is a size in points"),
        "{reply:?}"
    );
    assert!(said(&reply).contains("PAPER_A4_MM"), "{reply:?}");
    assert!(said(&reply).contains("line 2"), "{reply:?}");
    for right in [
        wrong.replace("PAPER_A4,", "PAPER_A4_MM,"),
        wrong.replace("UNIT_MILLIMETERS", "UNIT_POINTS"),
        // Un nombre égal est un nombre : l'A7 en points a la taille de l'A4 en millimètres.
        wrong.replace("scribus.PAPER_A4,", "(210, 297),"),
    ] {
        let reply = fixture.run(&right);
        assert!(reply.ok, "{right}: {reply:?}");
    }
}

#[test]
fn the_fonts_scan_is_kept_between_calls_and_the_home_is_never_the_operators() {
    let fixture = Fixture::new();
    assert!(fixture.run(PAGE).ok);
    assert!(fixture.run(PAGE).ok);
    let log = fixture.log();
    let scans: Vec<&str> = log
        .lines()
        .filter(|line| line.starts_with("fonts-cache"))
        .collect();
    assert_eq!(
        scans,
        ["fonts-cache absent", "fonts-cache present"],
        "{log}"
    );
    for line in log.lines().filter(|line| line.starts_with("home ")) {
        assert!(
            !line.contains("/install") && line.contains("lmm-scribus-"),
            "{line}"
        );
    }
}

#[test]
fn a_scribus_that_dies_or_never_plays_the_script_is_said() {
    let fixture = Fixture::new();
    for (mode, script, reason) in [
        (
            "dead",
            format!("{PAGE}export_pdf('x.pdf')"),
            "code -11 before the script finished",
        ),
        (
            "silent",
            format!("{PAGE}export_pdf('x.pdf')"),
            "code 0 before the script finished",
        ),
        (
            "",
            format!("{PAGE}import scribus\nscribus.crash()"),
            "code -11 before the script finished",
        ),
    ] {
        let reply = fixture.run_in(mode, &script);
        assert!(!reply.ok, "{mode}: {reply:?}");
        assert!(said(&reply).contains(reason), "{mode}: {reply:?}");
    }
}

#[test]
fn a_file_that_scribus_did_not_write_whole_is_not_taken_for_an_export() {
    let fixture = Fixture::new();
    for (mode, script, reason) in [
        (
            "nowrite",
            format!("{PAGE}export_pdf('x.pdf')"),
            "wrote no pdf",
        ),
        (
            "truncated",
            format!("{PAGE}export_pdf('x.pdf')"),
            "not a complete PDF",
        ),
        (
            "nowrite",
            format!("{PAGE}export_png('x.png')"),
            "wrote no png",
        ),
    ] {
        let reply = fixture.run_in(mode, &script);
        assert!(!reply.ok, "{mode}: {reply:?}");
        assert!(said(&reply).contains(reason), "{mode}: {reply:?}");
        assert!(fixture.hidden_files().is_empty(), "{mode}");
        assert!(
            !fixture.shared.join("x.pdf").exists() && !fixture.shared.join("x.png").exists(),
            "{mode}"
        );
    }
}

#[test]
fn the_state_says_when_the_last_file_was_replaced_by_something_that_is_not_an_export() {
    let fixture = Fixture::new();
    assert!(fixture.run(&format!("{PAGE}export_pdf('page.pdf')")).ok);
    for (replacement, reason) in [
        ("junk", "not a complete PDF"),
        ("%PDF-1.4\nunfinished", "not a complete PDF"),
    ] {
        fs::write(fixture.shared.join("page.pdf"), replacement).expect("replacement");
        let state = fixture.state();
        assert!(
            state["render"]["error"]
                .as_str()
                .is_some_and(|text| text.contains(reason)),
            "{replacement}: {state}"
        );
    }
    fs::write(fixture.shared.join("page.pdf"), "").expect("empty");
    assert!(
        fixture.state()["render"]["error"]
            .as_str()
            .is_some_and(|text| text.contains("is empty"))
    );
}

#[test]
fn the_version_is_read_from_the_program() {
    let health = Fixture::new().module_in("").health();
    assert_eq!(health.app_version.as_deref(), Some("9.9.9"), "{health:?}");
}
