//! Le moteur `latex` contre un faux pdfTeX.
//!
//! Pourquoi ce module existe
//! pdfTeX sort à 1 sur la première erreur et dit le reste dans son journal, sort à 0 sans page pour un document
//! vide, demande des passes qu'il ne refait pas, et lance `mktextfm` pour une police absente quand on ne le lui
//! interdit pas. Le faux joue ces cas et note les arguments, l'environnement et l'enveloppe qu'il reçoit ; la
//! description, les amorces et le bac sont les vrais.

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

const FAKE_PDFLATEX: &str = include_str!("fixtures/latex/pdflatex");
const FAKE_GS: &str = include_str!("fixtures/latex/gs");

const DOCUMENT: &str = "\\documentclass{article}\n\\begin{document}\nA page.\n\\end{document}\n";

fn cli() -> &'static CliSpec {
    match &Catalog::embedded().get("latex").expect("latex").connection {
        Connection::Cli(cli) => cli,
        other => panic!("latex is not a cli engine: {other:?}"),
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
        for (name, text) in [("pdflatex", FAKE_PDFLATEX), ("gs", FAKE_GS)] {
            fs::write(root.join("install").join(name), text).expect("fake");
            fs::set_permissions(
                root.join("install").join(name),
                fs::Permissions::from_mode(0o700),
            )
            .expect("mode");
        }
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self, mode: &str) -> InkscapeModule {
        let root = self.base.path();
        let mut paths = default_paths(cli());
        paths.insert("application".to_owned(), root.join("install/pdflatex"));
        paths.insert("ghostscript".to_owned(), root.join("install/gs"));
        let read = [root.join("install").display().to_string()];
        fs::write(root.join("install/mode"), mode).expect("mode");
        InkscapeModule::from_engine(
            "latex",
            cli(),
            paths,
            Limits::default(),
            vec![("HOME".into(), root.join("home").into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into()).with_roots(&read, &[])))
    }

    fn run(&self, mode: &str, source: &str) -> ExecReply {
        self.module(mode)
            .execute(source, 30, &self.work)
            .expect("execute")
    }

    fn state(&self) -> Value {
        self.module("ok")
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
            .state
    }

    fn noted(&self) -> Vec<Value> {
        fs::read_to_string(self.work.join("fake.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("line"))
            .collect()
    }

    fn shared_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.shared)
            .expect("shared")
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

    fn work_names(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.work)
            .expect("work")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| name != "fake.log" && name != "render.json")
            .collect();
        names.sort();
        names
    }
}

fn said(reply: &ExecReply) -> String {
    format!("{} {}", reply.error, reply.stderr)
}

#[test]
fn a_document_is_composed_to_a_pdf_and_a_png_and_never_with_a_shell_escape() {
    let fixture = Fixture::new();
    assert_eq!(fixture.state(), json!({"render": null, "document": null}));
    let reply = fixture.run("ok", DOCUMENT);
    assert!(reply.ok, "{}", said(&reply));
    assert_eq!(
        fixture.shared_names(),
        ["from-document.txt", "latex.log", "latex.pdf", "latex.png"]
    );
    let noted = fixture.noted();
    assert_eq!(noted.len(), 1, "{noted:?}");
    let call = &noted[0];
    let args: Vec<&str> = call["args"]
        .as_array()
        .expect("args")
        .iter()
        .map(|arg| arg.as_str().expect("text"))
        .collect();
    for flag in [
        "-no-shell-escape",
        "-no-mktex=tfm",
        "-no-mktex=pk",
        "-no-mktex=tex",
        "-halt-on-error",
        "-interaction=nonstopmode",
        "-file-line-error",
        "-jobname=document",
    ] {
        assert!(args.contains(&flag), "{flag} is missing: {args:?}");
    }
    assert_eq!(args.last(), Some(&"lmm-wrapper.tex"));
    assert_eq!(call["script"], DOCUMENT);
    assert_eq!(call["linked"], true, "the exchange directory is shared/");
    assert_eq!(
        call["fsize"],
        256 * 1024 * 1024,
        "no file grows past 256 MiB"
    );
    assert!(
        call["wrapper"]
            .as_str()
            .expect("wrapper")
            .contains("\\newcommand*\\LMMprint[1]{\\immediate\\write\\lmmprintfile{#1}}"),
        "{call}"
    );
    assert!(
        call["wrapper"]
            .as_str()
            .expect("wrapper")
            .starts_with("\\pdfobjcompresslevel=0\n"),
        "{call}"
    );
    let env = &call["env"];
    for (key, value) in [("openout_any", "p"), ("max_print_line", "1000")] {
        assert_eq!(env[key], value, "{key}: {env}");
    }
    assert_eq!(env["DISPLAY"], Value::Null);
    assert_eq!(env["LMM_CANARY"], Value::Null);
    assert_eq!(fixture.work_names(), Vec::<String>::new());
    let state = fixture.state();
    assert_eq!(state["render"]["pages"], 1, "{state}");
    assert_eq!(state["render"]["changed"], false);
    assert_eq!(
        state["document"],
        json!({"pages": 1, "passes": 1, "warnings": []})
    );
}

#[test]
fn latex_is_composed_again_while_it_asks_for_it_and_no_more_than_four_times() {
    let fixture = Fixture::new();
    let reply = fixture.run("rerun", DOCUMENT);
    assert!(reply.ok, "{}", said(&reply));
    assert_eq!(fixture.noted().len(), 3);
    assert_eq!(fixture.state()["document"]["passes"], 3);
    fs::remove_file(fixture.work.join("render.json")).expect("record");
    let reply = fixture.run("forever", DOCUMENT);
    assert!(reply.ok, "{}", said(&reply));
    assert_eq!(fixture.state()["document"]["passes"], 4);
}

#[test]
fn every_page_has_its_image_and_the_images_of_a_longer_document_do_not_outlive_it() {
    let fixture = Fixture::new();
    assert!(fixture.run("pages3", DOCUMENT).ok);
    assert_eq!(
        fixture.shared_names(),
        [
            "from-document.txt",
            "latex-1.png",
            "latex-2.png",
            "latex-3.png",
            "latex.log",
            "latex.pdf"
        ]
    );
    assert_eq!(fixture.state()["render"]["pages"], 3);
    assert!(fixture.run("ok", DOCUMENT).ok);
    assert_eq!(
        fixture.shared_names(),
        ["from-document.txt", "latex.log", "latex.pdf", "latex.png"]
    );
}

#[test]
fn the_first_error_of_the_log_is_cited_with_its_line_and_the_previous_files_stay() {
    let fixture = Fixture::new();
    assert!(fixture.run("ok", DOCUMENT).ok);
    let pdf = fs::read(fixture.shared.join("latex.pdf")).expect("pdf");
    let names = fixture.shared_names();
    let reply = fixture.run(
        "error",
        "\\documentclass{article}\n\\begin{document}\n\\frobnicate\n\\end{document}\n",
    );
    assert!(!reply.ok, "{reply:?}");
    let message = said(&reply);
    assert!(
        message.contains("./document.tex:3: Undefined control sequence.")
            && message.contains("l.3 \\frobnicate"),
        "{message}"
    );
    assert!(!message.contains("lmm-call"), "{message}");
    assert!(!message.contains("Here is how much"), "{message}");
    assert_eq!(fixture.shared_names(), names);
    assert_eq!(
        fs::read(fixture.shared.join("latex.pdf")).expect("pdf"),
        pdf
    );
    assert_eq!(fixture.work_names(), Vec::<String>::new());
}

#[test]
fn what_a_model_cannot_know_from_the_log_is_added_to_the_error() {
    let fixture = Fixture::new();
    for (mode, said_by_the_log, hint) in [
        (
            "package",
            "File `nexistepas.sty' not found",
            "is not installed on this computer",
        ),
        (
            "shell",
            "-shell-escape flag",
            "shell escape is never enabled",
        ),
        ("font", "not loadable: Metric", "none is ever made"),
        ("runaway", "Runaway argument?", ""),
    ] {
        let reply = fixture.run(mode, DOCUMENT);
        assert!(!reply.ok, "{mode}: {reply:?}");
        let message = said(&reply);
        assert!(message.contains(said_by_the_log), "{mode}: {message}");
        assert!(message.to_lowercase().contains(hint), "{mode}: {message}");
    }
}

#[test]
fn a_document_with_no_page_is_an_error_not_an_empty_success() {
    let fixture = Fixture::new();
    let reply = fixture.run("nopage", DOCUMENT);
    assert!(!reply.ok, "{reply:?}");
    assert!(said(&reply).contains("wrote no page"), "{}", said(&reply));
    assert_eq!(fixture.shared_names(), ["from-document.txt"]);
}

#[test]
fn warnings_come_back_counted_and_what_the_document_prints_is_its_output() {
    let fixture = Fixture::new();
    let reply = fixture.run("warn", DOCUMENT);
    assert!(reply.ok, "{}", said(&reply));
    for line in [
        "Reference `fig:a' on page 1 undefined",
        "Overfull \\hbox (12.3pt too wide)",
        "Missing character: There is no",
    ] {
        assert!(reply.stderr.contains(line), "{line}: {}", reply.stderr);
    }
    assert!(
        reply
            .stderr
            .contains("1 overfull, 1 underfull, 1 undefined"),
        "{}",
        reply.stderr
    );
    assert_eq!(
        fixture.state()["document"]["warnings"]
            .as_array()
            .expect("warnings")
            .len(),
        4
    );
    let reply = fixture.run("print", DOCUMENT);
    assert!(reply.ok, "{}", said(&reply));
    assert!(reply.stdout.starts_with("first line\n"), "{}", reply.stdout);
    assert_eq!(reply.result, json!([1, 2]), "{reply:?}");
}

#[test]
fn a_file_named_like_the_exchange_directory_is_never_replaced() {
    let fixture = Fixture::new();
    fs::write(fixture.work.join("shared"), "mine").expect("file");
    let reply = fixture.run("ok", DOCUMENT);
    assert!(!reply.ok, "{reply:?}");
    assert!(
        said(&reply).contains("A file named shared"),
        "{}",
        said(&reply)
    );
    assert_eq!(
        fs::read_to_string(fixture.work.join("shared")).expect("file"),
        "mine"
    );
    assert!(fixture.noted().is_empty());
}

#[test]
fn a_pdftex_that_is_killed_is_said() {
    let fixture = Fixture::new();
    let reply = fixture.run("killed", DOCUMENT);
    assert!(!reply.ok, "{reply:?}");
    assert!(
        said(&reply).contains("pdfTeX was ended by SIGKILL")
            && said(&reply).contains("ended by signal 9"),
        "{}",
        said(&reply)
    );
    assert_eq!(fixture.work_names(), Vec::<String>::new());
}

#[test]
fn the_state_says_when_the_last_file_was_replaced_by_something_that_is_not_a_complete_pdf() {
    let fixture = Fixture::new();
    assert!(fixture.run("ok", DOCUMENT).ok);
    let pdf = fixture.shared.join("latex.pdf");
    fs::write(&pdf, "%PDF-1.5\ncut short").expect("replace");
    let state = fixture.state();
    assert!(
        state["render"]["error"]
            .as_str()
            .is_some_and(|text| text.contains("is not a complete PDF file")),
        "{state}"
    );
    fs::write(&pdf, "").expect("empty");
    assert!(
        fixture.state()["render"]["error"]
            .as_str()
            .is_some_and(|text| text.contains("is empty")),
        "{}",
        fixture.state()
    );
}

#[test]
fn the_version_is_read_from_the_program() {
    assert_eq!(cli().version.prefix, "pdfTeX");
}
