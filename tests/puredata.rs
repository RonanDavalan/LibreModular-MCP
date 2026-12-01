//! Le moteur `puredata` contre un faux `pd` : ce que le Hub garantit à un patch rendu en son.
//!
//! Pourquoi ce module existe
//! `pd` sort à zéro et écrit un WAV muet, ou aucun fichier, quand un objet n'existe pas, quand le patch
//! est introuvable, quand le fichier ne s'écrit pas ou quand le patch envoie `pd quit` avant
//! l'enregistreur ; un patch sans fin ne finit pas. Un script recevrait un succès pour du silence. Le
//! faux programme se conduit comme lui, selon le mode que le patch annonce dans un commentaire, et chaque
//! test dit que le rendu est refusé avec sa raison. Pure Data n'est pas requis ; le moteur réel est essayé
//! par le pilote du projet.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use common::binary::BINARY;
use libremodular_mcp::config::Limits;
use libremodular_mcp::engines::{Catalog, CliSpec, Connection};
use libremodular_mcp::modules::inkscape::{InkscapeModule, default_paths};
use libremodular_mcp::modules::{ExecReply, Module};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

/// Le faux `pd` : il note son lancement et le patch enregistreur, puis se conduit selon le commentaire
/// `fake <mode>` du patch du modèle, avec les lignes que le vrai programme écrit. Il écrit le fichier que
/// l'enregistreur nomme, à côté de l'enregistreur, comme le fait `soundfiler`. Le mode `audible`, celui d'un
/// patch qui ne dit rien, rend un sinus ; les autres reproduisent les échecs que pd ne dit pas par son code.
const FAKE_PD: &str = r##"#!/usr/bin/python3
import array, json, math, os, re, sys, time, wave

args = sys.argv[1:]
opens = [args[i + 1] for i, a in enumerate(args) if a == "-open"]
rate = int(args[args.index("-r") + 1])
model, recorder = opens[0], opens[1]
model_text = open(model, encoding="utf-8").read() if os.path.isfile(model) else ""
recorder_text = open(recorder, encoding="utf-8").read()
with open("calls.log", "a", encoding="utf-8") as log:
    log.write(json.dumps({"args": args, "recorder": recorder_text}) + "\n")
found = re.search(r"#X text \d+ \d+ fake (\w+);", model_text)
mode = found.group(1) if found else "audible"
frames, name = re.search(r"write -wave -bytes 2 -nframes (\d+) (\S+)", recorder_text).groups()
out = os.path.join(os.path.dirname(recorder), name)


def write(count, amplitude):
    values = array.array("h", (int(amplitude * math.sin(2 * math.pi * 440 * i / rate)) for i in range(count)))
    stereo = array.array("h")
    for value in values:
        stereo.extend((value, value))
    with wave.open(out, "wb") as sound:
        sound.setnchannels(2)
        sound.setsampwidth(2)
        sound.setframerate(rate)
        sound.writeframes(stereo.tobytes())


def say(*lines):
    sys.stderr.write("\n".join(lines) + "\n")


count = int(frames)
if mode == "audible":
    write(count, 16384)
    say("lmm-render.wav: biggest amplitude = 0.5")
elif mode == "silent":
    write(count, 0)
elif mode == "unknown":
    say("objet-inexistant~", "error: ... couldn't create")
    write(count, 0)
elif mode == "cantopen":
    say("error: %s: can't open" % model)
    write(count, 0)
elif mode == "denied":
    say("error: [soundfiler] write wave: %s: Permission denied" % name)
elif mode == "quit":
    pass
elif mode == "connection":
    say("cannot connect to non-existing object", "%s 0 0 5 0 (osc~->???) connection failed" % os.path.basename(model))
    write(count, 16384)
elif mode == "twice":
    say("warning: lmm-left: multiply defined")
    write(count, 16384)
elif mode == "nosamples":
    write(0, 0)
elif mode == "fail":
    say("boom")
    sys.exit(3)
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

/// Ce que le moteur voit de Pure Data sur la machine d'essai : un faux programme.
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
        fs::write(root.join("pd"), FAKE_PD).expect("fake pd");
        fs::set_permissions(root.join("pd"), fs::Permissions::from_mode(0o700)).expect("mode");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self) -> InkscapeModule {
        let mut paths = default_paths(cli("puredata"));
        paths.insert("application".to_owned(), self.base.path().join("pd"));
        let home = self.base.path().join("home");
        InkscapeModule::from_engine(
            "puredata",
            cli("puredata"),
            paths,
            Limits::default(),
            vec![("HOME".into(), home.into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
    }

    /// Les lancements du faux programme, un objet par ligne de `calls.log`.
    fn launches(&self) -> Vec<Value> {
        fs::read_to_string(self.work.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a log line"))
            .collect()
    }

    fn rendered(&self) -> PathBuf {
        self.shared.join("puredata.wav")
    }
}

/// Un patch qui se rend : un oscillateur envoyé aux deux bus, sous le mode `mode` du faux programme.
fn patch(mode: &str) -> String {
    format!(
        "#N canvas 0 0 450 300 12;\n#X text 10 10 fake {mode};\n#X obj 20 20 osc~ 440;\n\
         #X obj 20 60 throw~ lmm-left;\n#X obj 20 90 throw~ lmm-right;\n\
         #X connect 1 0 2 0;\n#X connect 1 0 3 0;\n"
    )
}

/// Le script qui écrit `text` dans le document de travail puis exécute `call`.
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
    let reply = run(fixture, module, &writing(&patch("audible"), "render(2)"));
    assert!(reply.ok, "{reply:?}");
    reply.result
}

fn strings(value: &Value) -> Vec<String> {
    serde_json::from_value(value.clone()).expect("strings")
}

#[test]
fn a_patch_is_rendered_to_the_exchange_directory_and_measured() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let measure = rendered_with(&fixture, &module);
    assert_eq!(measure["duration_s"], json!(2.0), "{measure}");
    assert_eq!(measure["sample_rate"], 44100);
    assert_eq!(measure["bits"], 16);
    assert_eq!(measure["stale"], false);
    assert_eq!(
        measure["path"],
        fixture.rendered().to_string_lossy().as_ref()
    );
    let channels = measure["channels"].as_array().expect("channels");
    assert_eq!(channels.len(), 2);
    assert!(
        channels
            .iter()
            .all(|c| c["peak_dbfs"] == json!(-6.02) && c["full_scale_samples"] == 0),
        "{measure}"
    );
    let launches = fixture.launches();
    assert_eq!(launches.len(), 1, "{launches:?}");
    let args = strings(&launches[0]["args"]);
    assert_eq!(
        &args[..7],
        [
            "-batch", "-nogui", "-noaudio", "-nomidi", "-noprefs", "-r", "44100"
        ]
    );
    assert_eq!(args[7], "-open");
    assert!(args[8].ends_with("/current.pd"), "{args:?}");
    assert_eq!(args[9], "-open");
    assert_eq!(
        args[10],
        fixture.work.join("lmm-recorder.pd").to_str().expect("path")
    );
    // Le patch enregistreur reçoit les deux bus et écrit sous un nom sans chemin, à côté de lui.
    let recorder = launches[0]["recorder"].as_str().expect("recorder");
    for expected in [
        "#X array lmm-left 88200 float 2;",
        "#X array lmm-right 88200 float 2;",
        "#X obj 20 130 delay 2020;",
        "#X obj 400 40 catch~ lmm-left;",
        "#X obj 560 40 catch~ lmm-right;",
        "#X msg 140 190 write -wave -bytes 2 -nframes 88200 lmm-render.wav lmm-left lmm-right;",
        "#X msg 20 260 \\; pd quit;",
    ] {
        assert!(recorder.contains(expected), "{expected}\n{recorder}");
    }
    // Le rendu est copié sous un nom caché puis renommé : rien ne reste de ce nom, ni du fichier du
    // répertoire de travail.
    assert!(!fixture.shared.join(".lmm-puredata.wav").exists());
    assert!(!fixture.work.join("lmm-render.wav").exists());
    assert!(fixture.rendered().is_file());
}

#[test]
fn the_length_and_the_rate_reach_pd_and_the_file() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let reply = run(
        &fixture,
        &module,
        &writing(&patch("audible"), "render(1.5, rate=48000)"),
    );
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.result["duration_s"], json!(1.5), "{}", reply.result);
    assert_eq!(reply.result["sample_rate"], 48000);
    let launch = &fixture.launches()[0];
    assert_eq!(&strings(&launch["args"])[5..7], ["-r", "48000"]);
    let recorder = launch["recorder"].as_str().expect("recorder");
    assert!(recorder.contains("-nframes 72000 "), "{recorder}");
    assert!(recorder.contains("delay 1520;"), "{recorder}");
    for wrong in [
        "0",
        "-1",
        "601",
        "True",
        "'2'",
        "float('nan')",
        "float('inf')",
        "2, rate=7",
        "2, rate=True",
        "2, rate=44100.0",
        "2, rate=192001",
        // 150 s à 192 kHz tiennent dans le tableau (28 800 000 échantillons), 151 s non.
        "151, rate=192000",
    ] {
        let reply = run(
            &fixture,
            &module,
            &writing(&patch("audible"), &format!("render({wrong})")),
        );
        assert_eq!(reply.error["type"], "RenderError", "{wrong}: {reply:?}");
    }
    assert_eq!(fixture.launches().len(), 1, "pd was run for a wrong value");
}

/// Les patchs que `pd` rendrait muets ou ne rendrait pas, et le commentaire de leur mode.
const SILENT_MODES: [&str; 5] = ["unknown", "cantopen", "denied", "quit", "nosamples"];

/// La contre-preuve de la liste : lancé directement, le faux programme sort à zéro et ne dit rien par son
/// code (pas de fichier, un fichier muet ou un fichier sans échantillon) ; un patch sans fin ne finit pas.
#[test]
fn counter_proof_pd_ends_with_code_0_and_writes_nothing_audible_for_each_patch_that_cannot_play() {
    let fixture = Fixture::new();
    let folder = fixture.base.path().join("direct");
    private_directory(&folder);
    let recorder =
        "#X msg 140 190 write -wave -bytes 2 -nframes 44100 lmm-render.wav lmm-left lmm-right;\n";
    fs::write(folder.join("recorder.pd"), recorder).expect("recorder");
    let launch = |mode: &str| {
        fs::write(folder.join("model.pd"), patch(mode)).expect("patch");
        let mut child = Command::new(fixture.base.path().join("pd"))
            .args([
                "-batch", "-nogui", "-noaudio", "-nomidi", "-noprefs", "-r", "44100", "-open",
            ])
            .arg(folder.join("model.pd"))
            .arg("-open")
            .arg(folder.join("recorder.pd"))
            .current_dir(&fixture.work)
            .stderr(Stdio::null())
            .spawn()
            .expect("run");
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait().expect("wait") {
                return Some(status);
            }
            if started.elapsed() > Duration::from_secs(2) {
                child.kill().expect("kill");
                child.wait().expect("wait");
                return None;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    };
    for mode in SILENT_MODES {
        let _ = fs::remove_file(folder.join("lmm-render.wav"));
        let status = launch(mode).unwrap_or_else(|| panic!("{mode}: pd did not end"));
        assert!(status.success(), "{mode}: {status:?}");
        match fs::read(folder.join("lmm-render.wav")) {
            Err(_) => {}
            Ok(wav) => assert!(
                wav.len() <= 44 || wav[44..].iter().all(|byte| *byte == 0),
                "{mode}: the file is audible"
            ),
        }
    }
    assert!(launch("hang").is_none(), "a patch without an end finished");
}

/// Les documents que le moteur refuse avant de lancer `pd`, avec ce que l'erreur doit dire.
fn refused_documents() -> Vec<(&'static str, String, &'static str)> {
    vec![
        ("empty", String::new(), "does not exist or is empty"),
        (
            "not a patch",
            "hello this is not a patch\n".to_owned(),
            "not a Pure Data patch",
        ),
        (
            "no object at all",
            "#N canvas 0 0 450 300 12;\n".to_owned(),
            "sends no sound to the buses",
        ),
        (
            "no bus",
            patch("audible")
                .replace("lmm-left", "lmm-centre")
                .replace("lmm-right", "lmm-middle"),
            "[throw~ lmm-left]",
        ),
        (
            "a bus in a comment",
            "#N canvas 0 0 450 300 12;\n#X text 10 10 throw~ lmm-left and throw~ lmm-right;\n\
             #X obj 20 20 osc~ 440;\n"
                .to_owned(),
            "sends no sound to the buses",
        ),
        (
            "a bus caught instead of thrown",
            "#N canvas 0 0 450 300 12;\n#X obj 20 20 catch~ lmm-left;\n".to_owned(),
            "sends no sound to the buses",
        ),
    ]
}

#[test]
fn a_document_pd_would_render_silent_is_refused_with_its_reason_before_pd_runs() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let first = rendered_with(&fixture, &module);
    let kept = fs::read(fixture.rendered()).expect("wav");
    for (label, text, fragment) in refused_documents() {
        let reply = run(&fixture, &module, &writing(&text, "render(2)"));
        assert_eq!(reply.error["type"], "RenderError", "{label}: {reply:?}");
        let message = reply.error["message"].as_str().expect("message");
        assert!(message.contains(fragment), "{label}: {message}");
        assert!(
            reply.error["traceback"]
                .as_str()
                .expect("trace")
                .contains("line 3, in <module>"),
            "{label}: {reply:?}"
        );
        assert_eq!(fixture.launches().len(), 1, "{label}: pd was run");
    }
    assert_eq!(fs::read(fixture.rendered()).expect("wav"), kept);
    assert_eq!(first["stale"], false);
}

/// Un son envoyé aux bus depuis un sous-patch est un son envoyé aux bus.
#[test]
fn a_bus_fed_from_a_subpatch_is_accepted() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let text = "#N canvas 0 0 450 300 12;\n#N canvas 0 0 450 300 out 0;\n#X obj 10 10 osc~ 220;\n\
                #X obj 10 40 throw~ lmm-right;\n#X connect 0 0 1 0;\n#X restore 20 20 pd out;\n";
    let reply = run(&fixture, &module, &writing(text, "render(1)"));
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.result["duration_s"], json!(1.0));
}

/// Ce que pd dit après son lancement : chaque cas échoue avec sa raison, et le dernier rendu reste.
#[test]
fn what_pd_reports_or_leaves_undone_is_an_error_and_the_last_render_stays() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    let kept = fs::read(fixture.rendered()).expect("wav");
    let cases = [
        (
            "unknown",
            "render(2)",
            "objet-inexistant~ -> error: ... couldn't create",
        ),
        ("cantopen", "render(2)", "/current.pd: can't open"),
        (
            "denied",
            "render(2)",
            "error: [soundfiler] write wave: lmm-render.wav: Permission denied",
        ),
        ("connection", "render(2)", "connection failed"),
        ("twice", "render(2)", "lmm-left: multiply defined"),
        ("quit", "render(2)", "pd wrote no file"),
        (
            "nosamples",
            "render(2)",
            "0.0 seconds of sound, not the 2.0 asked for",
        ),
        ("fail", "render(2)", "code 3: boom"),
        (
            "hang",
            "render(2, timeout=1)",
            "did not end within 1 seconds",
        ),
    ];
    for (launched, (mode, call, fragment)) in cases.into_iter().enumerate() {
        let reply = run(&fixture, &module, &writing(&patch(mode), call));
        assert_eq!(reply.error["type"], "RenderError", "{mode}: {reply:?}");
        let message = reply.error["message"].as_str().expect("message");
        assert!(message.contains(fragment), "{mode}: {message}");
        assert_eq!(fixture.launches().len(), launched + 2, "{mode}");
        assert!(!fixture.shared.join(".lmm-puredata.wav").exists(), "{mode}");
        assert!(!fixture.work.join("lmm-render.wav").exists(), "{mode}");
    }
    assert_eq!(fs::read(fixture.rendered()).expect("wav"), kept);
}

/// Un fichier que le script a laissé sous le nom du rendu n'est jamais pris pour le rendu d'un patch qui
/// a quitté avant l'enregistreur.
#[test]
fn a_file_left_under_the_name_of_the_render_is_not_taken_for_a_render() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    let script = format!(
        "import os, shutil\nshutil.copyfile(os.environ['LMM_SHARED_DIR'] + '/puredata.wav', os.environ['LMM_WORK_DIR'] + '/lmm-render.wav')\n{}",
        writing(&patch("quit"), "render(2)")
    );
    let reply = run(&fixture, &module, &script);
    assert_eq!(reply.error["type"], "RenderError", "{reply:?}");
    assert!(
        reply.error["message"]
            .as_str()
            .expect("message")
            .contains("pd wrote no file"),
        "{reply:?}"
    );
}

#[test]
fn a_silent_patch_is_rendered_and_its_measure_says_silence() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let reply = run(&fixture, &module, &writing(&patch("silent"), "render(1)"));
    assert!(reply.ok, "{reply:?}");
    for channel in reply.result["channels"].as_array().expect("channels") {
        assert_eq!(channel["peak_dbfs"], Value::Null, "{}", reply.result);
        assert_eq!(channel["rms_dbfs"], Value::Null);
    }
}

const STRUCTURED: &str = "#N canvas 0 0 450 300 12;\n#X text 10 10 fake audible;\n\
    #N canvas 0 0 450 300 voice 0;\n#X obj 10 10 osc~ 220;\n#X obj 10 40 outlet~;\n#X connect 0 0 1 0;\n\
    #X restore 20 40 pd voice;\n#N canvas 0 0 450 300 table 0;\n#X array notes 16 float 2;\n\
    #X restore 200 40 graph;\n#X obj 20 80 throw~ lmm-left;\n#X obj 20 110 throw~ lmm-right;\n\
    #X msg 20 150 0.5 \\, 0 1500 \\; foo;\n#X connect 1 0 3 0;\n#X connect 1 0 4 0;\n";

#[test]
fn the_state_gives_the_structure_of_the_patch_and_the_measure_of_the_render() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let capture = fixture.base.path().join("capture.png");
    let none = module.state(&capture, &fixture.work).expect("state");
    assert_eq!(none.state, json!({}), "{none:?}");
    assert!(none.warnings[0].contains("no document yet"), "{none:?}");
    let reply = run(&fixture, &module, &writing(STRUCTURED, "None"));
    assert!(reply.ok, "{reply:?}");
    let before = module.state(&capture, &fixture.work).expect("state").state;
    assert_eq!(before["render"], Value::Null, "{before}");
    let measure = run(&fixture, &module, &writing(STRUCTURED, "render(2)")).result;
    let state = module.state(&capture, &fixture.work).expect("state").state;
    assert_eq!(
        state["objects"],
        json!([
            {"rank": 0, "kind": "comment", "text": "fake audible"},
            {"rank": 1, "kind": "subpatch", "text": "pd voice", "inside": {"objects": 2, "connections": 1}},
            {"rank": 2, "kind": "graph", "text": "graph", "inside": {"objects": 0, "connections": 0}},
            {"rank": 3, "kind": "obj", "text": "throw~ lmm-left"},
            {"rank": 4, "kind": "obj", "text": "throw~ lmm-right"},
            {"rank": 5, "kind": "msg", "text": "0.5 \\, 0 1500 \\; foo"},
        ]),
        "{state}"
    );
    assert_eq!(
        state["connections"], 2,
        "the connection inside the subpatch is counted in `inside`"
    );
    assert_eq!(state["arrays"], json!([{"name": "notes", "size": 16}]));
    assert_eq!(state["render"], measure);
    // Le patch change : le rendu est celui d'un autre patch.
    run(
        &fixture,
        &module,
        &writing(&STRUCTURED.replace("osc~ 220", "osc~ 330"), "None"),
    );
    let stale = module.state(&capture, &fixture.work).expect("state").state;
    assert_eq!(stale["render"]["stale"], true, "{stale}");
    assert_eq!(stale["render"]["duration_s"], measure["duration_s"]);
}

#[test]
fn the_state_counts_the_connections_of_the_patch_itself() {
    let fixture = Fixture::new();
    let module = fixture.module();
    run(&fixture, &module, &writing(&patch("audible"), "None"));
    let state = module
        .state(&fixture.base.path().join("capture.png"), &fixture.work)
        .expect("state")
        .state;
    assert_eq!(state["connections"], 2, "{state}");
    assert_eq!(state["objects"].as_array().expect("objects").len(), 4);
    assert_eq!(state["arrays"], json!([]));
}

#[test]
fn the_state_of_a_document_that_is_not_a_patch_says_so() {
    let fixture = Fixture::new();
    let module = fixture.module();
    run(
        &fixture,
        &module,
        "import os\nopen(os.environ['LMM_DOCUMENT'], 'w').write('hello\\n')\n",
    );
    let reply = module
        .state(&fixture.base.path().join("capture.png"), &fixture.work)
        .expect("state");
    assert_eq!(reply.state, json!({}), "{reply:?}");
    assert!(
        reply.warnings[0].contains("not a Pure Data patch"),
        "{reply:?}"
    );
}

#[test]
fn only_the_script_of_the_puredata_engine_receives_render() {
    let fixture = Fixture::new();
    let puredata = fixture.module();
    let reply = run(
        &fixture,
        &puredata,
        "print('render' in globals(), 'RenderError' in globals(), callable(render.__globals__['measure']))\n",
    );
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.stdout.trim(), "True True True");
    let python_work = fixture.base.path().join("python");
    private_directory(&python_work);
    let python = InkscapeModule::from_engine(
        "python",
        cli("python"),
        default_paths(cli("python")),
        Limits::default(),
        Vec::new(),
        Arc::new(HubWorkFiles),
    )
    .with_sandbox(Arc::new(Sandbox::new(BINARY.into())));
    let reply = python
        .execute(
            "print('render' in globals(), 'RenderError' in globals())\n",
            30,
            &python_work,
        )
        .expect("execute");
    assert_eq!(reply.stdout.trim(), "False False", "{reply:?}");
}

#[test]
fn a_missing_program_makes_the_engine_unavailable() {
    let fixture = Fixture::new();
    let mut paths = default_paths(cli("puredata"));
    paths.insert(
        "application".to_owned(),
        fixture.base.path().join("no-application"),
    );
    let module = InkscapeModule::from_engine(
        "puredata",
        cli("puredata"),
        paths,
        Limits::default(),
        Vec::new(),
        Arc::new(HubWorkFiles),
    )
    .with_sandbox(Arc::new(Sandbox::new(BINARY.into())));
    match module.execute("pass\n", 30, &fixture.work) {
        Err(libremodular_mcp::modules::ModuleError::Unavailable(reason)) => {
            assert!(reason.contains("no-application"), "{reason}");
        }
        other => panic!("the script ran: {other:?}"),
    }
    assert!(!module.health().connected);
}
