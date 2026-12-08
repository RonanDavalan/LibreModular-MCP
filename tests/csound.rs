//! Le moteur `csound` contre un faux `csound` : ce que le Hub garantit à un document rendu en son.
//!
//! Pourquoi ce module existe
//! `csound` sort à zéro et écrit un fichier muet, vide ou plein de valeurs qui ne sont pas des nombres, et il
//! écrit sans fin quand la partition est vide : un script recevrait un succès pour du silence, ou remplirait le
//! disque. Le faux programme se conduit comme lui, selon le mode qu'un commentaire du document annonce ; la
//! contre-preuve le montre sortir à zéro, et chaque test dit que le rendu est refusé avec sa raison. Csound
//! n'est pas requis ; le moteur réel est essayé par le pilote du projet.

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

/// Le faux `csound` : il note son lancement, sa borne de fichier et ses chemins de recherche, puis se conduit
/// selon le commentaire `; fake <mode>` du document, avec les lignes que le vrai programme écrit.
const FAKE_CSOUND: &str = r##"#!/usr/bin/python3
import array, json, math, os, re, resource, signal, sys, time, wave

args = sys.argv[1:]
out, document = args[args.index("-o") + 1], args[-1]
text = open(document, encoding="utf-8").read()
with open("calls.log", "a", encoding="utf-8") as log:
    log.write(json.dumps({
        "args": args, "read": text, "fsize": resource.getrlimit(resource.RLIMIT_FSIZE)[0],
        "env": {name: os.environ.get(name) for name in ("LC_ALL", "SSDIR", "SADIR", "INCDIR")},
    }) + "\n")
found = re.search(r"; fake (\w+)", text)
mode = found.group(1) if found else "audible"


def say(*lines):
    sys.stderr.write("\n".join(lines) + "\n")


def write(seconds, left, right, rate=8000):
    frame = array.array("h")
    for i in range(int(seconds * rate)):
        wave_value = math.sin(2 * math.pi * 440 * i / rate)
        for amplitude in (left, right):
            frame.append(-32768 if amplitude is None else int(amplitude * wave_value))
    with wave.open(out, "wb") as sound:
        sound.setnchannels(2)
        sound.setsampwidth(2)
        sound.setframerate(rate)
        sound.writeframes(frame.tobytes())


def end(amps, outside="0        0", errors=0):
    say("end of score.\t\t   overall amps:  %s" % amps, "\t   overall samples out of range:        %s" % outside,
        "%d errors in performance" % errors)


say("WARNING: could not open library '/usr/lib/csound/liblinear_algebra.so' (undefined symbol: dorgqr_)")
if mode == "audible":
    write(2, 16384, 16384)
    end("0.50000  0.50000")
elif mode == "oneside":
    write(1, 16384, 0)
    end("0.50000  0.00000")
elif mode == "silent":
    write(1, 0, 0)
    end("0.00000  0.00000")
elif mode == "nosample":
    write(0, 0, 0)
    end("0.00000  0.00000")
elif mode == "nan":
    write(1, 16384, None)
    end("0.50000  0.00000")
elif mode == "infinite":
    write(1, 32767, 32767)
    end("    inf      inf", "8000     8000")
elif mode == "clipped":
    write(1, 32767, 32767)
    end("3.00000  3.00000", "3000     2000")
elif mode == "warned":
    write(1, 16384, 16384)
    say("WARNING: instr 1 uses 3 p-fields but is given 2")
    end("0.50000  0.50000")
elif mode == "long":
    write(601, 16384, 16384)
    end("0.50000  0.50000")
elif mode == "deleted":
    write(1, 16384, 16384)
    say("\t  B  1.000 - note deleted. instr 7(200) undefined")
    end("0.50000  0.50000", errors=1)
    sys.exit(1)
elif mode == "syntax":
    say("error: syntax error, unexpected T_IDENT  (token \"zorglub\")", " from file %s (1), line 11:" % os.path.basename(document),
        " >>>  a1 zorglub  <<<")
    end("0.0", "0", errors=1)
    sys.exit(1)
elif mode == "endless":
    write(1, 0, 0)
    say("csound command: File size limit exceeded")
    end("0.00000  0.00000")
    sys.exit(1)
elif mode == "limit":
    signal.signal(signal.SIGXFSZ, signal.SIG_DFL)
    os.kill(os.getpid(), 25)
elif mode == "killed":
    os.kill(os.getpid(), 9)
elif mode == "nofile":
    end("0.50000  0.50000")
elif mode == "hang":
    time.sleep(60)
"##;

fn cli(name: &str) -> &'static CliSpec {
    match &Catalog::embedded().get(name).expect("engine").connection {
        Connection::Cli(cli) => cli,
        other => panic!("{name} is not a cli engine: {other:?}"),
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
        fs::write(root.join("csound"), FAKE_CSOUND).expect("fake csound");
        fs::set_permissions(root.join("csound"), fs::Permissions::from_mode(0o700)).expect("mode");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module_with(&self, application: &Path) -> InkscapeModule {
        let mut paths = default_paths(cli("csound"));
        paths.insert("application".to_owned(), application.to_owned());
        let home = self.base.path().join("home");
        InkscapeModule::from_engine(
            "csound",
            cli("csound"),
            paths,
            Limits::default(),
            vec![("HOME".into(), home.into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
    }

    fn module(&self) -> InkscapeModule {
        self.module_with(&self.base.path().join("csound"))
    }

    fn launches(&self) -> Vec<Value> {
        fs::read_to_string(self.work.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a log line"))
            .collect()
    }

    fn rendered(&self) -> PathBuf {
        self.shared.join("csound.wav")
    }

    fn state(&self, module: &InkscapeModule) -> libremodular_mcp::modules::StateReply {
        module
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
    }
}

/// Un document qui se rend, sous le mode `mode` du faux programme.
fn document(mode: &str) -> String {
    format!(
        "<CsoundSynthesizer>\n<CsInstruments>\n; fake {mode}\nsr = 48000\nksmps = 32\nnchnls = 2\n0dbfs = 1\n\
         instr 1, Bell ; instr 9 en commentaire\n  outs oscili(0.5, 440), oscili(0.5, 440)\nendin\n\
         opcode Boost, a, a\nendop\n</CsInstruments>\n<CsScore>\nf 1 0 1024 10 1\ni 1 0 1\ni1 1 1\n\
         /* i 1 5 1 */\n</CsScore>\n</CsoundSynthesizer>\n"
    )
}

fn writing(text: &str, call: &str) -> String {
    format!(
        "import json, os\nopen(os.environ['LMM_DOCUMENT'], 'w').write({})\nprint('LMM_RESULT: ' + json.dumps({call}))\n",
        serde_json::to_string(text).expect("a string")
    )
}

fn run(fixture: &Fixture, module: &InkscapeModule, script: &str) -> ExecReply {
    module.execute(script, 30, &fixture.work).expect("execute")
}

fn rendered_with(fixture: &Fixture, module: &InkscapeModule) -> Value {
    let reply = run(fixture, module, &writing(&document("audible"), "render()"));
    assert!(reply.ok, "{reply:?}");
    reply.result
}

fn message(reply: &ExecReply, label: &str) -> String {
    assert_eq!(reply.error["type"], "RenderError", "{label}: {reply:?}");
    reply.error["message"].as_str().expect("message").to_owned()
}

#[test]
fn a_document_is_rendered_to_the_exchange_directory_and_measured() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let measure = rendered_with(&fixture, &module);
    assert_eq!(measure["duration_s"], json!(2.0), "{measure}");
    assert_eq!(measure["sample_rate"], 8000);
    assert_eq!(measure["bits"], 16);
    assert_eq!(measure["stale"], false);
    assert_eq!(
        measure["warnings"],
        json!([]),
        "the broken plugin of the distribution says nothing"
    );
    assert_eq!(
        measure["path"],
        fixture.rendered().to_string_lossy().as_ref()
    );
    for channel in measure["channels"].as_array().expect("channels") {
        assert_eq!(channel["peak_dbfs"], json!(-6.02), "{measure}");
    }
    let launches = fixture.launches();
    let args: Vec<String> = serde_json::from_value(launches[0]["args"].clone()).expect("args");
    assert_eq!(
        &args[..5],
        ["-+msg_color=false", "-d", "-m0", "--format=wav:short", "-o"]
    );
    assert_eq!(
        args[5],
        fixture
            .shared
            .join(".lmm-csound.wav")
            .to_str()
            .expect("path")
    );
    assert_eq!(
        args[6],
        fixture.work.join("lmm-render.csd").to_str().expect("path")
    );
    assert_eq!(
        launches[0]["fsize"],
        json!(600 * 1024 * 1024),
        "a score without end is bounded"
    );
    let shared = fixture.shared.to_str().expect("path");
    assert_eq!(
        launches[0]["env"],
        json!({"LC_ALL": "C", "SSDIR": shared, "SADIR": shared, "INCDIR": shared})
    );
    assert!(!fixture.shared.join(".lmm-csound.wav").exists());
    assert!(!fixture.work.join("csound.log").exists());
    assert!(!fixture.work.join("lmm-render.csd").exists());
    assert!(fixture.rendered().is_file());
}

/// Une balise citée dans un commentaire n'ouvre pas de section : le document reste entier. Aucune balise ne
/// parvient à csound, qui en reconnaît une après un retour chariot ou dans un commentaire en bloc.
#[test]
fn a_tag_quoted_in_a_comment_leaves_the_document_whole() {
    let fixture = Fixture::new();
    let module = fixture.module();
    for hidden in [
        "; no <CsOptions> section is needed\n<CsInstruments>",
        "/*\n<CsOptions>\n--daemon\n</CsOptions>\n*/\n<CsInstruments>",
        "; x\r<CsOptions>\n--daemon\n</CsOptions>\n<CsInstruments>",
        "  \t<CsOptions>\n--daemon\n</CsOptions>\n<CsInstruments>",
    ] {
        let text = document("audible").replace("<CsInstruments>", hidden);
        let reply = run(&fixture, &module, &writing(&text, "render()"));
        assert!(reply.ok, "{hidden:?}: {reply:?}");
        let launches = fixture.launches();
        let read = launches.last().expect("launch")["read"]
            .as_str()
            .expect("read")
            .to_owned();
        assert!(
            !read.contains("<CsOptions>") && !read.contains("--daemon"),
            "{hidden:?}: {read}"
        );
    }
}

/// Les options d'un document ne parviennent pas à csound, et les lignes gardent leur numéro.
#[test]
fn the_options_of_the_document_do_not_reach_csound() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let with_options = document("audible").replace(
        "<CsInstruments>",
        "<CsOptions>\n--port=7770\n--daemon\n</CsOptions>\n<CsInstruments>",
    );
    let reply = run(&fixture, &module, &writing(&with_options, "render()"));
    assert!(reply.ok, "{reply:?}");
    let read = fixture.launches()[0]["read"]
        .as_str()
        .expect("read")
        .to_owned();
    assert!(
        !read.contains("--port") && !read.contains("CsOptions"),
        "{read}"
    );
    assert_eq!(read.lines().count(), with_options.lines().count(), "{read}");
}

#[test]
fn one_silent_channel_and_clipped_or_warned_sound_are_rendered_and_told() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let reply = run(
        &fixture,
        &module,
        &writing(&document("oneside"), "render()"),
    );
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.result["channels"][1]["peak_dbfs"], Value::Null);
    let reply = run(
        &fixture,
        &module,
        &writing(&document("clipped"), "render()"),
    );
    assert_eq!(
        reply.result["warnings"],
        json!(["5000 samples out of range were clipped: lower the amplitudes"]),
        "{reply:?}"
    );
    let reply = run(&fixture, &module, &writing(&document("warned"), "render()"));
    assert_eq!(
        reply.result["warnings"],
        json!(["WARNING: instr 1 uses 3 p-fields but is given 2"]),
        "{reply:?}"
    );
}

/// La contre-preuve : lancé directement, le faux programme sort à zéro pour un son muet, vide, faux ou trop long.
#[test]
fn counter_proof_csound_ends_with_code_0_for_each_sound_that_is_not_one() {
    let fixture = Fixture::new();
    let folder = fixture.base.path().join("direct");
    private_directory(&folder);
    for mode in ["silent", "nosample", "nan", "infinite", "long", "nofile"] {
        let _ = fs::remove_file(folder.join("out.wav"));
        fs::write(folder.join("current.csd"), document(mode)).expect("document");
        let status = Command::new(fixture.base.path().join("csound"))
            .args(["-o", "out.wav", "current.csd"])
            .current_dir(&folder)
            .stderr(std::process::Stdio::null())
            .status()
            .expect("run");
        assert!(status.success(), "{mode}: {status:?}");
    }
}

/// Les documents que le moteur refuse avant de lancer `csound`, avec ce que l'erreur doit dire.
fn refused_documents() -> Vec<(&'static str, String, &'static str)> {
    let whole = document("audible");
    let scoreless = |score: &str| {
        format!(
            "<CsoundSynthesizer>\n<CsInstruments>\ninstr 1\nendin\n</CsInstruments>\n<CsScore>\n{score}</CsScore>\n</CsoundSynthesizer>\n"
        )
    };
    vec![
        ("empty", String::new(), "does not exist or is empty"),
        (
            "not a csd",
            "bonjour\n".to_owned(),
            "no <CsoundSynthesizer>",
        ),
        (
            "no orchestra",
            whole.replace("CsInstruments", "Orchestra"),
            "no <CsInstruments>",
        ),
        ("no score", whole.replace("</CsScore>", ""), "no <CsScore>"),
        ("empty score", scoreless("\n"), "the score is empty"),
        (
            "a score of comments",
            scoreless("; i 1 0 1\n/* i 1 0 1 */\n// i 1 0 1\n"),
            "the score is empty",
        ),
        (
            "larger than allowed",
            format!("{whole};{}", "x".repeat(4 * 1024 * 1024)),
            "is larger than",
        ),
    ]
}

#[test]
fn a_document_csound_would_not_render_is_refused_before_it_runs() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    let kept = fs::read(fixture.rendered()).expect("wav");
    for (label, text, fragment) in refused_documents() {
        let reply = run(&fixture, &module, &writing(&text, "render()"));
        let said = message(&reply, label);
        assert!(said.contains(fragment), "{label}: {said}");
        assert_eq!(fixture.launches().len(), 1, "{label}: csound was run");
    }
    for wrong in ["0", "-1", "True", "'2'", "float('nan')", "float('inf')"] {
        let reply = run(
            &fixture,
            &module,
            &writing(&document("audible"), &format!("render(timeout={wrong})")),
        );
        assert!(
            message(&reply, wrong).contains("timeout is a number"),
            "{reply:?}"
        );
    }
    assert_eq!(fixture.launches().len(), 1);
    assert_eq!(fs::read(fixture.rendered()).expect("wav"), kept);
}

#[test]
fn what_csound_reports_or_leaves_wrong_is_an_error_and_the_last_render_stays() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    let kept = fs::read(fixture.rendered()).expect("wav");
    let cases = [
        ("silent", "render()", "silent on every channel"),
        ("nosample", "render()", "no note played"),
        (
            "nan",
            "render()",
            "channel 2 holds values that are not numbers",
        ),
        ("infinite", "render()", "infinite values"),
        ("long", "render()", "601.0 seconds long"),
        (
            "deleted",
            "render()",
            "code 1: B  1.000 - note deleted. instr 7(200) undefined",
        ),
        (
            "syntax",
            "render()",
            "token \"zorglub\") | from file current.csd (1), line 11: | >>>  a1 zorglub",
        ),
        ("endless", "render()", "a score that does not end"),
        ("limit", "render()", "a score that does not end"),
        ("killed", "render()", "ended by signal 9"),
        ("nofile", "render()", "csound wrote no file"),
        ("hang", "render(timeout=1)", "did not end within 1 seconds"),
    ];
    for (launched, (mode, call, fragment)) in cases.into_iter().enumerate() {
        let reply = run(&fixture, &module, &writing(&document(mode), call));
        let said = message(&reply, mode);
        assert!(said.contains(fragment), "{mode}: {said}");
        assert!(!said.contains("linear_algebra"), "{mode}: {said}");
        assert_eq!(fixture.launches().len(), launched + 2, "{mode}");
        assert!(!fixture.shared.join(".lmm-csound.wav").exists(), "{mode}");
        assert!(!fixture.work.join("csound.log").exists(), "{mode}");
    }
    assert_eq!(fs::read(fixture.rendered()).expect("wav"), kept);
}

#[test]
fn the_state_gives_the_document_and_the_measure_of_the_file() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let none = fixture.state(&module);
    assert_eq!(none.state, json!({}), "{none:?}");
    assert!(none.warnings[0].contains("no document yet"), "{none:?}");
    run(&fixture, &module, "pass\n");
    let empty = fixture.state(&module).state;
    assert_eq!(empty["instruments"], json!([]), "{empty}");
    assert_eq!(empty["render"], Value::Null);
    let measure = rendered_with(&fixture, &module);
    let state = fixture.state(&module).state;
    assert_eq!(
        state["header"],
        json!({"sr": "48000", "kr": null, "ksmps": "32", "nchnls": "2", "0dbfs": "1"}),
        "{state}"
    );
    assert_eq!(state["instruments"], json!(["1, Bell"]));
    assert_eq!(state["opcodes"], json!(["Boost"]));
    assert_eq!(
        state["score"],
        json!({"i_statements": 2, "f_statements": 1})
    );
    assert_eq!(state["render"]["duration_s"], measure["duration_s"]);
    assert_eq!(state["render"]["channels"], measure["channels"]);
    assert_eq!(state["render"]["stale"], false);
    run(&fixture, &module, &writing(&document("silent"), "None"));
    assert_eq!(fixture.state(&module).state["render"]["stale"], true);
    // La mesure est celle du fichier tel qu'il est, non celle qu'un rendu a retenue.
    fs::write(fixture.rendered(), b"not a wav").expect("write");
    let broken = fixture.state(&module).state;
    assert!(
        broken["render"]["error"]
            .as_str()
            .expect("error")
            .contains("not a PCM WAV"),
        "{broken}"
    );
}

#[test]
fn only_the_script_of_the_engine_receives_render() {
    let fixture = Fixture::new();
    let reply = run(
        &fixture,
        &fixture.module(),
        "print('render' in globals(), 'RenderError' in globals())\n",
    );
    assert_eq!(reply.stdout.trim(), "True True", "{reply:?}");
}

#[test]
fn a_missing_program_makes_the_engine_unavailable() {
    let fixture = Fixture::new();
    let module = fixture.module_with(&fixture.base.path().join("no-application"));
    match module.execute("pass\n", 30, &fixture.work) {
        Err(ModuleError::Unavailable(reason)) => {
            assert!(reason.contains("no-application"), "{reason}")
        }
        other => panic!("the script ran: {other:?}"),
    }
    assert!(!module.health().connected);
}
