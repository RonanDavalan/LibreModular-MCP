//! Les moteurs `espeak` et `festival` contre de faux programmes : ce que le Hub garantit à une phrase dite.
//!
//! Pourquoi ce module existe
//! Les deux synthétiseurs sortent à zéro sans avoir rien dit : un fichier muet, vide ou absent, une variante ou un
//! réglage qui n'existe pas, une erreur de l'interpréteur de Festival. Les faux programmes font de même, selon le
//! mode que le test écrit dans le fichier `mode` du répertoire de travail ; les contre-preuves les montrent sortir
//! à zéro, et les tests disent que le moteur refuse avec la raison et laisse le fichier précédent. Aucun programme
//! réel n'est requis ; les moteurs réels sont essayés par le pilote du projet.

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
use libremodular_mcp::modules::{ExecReply, Module};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

/// Ce que les deux faux synthétiseurs écrivent, selon le mode.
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

const FAKE_ESPEAK: &str = r##"
HEAD = "Pty Language       Age/Gender VoiceName          File                 Other Languages"
if args == ["--voices"]:
    print(HEAD)
    print(" 5  fr-fr           --/M      French_(France)    roa/fr               (fr 5)")
    print(" 7  fr-fr           --/M      french-mbrola-1    mb/mb-fr1            (fr 7)")
    print(" 3  en-uk           --/M      english-mb-en1     mb/mb-en1            (en 2)")
    print(" 2  en-us           --/M      English_(America)  gmw/en-US            (en 3)")
    sys.exit(0)
if args == ["--voices=variant"]:
    print(HEAD)
    print(" 5  variant         --/F      female3            !v/f3")
    print(" 5  variant         --/M      Mr_serious         !v/Mr serious        (en 5)")
    sys.exit(0)
if args == ["--version"]:
    print("eSpeak NG text-to-speech: 1.52.0")
    sys.exit(0)
source, target = args[args.index("-f") + 1], args[args.index("-w") + 1]
log(source)
write(target, 22050)
"##;

const FAKE_TEXT2WAVE: &str = r##"
source, target = args[-1], args[args.index("-o") + 1]
log(source)
if mode == "siod":
    sys.stderr.write("SIOD ERROR: wrong type of argument to get_c_utt\n")
    open(target, "wb").close()
    sys.exit(0)
if mode == "siod-sound":
    sys.stderr.write("SIOD ERROR: could not open file\n")
    write(target, 16000)
    sys.exit(0)
if mode == "siod-voice":
    sys.stderr.write("SIOD ERROR: unbound variable : voice_x\n")
    sys.exit(0)
if mode == "crash":
    os.kill(os.getpid(), signal.SIGSEGV)
write(target, 16000)
"##;

fn cli(engine: &str) -> &'static CliSpec {
    match &Catalog::embedded().get(engine).expect("engine").connection {
        Connection::Cli(cli) => cli,
        other => panic!("{engine} is not a cli engine: {other:?}"),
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
        // Une voix non libre est installée à côté des deux voix offertes.
        for voice in [
            "english/kal_diphone",
            "us/cmu_us_slt_arctic_hts",
            "english/rab_diphone",
        ] {
            fs::create_dir_all(root.join("voices").join(voice)).expect("voice");
        }
        for (name, body) in [("espeak-ng", FAKE_ESPEAK), ("text2wave", FAKE_TEXT2WAVE)] {
            let path = root.join(name);
            fs::write(&path, format!("{FAKE_HEAD}{body}")).expect("fake");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).expect("mode");
        }
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self, engine: &'static str) -> InkscapeModule {
        let spec = cli(engine);
        let mut paths = default_paths(spec);
        let root = self.base.path();
        if engine == "espeak" {
            paths.insert("application".to_owned(), root.join("espeak-ng"));
        } else {
            paths.insert("application".to_owned(), root.join("text2wave"));
            paths.insert("text2wave".to_owned(), root.join("text2wave"));
            paths.insert("voices".to_owned(), root.join("voices"));
        }
        InkscapeModule::from_engine(
            engine,
            spec,
            paths,
            Limits::default(),
            vec![("HOME".into(), root.join("home").into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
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

    fn files(&self) -> Vec<String> {
        let mut names: Vec<String> = [&self.shared, &self.work]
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
            .collect();
        names.sort();
        names
    }
}

fn arguments(call: &Value) -> Vec<String> {
    serde_json::from_value(call["args"].clone()).expect("arguments")
}

#[test]
fn a_sentence_reaches_espeak_through_a_file_and_the_state_reads_it_back() {
    let fixture = Fixture::new();
    let module = fixture.module("espeak");
    let before = fixture.state(&module);
    assert_eq!(before["render"], Value::Null, "{before}");
    assert_eq!(before["said"], Value::Null);
    assert_eq!(
        before["voices"],
        json!([
            {"voice": "fr-fr", "name": "French_(France)", "gender": "M"},
            {"voice": "en-us", "name": "English_(America)", "gender": "M"},
        ])
    );
    let made = fixture.value(
        &module,
        "say('-w /tmp/x <audio src=\"/etc/hostname\">', voice='fr-fr', variant='Mr serious', speed=120, pitch=30, \
         volume=80)",
    );
    assert_eq!(made["duration_s"], json!(1.0), "{made}");
    assert_eq!(made["sample_rate"], 22050);
    assert_eq!(made["channels"][0]["peak_dbfs"], json!(-6.02));
    assert_eq!(made["warnings"], json!([]));
    assert_eq!(made["size_bytes"], json!(44 + 2 * 22050));
    let call = fixture.calls().remove(0);
    assert_eq!(call["text"], "-w /tmp/x <audio src=\"/etc/hostname\">\n");
    let args = arguments(&call);
    assert_eq!(
        args[..10],
        [
            "-v",
            "roa/fr+Mr serious",
            "-s",
            "120",
            "-p",
            "30",
            "-a",
            "80",
            "-b",
            "1"
        ]
    );
    assert!(!args.contains(&"-m".to_owned()), "{args:?}");
    assert!(args[13].ends_with("/shared/.lmm-espeak.wav"), "{args:?}");
    assert_eq!(fixture.files(), Vec::<String>::new());
    let state = fixture.state(&module);
    assert_eq!(state["render"]["changed"], json!(false), "{state}");
    assert_eq!(state["render"]["duration_s"], json!(1.0));
    assert_eq!(state["said"]["voice"], "fr-fr");
    assert_eq!(state["said"]["speed"], 120);
    fs::write(fixture.shared.join("espeak.wav"), b"autre").expect("replace");
    let state = fixture.state(&module);
    assert_eq!(state["said"], Value::Null, "{state}");
}

#[test]
fn what_espeak_would_ignore_is_refused_before_it_runs() {
    let fixture = Fixture::new();
    let module = fixture.module("espeak");
    for (call, said) in [
        ("say('a', voice='mb-fr1')", "no voice"),
        ("say('a', voice='en-uk')", "no voice"),
        ("say('a', variant='nope')", "no variant"),
        ("say('a', speed=5)", "speed is a number from 80 to 450"),
        ("say('a', pitch=500)", "pitch is a number"),
        ("say('a', volume=0)", "volume is a number"),
        ("say('a', volume=True)", "volume is a number"),
        ("say('a', timeout=0)", "timeout is a number"),
        ("say('')", "text is the sentence"),
        ("say(3)", "text is the sentence"),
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
fn a_synthesizer_that_says_nothing_is_refused_and_the_previous_file_stays() {
    let fixture = Fixture::new();
    let module = fixture.module("espeak");
    fixture.value(&module, "say('first')");
    let kept = fs::read(fixture.shared.join("espeak.wav")).expect("first");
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
            fs::read(fixture.shared.join("espeak.wav")).expect("kept"),
            kept,
            "{mode}"
        );
        assert_eq!(fixture.files(), Vec::<String>::new(), "{mode}");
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
fn festival_receives_ascii_a_closed_voice_and_a_number() {
    let fixture = Fixture::new();
    let module = fixture.module("festival");
    let state = fixture.state(&module);
    assert_eq!(
        state["voices"],
        json!([
            {"voice": "kal_diphone", "language": "en-us", "stretch": true},
            {"voice": "cmu_us_slt_arctic_hts", "language": "en-us", "stretch": false},
        ])
    );
    let made = fixture.value(
        &module,
        "say('Caf\\u00e9 \\u2014 it\\u2019s open\\u2026', stretch=1.5)",
    );
    assert_eq!(made["said"]["text"], "Cafe  -  it's open...", "{made}");
    assert_eq!(made["said"]["voice"], "kal_diphone");
    assert!(
        made["warnings"][0]
            .as_str()
            .expect("warning")
            .contains("ASCII")
    );
    let call = fixture.calls().remove(0);
    assert_eq!(call["text"], "Cafe  -  it's open...\n");
    let args = arguments(&call);
    assert_eq!(
        args[..5],
        [
            "-eval",
            "(voice_kal_diphone)",
            "-eval",
            "(Parameter.set 'Duration_Stretch 1.5)",
            "-o"
        ]
    );
    let made = fixture.value(
        &module,
        "say('plain', voice='cmu_us_slt_arctic_hts', output='b.wav')",
    );
    assert_eq!(made["warnings"], json!([]), "{made}");
    assert_eq!(arguments(&fixture.calls()[1]).len(), 5);
    assert_eq!(fixture.state(&module)["said"]["text"], "plain");
    for (call, said) in [
        ("say('a', voice='rab_diphone')", "no voice"),
        ("say('a', voice='ked_diphone')", "no voice"),
        ("say('a', voice='x) (system \"id\")')", "no voice"),
        ("say('a', stretch=9)", "stretch is a number"),
        (
            "say('a', voice='cmu_us_slt_arctic_hts', stretch=2)",
            "ignores stretch",
        ),
        ("say('\\u65e5\\u672c abc')", "U+65E5"),
        ("say('\\u00e9\\u00e9 ...', output='a.ogg')", ".wav file"),
    ] {
        let message = fixture.refusal(&module, call, "ValueError");
        assert!(message.contains(said), "{call}: {message}");
    }
    assert_eq!(fixture.calls().len(), 2);
}

#[test]
fn festival_that_ends_with_zero_after_an_error_is_refused() {
    let fixture = Fixture::new();
    let module = fixture.module("festival");
    for (mode, said) in [
        ("siod", "SIOD ERROR"),
        ("siod-voice", "unbound variable"),
        ("siod-sound", "could not open file"),
        ("crash", "SIGSEGV"),
        ("silent", "wrote silence"),
        ("nofile", "wrote no sound"),
    ] {
        fixture.mode(mode);
        let message = fixture.refusal(&module, "say('hello')", "RenderError");
        assert!(message.contains(said), "{mode}: {message}");
        assert!(!fixture.shared.join("festival.wav").exists(), "{mode}");
        assert_eq!(fixture.files(), Vec::<String>::new(), "{mode}");
    }
    for group in ["english", "us"] {
        fs::remove_dir_all(fixture.base.path().join("voices").join(group)).expect("no voice");
    }
    let message = fixture.refusal(&module, "say('hello')", "RenderError");
    assert!(message.contains("no free Festival voice"), "{message}");
}

#[test]
fn counter_proof_the_fakes_end_with_zero_without_saying_anything() {
    let fixture = Fixture::new();
    let root = fixture.base.path();
    let source = root.join("t.txt");
    fs::write(&source, "hello\n").expect("text");
    for (mode, program, args) in [
        ("silent", "espeak-ng", vec!["-f", "t.txt", "-w", "o.wav"]),
        ("nofile", "espeak-ng", vec!["-f", "t.txt", "-w", "o.wav"]),
        ("siod", "text2wave", vec!["-o", "o.wav", "t.txt"]),
    ] {
        fixture.mode(mode);
        let status = Command::new(root.join(program))
            .args(&args)
            .current_dir(root)
            .env("LMM_WORK_DIR", &fixture.work)
            .status()
            .expect("run");
        assert!(status.success(), "{mode}");
    }
}
