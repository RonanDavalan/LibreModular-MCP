//! Le moteur `fluidsynth` contre un faux `fluidsynth` : ce que le Hub garantit à une mélodie rendue en son.
//!
//! Pourquoi ce module existe
//! `fluidsynth` sort à zéro et écrit un WAV muet, ou le rendu d'une autre banque, quand la banque manque,
//! quand le fichier MIDI est illisible, quand il n'a aucune note, quand la sortie n'est pas inscriptible ou
//! quand la banque n'a pas l'instrument demandé ; sans fichier MIDI il sort à 255 : un script recevrait un
//! succès pour du silence. Le faux programme se conduit comme lui, selon le mode que le test écrit dans le
//! fichier `mode` du répertoire de travail, et chaque test dit que le rendu est refusé avec sa raison.
//! FluidSynth n'est pas requis ; le moteur réel est essayé par le pilote du projet.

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

/// Le faux `fluidsynth` : il note son lancement, lit la durée de la partition dans le fichier MIDI (le temps
/// de la dernière fin de note, avec le tempo du fichier) puis se conduit selon le mode du fichier `mode`, avec
/// les lignes que le vrai programme écrit. Le mode `audible` rend un sinus, deux secondes plus long que la
/// dernière note comme le vrai ; les autres reproduisent les échecs que `fluidsynth` ne dit pas par son code.
const FAKE_FLUIDSYNTH: &str = r##"#!/usr/bin/python3
import array, json, math, os, sys, time, wave

args = sys.argv[1:]
with open("calls.log", "a", encoding="utf-8") as log:
    log.write(json.dumps({"args": args}) + "\n")
out = args[args.index("-F") + 1]
rate = int(args[args.index("-r") + 1])
gain = float(args[args.index("-g") + 1])
midi = args[-1]
mode = open("mode", encoding="utf-8").read().strip() if os.path.isfile("mode") else "audible"


def vlq(data, position):
    value = 0
    while True:
        byte = data[position]
        position += 1
        value = (value << 7) | (byte & 0x7F)
        if not byte & 0x80:
            return value, position


def score_seconds(path):
    data = open(path, "rb").read()
    if data[:4] != b"MThd":
        return 0.0
    division = int.from_bytes(data[12:14], "big")
    position, seconds, micro, last = 22, 0.0, 500000, 0.0
    while position < len(data):
        delta, position = vlq(data, position)
        seconds += delta * micro / division / 1e6
        status = data[position]
        position += 1
        if status == 0xFF:
            kind = data[position]
            size, position = vlq(data, position + 1)
            if kind == 0x51:
                micro = int.from_bytes(data[position:position + size], "big")
            position += size
            if kind == 0x2F:
                break
        else:
            position += 1 if status & 0xF0 in (0xC0, 0xD0) else 2
            if status & 0xF0 == 0x80:
                last = seconds
    return last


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


def audible(seconds=None):
    length = score_seconds(midi) + 2.0 if seconds is None else seconds
    say("Rendering audio to file '%s'.." % out)
    write(round(length * rate), min(32767, int(16384 * gain / 0.2)))


if mode == "audible":
    audible()
elif mode == "silent":
    say("Rendering audio to file '%s'.." % out)
    write(round((score_seconds(midi) + 2.0) * rate), 0)
elif mode == "bank":
    say("fluidsynth: error: fluid_is_soundfont(): fopen() failed: 'File does not exist.'")
    audible()
elif mode == "warning":
    say("fluidsynth: warning: Instrument not found on channel 0 [bank=8 prog=0], substituted [bank=0 prog=0]")
    audible()
elif mode == "unplayed":
    say(*("fluidsynth: warning: No preset found on channel %d [bank=%d prog=0]" % (channel, 128 if channel == 9 else 0)
          for channel in range(16)))
    audible()
elif mode == "unfound":
    say("fluidsynth: warning: No preset found on channel 0 [bank=0 prog=24]")
    audible()
elif mode == "broken":
    say("Rendering audio to file '%s'.." % out)
    write(64, 0)
elif mode == "denied":
    say("fluidsynth: error: Failed to open audio file '%s' for writing" % out)
elif mode == "nofile":
    say("Rendering audio to file '%s'.." % out)
elif mode == "nomidi":
    say("fluidsynth: error: fluid_is_soundfont(): fopen() failed: 'File does not exist.'", "No midi file specified!")
    sys.exit(255)
elif mode == "short":
    audible(1.0)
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

/// Une banque SoundFont réduite à ce que le moteur en lit : `RIFF`, `sfbk`, la liste `pdta` et son bloc
/// `phdr` de 38 octets par instrument, suivi de la fin de liste.
fn soundfont(presets: &[(u16, u16, &str)]) -> Vec<u8> {
    let mut phdr = Vec::new();
    for (bank, program, name) in presets.iter().chain(&[(0, 0, "EOP")]) {
        let mut entry = [0u8; 38];
        entry[..name.len()].copy_from_slice(name.as_bytes());
        entry[20..22].copy_from_slice(&program.to_le_bytes());
        entry[22..24].copy_from_slice(&bank.to_le_bytes());
        phdr.extend_from_slice(&entry);
    }
    let mut list = b"pdta".to_vec();
    list.extend_from_slice(b"phdr");
    list.extend_from_slice(&u32::try_from(phdr.len()).expect("size").to_le_bytes());
    list.extend_from_slice(&phdr);
    let mut body = b"sfbk".to_vec();
    body.extend_from_slice(b"LIST");
    body.extend_from_slice(&u32::try_from(list.len()).expect("size").to_le_bytes());
    body.extend_from_slice(&list);
    let mut file = b"RIFF".to_vec();
    file.extend_from_slice(&u32::try_from(body.len()).expect("size").to_le_bytes());
    file.extend_from_slice(&body);
    file
}

const BANK: [(u16, u16, &str); 6] = [
    (0, 0, "Fake Piano"),
    (0, 24, "Fake Nylon Guitar"),
    (0, 40, "Fake Violin"),
    (8, 24, "Fake Ukulele"),
    (128, 0, "Fake Standard Kit"),
    (128, 25, "Fake TR-808 Kit"),
];

/// Ce que le moteur voit de FluidSynth sur la machine d'essai : un faux programme et une banque factice.
struct Fixture {
    base: tempfile::TempDir,
    work: PathBuf,
    shared: PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let base = common::private_tempdir();
        let root = base.path();
        for name in ["work", "shared", "home", "bank"] {
            private_directory(&root.join(name));
        }
        fs::write(root.join("fluidsynth"), FAKE_FLUIDSYNTH).expect("fake fluidsynth");
        fs::set_permissions(root.join("fluidsynth"), fs::Permissions::from_mode(0o700))
            .expect("mode");
        fs::write(root.join("bank/default-GM.sf2"), soundfont(&BANK)).expect("bank");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn default_bank(&self) -> PathBuf {
        self.base.path().join("bank/default-GM.sf2")
    }

    fn module(&self) -> InkscapeModule {
        let mut paths = default_paths(cli("fluidsynth"));
        paths.insert(
            "application".to_owned(),
            self.base.path().join("fluidsynth"),
        );
        paths.insert("soundfont".to_owned(), self.default_bank());
        let home = self.base.path().join("home");
        InkscapeModule::from_engine(
            "fluidsynth",
            cli("fluidsynth"),
            paths,
            Limits::default(),
            vec![("HOME".into(), home.into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
    }

    /// Le mode du faux programme pour les lancements qui suivent.
    fn mode(&self, mode: &str) {
        fs::write(self.work.join("mode"), mode).expect("mode");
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
        self.shared.join("fluidsynth.wav")
    }
}

/// Huit notes d'une guitare, à 120, une par temps : quatre secondes de notes.
const TUNE: &str = "score = Score(bpm=120)\nscore.program(0, 24)\n\
    for beat, pitch in enumerate((60, 62, 64, 65, 67, 69, 71, 72)):\n    score.note(0, pitch, beat, 1)\nscore.save()\n";

/// Le script qui exécute `before`, puis écrit en résultat la valeur de `call`.
fn script(before: &str, call: &str) -> String {
    format!("import json\n{before}print('LMM_RESULT: ' + json.dumps({call}))\n")
}

/// Le numéro de la ligne de l'appel d'un script fait par [`script`].
fn call_line(before: &str) -> usize {
    2 + before.lines().count()
}

fn run(fixture: &Fixture, module: &InkscapeModule, source: &str) -> ExecReply {
    module.execute(source, 30, &fixture.work).expect("execute")
}

fn rendered_with(fixture: &Fixture, module: &InkscapeModule) -> Value {
    let reply = run(fixture, module, &script(TUNE, "render()"));
    assert!(reply.ok, "{reply:?}");
    reply.result
}

fn strings(value: &Value) -> Vec<String> {
    serde_json::from_value(value.clone()).expect("strings")
}

fn message(reply: &ExecReply) -> String {
    reply.error["message"].as_str().expect("message").to_owned()
}

#[test]
fn a_tune_is_rendered_to_the_exchange_directory_and_measured() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let measure = rendered_with(&fixture, &module);
    // Quatre secondes de notes, et deux secondes que le son met à s'éteindre.
    assert_eq!(measure["duration_s"], json!(6.0), "{measure}");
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
    assert_eq!(&args[0..2], ["-ni", "-F"]);
    assert!(args[2].ends_with("/shared/.lmm-fluidsynth.wav"), "{args:?}");
    assert_eq!(
        &args[3..11],
        ["-T", "wav", "-O", "s16", "-r", "44100", "-g", "0.2"]
    );
    assert_eq!(args[11], fixture.default_bank().to_str().expect("path"));
    assert!(args[12].ends_with("/current.mid"), "{args:?}");
    assert_eq!(args.len(), 13);
    // Le rendu est écrit sous un nom caché puis renommé : rien ne reste de ce nom.
    assert!(!fixture.shared.join(".lmm-fluidsynth.wav").exists());
    assert!(fixture.rendered().is_file());
}

#[test]
fn the_soundfont_the_gain_and_the_rate_reach_fluidsynth_and_the_file() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let other = fixture.work.join("other.sf2");
    fs::write(&other, soundfont(&[(0, 24, "Other Guitar")])).expect("bank");
    let call = format!(
        "render(soundfont={:?}, gain=0.1, rate=48000)",
        other.to_str().expect("path")
    );
    let reply = run(&fixture, &module, &script(TUNE, &call));
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.result["sample_rate"], 48000);
    assert_eq!(
        reply.result["channels"][0]["peak_dbfs"],
        json!(-12.04),
        "the gain reached the program"
    );
    let args = strings(&fixture.launches()[0]["args"]);
    assert_eq!(
        &args[8..12],
        ["48000", "-g", "0.1", other.to_str().expect("path")]
    );
}

#[test]
fn a_wrong_parameter_is_refused_before_fluidsynth_runs() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    for wrong in [
        "gain=0",
        "gain=-1",
        "gain=10.5",
        "gain=True",
        "gain='loud'",
        "gain=float('nan')",
        "gain=float('inf')",
        "rate=7999",
        "rate=96001",
        "rate=True",
        "rate=44100.0",
        "soundfont=3",
        "soundfont=''",
    ] {
        let reply = run(
            &fixture,
            &module,
            &script(TUNE, &format!("render({wrong})")),
        );
        assert_eq!(reply.error["type"], "RenderError", "{wrong}: {reply:?}");
    }
    assert_eq!(
        fixture.launches().len(),
        1,
        "fluidsynth was run for a wrong value"
    );
}

/// Les modes où `fluidsynth` sort à zéro sans rien dire de ce qui manque, d'après les mesures du poste.
const SILENT_MODES: [&str; 5] = ["silent", "bank", "warning", "broken", "denied"];

/// La contre-preuve de la liste : lancé directement, le faux programme sort à zéro et ne dit rien par son code
/// (un fichier muet, un rendu de la banque par défaut, une substitution d'instrument, un fichier de 64
/// échantillons ou aucun fichier) ; sans fichier MIDI il sort à 255 ; un rendu sans fin ne finit pas.
#[test]
fn counter_proof_fluidsynth_ends_with_code_0_and_writes_nothing_right_for_each_input_that_cannot_play()
 {
    let fixture = Fixture::new();
    let folder = fixture.base.path().join("direct");
    private_directory(&folder);
    let midi = folder.join("tune.mid");
    // Une partition d'une note, comme `Score` l'écrit : tempo, note, fin de piste.
    fs::write(
        &midi,
        b"MThd\x00\x00\x00\x06\x00\x00\x00\x01\x01\xe0MTrk\x00\x00\x00\x14\
          \x00\xff\x51\x03\x07\xa1\x20\x00\x90\x3c\x60\x83\x60\x80\x3c\x00\x00\xff\x2f\x00",
    )
    .expect("midi");
    let launch = |mode: &str| {
        fs::write(folder.join("mode"), mode).expect("mode");
        let _ = fs::remove_file(folder.join("out.wav"));
        let mut child = Command::new(fixture.base.path().join("fluidsynth"))
            .args([
                "-ni", "-F", "out.wav", "-T", "wav", "-O", "s16", "-r", "44100", "-g", "0.2",
            ])
            .arg(fixture.default_bank())
            .arg(&midi)
            .current_dir(&folder)
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .expect("run");
        let started = Instant::now();
        loop {
            if let Some(status) = child.try_wait().expect("wait") {
                let mut said = String::new();
                std::io::Read::read_to_string(&mut child.stderr.take().expect("pipe"), &mut said)
                    .expect("stderr");
                return Some((status, said));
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
        let (status, said) =
            launch(mode).unwrap_or_else(|| panic!("{mode}: fluidsynth did not end"));
        assert!(status.success(), "{mode}: {status:?}");
        let wrong = match fs::read(folder.join("out.wav")) {
            Err(_) => true,
            Ok(wav) => wav.len() <= 44 + 4 * 64 || wav[44..].iter().all(|byte| *byte == 0),
        };
        assert!(
            wrong || said.contains("fluidsynth: error") || said.contains("fluidsynth: warning"),
            "{mode}: nothing tells that the render is wrong: {said}"
        );
    }
    let (status, said) = launch("nomidi").expect("ends");
    assert_eq!(status.code(), Some(255), "{said}");
    assert!(!folder.join("out.wav").exists());
    assert!(launch("hang").is_none(), "a render without an end finished");
}

/// Les documents et les banques que le moteur refuse avant de lancer `fluidsynth`, avec ce que l'erreur dit.
fn refused_documents() -> Vec<(&'static str, String, &'static str)> {
    let writing =
        |text: &str| format!("import os\nopen(os.environ['LMM_DOCUMENT'], 'w').write({text:?})\n");
    vec![
        (
            "empty",
            "import os\nopen(os.environ['LMM_DOCUMENT'], 'w').close()\n".to_owned(),
            "does not exist or is empty",
        ),
        (
            "not a MIDI file",
            writing("hello this is not MIDI\n"),
            "not a Standard MIDI file",
        ),
        (
            "no note",
            "score = Score()\nscore.program(0, 24)\nscore.save()\n".to_owned(),
            "has no note",
        ),
        (
            "a program the bank lacks",
            "score = Score()\nscore.program(0, 100)\nscore.note(0, 60, 0, 1)\nscore.save()\n"
                .to_owned(),
            "channel 0 (program 100, bank 0)",
        ),
        (
            "a bank the soundfont lacks",
            "score = Score()\nscore.program(0, 0, bank=9)\nscore.note(0, 60, 0, 1)\nscore.save()\n"
                .to_owned(),
            "channel 0 (program 0, bank 9)",
        ),
        (
            "a percussion kit the soundfont lacks",
            "score = Score()\nscore.program(9, 56)\nscore.note(9, 36, 0, 1)\nscore.save()\n"
                .to_owned(),
            "channel 9 (kit 56)",
        ),
        (
            "a score of more than 600 seconds",
            "score = Score(bpm=60)\nscore.note(0, 60, 700, 1)\nscore.save()\n".to_owned(),
            "at most 600",
        ),
        (
            "a score just over 600 seconds at another tempo",
            "score = Score(bpm=240)\nscore.note(0, 60, 2400, 1)\nscore.save()\n".to_owned(),
            "600.2 seconds long",
        ),
    ]
}

#[test]
fn a_document_fluidsynth_would_render_wrong_is_refused_with_its_reason_before_it_runs() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    let kept = fs::read(fixture.rendered()).expect("wav");
    for (label, before, fragment) in refused_documents() {
        let reply = run(&fixture, &module, &script(&before, "render()"));
        assert_eq!(reply.error["type"], "RenderError", "{label}: {reply:?}");
        assert!(
            message(&reply).contains(fragment),
            "{label}: {}",
            message(&reply)
        );
        assert!(
            reply.error["traceback"]
                .as_str()
                .expect("trace")
                .contains(&format!("line {}, in <module>", call_line(&before))),
            "{label}: {reply:?}"
        );
    }
    assert_eq!(
        fixture.launches().len(),
        1,
        "fluidsynth was run for a document it cannot play"
    );
    assert_eq!(fs::read(fixture.rendered()).expect("wav"), kept);
}

#[test]
fn a_soundfont_that_is_not_one_is_refused_with_its_reason_before_fluidsynth_runs() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let cases: Vec<(&str, Vec<u8>, &str)> = vec![
        (
            "not a soundfont",
            b"hello".to_vec(),
            "is not a SoundFont file",
        ),
        (
            "a RIFF of another kind",
            b"RIFF\x04\x00\x00\x00WAVE".to_vec(),
            "is not a SoundFont file",
        ),
        (
            "no list of instruments",
            b"RIFF\x04\x00\x00\x00sfbk".to_vec(),
            "without the list of its instruments",
        ),
    ];
    for (label, content, fragment) in cases {
        let path = fixture.work.join("odd.sf2");
        fs::write(&path, content).expect("bank");
        let call = format!("render(soundfont={:?})", path.to_str().expect("path"));
        let reply = run(&fixture, &module, &script(TUNE, &call));
        assert_eq!(reply.error["type"], "RenderError", "{label}: {reply:?}");
        assert!(
            message(&reply).contains(fragment),
            "{label}: {}",
            message(&reply)
        );
    }
    let reply = run(
        &fixture,
        &module,
        &script(TUNE, "render(soundfont='/nowhere/missing.sf2')"),
    );
    assert_eq!(reply.error["type"], "RenderError", "{reply:?}");
    assert!(
        message(&reply).contains("/nowhere/missing.sf2 does not exist"),
        "{}",
        message(&reply)
    );
    assert!(
        fixture.launches().is_empty(),
        "fluidsynth was run for a bank it cannot use"
    );
}

/// Ce que `fluidsynth` dit après son lancement : chaque cas échoue avec sa raison, et le dernier rendu reste.
#[test]
fn what_fluidsynth_reports_or_leaves_undone_is_an_error_and_the_last_render_stays() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    let kept = fs::read(fixture.rendered()).expect("wav");
    let cases = [
        (
            "bank",
            "render()",
            "fluidsynth: error: fluid_is_soundfont()",
        ),
        ("warning", "render()", "Instrument not found on channel 0"),
        ("unfound", "render()", "No preset found on channel 0"),
        ("denied", "render()", "Failed to open audio file"),
        ("nofile", "render()", "fluidsynth wrote no file"),
        ("nomidi", "render()", "code 255"),
        (
            "broken",
            "render()",
            "wrote 0.001 seconds of sound for a score of 4.000",
        ),
        (
            "short",
            "render()",
            "wrote 1.0 seconds of sound for a score of 4.000",
        ),
        ("fail", "render()", "code 3: boom"),
        ("hang", "render(timeout=1)", "did not end within 1 seconds"),
    ];
    for (launched, (mode, call, fragment)) in cases.into_iter().enumerate() {
        fixture.mode(mode);
        let reply = run(&fixture, &module, &script(TUNE, call));
        assert_eq!(reply.error["type"], "RenderError", "{mode}: {reply:?}");
        assert!(
            message(&reply).contains(fragment),
            "{mode}: {}",
            message(&reply)
        );
        assert_eq!(fixture.launches().len(), launched + 2, "{mode}");
        assert!(
            !fixture.shared.join(".lmm-fluidsynth.wav").exists(),
            "{mode}"
        );
    }
    assert_eq!(fs::read(fixture.rendered()).expect("wav"), kept);
}

/// `fluidsynth` donne à chaque canal l'instrument 0 avant de lire la partition, au canal 9 le kit 0, et avertit
/// quand la banque ne l'a pas : une banque sans batterie, ou d'un seul instrument, joue pourtant juste.
#[test]
fn a_soundfont_without_drums_renders_a_tune_that_has_none_and_is_refused_for_one_that_has() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let single = fixture.work.join("single.sf2");
    fs::write(&single, soundfont(&[(0, 24, "Only Guitar")])).expect("bank");
    let call = format!("render(soundfont={:?})", single.to_str().expect("path"));
    fixture.mode("unplayed");
    let reply = run(&fixture, &module, &script(TUNE, &call));
    assert!(reply.ok, "{reply:?}");
    assert_eq!(fixture.launches().len(), 1);

    let drums = TUNE.replace("score.save()", "score.note(9, 36, 0, 1)\nscore.save()");
    let reply = run(&fixture, &module, &script(&drums, &call));
    assert_eq!(reply.error["type"], "RenderError", "{reply:?}");
    assert!(
        message(&reply).contains("channel 9 (kit 0)"),
        "{}",
        message(&reply)
    );
    assert_eq!(fixture.launches().len(), 1);
}

/// Un fichier que le script a laissé sous le nom caché du rendu n'est jamais pris pour le rendu d'un lancement
/// qui n'a rien écrit.
#[test]
fn a_file_left_under_the_hidden_name_is_not_taken_for_a_render() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    fixture.mode("nofile");
    let before = format!(
        "import os, shutil\nshutil.copyfile(os.environ['LMM_SHARED_DIR'] + '/fluidsynth.wav', os.environ['LMM_SHARED_DIR'] + '/.lmm-fluidsynth.wav')\n{TUNE}"
    );
    let reply = run(&fixture, &module, &script(&before, "render()"));
    assert_eq!(reply.error["type"], "RenderError", "{reply:?}");
    assert!(
        message(&reply).contains("fluidsynth wrote no file"),
        "{}",
        message(&reply)
    );
}

#[test]
fn a_silent_render_is_returned_and_its_measure_says_silence() {
    let fixture = Fixture::new();
    let module = fixture.module();
    fixture.mode("silent");
    let reply = run(&fixture, &module, &script(TUNE, "render()"));
    assert!(reply.ok, "{reply:?}");
    for channel in reply.result["channels"].as_array().expect("channels") {
        assert_eq!(channel["peak_dbfs"], Value::Null, "{}", reply.result);
        assert_eq!(channel["rms_dbfs"], Value::Null);
    }
}

#[test]
fn a_score_of_another_tempo_has_the_length_that_the_tempo_gives() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let before = "score = Score(bpm=480)\nscore.note(0, 60, 119, 1)\nscore.save()\n";
    let reply = run(&fixture, &module, &script(before, "render()"));
    assert!(reply.ok, "{reply:?}");
    // 120 temps à 480 : 15 s, et deux secondes que le son met à s'éteindre.
    assert_eq!(reply.result["duration_s"], json!(17.0), "{}", reply.result);
}

/// Les valeurs que `Score` refuse, chacune avec son erreur de Python, et aucune note ne reste.
#[test]
fn a_score_refuses_a_value_midi_cannot_hold() {
    let fixture = Fixture::new();
    let module = fixture.module();
    for wrong in [
        "Score(bpm=0)",
        "Score(bpm=-120)",
        "Score(bpm=3)",
        "Score(bpm=True)",
        "Score(bpm='fast')",
        "Score(bpm=float('nan'))",
        "Score().program(16, 0)",
        "Score().program(-1, 0)",
        "Score().program(0, 128)",
        "Score().program(0, 0, bank=128)",
        "Score().program(9, 0, bank=1)",
        "Score().program(True, 0)",
        "Score().program(0.5, 0)",
        "Score().note(0, 128, 0, 1)",
        "Score().note(0, -1, 0, 1)",
        "Score().note(0, 60, -1, 1)",
        "Score().note(0, 60, 0, 0)",
        "Score().note(0, 60, 0, -1)",
        "Score().note(0, 60, 0, 1, velocity=0)",
        "Score().note(0, 60, 0, 1, velocity=128)",
        "Score().note(0, 60, float('inf'), 1)",
        "Score().note(0, 60, 600000, 1)",
        "Score().note(0, 60, 0, 1.5, velocity=64.0)",
    ] {
        let reply = run(&fixture, &module, &script("", &format!("str({wrong})")));
        assert_eq!(reply.error["type"], "ValueError", "{wrong}: {reply:?}");
    }
    let reply = run(
        &fixture,
        &module,
        &script(
            "",
            "[Score().program(9, 25), Score().note(9, 36, 0.5, 0.25, 127)]",
        ),
    );
    assert!(reply.ok, "{reply:?}");
}

/// Un morceau de la partition écrit à la main (deux pistes, état courant, tempo changé, fin de note par une
/// note à vélocité nulle, instrument choisi par la banque 8) est lu comme tel par l'état.
#[test]
fn the_state_reads_a_midi_file_that_the_script_wrote_itself() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let before = "import os\n\
        def vlq(n):\n    out = [n & 0x7F]\n    n >>= 7\n    while n:\n        out.append(0x80 | (n & 0x7F))\n        n >>= 7\n    return bytes(reversed(out))\n\
        track0 = vlq(0) + bytes([0xFF, 0x51, 3]) + (500000).to_bytes(3, 'big') + vlq(960) + bytes([0xFF, 0x51, 3]) + (250000).to_bytes(3, 'big') + vlq(0) + bytes([0xFF, 0x2F, 0])\n\
        track1 = vlq(0) + bytes([0xB2, 0, 8]) + vlq(0) + bytes([0xC2, 24]) + vlq(0) + bytes([0x92, 60, 90]) + vlq(480) + bytes([0x92, 60, 0]) + vlq(0) + bytes([62, 80]) + vlq(480) + bytes([62, 0]) + vlq(0) + bytes([0xFF, 0x2F, 0])\n\
        def chunk(kind, body):\n    return kind + len(body).to_bytes(4, 'big') + body\n\
        data = chunk(b'MThd', (1).to_bytes(2, 'big') + (2).to_bytes(2, 'big') + (480).to_bytes(2, 'big')) + chunk(b'MTrk', track0) + chunk(b'MTrk', track1)\n\
        open(os.environ['LMM_DOCUMENT'], 'wb').write(data)\n";
    let reply = run(&fixture, &module, &script(before, "None"));
    assert!(reply.ok, "{reply:?}");
    let state = module
        .state(&fixture.base.path().join("capture.png"), &fixture.work)
        .expect("state")
        .state;
    assert_eq!(state["tempo"], json!(120.0), "{state}");
    assert_eq!(state["tempo_changes"], json!([{"beat": 2.0, "bpm": 240.0}]));
    assert_eq!(state["beats"], json!(2.0));
    assert_eq!(
        state["notes"],
        json!([
            {"channel": 2, "pitch": 60, "beat": 0.0, "beats": 1.0, "velocity": 90},
            {"channel": 2, "pitch": 62, "beat": 1.0, "beats": 1.0, "velocity": 80},
        ])
    );
    assert_eq!(state["channels"][0]["bank"], 8);
    assert_eq!(state["channels"][0]["program"], 24);
    assert_eq!(state["channels"][0]["instrument"], "Fake Ukulele");
}

#[test]
fn the_state_gives_the_soundfont_the_instruments_the_notes_and_the_measure() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let capture = fixture.base.path().join("capture.png");
    let none = module.state(&capture, &fixture.work).expect("state");
    assert_eq!(none.state, json!({}), "{none:?}");
    assert!(none.warnings[0].contains("no document yet"), "{none:?}");
    // Le premier script crée le document vide : la banque se lit déjà.
    let first = run(&fixture, &module, "pass\n");
    assert!(first.ok, "{first:?}");
    let empty = module.state(&capture, &fixture.work).expect("state").state;
    assert_eq!(
        empty["soundfont"],
        fixture.default_bank().to_str().expect("path"),
        "{empty}"
    );
    assert_eq!(empty["soundfont_error"], Value::Null);
    assert_eq!(empty["notes"], json!([]));
    assert_eq!(empty["channels"], json!([]));
    assert_eq!(empty["render"], Value::Null);
    assert_eq!(
        empty["instruments"][0],
        json!({"bank": 0, "program": 0, "name": "Fake Piano"})
    );
    assert_eq!(
        empty["instruments"].as_array().expect("list").len(),
        BANK.len()
    );
    let before = format!(
        "{TUNE}score = Score(bpm=90)\nscore.program(0, 40)\nscore.program(9, 25)\nscore.note(0, 55, 0, 2, 100)\nscore.note(9, 36, 1, 0.5)\nscore.note(9, 38, 1.5, 0.5)\nscore.save()\n"
    );
    let measure = run(&fixture, &module, &script(&before, "render()")).result;
    let state = module.state(&capture, &fixture.work).expect("state").state;
    assert_eq!(state["tempo"], json!(90.0));
    assert_eq!(state["tempo_changes"], json!([]));
    assert_eq!(state["beats"], json!(2.0));
    assert_eq!(
        state["channels"],
        json!([
            {"channel": 0, "bank": 0, "program": 40, "instrument": "Fake Violin", "notes": 1, "lowest": 55, "highest": 55, "later": []},
            {"channel": 9, "bank": 0, "program": 25, "instrument": "Fake TR-808 Kit", "notes": 2, "lowest": 36, "highest": 38, "later": []},
        ]),
        "{state}"
    );
    assert_eq!(
        state["notes"][0],
        json!({"channel": 0, "pitch": 55, "beat": 0.0, "beats": 2.0, "velocity": 100})
    );
    assert_eq!(state["notes"].as_array().expect("notes").len(), 3);
    assert_eq!(state["render"], measure);
    // Le document change : le rendu est celui d'une autre partition.
    run(&fixture, &module, &script(TUNE, "None"));
    let stale = module.state(&capture, &fixture.work).expect("state").state;
    assert_eq!(stale["render"]["stale"], true, "{stale}");
    assert_eq!(stale["render"]["duration_s"], measure["duration_s"]);
}

#[test]
fn the_state_names_the_soundfont_of_the_last_render_and_reads_its_instruments() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let other = fixture.work.join("other.sf2");
    fs::write(&other, soundfont(&[(0, 24, "Other Guitar")])).expect("bank");
    let call = format!("render(soundfont={:?})", other.to_str().expect("path"));
    let reply = run(&fixture, &module, &script(TUNE, &call));
    assert!(reply.ok, "{reply:?}");
    let state = module
        .state(&fixture.base.path().join("capture.png"), &fixture.work)
        .expect("state")
        .state;
    assert_eq!(state["soundfont"], other.to_str().expect("path"), "{state}");
    assert_eq!(state["channels"][0]["instrument"], "Other Guitar");
    assert_eq!(
        state["instruments"],
        json!([{"bank": 0, "program": 24, "name": "Other Guitar"}])
    );
    // La banque disparue : l'état le dit et ne nomme plus d'instrument, sans échouer.
    fs::remove_file(&other).expect("remove");
    let gone = module
        .state(&fixture.base.path().join("capture.png"), &fixture.work)
        .expect("state")
        .state;
    assert!(
        gone["soundfont_error"]
            .as_str()
            .expect("error")
            .contains("does not exist"),
        "{gone}"
    );
    assert_eq!(gone["instruments"], json!([]));
    assert_eq!(gone["channels"][0]["instrument"], Value::Null);
}

#[test]
fn the_notes_of_a_long_tune_go_to_a_file() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let before = "score = Score()\nfor i in range(4000):\n    score.note(0, 60 + i % 12, i * 0.25, 0.25)\nscore.save()\n";
    let reply = run(&fixture, &module, &script(before, "None"));
    assert!(reply.ok, "{reply:?}");
    let state = module
        .state(&fixture.base.path().join("capture.png"), &fixture.work)
        .expect("state")
        .state;
    assert!(state.get("notes").is_none(), "the notes are in the state");
    let path = state["notes_file"].as_str().expect("notes_file");
    let notes: Value =
        serde_json::from_str(&fs::read_to_string(path).expect("file")).expect("json");
    assert_eq!(notes.as_array().expect("notes").len(), 4000);
    assert_eq!(state["channels"][0]["notes"], 4000);
}

#[test]
fn the_state_of_a_document_that_is_not_midi_says_so() {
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
        reply.warnings[0].contains("not a Standard MIDI file"),
        "{reply:?}"
    );
}

#[test]
fn only_the_script_of_the_fluidsynth_engine_receives_render_and_score() {
    let fixture = Fixture::new();
    let fluidsynth = fixture.module();
    let reply = run(
        &fixture,
        &fluidsynth,
        "print('render' in globals(), 'RenderError' in globals(), 'Score' in globals(), callable(render.__globals__['measure']))\n",
    );
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.stdout.trim(), "True True True True");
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
            "print('render' in globals(), 'RenderError' in globals(), 'Score' in globals())\n",
            30,
            &python_work,
        )
        .expect("execute");
    assert_eq!(reply.stdout.trim(), "False False False", "{reply:?}");
}

#[test]
fn a_missing_program_or_default_soundfont_makes_the_engine_unavailable() {
    for missing in ["application", "soundfont"] {
        let fixture = Fixture::new();
        let mut paths = default_paths(cli("fluidsynth"));
        paths.insert(
            "application".to_owned(),
            fixture.base.path().join("fluidsynth"),
        );
        paths.insert("soundfont".to_owned(), fixture.default_bank());
        paths.insert(missing.to_owned(), fixture.base.path().join("absent"));
        let module = InkscapeModule::from_engine(
            "fluidsynth",
            cli("fluidsynth"),
            paths,
            Limits::default(),
            Vec::new(),
            Arc::new(HubWorkFiles),
        )
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())));
        match module.execute("pass\n", 30, &fixture.work) {
            Err(libremodular_mcp::modules::ModuleError::Unavailable(reason)) => {
                assert!(reason.contains("absent"), "{missing}: {reason}");
            }
            other => panic!("{missing}: the script ran: {other:?}"),
        }
        assert!(!module.health().connected, "{missing}");
    }
}
