//! Le moteur `hydrogen` contre un faux `h2cli` : ce que le Hub garantit à un morceau rendu en son.
//!
//! Pourquoi ce module existe
//! `h2cli` sort à zéro et écrit un WAV muet quand le morceau est illisible, sans motif ou sans son
//! échantillon : un script recevrait un succès pour du silence. Le faux programme se conduit comme
//! lui, et chaque test dit que le rendu est refusé avant de le lancer. Hydrogen n'est pas requis ; le
//! moteur réel est essayé par le pilote du projet.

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
use libremodular_mcp::modules::{ExecReply, Module};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

/// Le faux `h2cli` : il note ses lancements et les pilotes de ses préférences, puis se conduit selon le
/// nom du morceau. Un morceau qui n'est pas nommé `audible` donne un fichier muet et le code 0, comme le
/// vrai programme.
const FAKE_H2CLI: &str = r#"#!/usr/bin/python3
import array, json, math, os, re, sys, time, wave

args = sys.argv[1:]
song, out = args[args.index("-s") + 1], args[args.index("-o") + 1]
text = open(song, encoding="utf-8").read() if os.path.isfile(song) else ""
path = os.path.expanduser("~/.hydrogen/hydrogen.conf")
conf = open(path, encoding="utf-8").read() if os.path.isfile(path) else ""
with open("calls.log", "a", encoding="utf-8") as log:
    log.write(json.dumps({
        "args": args,
        "audio": re.findall(r"<audio_driver>(.*?)</audio_driver>", conf),
        "midi": re.findall(r"<driverName>(.*?)</driverName>", conf),
        "jack_no_start": os.environ.get("JACK_NO_START_SERVER"),
    }) + "\n")
found = re.search(r"<name>(.*?)</name>", text)
mode = found.group(1) if found else ""


def write(seconds, amplitude):
    frames = int(44100 * seconds)
    values = array.array("h", (int(amplitude * math.sin(2 * math.pi * 440 * i / 44100)) for i in range(frames)))
    stereo = array.array("h")
    for value in values:
        stereo.extend((value, value))
    with wave.open(out, "wb") as sound:
        sound.setnchannels(2)
        sound.setsampwidth(2)
        sound.setframerate(int(args[args.index("-r") + 1]))
        sound.writeframes(stereo.tobytes())


if mode == "hang":
    time.sleep(60)
elif mode == "fail":
    sys.stderr.write("(E) the engine broke\n")
    sys.exit(3)
elif mode == "nofile":
    pass
elif mode == "tiny":
    write(0.01, 16000)
elif mode == "kitline":
    print("\x1b[31m(E) Drumkit [Elsewhere] could not be loaded.\x1b[0m")
    write(1, 16000)
elif mode == "audible":
    write(2, 16384)
else:
    write(2.001, 0)
"#;

const DEFAULT_CONF: &str = "<hydrogen_preferences>\n<audio_engine>\n<audio_driver>Auto</audio_driver>\n\
    <midi_driver>\n<driverName>ALSA</driverName>\n</midi_driver>\n</audio_engine>\n</hydrogen_preferences>\n";

const KIT_FILE: &str = "<drumkit_info xmlns=\"http://www.hydrogen-music.org/drumkit\"><name>FakeKit</name>\
    <instrumentList><instrument><id>0</id><name>Tick</name></instrument>\
    <instrument><id>1</id><name>Tock</name></instrument></instrumentList></drumkit_info>";

/// Un morceau qui se rend : un instrument du kit factice, un motif d'une note, une séquence d'un groupe.
const SONG: &str = "<song><version>1.2.2</version><bpm>120</bpm><name>audible</name>\
    <instrumentList><instrument><id>0</id><name>Tick</name><drumkit>FakeKit</drumkit>\
    <drumkitLookup>2</drumkitLookup><instrumentComponent><component_id>0</component_id>\
    <layer><filename>Tick.wav</filename></layer></instrumentComponent></instrument></instrumentList>\
    <patternList><pattern><name>beat</name><size>192</size><denominator>4</denominator>\
    <noteList><note><position>0</position><instrument>0</instrument></note></noteList></pattern></patternList>\
    <patternSequence><group><patternID>beat</patternID></group></patternSequence></song>";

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

/// Ce que le moteur voit d'Hydrogen sur la machine d'essai : un faux programme, des préférences et un kit.
struct Fixture {
    base: tempfile::TempDir,
    work: PathBuf,
    shared: PathBuf,
}

impl Fixture {
    fn new() -> Fixture {
        let base = common::private_tempdir();
        let root = base.path();
        for name in ["work", "shared", "home", "data/drumkits/FakeKit"] {
            private_directory(&root.join(name));
        }
        fs::write(root.join("data/hydrogen.default.conf"), DEFAULT_CONF).expect("conf");
        fs::write(root.join("data/drumkits/FakeKit/drumkit.xml"), KIT_FILE).expect("kit");
        fs::write(root.join("data/drumkits/FakeKit/Tick.wav"), b"RIFF").expect("sample");
        fs::write(root.join("h2cli"), FAKE_H2CLI).expect("fake h2cli");
        fs::set_permissions(root.join("h2cli"), fs::Permissions::from_mode(0o700)).expect("mode");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self) -> InkscapeModule {
        let mut paths = default_paths(cli("hydrogen"));
        paths.insert("application".to_owned(), self.base.path().join("h2cli"));
        paths.insert("data".to_owned(), self.base.path().join("data"));
        let home = self.base.path().join("home");
        InkscapeModule::from_engine(
            "hydrogen",
            cli("hydrogen"),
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
}

/// Le script qui écrit `song` dans le document de travail puis le rend.
fn rendering(song: &str, call: &str) -> String {
    format!(
        "import json, os\nopen(os.environ['LMM_DOCUMENT'], 'w').write({})\nprint('LMM_RESULT: ' + json.dumps({call}))\n",
        serde_json::to_string(song).expect("a string")
    )
}

fn named(song_name: &str) -> String {
    SONG.replace("<name>audible</name>", &format!("<name>{song_name}</name>"))
}

fn run(fixture: &Fixture, module: &InkscapeModule, script: &str) -> ExecReply {
    module.execute(script, 30, &fixture.work).expect("execute")
}

fn rendered_with(fixture: &Fixture, module: &InkscapeModule) -> Value {
    let reply = run(fixture, module, &rendering(SONG, "render()"));
    assert!(reply.ok, "{reply:?}");
    reply.result
}

#[test]
fn a_song_is_rendered_to_the_exchange_directory_and_measured() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let measure = rendered_with(&fixture, &module);
    assert_eq!(measure["duration_s"], json!(2.0), "{measure}");
    assert_eq!(measure["sample_rate"], 44100);
    assert_eq!(measure["bits"], 16);
    assert_eq!(measure["stale"], false);
    assert_eq!(
        measure["path"],
        fixture
            .shared
            .join("hydrogen.wav")
            .to_string_lossy()
            .as_ref()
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
    // Le fichier du rendu est écrit sous un nom caché puis renommé : rien ne reste de ce nom.
    let args: Vec<String> = serde_json::from_value(launches[0]["args"].clone()).expect("args");
    assert_eq!(
        &args[2..],
        [
            "-o",
            fixture
                .shared
                .join(".lmm-hydrogen.wav")
                .to_str()
                .expect("path"),
            "-r",
            "44100",
            "-b",
            "16"
        ]
    );
    assert!(!fixture.shared.join(".lmm-hydrogen.wav").exists());
    assert!(fixture.shared.join("hydrogen.wav").is_file());
}

/// Les préférences du paquet, avec un pilote de son nul et aucun pilote MIDI : ni JACK ni ALSA.
#[test]
fn the_preferences_given_to_hydrogen_have_no_sound_driver() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    let launch = &fixture.launches()[0];
    assert_eq!(launch["audio"], json!(["NullDriver"]), "{launch}");
    assert_eq!(launch["midi"], json!(["None"]), "{launch}");
}

#[test]
fn hydrogen_never_starts_a_sound_server_even_when_it_does_not_know_the_driver_name() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    let launch = &fixture.launches()[0];
    assert_eq!(launch["jack_no_start"], json!("1"), "{launch}");
}

#[test]
fn the_rate_and_the_depth_reach_hydrogen_and_the_file() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let reply = run(
        &fixture,
        &module,
        &rendering(SONG, "render(rate=48000, bits=24)"),
    );
    assert!(reply.ok, "{reply:?}");
    let args: Vec<String> =
        serde_json::from_value(fixture.launches()[0]["args"].clone()).expect("args");
    assert_eq!(&args[4..], ["-r", "48000", "-b", "24"]);
    assert_eq!(reply.result["sample_rate"], 48000);
    for wrong in ["rate=7", "rate=True", "rate='44100'", "bits=8", "bits=True"] {
        let reply = run(
            &fixture,
            &module,
            &rendering(SONG, &format!("render({wrong})")),
        );
        assert_eq!(reply.error["type"], "RenderError", "{wrong}: {reply:?}");
    }
    assert_eq!(fixture.launches().len(), 1);
}

/// Les morceaux que `h2cli` rendrait muets, avec ce que l'erreur du moteur doit dire. Aucun n'est nommé
/// `audible` : le faux programme les rend en silence, comme le vrai.
fn silent_songs() -> Vec<(&'static str, String, &'static str)> {
    let muted = |song: String| song.replace("<name>audible</name>", "<name>muet</name>");
    let cases: Vec<(&'static str, String, &'static str)> = vec![
        (
            "unreadable",
            "<song><version>1.2.2</version><bpm>12\n".to_owned(),
            "not well-formed",
        ),
        ("empty", String::new(), "does not exist or is empty"),
        (
            "an element in a namespace",
            SONG.replace("<song>", "<song xmlns:ns0=\"urn:kit\">")
                .replace("<patternList>", "<ns0:patternList>")
                .replace("</patternList>", "</ns0:patternList>"),
            "XML namespace",
        ),
        (
            "not a song",
            "<hydrogen_preferences />".to_owned(),
            "not a Hydrogen song",
        ),
        (
            "entities",
            format!("<!DOCTYPE song [<!ENTITY a \"b\">]>{SONG}"),
            "XML entities",
        ),
        ("no tempo", SONG.replace("<bpm>120</bpm>", ""), "<bpm>"),
        (
            "a missing sample",
            SONG.replace("Tick.wav", "Absent.wav"),
            "'Absent.wav' of the instrument 'Tick'",
        ),
        (
            "an unknown kit",
            SONG.replace("<drumkit>FakeKit", "<drumkit>Elsewhere"),
            "'Elsewhere'",
        ),
        (
            "a path as a kit",
            SONG.replace("<drumkit>FakeKit", "<drumkit>../data"),
            "without a path",
        ),
        (
            "a sample without a kit",
            SONG.replace("<drumkit>FakeKit", "<drumkit>"),
            "absolute path",
        ),
        (
            "no pattern",
            SONG.replace("<pattern><name>beat", "<x><name>beat")
                .replace("</pattern>", "</x>"),
            "no pattern",
        ),
        (
            "an empty sequence",
            SONG.replace("<group><patternID>beat</patternID></group>", ""),
            "sequence is empty",
        ),
        (
            "an unknown pattern",
            SONG.replace("<patternID>beat", "<patternID>nope"),
            "'nope'",
        ),
        (
            "an unknown instrument",
            SONG.replace(
                "<instrument>0</instrument></note>",
                "<instrument>7</instrument></note>",
            ),
            "instrument '7'",
        ),
        (
            "no note",
            SONG.replace(
                "<note><position>0</position><instrument>0</instrument></note>",
                "",
            ),
            "no note",
        ),
        (
            "an instrument without a sample",
            SONG.replace("<layer><filename>Tick.wav</filename></layer>", ""),
            "no sample layer",
        ),
        (
            "two instruments with one id",
            SONG.replace(
                "</instrumentList>",
                "<instrument><id>0</id></instrument></instrumentList>",
            ),
            "repeats one",
        ),
    ];
    cases
        .into_iter()
        .map(|(label, song, fragment)| (label, muted(song), fragment))
        .collect()
}

/// La contre-preuve de la liste : lancé directement sur chacun de ces morceaux, le faux programme sort à
/// zéro et écrit un fichier de plus d'une seconde dont aucun échantillon n'est audible.
#[test]
fn counter_proof_hydrogen_ends_with_code_0_and_a_silent_file_for_each_song_that_cannot_play() {
    let fixture = Fixture::new();
    let conf = fixture.base.path().join("home/.hydrogen");
    private_directory(&conf);
    fs::write(conf.join("hydrogen.conf"), DEFAULT_CONF).expect("conf");
    for (label, song, _) in silent_songs() {
        let path = fixture.base.path().join("song.h2song");
        fs::write(&path, song).expect("song");
        let out = fixture.base.path().join("silent.wav");
        let done = std::process::Command::new(fixture.base.path().join("h2cli"))
            .arg("-s")
            .arg(&path)
            .arg("-o")
            .arg(&out)
            .args(["-r", "44100", "-b", "16"])
            .current_dir(&fixture.work)
            .env("HOME", fixture.base.path().join("home"))
            .output()
            .expect("run");
        assert!(done.status.success(), "{label}: {done:?}");
        let wav = fs::read(&out).expect("a file");
        assert!(wav.len() > 2 * 44100 * 2, "{label}: {} bytes", wav.len());
        assert!(
            wav[44..].iter().all(|byte| *byte == 0),
            "{label}: the file is not silent"
        );
        fs::remove_file(&out).expect("remove");
    }
}

#[test]
fn a_song_hydrogen_would_render_silent_is_refused_with_its_reason_before_hydrogen_runs() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let first = rendered_with(&fixture, &module);
    let kept = fs::read(fixture.shared.join("hydrogen.wav")).expect("wav");
    for (label, song, fragment) in silent_songs() {
        let reply = run(&fixture, &module, &rendering(&song, "render()"));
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
        assert_eq!(fixture.launches().len(), 1, "{label}: hydrogen was run");
    }
    assert_eq!(
        fs::read(fixture.shared.join("hydrogen.wav")).expect("wav"),
        kept
    );
    assert_eq!(first["stale"], false);
}

/// Quatorze des seize kits installés gardent les couches d'un instrument directement sous lui, sans
/// `instrumentComponent` : Hydrogen les joue, le rendu ne les refuse pas.
#[test]
fn an_instrument_with_its_layers_directly_under_it_is_rendered_and_its_samples_are_checked() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let direct = SONG
        .replace("<instrumentComponent><component_id>0</component_id>", "")
        .replace("</layer></instrumentComponent>", "</layer>");
    assert!(!direct.contains("instrumentComponent"));
    let reply = run(&fixture, &module, &rendering(&direct, "render()"));
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.result["duration_s"], json!(2.0), "{}", reply.result);
    let missing = direct.replace("Tick.wav", "Absent.wav");
    let reply = run(&fixture, &module, &rendering(&missing, "render()"));
    assert_eq!(reply.error["type"], "RenderError", "{reply:?}");
    let message = reply.error["message"].as_str().expect("message");
    assert!(
        message.contains("'Absent.wav' of the instrument 'Tick'"),
        "{message}"
    );
    assert_eq!(fixture.launches().len(), 1, "hydrogen was run");
}

#[test]
fn a_program_that_fails_hangs_or_writes_nothing_is_reported_and_the_last_render_stays() {
    let fixture = Fixture::new();
    let module = fixture.module();
    rendered_with(&fixture, &module);
    let kept = fs::read(fixture.shared.join("hydrogen.wav")).expect("wav");
    for (mode, call, fragment) in [
        ("fail", "render()", "code 3: (E) the engine broke"),
        ("hang", "render(timeout=1)", "did not end within 1 seconds"),
        ("nofile", "render()", "wrote no file"),
        ("tiny", "render()", "empty sound"),
        (
            "kitline",
            "render()",
            "could not load a drum kit: (E) Drumkit [Elsewhere] could not be loaded.",
        ),
    ] {
        let reply = run(&fixture, &module, &rendering(&named(mode), call));
        assert_eq!(reply.error["type"], "RenderError", "{mode}: {reply:?}");
        let message = reply.error["message"].as_str().expect("message");
        assert!(message.contains(fragment), "{mode}: {message}");
        assert!(!fixture.shared.join(".lmm-hydrogen.wav").exists(), "{mode}");
    }
    assert_eq!(
        fs::read(fixture.shared.join("hydrogen.wav")).expect("wav"),
        kept
    );
}

#[test]
fn the_state_gives_the_song_the_installed_kits_and_the_measure_of_the_render() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let none = module
        .state(&fixture.base.path().join("capture.png"), &fixture.work)
        .expect("state");
    assert_eq!(none.state, json!({}), "{none:?}");
    assert!(none.warnings[0].contains("no document yet"), "{none:?}");
    let reply = run(&fixture, &module, &rendering(SONG, "None"));
    assert!(reply.ok, "{reply:?}");
    let capture = fixture.base.path().join("capture.png");
    let before = module.state(&capture, &fixture.work).expect("state").state;
    assert_eq!(before["render"], Value::Null, "{before}");
    let measure = rendered_with(&fixture, &module);
    let state = module.state(&capture, &fixture.work).expect("state").state;
    assert_eq!(state["name"], "audible");
    assert_eq!(state["bpm"], json!(120.0));
    assert_eq!(
        state["instruments"],
        json!([{"id": 0, "name": "Tick", "kit": "FakeKit"}])
    );
    assert_eq!(
        state["patterns"],
        json!([{"name": "beat", "size": 192, "notes": 1}])
    );
    assert_eq!(state["sequence"], json!([["beat"]]));
    assert_eq!(
        state["kits"],
        json!([{"name": "FakeKit", "instruments": [{"id": 0, "name": "Tick"}, {"id": 1, "name": "Tock"}]}])
    );
    assert_eq!(state["render"], measure);
    // Le morceau change : le rendu est celui d'un autre morceau.
    run(
        &fixture,
        &module,
        &rendering(&SONG.replace("<bpm>120", "<bpm>90"), "None"),
    );
    let stale = module.state(&capture, &fixture.work).expect("state").state;
    assert_eq!(stale["render"]["stale"], true, "{stale}");
    assert_eq!(stale["render"]["duration_s"], measure["duration_s"]);
    assert_eq!(stale["bpm"], json!(90.0));
}

#[test]
fn the_state_of_an_unreadable_song_says_so() {
    let fixture = Fixture::new();
    let module = fixture.module();
    run(
        &fixture,
        &module,
        "import os\nopen(os.environ['LMM_DOCUMENT'], 'w').write('<song')\n",
    );
    let reply = module
        .state(&fixture.base.path().join("capture.png"), &fixture.work)
        .expect("state");
    assert_eq!(reply.state, json!({}), "{reply:?}");
    assert!(reply.warnings[0].contains("not well-formed"), "{reply:?}");
}

#[test]
fn only_the_script_of_the_hydrogen_engine_receives_render() {
    let fixture = Fixture::new();
    let hydrogen = fixture.module();
    let reply = run(
        &fixture,
        &hydrogen,
        "print('render' in globals(), 'RenderError' in globals())\n",
    );
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.stdout.trim(), "True True");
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
fn a_missing_program_or_data_directory_makes_the_engine_unavailable() {
    for missing in ["application", "data"] {
        let fixture = Fixture::new();
        let mut paths = default_paths(cli("hydrogen"));
        paths.insert("application".to_owned(), fixture.base.path().join("h2cli"));
        paths.insert("data".to_owned(), fixture.base.path().join("data"));
        paths.insert(
            missing.to_owned(),
            fixture.base.path().join(format!("no-{missing}")),
        );
        let module = InkscapeModule::from_engine(
            "hydrogen",
            cli("hydrogen"),
            paths,
            Limits::default(),
            Vec::new(),
            Arc::new(HubWorkFiles),
        )
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())));
        match module.execute("pass\n", 30, &fixture.work) {
            Err(libremodular_mcp::modules::ModuleError::Unavailable(reason)) => {
                assert!(reason.contains(&format!("no-{missing}")), "{reason}");
            }
            other => panic!("the script ran: {other:?}"),
        }
        assert!(!module.health().connected, "{missing}");
    }
}

/// La mesure, appelée telle qu'elle est définie : des fichiers de toutes les profondeurs, un écrêtage, un
/// silence, un fichier qui n'est pas du PCM.
#[test]
fn the_measure_reads_every_depth_counts_full_scale_and_refuses_what_is_not_pcm() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let script = r#"
import array, os, struct, wave
measure = render.__globals__["measure"]
folder = os.environ["LMM_WORK_DIR"]


def write(name, channels, width, rate, frames):
    path = os.path.join(folder, name)
    with wave.open(path, "wb") as sound:
        sound.setnchannels(channels)
        sound.setsampwidth(width)
        sound.setframerate(rate)
        sound.writeframes(frames)
    return path


half = array.array("h", [16384, -16384] * 500).tobytes()
mono = measure(write("mono.wav", 1, 2, 22050, half))
assert (mono["duration_s"], mono["sample_rate"], mono["bits"]) == (0.045, 22050, 16), mono
assert mono["channels"] == [{"peak_dbfs": -6.02, "rms_dbfs": -6.02, "full_scale_samples": 0}], mono

clipped = array.array("h")
for _ in range(100):
    clipped.extend((32767, 0))
    clipped.extend((-32768, 0))
both = measure(write("clip.wav", 2, 2, 44100, clipped.tobytes()))
assert both["channels"][0]["full_scale_samples"] == 200, both
assert both["channels"][1] == {"peak_dbfs": None, "rms_dbfs": None, "full_scale_samples": 0}, both

deep = b"".join((8388607).to_bytes(3, "little", signed=True) for _ in range(100))
three = measure(write("deep.wav", 1, 3, 48000, deep))
assert three["bits"] == 24 and three["channels"][0]["full_scale_samples"] == 100, three
assert three["channels"][0]["peak_dbfs"] == 0.0, three

wide = array.array("i", [2 ** 30] * 100).tobytes()
four = measure(write("wide.wav", 1, 4, 44100, wide))
assert four["bits"] == 32 and four["channels"][0]["peak_dbfs"] == -6.02, four

path = os.path.join(folder, "float.wav")
header = b"RIFF" + struct.pack("<I", 36 + 8) + b"WAVEfmt " + struct.pack("<IHHIIHH", 16, 3, 1, 44100, 176400, 4, 32)
with open(path, "wb") as out:
    out.write(header + b"data" + struct.pack("<I", 8) + b"\x00" * 8)
try:
    measure(path)
except ValueError as error:
    assert "PCM WAV" in str(error), error
else:
    raise AssertionError("a float file was measured")
try:
    measure(os.path.join(folder, "absent.wav"))
except ValueError as error:
    assert "PCM WAV" in str(error), error
else:
    raise AssertionError("a missing file was measured")
print("measured")
"#;
    let reply = run(&fixture, &module, script);
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.stdout.trim(), "measured");
}
