//! Le moteur `abc` contre de faux `abc2midi`, `abcm2ps` et `gs` : ce que le Hub garantit à une notation rendue
//! en un fichier MIDI et des pages.
//!
//! Pourquoi ce module existe
//! `abc2midi` sort à zéro après ses propres erreurs, sans fichier ou avec un MIDI sans note, et écrit tel quel
//! un programme hors de 0 à 127 ; `abcm2ps` laisse sa page même en erreur : un script recevrait un succès pour
//! une partition fausse. Les faux programmes se conduisent comme eux, selon les commentaires `% midi <mode>`,
//! `% ps <mode>` et `% gs <mode>` du document ; la contre-preuve les montre sortir à zéro. Aucun programme réel
//! n'est requis ; le moteur réel est essayé par le pilote du projet.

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
use libremodular_mcp::modules::{ExecReply, Module, ModuleError};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

const FAKE_HEAD: &str = r##"#!/usr/bin/python3
import json, os, re, sys, time

args = sys.argv[1:]
with open("calls.log", "a", encoding="utf-8") as log:
    log.write(json.dumps({"program": os.path.basename(sys.argv[0]), "args": args}) + "\n")


def mode_of(path, word):
    found = re.search(r"%% %s (\w+)" % word, open(path, encoding="utf-8").read())
    return found.group(1) if found else "ok"
"##;

/// Le faux `abc2midi` : un MIDI de format 1 à 480 ticks par noire, deux canaux, quatre noires à 120.
const FAKE_ABC2MIDI: &str = r##"
document, out = args[0], args[args.index("-o") + 1]
mode = mode_of(document, "midi")


def track(events):
    body = events + b"\x00\xff\x2f\x00"
    return b"MTrk" + len(body).to_bytes(4, "big") + body


def write(program, notes):
    first = b"\x00\xff\x51\x03" + (500000).to_bytes(3, "big")
    second = b"\x00\xc0" + bytes((program,))
    for pitch in range(60, 60 + notes):
        second += bytes((0, 0x90, pitch, 90, 0x83, 0x60, 0x80, pitch, 0))
    drum = bytes((0, 0x99, 38, 90, 0x83, 0x60, 0x89, 38, 0)) if notes else b""
    head = b"MThd" + (6).to_bytes(4, "big") + (1).to_bytes(2, "big") + (3).to_bytes(2, "big") + (480).to_bytes(2, "big")
    open(out, "wb").write(head + track(first) + track(second) + track(drum))


print("5.02 February 16 2025 abc2midi")
if mode == "ok":
    write(73, 4)
elif mode == "warned":
    print("Warning in line-char 7-9 : Track 0 Bar 1 has 1 time units while the time signature has 4")
    write(73, 4)
elif mode == "error":
    print("Error in line-char 7-6 : Unrecognized character: @")
    write(73, 4)
elif mode == "nofile":
    print("Warning in line-char 3-0 : Ignoring text")
elif mode == "nonotes":
    write(0, 0)
elif mode == "program":
    write(200, 4)
elif mode == "garbage":
    open(out, "wb").write(b"MThd")
elif mode == "fail":
    write(73, 4)
    print("boom")
    sys.exit(3)
elif mode == "hang":
    time.sleep(60)
"##;

/// Le faux `abcm2ps` : son dessin ne porte que le nombre de pages et le mode du faux `gs`.
const FAKE_ABCM2PS: &str = r##"
document, out = args[-3], args[-1]
mode = mode_of(document, "ps")
pages = {"two": 2, "many": 31}.get(mode, 1)
print("abcm2ps-8.14.17 (2025-02-16)")
print("File " + document)
open(out, "w").write("%d %s\n" % (pages, mode_of(document, "gs")))
if mode == "error":
    print("current.abc:7:2: error: Bad character\n   7 CD$EF\n       ^")
if mode == "warned":
    print("current.abc:7:0: warning: Line too much shrunk")
if mode == "nopage":
    sys.exit(0)
print("Output written on %s (%d page%s, 1 title, 20000 bytes)" % (out, pages, "s" if pages > 1 else ""))
sys.exit(1 if mode == "error" else 0)
"##;

const FAKE_GS: &str = r##"
pages, mode = open(args[-1]).read().split()
pattern = [a for a in args if a.startswith("-sOutputFile=")][0].split("=", 1)[1]
if mode == "fail":
    print("Error: /syntaxerror")
    sys.exit(1)
for rank in range(1, int(pages) + 1):
    if mode == "missing":
        break
    head = b"\x89PNG\r\n\x1a\n" + (13).to_bytes(4, "big") + b"IHDR" + (1275).to_bytes(4, "big") + (1650).to_bytes(4, "big")
    open(pattern % rank, "wb").write(head + bytes((rank,)))
"##;

fn cli() -> &'static CliSpec {
    match &Catalog::embedded().get("abc").expect("engine").connection {
        Connection::Cli(cli) => cli,
        other => panic!("abc is not a cli engine: {other:?}"),
    }
}

fn private_directory(path: &Path) {
    fs::create_dir_all(path).expect("directory");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("mode");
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
            private_directory(&root.join(name));
        }
        for (name, body) in [
            ("abc2midi", FAKE_ABC2MIDI),
            ("abcm2ps", FAKE_ABCM2PS),
            ("gs", FAKE_GS),
        ] {
            fs::write(root.join(name), format!("{FAKE_HEAD}{body}")).expect("fake program");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module_with(&self, engraver: &str) -> InkscapeModule {
        let mut paths = default_paths(cli());
        for (key, name) in [
            ("application", "abc2midi"),
            ("engraver", engraver),
            ("raster", "gs"),
        ] {
            paths.insert(key.to_owned(), self.base.path().join(name));
        }
        let home = self.base.path().join("home");
        InkscapeModule::from_engine(
            "abc",
            cli(),
            paths,
            Limits::default(),
            vec![("HOME".into(), home.into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
    }

    fn module(&self) -> InkscapeModule {
        self.module_with("abcm2ps")
    }

    fn launches(&self) -> Vec<Value> {
        fs::read_to_string(self.work.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a log line"))
            .collect()
    }

    fn produced(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.shared)
            .expect("shared")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .into_string()
                    .expect("name")
            })
            .collect();
        names.sort();
        names
    }

    fn left_in_work(&self) -> Vec<String> {
        fs::read_dir(&self.work)
            .expect("work")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .into_string()
                    .expect("name")
            })
            .filter(|name| name.starts_with("lmm-abc"))
            .collect()
    }

    fn state(&self, module: &InkscapeModule) -> Value {
        module
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
            .state
    }
}

fn tune(marks: &str) -> String {
    format!(
        "X:1\n% {marks}\nT:Little tune % remark\nC:Nobody\nM:4/4\nL:1/4\nQ:1/4=120\nK:G\nT:Not the title\nCDEF|\n"
    )
}

fn writing(text: &str, call: &str) -> String {
    format!(
        "import json, os\nopen(os.environ['LMM_DOCUMENT'], 'w').write({})\nprint('LMM_RESULT: ' + json.dumps({call}))\n",
        serde_json::to_string(text).expect("a string")
    )
}

fn run(fixture: &Fixture, module: &InkscapeModule, text: &str, call: &str) -> ExecReply {
    module
        .execute(&writing(text, call), 30, &fixture.work)
        .expect("execute")
}

fn rendered(fixture: &Fixture, module: &InkscapeModule, marks: &str) -> Value {
    let reply = run(fixture, module, &tune(marks), "render()");
    assert!(reply.ok, "{reply:?}");
    reply.result
}

fn message(reply: &ExecReply, label: &str) -> String {
    assert_eq!(reply.error["type"], "RenderError", "{label}: {reply:?}");
    reply.error["message"].as_str().expect("message").to_owned()
}

#[test]
fn a_tune_is_rendered_to_a_midi_file_and_a_page() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let result = rendered(&fixture, &module, "midi ok");
    let shared = fixture.shared.to_str().expect("path");
    assert_eq!(
        result["midi"],
        json!({
            "path": format!("{shared}/abc.mid"), "duration_s": 2.0, "tempo": 120.0, "notes": 5,
            "channels": [
                {"channel": 0, "programs": [73], "notes": 4, "lowest": 60, "highest": 63},
                {"channel": 9, "programs": [0], "notes": 1, "lowest": 38, "highest": 38},
            ],
        }),
        "{result}"
    );
    assert_eq!(
        result["pages"],
        json!([{"path": format!("{shared}/abc.png"), "width": 1275, "height": 1650, "size_bytes": 25}])
    );
    assert_eq!(result["warnings"], json!([]));
    assert_eq!(result["stale"], false);
    assert_eq!(fixture.produced(), ["abc.mid", "abc.png"]);
    assert_eq!(fixture.left_in_work(), Vec::<String>::new());
    let launches = fixture.launches();
    assert_eq!(launches.len(), 3, "{launches:?}");
    assert_eq!(
        launches[1]["args"][0], "-S",
        "PostScript of the document is refused"
    );
    let raster: Vec<String> = serde_json::from_value(launches[2]["args"].clone()).expect("args");
    assert!(raster.contains(&"-dSAFER".to_owned()), "{raster:?}");
    assert!(raster.contains(&"-sDEVICE=png16m".to_owned()), "{raster:?}");
}

#[test]
fn several_pages_take_numbered_names_and_the_old_ones_go() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered(&fixture, &module, "ps two");
    assert_eq!(
        fixture.produced(),
        ["abc-page1.png", "abc-page2.png", "abc.mid"]
    );
    let state = fixture.state(&module);
    assert_eq!(
        state["render"]["pages"].as_array().expect("pages").len(),
        2,
        "{state}"
    );
    // Un fichier que le moteur n'a pas écrit reste.
    fs::write(fixture.shared.join("abc-mine.png"), b"mine").expect("write");
    rendered(&fixture, &module, "midi ok");
    assert_eq!(fixture.produced(), ["abc-mine.png", "abc.mid", "abc.png"]);
}

#[test]
fn warnings_of_both_programs_are_returned() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let result = rendered(&fixture, &module, "midi warned\n% ps warned");
    assert_eq!(
        result["warnings"],
        json!([
            "Warning in line-char 7-9 : Track 0 Bar 1 has 1 time units while the time signature has 4",
            "current.abc:7:0: warning: Line too much shrunk",
        ]),
        "{result}"
    );
}

/// La contre-preuve : les faux programmes sortent à zéro, comme les vrais, pour un résultat faux.
#[test]
fn counter_proof_the_programs_end_with_code_0_for_each_wrong_result() {
    let fixture = Fixture::new();
    let folder = fixture.base.path().join("direct");
    private_directory(&folder);
    let launch = |program: &str, args: &[&str]| {
        Command::new(fixture.base.path().join(program))
            .args(args)
            .current_dir(&folder)
            .stdout(std::process::Stdio::null())
            .status()
            .expect("run")
    };
    for mode in ["error", "nofile", "nonotes", "program", "garbage"] {
        fs::write(folder.join("t.abc"), tune(&format!("midi {mode}"))).expect("tune");
        assert!(
            launch("abc2midi", &["t.abc", "-o", "o.mid"]).success(),
            "{mode}"
        );
    }
    for mode in ["many", "nopage"] {
        fs::write(folder.join("t.abc"), tune(&format!("ps {mode}"))).expect("tune");
        assert!(
            launch("abcm2ps", &["t.abc", "-O", "o.ps"]).success(),
            "{mode}"
        );
    }
    fs::write(folder.join("o.ps"), "1 missing\n").expect("ps");
    assert!(launch("gs", &["-sOutputFile=p%d.png", "o.ps"]).success());
    assert!(!folder.join("p1.png").exists());
}

#[test]
fn what_the_programs_report_or_leave_wrong_is_an_error_and_the_last_files_stay() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered(&fixture, &module, "midi ok");
    let midi = fs::read(fixture.shared.join("abc.mid")).expect("mid");
    let page = fs::read(fixture.shared.join("abc.png")).expect("png");
    let cases = [
        ("midi error", "render()", "Unrecognized character: @"),
        ("midi nofile", "render()", "abc2midi wrote no MIDI file"),
        ("midi nonotes", "render()", "no note"),
        (
            "midi program",
            "render()",
            "`%%MIDI program` takes 0 to 127, not 200",
        ),
        ("midi garbage", "render()", "a file that is not read"),
        ("midi fail", "render()", "boom"),
        (
            "midi hang",
            "render(timeout=1)",
            "abc2midi did not end in time",
        ),
        ("ps error", "render()", "error: Bad character"),
        ("ps nopage", "render()", "abcm2ps wrote no page"),
        ("ps many", "render()", "31 pages long"),
        (
            "gs fail",
            "render()",
            "Ghostscript did not draw the 1 pages",
        ),
        (
            "gs missing",
            "render()",
            "Ghostscript did not draw the 1 pages",
        ),
    ];
    for (marks, call, fragment) in cases {
        let reply = run(&fixture, &module, &tune(marks), call);
        let said = message(&reply, marks);
        assert!(said.contains(fragment), "{marks}: {said}");
        assert_eq!(fixture.produced(), ["abc.mid", "abc.png"], "{marks}");
        assert_eq!(fixture.left_in_work(), Vec::<String>::new(), "{marks}");
    }
    assert_eq!(fs::read(fixture.shared.join("abc.mid")).expect("mid"), midi);
    assert_eq!(fs::read(fixture.shared.join("abc.png")).expect("png"), page);
}

#[test]
fn a_document_that_is_not_one_tune_is_refused_before_the_programs_run() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let two = format!("{}\nX:2\nK:C\nC|\n", tune("midi ok"));
    let large = format!("{}%{}", tune("midi ok"), "x".repeat(1024 * 1024));
    let cut = format!("{}\n\nCDEF|\n", tune("midi ok"));
    let spaced = format!("{}\n   \nCDEF|\n", tune("midi ok"));
    for (label, text, fragment) in [
        ("empty", "", "does not exist or is empty"),
        ("blank line", cut.as_str(), "a blank line ends the tune"),
        (
            "line of spaces",
            spaced.as_str(),
            "a blank line ends the tune",
        ),
        ("no tune", "bonjour\n", "holds 0 tunes"),
        ("two tunes", two.as_str(), "holds 2 tunes"),
        ("too large", large.as_str(), "is larger than"),
    ] {
        let reply = run(&fixture, &module, text, "render()");
        let said = message(&reply, label);
        assert!(said.contains(fragment), "{label}: {said}");
    }
    for wrong in ["0", "-1", "True", "'2'", "float('inf')"] {
        let reply = run(
            &fixture,
            &module,
            &tune("midi ok"),
            &format!("render(timeout={wrong})"),
        );
        assert!(
            message(&reply, wrong).contains("timeout is a number"),
            "{reply:?}"
        );
    }
    assert!(fixture.launches().is_empty(), "{:?}", fixture.launches());
}

#[test]
fn the_state_gives_the_header_and_reads_the_files_as_they_are() {
    let fixture = Fixture::new();
    let module = fixture.module();
    assert_eq!(fixture.state(&module), json!({}));
    module
        .execute("pass\n", 30, &fixture.work)
        .expect("execute");
    let empty = fixture.state(&module);
    assert_eq!(empty["tunes"], 0, "{empty}");
    assert_eq!(empty["render"], Value::Null);
    let result = rendered(&fixture, &module, "midi ok");
    let state = fixture.state(&module);
    for (key, value) in [
        ("title", "Little tune"),
        ("composer", "Nobody"),
        ("meter", "4/4"),
        ("unit_length", "1/4"),
        ("tempo", "1/4=120"),
        ("key", "G"),
    ] {
        assert_eq!(state[key], value, "{key}: {state}");
    }
    assert_eq!(state["tunes"], 1);
    assert_eq!(state["render"]["midi"], result["midi"]);
    assert_eq!(state["render"]["pages"], result["pages"]);
    assert_eq!(state["render"]["stale"], false);
    assert_eq!(state["render"]["changed"], false);
    run(&fixture, &module, &tune("midi warned"), "None");
    assert_eq!(fixture.state(&module)["render"]["stale"], true);
    // Une autre page, lisible, sous le même nom : le fichier a été remplacé.
    let mut other = fs::read(fixture.shared.join("abc.png")).expect("png");
    other.push(0);
    fs::write(fixture.shared.join("abc.png"), &other).expect("write");
    let state = fixture.state(&module);
    assert_eq!(state["render"]["changed"], true, "{state}");
    assert_eq!(state["render"]["pages"][0]["size_bytes"], 26);
    fs::write(fixture.shared.join("abc.mid"), b"replaced").expect("write");
    let state = fixture.state(&module);
    assert_eq!(state["render"]["changed"], true, "{state}");
    assert!(
        state["render"]["midi"]["error"]
            .as_str()
            .expect("error")
            .contains("not a Standard MIDI")
    );
    fs::remove_file(fixture.shared.join("abc.png")).expect("remove");
    let state = fixture.state(&module);
    assert!(state["render"]["pages"][0]["error"].is_string(), "{state}");
}

#[test]
fn only_the_script_of_the_engine_receives_render() {
    let fixture = Fixture::new();
    let reply = fixture
        .module()
        .execute(
            "print('render' in globals(), 'RenderError' in globals())\n",
            30,
            &fixture.work,
        )
        .expect("execute");
    assert_eq!(reply.stdout.trim(), "True True", "{reply:?}");
}

#[test]
fn a_missing_program_makes_the_engine_unavailable() {
    let fixture = Fixture::new();
    let module = fixture.module_with("no-engraver");
    match module.execute("pass\n", 30, &fixture.work) {
        Err(ModuleError::Unavailable(reason)) => {
            assert!(reason.contains("no-engraver"), "{reason}")
        }
        other => panic!("the script ran: {other:?}"),
    }
}

#[test]
fn a_page_that_cannot_take_its_name_leaves_the_midi_file_untouched() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered(&fixture, &module, "");
    fs::write(fixture.shared.join("abc.mid"), b"le MIDI precedent").expect("sentinel");
    fs::remove_file(fixture.shared.join("abc.png")).expect("page");
    fs::create_dir(fixture.shared.join("abc.png")).expect("a directory in the way");
    let reply = run(&fixture, &module, &tune(""), "render()");
    assert!(!reply.ok, "{reply:?}");
    let said = message(&reply, "directory");
    assert!(said.contains("it is a directory"), "{said}");
    assert_eq!(
        fs::read(fixture.shared.join("abc.mid")).expect("midi"),
        b"le MIDI precedent"
    );
    assert_eq!(fixture.produced(), ["abc.mid", "abc.png"]);
}
