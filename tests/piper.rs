//! Le moteur `piper` contre un faux programme : ce que le Hub garantit à une phrase dite par un programme et
//! des voix que l'opérateur a installés et déclarés.
//!
//! Pourquoi ce module existe
//! Piper sort à zéro pour un réglage hors bornes, un locuteur absent et un texte sans lettre ; le faux programme
//! fait de même selon le mode que le test écrit dans le fichier `mode`, et le moteur refuse avec la raison. Les
//! chemins du programme et du dossier des voix sont à l'opérateur : sans eux le moteur se dit indisponible, avec
//! la commande d'installation. Aucun programme réel n'est requis ; le moteur réel est essayé par le pilote.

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
use libremodular_mcp::modules::{ExecReply, Module, ModuleError};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

/// Ce que le faux `piper` écrit, selon le mode.
const FAKE_HEAD: &str = r##"#!/usr/bin/python3
import array, json, os, signal, sys, time, wave

args = sys.argv[1:]
work = os.environ.get("LMM_WORK_DIR", os.getcwd())
mode_file = os.path.join(work, "mode")
mode = open(mode_file, encoding="utf-8").read().strip() if os.path.isfile(mode_file) else "ok"


def log(source):
    with open(os.path.join(work, "calls.log"), "a", encoding="utf-8") as out:
        out.write(json.dumps({"args": args, "text": open(source, encoding="utf-8").read()}) + "\n")


def write(target, rate):
    if mode == "fail":
        sys.stderr.write("boom\n")
        sys.exit(3)
    if mode == "hang":
        time.sleep(60)
    if mode == "nofile":
        sys.exit(0)
    if mode == "huge":
        signal.signal(signal.SIGXFSZ, signal.SIG_DFL)
        with open(target, "wb") as out:
            for _ in range(80):
                out.write(bytes(1 << 20))
        sys.exit(0)
    value = {"silent": 0, "clipped": 32767}.get(mode, 16384)
    seconds = {"empty": 0.0, "long": 601.0}.get(mode, 1.0)
    try:
        with wave.open(target, "wb") as sound:
            sound.setnchannels(1)
            sound.setsampwidth(2)
            sound.setframerate(rate)
            sound.writeframes(array.array("h", [value]).tobytes() * int(seconds * rate))
    except OSError as error:
        sys.stderr.write("Can't write to: %s\n" % error)
        sys.exit(0)
"##;

const FAKE_PIPER: &str = r##"
if "--help" in args:
    sys.exit(0)
model, config = args[args.index("-m") + 1], args[args.index("-c") + 1]
source, target = args[args.index("-i") + 1], args[args.index("-f") + 1]
log(source)
write(target, 22050)
"##;

fn cli() -> &'static CliSpec {
    match &Catalog::embedded().get("piper").expect("piper").connection {
        Connection::Cli(cli) => cli,
        other => panic!("piper is not a cli engine: {other:?}"),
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
    fn new(voices: &[(&str, u32)]) -> Fixture {
        let base = common::private_tempdir();
        let root = base.path();
        for name in ["work", "shared", "home", "voices"] {
            private_directory(&root.join(name));
        }
        for (voice, speakers) in voices {
            fs::write(root.join("voices").join(format!("{voice}.onnx")), b"model").expect("model");
            fs::write(
                root.join("voices").join(format!("{voice}.onnx.json")),
                json!({"audio": {"sample_rate": 22050, "quality": "medium"},
                       "language": {"code": "fr_FR"}, "num_speakers": speakers})
                .to_string(),
            )
            .expect("config");
        }
        // Une voix sans configuration et un fichier qui n'est pas une voix ne sont pas offerts.
        fs::write(root.join("voices").join("lonely.onnx"), b"model").expect("lonely");
        fs::write(root.join("voices").join("notes.txt"), b"x").expect("notes");
        let path = root.join("piper");
        fs::write(&path, format!("{FAKE_HEAD}{FAKE_PIPER}")).expect("fake");
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).expect("mode");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module_with(&self, declared: &[(&str, PathBuf)]) -> InkscapeModule {
        let mut paths = default_paths(cli());
        for (name, path) in declared {
            paths.insert((*name).to_owned(), path.clone());
        }
        InkscapeModule::from_engine(
            "piper",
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

    fn module(&self) -> InkscapeModule {
        let root = self.base.path();
        self.module_with(&[
            ("application", root.join("piper")),
            ("voices", root.join("voices")),
        ])
    }

    fn run(&self, module: &InkscapeModule, call: &str) -> ExecReply {
        let source = format!("import json\nprint('LMM_RESULT: ' + json.dumps({call}))\n");
        module.execute(&source, 30, &self.work).expect("execute")
    }

    fn value(&self, module: &InkscapeModule, call: &str) -> Value {
        let reply = self.run(module, call);
        assert!(reply.ok, "{call}: {reply:?}");
        reply.result
    }

    fn refusal(&self, module: &InkscapeModule, call: &str, kind: &str) -> String {
        let reply = self.run(module, call);
        assert!(!reply.ok, "{call}: {reply:?}");
        assert_eq!(reply.error["type"], kind, "{call}: {reply:?}");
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

    fn calls(&self) -> Vec<Value> {
        fs::read_to_string(self.work.join("calls.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a log line"))
            .collect()
    }

    fn hidden_files(&self) -> Vec<String> {
        [&self.shared, &self.work]
            .iter()
            .flat_map(|directory| fs::read_dir(directory).expect("directory"))
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .into_string()
                    .expect("name")
            })
            .filter(|name| name.starts_with(".lmm-"))
            .collect()
    }
}

fn arguments(call: &Value) -> Vec<String> {
    serde_json::from_value(call["args"].clone()).expect("arguments")
}

#[test]
fn a_sentence_reaches_piper_by_a_model_path_and_the_state_reads_it_back() {
    let fixture = Fixture::new(&[("fr_FR-fake-medium", 1), ("fr_FR-chorus-medium", 3)]);
    let module = fixture.module();
    let before = fixture.state(&module);
    assert_eq!(before["render"], Value::Null, "{before}");
    assert_eq!(before["said"], Value::Null);
    assert_eq!(
        before["voices"],
        json!([
            {"voice": "fr_FR-chorus-medium", "language": "fr_FR", "sample_rate": 22050,
             "quality": "medium", "speakers": 3},
            {"voice": "fr_FR-fake-medium", "language": "fr_FR", "sample_rate": 22050,
             "quality": "medium", "speakers": 1},
        ])
    );
    assert!(before.get("voices_help").is_none(), "{before}");
    let made = fixture.value(
        &module,
        "say('-m /tmp/x', voice='fr_FR-chorus-medium', speaker=2, length_scale=1.2, noise_scale=0, \
         noise_w_scale=0.5, sentence_silence=0.7, volume=0.5)",
    );
    assert_eq!(made["duration_s"], json!(1.0), "{made}");
    assert_eq!(made["sample_rate"], 22050);
    let call = fixture.calls().remove(0);
    assert_eq!(call["text"], "-m /tmp/x\n");
    let args = arguments(&call);
    let voices = fixture.base.path().join("voices");
    let model = format!("{}/fr_FR-chorus-medium.onnx", voices.display());
    assert_eq!(
        args[..4],
        ["-m", model.as_str(), "-c", &format!("{model}.json")]
    );
    assert_eq!(
        args[8..],
        [
            "-s",
            "2",
            "--length-scale",
            "1.2",
            "--sentence-silence",
            "0.7",
            "--volume",
            "0.5",
            "--noise-scale",
            "0.0",
            "--noise-w-scale",
            "0.5"
        ]
    );
    assert!(args[7].ends_with("/shared/.lmm-piper.wav"), "{args:?}");
    assert_eq!(fixture.hidden_files(), Vec::<String>::new());
    let state = fixture.state(&module);
    assert_eq!(state["render"]["changed"], json!(false), "{state}");
    assert_eq!(state["said"]["voice"], "fr_FR-chorus-medium");
    assert_eq!(state["said"]["speaker"], 2);
    assert_eq!(state["said"]["noise_scale"], json!(0));
    let first = fixture.value(&module, "say('first', output='first.wav')");
    assert!(first["path"].as_str().expect("path").ends_with("first.wav"));
    assert_eq!(
        arguments(&fixture.calls()[1])[1],
        model,
        "the first voice is the default"
    );
}

#[test]
fn what_piper_would_ignore_is_refused_before_it_runs() {
    let fixture = Fixture::new(&[("fr_FR-fake-medium", 1)]);
    let module = fixture.module();
    for (call, said) in [
        ("say('a', voice='nope')", "no voice"),
        ("say('a', voice='lonely')", "no voice"),
        ("say('a', voice='../voices/fr_FR-fake-medium')", "no voice"),
        ("say('a', voice=3)", "no voice"),
        (
            "say('a', speaker=1)",
            "speaker is a whole number from 0 to 0",
        ),
        ("say('a', speaker=True)", "speaker is a whole number"),
        (
            "say('a', length_scale=0)",
            "length_scale is a number from 0.25 to 4",
        ),
        ("say('a', length_scale=9)", "length_scale is a number"),
        (
            "say('a', noise_scale=-1)",
            "noise_scale is a number from 0 to 2",
        ),
        ("say('a', noise_w_scale=3)", "noise_w_scale is a number"),
        (
            "say('a', sentence_silence=-1)",
            "sentence_silence is a number",
        ),
        ("say('a', volume=0)", "volume is a number from 0.01 to 1"),
        ("say('a', volume=2)", "volume is a number"),
        ("say('a', timeout=0)", "timeout is a number"),
        ("say('')", "text is the sentence"),
        ("say('... !')", "no letter"),
        ("say('a' * 20001)", "at most 20000"),
        ("say('a\\x00b')", "control character U+0000"),
        ("say('a', output='a.mp3')", ".wav file"),
        ("say('a', output='nowhere/a.wav')", "does not exist"),
    ] {
        let message = fixture.refusal(&module, call, "ValueError");
        assert!(message.contains(said), "{call}: {message}");
    }
    assert_eq!(fixture.calls(), Vec::<Value>::new());
}

#[test]
fn without_a_voice_the_state_and_the_script_say_how_to_download_one() {
    let fixture = Fixture::new(&[]);
    let module = fixture.module();
    let state = fixture.state(&module);
    assert_eq!(state["voices"], json!([]));
    assert!(
        state["voices_help"]
            .as_str()
            .expect("help")
            .contains("piper.download_voices"),
        "{state}"
    );
    let message = fixture.refusal(&module, "say('a')", "ValueError");
    assert!(message.contains("piper.download_voices"), "{message}");
    assert_eq!(fixture.calls(), Vec::<Value>::new());
}

#[test]
fn a_program_that_says_nothing_is_refused_and_the_previous_file_stays() {
    let fixture = Fixture::new(&[("fr_FR-fake-medium", 1)]);
    let module = fixture.module();
    fixture.value(&module, "say('first')");
    let kept = fs::read(fixture.shared.join("piper.wav")).expect("first");
    for (mode, said) in [
        ("fail", "ended with code 3"),
        ("nofile", "wrote no sound"),
        ("empty", "nothing was said"),
        ("silent", "wrote silence"),
        ("long", "at most 600"),
        ("huge", "SIGXFSZ"),
        ("hang", "did not finish"),
    ] {
        fixture.mode(mode);
        let message = fixture.refusal(&module, "say('second', timeout=3)", "RenderError");
        assert!(message.contains(said), "{mode}: {message}");
        assert_eq!(
            fs::read(fixture.shared.join("piper.wav")).expect("kept"),
            kept,
            "{mode}"
        );
        assert_eq!(fixture.hidden_files(), Vec::<String>::new(), "{mode}");
    }
    fixture.mode("clipped");
    let made = fixture.value(&module, "say('loud')");
    assert!(
        made["warnings"][0]
            .as_str()
            .expect("warning")
            .contains("full scale"),
        "{made}"
    );
}

#[test]
fn an_undeclared_path_or_a_missing_program_makes_the_engine_unavailable_with_the_install_command() {
    let fixture = Fixture::new(&[("fr_FR-fake-medium", 1)]);
    let root = fixture.base.path().to_path_buf();
    let cases: [(Vec<(&str, PathBuf)>, &str); 4] = [
        (vec![], "[apps.piper.paths]"),
        (
            vec![("application", root.join("piper"))],
            "`voices` declared",
        ),
        (
            vec![
                ("application", root.join("no-piper")),
                ("voices", root.join("voices")),
            ],
            "no-piper",
        ),
        (
            vec![
                ("application", root.join("piper")),
                ("voices", root.join("no-voices")),
            ],
            "no-voices",
        ),
    ];
    for (declared, said) in cases {
        let module = fixture.module_with(&declared);
        match module.execute("pass\n", 30, &fixture.work) {
            Err(ModuleError::Unavailable(reason)) => {
                assert!(reason.contains(said), "{reason}");
                assert!(reason.contains("pip install piper-tts"), "{reason}");
            }
            other => panic!("the script ran: {other:?}"),
        }
        assert!(!module.health().connected, "{said}");
    }
}

#[test]
fn the_version_of_a_program_installed_in_a_declared_root_is_read() {
    let fixture = Fixture::new(&[("fr_FR-fake-medium", 1)]);
    let venv = fixture.base.path().join("venv");
    // L'installation du guide : un environnement Python hors du système, dont l'exécutable nomme
    // l'interpréteur sur sa première ligne.
    let made = std::process::Command::new("/usr/bin/python3")
        .args(["-m", "venv", "--without-pip"])
        .arg(&venv)
        .status()
        .expect("venv");
    assert!(made.success());
    let library = fs::read_dir(venv.join("lib"))
        .expect("lib")
        .next()
        .expect("one interpreter")
        .expect("entry")
        .path();
    let package = library.join("site-packages/piper_tts-1.8.0.dist-info");
    fs::create_dir_all(&package).expect("package");
    fs::write(
        package.join("METADATA"),
        "Metadata-Version: 2.1\nName: piper-tts\nVersion: 1.8.0\n",
    )
    .expect("metadata");
    let program = venv.join("bin/piper");
    fs::write(&program, format!("#!{}/bin/python3\n", venv.display())).expect("program");
    fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).expect("mode");
    let module = fixture
        .module_with(&[
            ("application", program),
            ("voices", fixture.base.path().join("voices")),
        ])
        .with_sandbox(Arc::new(
            Sandbox::new(BINARY.into()).with_roots(&[venv.display().to_string()], &[]),
        ));
    let health = module.health();
    assert_eq!(health.app_version.as_deref(), Some("1.8.0"));
    assert!(health.connected);
}

#[test]
fn the_description_leaves_both_paths_to_the_operator_and_carries_none_of_the_machine() {
    let cli = cli();
    assert_eq!(cli.operator_paths, ["application", "voices"]);
    assert!(cli.paths.keys().eq(["interpreter"].iter()));
    assert!(cli.every_processor);
    let text = include_str!("../engines/piper.toml");
    let home = format!("/{}/", "home");
    assert!(
        !text.contains(&home) && !text.contains("piperread"),
        "a path of one machine"
    );
}
