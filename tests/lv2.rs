//! Le moteur `lv2` contre de faux programmes : ce que le Hub garantit à un son passé dans des greffons.
//!
//! Pourquoi ce module existe
//! L'hôte sort à zéro pour un réglage inconnu, hors bornes ou qui n'est pas un nombre, pour un port de sortie
//! et pour une entrée tronquée : un script recevrait un succès et un son inchangé ou coupé. Le faux `ffmpeg`
//! accepte tout comme le vrai, selon le mode que le test écrit dans le fichier `mode` du répertoire de travail ;
//! les contre-preuves le montrent sortir à zéro, et les tests disent que le moteur refuse avec la raison. Le
//! faux `lv2info` écrit ses ports avec l'indentation du vrai. Aucun programme réel n'est requis ; le moteur
//! réel est essayé par le pilote du projet.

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
import array, json, math, os, re, sys, time, wave

args = sys.argv[1:]
work = os.environ.get("LMM_WORK_DIR", os.getcwd())
mode_file = os.path.join(work, "mode")
mode = open(mode_file, encoding="utf-8").read().strip() if os.path.isfile(mode_file) else "ok"


def say(*lines):
    sys.stderr.write("\n".join(lines) + "\n")
"##;

const FAKE_LV2LS: &str = r##"
for name in ("Comp", "mono", "side", "pair", "synth", "needs"):
    print("http://fake.example/plugins/" + name)
"##;

/// Le faux `lv2info` : `Comp` (deux canaux), `mono`, et quatre greffons qu'un effet n'est pas.
const FAKE_LV2INFO: &str = r##"
LV2 = "http://lv2plug.in/ns/lv2core#"


def field(label, values):
    lines = "\t\t%-12s %s\n" % (label + ":", values[0])
    return lines + "".join("\t\t             %s\n" % value for value in values[1:])


def port(types, symbol, name, low=None, high=None, default=None, properties=(), points=(), group=None):
    text = field("Type", [LV2 + kind for kind in types])
    if points:
        text += "\t\tScale Points:\n" + "".join('\t\t\t%s = "%s"\n' % point for point in points)
    text += field("Symbol", [symbol]) + field("Name", [name])
    if group:
        text += field("Group", ["http://fake.example/groups#" + group])
    for label, value in (("Minimum", low), ("Maximum", high), ("Default", default)):
        if value is not None:
            text += field(label, ["%f" % value])
    if properties:
        text += field("Properties", [LV2 + word for word in properties])
    return text


def audio(direction, symbol, **more):
    return port(("AudioPort", direction), symbol, symbol, **more)


def control(symbol, low, high, default, **more):
    return port(("ControlPort", "InputPort"), symbol, symbol.title(), low, high, default, **more)


STEREO = [audio("InputPort", "in_l"), audio("InputPort", "in_r"), audio("OutputPort", "out_l"),
          audio("OutputPort", "out_r")]
PLUGINS = {
    "Comp": ("Fake Compressor", STEREO + [
        control("bypass", 0, 1, 0, properties=("toggled",)),
        control("ratio", 1, 20, 2),
        control("kind", 0, 2, 0, properties=("integer", "enumeration"), points=(("1", "Up"), ("0", "Down"), ("2", "Boost"))),
        control("bands", 1, 8, 4, properties=("integer",)),
        control("floor", 0.000000251, 1, 0.5),
        port(("OutputPort", "ControlPort"), "meter", "Meter", 0, 1),
    ]),
    "mono": ("Fake Mono Filter", [audio("InputPort", "in"), audio("OutputPort", "out"), control("freq", 10, 20000, 1000)]),
    "side": ("Fake Side Chain", [audio("InputPort", "in"), audio("InputPort", "sc", properties=("isSideChain",)),
                                 audio("OutputPort", "out")]),
    "pair": ("Fake A B Tester", [audio("InputPort", "in_1", group="first"), audio("InputPort", "in_2", group="second"),
                                 audio("OutputPort", "out")]),
    "synth": ("Fake Synth", [audio("OutputPort", "out_l"), audio("OutputPort", "out_r")]),
    "needs": ("Fake Worker", STEREO),
}
plugin = args[0].rsplit("/", 1)[-1]
if plugin not in PLUGINS:
    say("Plugin not found.")
    sys.exit(255)
name, ports = PLUGINS[plugin]
required = ["http://lv2plug.in/ns/ext/urid#map"]
if plugin == "needs":
    required.append("http://lv2plug.in/ns/ext/worker#schedule")
print(args[0])
print()
print("\tName:              %s" % name)
print("\tClass:             Plugin")
if plugin == "Comp":
    print("\tHas latency:       yes, reported by port 9")
print("\tRequired Features: " + required[0])
for value in required[1:]:
    print("\t                   " + value)
print("\tPresets: ")
for rank, text in enumerate(ports):
    print("\n\tPort %d:\n%s" % (rank, text), end="")
"##;

const FAKE_FFPROBE: &str = r##"
path = args[-1]
head = open(path, "rb").read(4)
if head == b"RIFF":
    with wave.open(path) as sound:
        codec = "pcm_s%dle" % (8 * sound.getsampwidth())
        channels, duration, container = sound.getnchannels(), sound.getnframes() / sound.getframerate(), "wav"
elif head == b"fLaC":
    codec, channels, duration, container = "flac", 2, 3.0, "flac"
else:
    say("%s: Invalid data found when processing input" % path)
    sys.exit(1)
print(json.dumps({"streams": [{"codec_name": codec, "channels": channels}],
                  "format": {"format_name": container, "duration": str(duration)}}))
"##;

/// Le faux `ffmpeg` : il écrit de vrais WAV, que la mesure commune lit. Un effet divise le signal par deux.
const FAKE_FFMPEG: &str = r##"
def write(path, values, channels, width, rate):
    with wave.open(path, "wb") as handle:
        handle.setnchannels(channels)
        handle.setsampwidth(width)
        handle.setframerate(rate)
        if width == 3:
            handle.writeframes(b"".join(v.to_bytes(3, "little", signed=True) for v in values))
        else:
            handle.writeframes(array.array("h" if width == 2 else "i", values).tobytes())


source, out = args[args.index("-i") + 1], args[-1]
width = {"pcm_s16le": 2, "pcm_s24le": 3, "pcm_s32le": 4}[args[args.index("-c:a") + 1]]
graph = args[args.index("-af") + 1] if "-af" in args else ""
if graph:
    with open(os.path.join(work, "ffmpeg.log"), "a", encoding="utf-8") as log:
        log.write(json.dumps(args) + "\n")
    if mode == "fail":
        say("[fatal] boom")
        sys.exit(3)
    if mode == "hang":
        time.sleep(60)
if source.endswith(".flac"):
    write(out, [1000] * 96000, 2, 4, 48000)
    sys.exit(0)
with wave.open(source) as sound:
    channels, step, rate = sound.getnchannels(), sound.getsampwidth(), sound.getframerate()
    block = sound.readframes(sound.getnframes())
values = [int.from_bytes(block[i:i + step], "little", signed=True) / (1 << (8 * step - 1))
          for i in range(0, len(block), step)]
if graph:
    pad = re.search(r"apad=pad_dur=([0-9.]+)", graph)
    if pad:
        values += [0.0] * (round(float(pad.group(1)) * rate) * channels)
    last = re.findall(r"pan=(mono|stereo)|plugins/(Comp|mono)", graph)[-1][1]
    wanted = 1 if last == "mono" else 2
    values = [v for v in values[::channels] for _ in range(wanted)]
    channels = wanted
    values = [v * {"silent": 0.0, "clipped": 4.0}.get(mode, 0.5) for v in values]
    if mode == "reported":
        say("[in#0/wav @ 0x55aa] [error] corrupt input packet in stream 0")
    elif mode == "unknown-option":
        say("[lv2 @ 0x55aa] [warning] Unknown option: <nope>")
    elif mode == "empty":
        values = []
    elif mode == "short":
        values = values[:len(values) // 2]
    elif mode == "nofile":
        sys.exit(0)
top = (1 << (8 * width - 1)) - 1
try:
    write(out, [max(-top - 1, min(top, round(v * (top + 1)))) for v in values], channels, width, rate)
except OSError as error:
    say("[fatal] Error opening output %s: %s" % (out, error.strerror))
    sys.exit(1)
"##;

fn cli() -> &'static CliSpec {
    match &Catalog::embedded().get("lv2").expect("engine").connection {
        Connection::Cli(cli) => cli,
        other => panic!("lv2 is not a cli engine: {other:?}"),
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
            ("ffmpeg", FAKE_FFMPEG),
            ("ffprobe", FAKE_FFPROBE),
            ("lv2ls", FAKE_LV2LS),
            ("lv2info", FAKE_LV2INFO),
        ] {
            let path = root.join(name);
            fs::write(&path, format!("{FAKE_HEAD}{body}")).expect("fake");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).expect("mode");
        }
        let fixture = Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        };
        fixture.sound("stereo.wav", 2, 1.0);
        fixture.sound("mono.wav", 1, 1.0);
        fixture
    }

    /// Un son de 16 bits à 48 kHz : une onde carrée à la moitié de la pleine échelle.
    fn sound(&self, name: &str, channels: u16, seconds: f64) {
        let rate = 48_000_u32;
        let frames = (f64::from(rate) * seconds) as u32;
        let data = frames * u32::from(channels) * 2;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data).to_le_bytes());
        bytes.extend_from_slice(b"WAVEfmt ");
        bytes.extend_from_slice(&16_u32.to_le_bytes());
        bytes.extend_from_slice(&1_u16.to_le_bytes());
        bytes.extend_from_slice(&channels.to_le_bytes());
        bytes.extend_from_slice(&rate.to_le_bytes());
        bytes.extend_from_slice(&(rate * u32::from(channels) * 2).to_le_bytes());
        bytes.extend_from_slice(&(channels * 2).to_le_bytes());
        bytes.extend_from_slice(&16_u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data.to_le_bytes());
        for frame in 0..frames {
            let value: i16 = if frame % 48 < 24 { 16_384 } else { -16_384 };
            for _ in 0..channels {
                bytes.extend_from_slice(&value.to_le_bytes());
            }
        }
        fs::write(self.shared.join(name), bytes).expect("sound");
    }

    fn module_without(&self, missing: Option<&str>) -> InkscapeModule {
        let mut paths = default_paths(cli());
        for (key, program) in [
            ("application", "ffmpeg"),
            ("probe", "ffprobe"),
            ("list", "lv2ls"),
            ("info", "lv2info"),
        ] {
            paths.insert(key.to_owned(), self.base.path().join(program));
        }
        if let Some(missing) = missing {
            paths.insert(missing.to_owned(), self.base.path().join("absent"));
        }
        let home = self.base.path().join("home");
        InkscapeModule::from_engine(
            "lv2",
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
        self.module_without(None)
    }

    fn run(&self, module: &InkscapeModule, source: &str) -> ExecReply {
        module
            .execute(&format!("import json, os\n{source}\n"), 30, &self.work)
            .expect("execute")
    }

    fn value(&self, module: &InkscapeModule, call: &str) -> Value {
        let reply = self.run(module, &returning(call));
        assert!(reply.ok, "{reply:?}");
        reply.result
    }

    fn refusal(&self, module: &InkscapeModule, call: &str, kind: &str) -> String {
        let reply = self.run(module, &returning(call));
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

    /// Les arguments de chaque passage dans des greffons ; les décodages de mesure n'y sont pas.
    fn launches(&self) -> Vec<Vec<String>> {
        fs::read_to_string(self.work.join("ffmpeg.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a log line"))
            .collect()
    }

    fn exchanged(&self, name: &str) -> bool {
        self.shared.join(name).exists()
    }
}

fn returning(call: &str) -> String {
    format!("print('LMM_RESULT: ' + json.dumps({call}))")
}

const COMP: &str = "lv2=p=http\\\\://fake.example/plugins/Comp";

#[test]
fn the_chain_reaches_the_host_and_the_file_is_measured_before_it_takes_its_name() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let before = fixture.state(&module);
    assert_eq!(before["render"], Value::Null, "{before}");
    assert_eq!(before["chain"], Value::Null);
    assert_eq!(before["source"], Value::Null);
    let made = fixture.value(
        &module,
        "effects('stereo.wav', [('Comp', {'ratio': 8, 'kind': 'Boost', 'bypass': True, 'floor': 0.000000251}), \
         'Comp'], output='out.wav', tail=0.5)",
    );
    assert_eq!(made["bits"], 24, "{made}");
    assert_eq!(made["duration_s"], json!(1.5));
    assert_eq!(made["sample_rate"], 48000);
    assert_eq!(made["warnings"], json!([]), "{made}");
    assert_eq!(made["source"]["duration_s"], json!(1.0));
    assert_eq!(made["source"]["channels"][0]["peak_dbfs"], json!(-6.02));
    assert_eq!(made["channels"][1]["peak_dbfs"], json!(-12.04), "{made}");
    assert_eq!(made["chain"][0]["set"]["kind"], 2);
    let args = fixture.launches().remove(0);
    let graph = &args[args.iter().position(|a| a == "-af").expect("-af") + 1];
    assert_eq!(
        graph,
        &format!("apad=pad_dur=0.5,{COMP}:c=ratio=8.0|kind=2.0|bypass=1.0|floor=2.51e-07,{COMP}")
    );
    assert!(
        args.last()
            .expect("output")
            .ends_with("/shared/.lmm-out.wav")
    );
    assert!(args.contains(&"-xerror".to_owned()));
    assert!(fixture.exchanged("out.wav") && !fixture.exchanged(".lmm-out.wav"));
    assert!(!fixture.work.join(".lmm-measure.wav").exists());

    let state = fixture.state(&module);
    assert_eq!(state["render"]["changed"], false, "{state}");
    assert_eq!(state["render"]["channels"], made["channels"]);
    assert_eq!(state["source"]["channels"], made["source"]["channels"]);
    let settings = &state["chain"][0]["settings"];
    assert_eq!(settings[1]["symbol"], "ratio", "{settings}");
    assert_eq!(settings[1]["value"], 8);
    assert_eq!(state["chain"][1]["settings"][1]["value"], 2);
    let listed: Vec<&str> = state["plugins"]
        .as_array()
        .expect("plugins")
        .iter()
        .map(|p| p["id"].as_str().expect("id"))
        .collect();
    assert_eq!(listed, ["Comp", "mono"]);
    assert_eq!(state["plugins"][0]["settings"], 5);
    let file = state["settings_file"].as_str().expect("file");
    let every: Value =
        serde_json::from_str(&fs::read_to_string(file).expect("settings")).expect("json");
    assert_eq!(every["mono"]["settings"][0]["max"], 20000, "{every}");
    fs::copy(
        fixture.shared.join("stereo.wav"),
        fixture.shared.join("out.wav"),
    )
    .expect("replace");
    assert_eq!(fixture.state(&module)["render"]["changed"], true);
}

#[test]
fn the_script_reads_the_plugins_and_their_settings() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let found = fixture.value(&module, "[p['id'] for p in plugins('FILTER')]");
    assert_eq!(found, json!(["mono"]));
    let comp = fixture.value(&module, "settings('http://fake.example/plugins/Comp')");
    assert_eq!(comp["latency"], true, "{comp}");
    assert_eq!(comp["inputs"], 2);
    assert_eq!(
        comp["settings"][2],
        json!({"symbol": "kind", "name": "Kind", "type": "choice", "default": 0, "min": 0, "max": 2,
               "choices": {"0": "Down", "1": "Up", "2": "Boost"}})
    );
    assert_eq!(comp["settings"][0]["type"], "toggle");
    assert_eq!(comp["settings"][3]["type"], "integer");
}

#[test]
fn the_channels_follow_the_plugin_and_the_script_is_told() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let made = fixture.value(
        &module,
        // La borne que `lv2info` arrondit à six décimales reste atteignable.
        "effects('mono.wav', ['Comp', ('mono', {'freq': 20000.0000004})], output='a.wav', bits=16)",
    );
    assert_eq!(made["bits"], 16, "{made}");
    assert_eq!(made["channels"].as_array().expect("channels").len(), 1);
    let warnings = made["warnings"].to_string();
    assert!(
        warnings.contains("copied on both") && warnings.contains("averaged"),
        "{warnings}"
    );
    let args = fixture.launches().remove(0);
    let graph = &args[args.iter().position(|a| a == "-af").expect("-af") + 1];
    assert!(
        graph.starts_with(&format!(
            "pan=stereo|c0=c0|c1=c0,{COMP},pan=mono|c0=0.5*c0+0.5*c1,lv2="
        )),
        "{graph}"
    );
}

const WRONG_CHAINS: [(&str, &str); 17] = [
    ("['Compp']", "there is no plugin 'Compp': did you mean Comp"),
    ("['side']", "side chain or another signal"),
    ("['pair']", "side chain or another signal"),
    ("['synth']", "0 audio inputs"),
    ("['needs']", "worker#schedule"),
    (
        "[('Comp', {'ratoi': 4})]",
        "has no setting 'ratoi': did you mean ratio",
    ),
    ("[('Comp', {'meter': 1})]", "has no setting 'meter'"),
    ("[('Comp', {'ratio': 21})]", "goes from 1 to 20, not 21"),
    ("[('Comp', {'ratio': 0.5})]", "goes from 1 to 20"),
    ("[('Comp', {'ratio': 'much'})]", "takes a number"),
    ("[('Comp', {'ratio': float('nan')})]", "finite number"),
    ("[('Comp', {'ratio': True})]", "finite number"),
    ("[('Comp', {'bypass': 0.5})]", "is a switch"),
    ("[('Comp', {'bands': 2.5})]", "whole number"),
    (
        "[('Comp', {'kind': 1.5})]",
        "takes one of 0 (Down), 1 (Up), 2 (Boost)",
    ),
    ("['Comp'] * 17", "at most 16 steps"),
    ("'Comp'", "chain is a list"),
];

#[test]
fn a_wrong_plugin_or_setting_is_refused_before_the_host_runs() {
    let fixture = Fixture::new();
    let module = fixture.module();
    for (chain, expected) in WRONG_CHAINS {
        let call = format!("effects('stereo.wav', {chain}, output='out.wav')");
        let why = fixture.refusal(&module, &call, "ValueError");
        assert!(why.contains(expected), "{chain}: {why}");
    }
    for (call, expected) in [
        (
            "effects('stereo.wav', ['Comp'], output='out.mp3')",
            "is a .wav file",
        ),
        (
            "effects('stereo.wav', ['Comp'], output='absent/out.wav')",
            "does not exist",
        ),
        (
            "effects('stereo.wav', ['Comp'], output='out.wav', bits=8)",
            "16, 24 or 32",
        ),
        (
            "effects('stereo.wav', ['Comp'], output='out.wav', tail=-1)",
            "tail is a number",
        ),
    ] {
        let why = fixture.refusal(&module, call, "ValueError");
        assert!(why.contains(expected), "{call}: {why}");
    }
    assert!(fixture.launches().is_empty(), "the host ran");
}

const HOST_FAILURES: [(&str, &str); 7] = [
    ("reported", "ended with code 0 but reported"),
    ("unknown-option", "ignored a setting"),
    ("nofile", "wrote no file"),
    ("empty", "no sound sample"),
    ("short", "s of sound expected"),
    ("fail", "ended with code 3"),
    ("hang", "did not finish in 1 seconds"),
];

#[test]
fn counter_proof_the_host_ends_with_code_0_for_each_wrong_result() {
    let fixture = Fixture::new();
    let source = fixture.shared.join("stereo.wav");
    let out = fixture.work.join("alone.wav");
    // Un réglage inconnu et hors bornes, puis les résultats faux : aucun code d'erreur.
    for (mode, setting) in [
        ("ok", "nope=1"),
        ("ok", "ratio=1000"),
        ("reported", ""),
        ("unknown-option", ""),
        ("nofile", ""),
        ("empty", ""),
        ("short", ""),
    ] {
        fixture.mode(mode);
        let graph = format!("{COMP}:c={setting}");
        let status = Command::new(fixture.base.path().join("ffmpeg"))
            .args([
                "-i",
                source.to_str().expect("path"),
                "-af",
                &graph,
                "-c:a",
                "pcm_s16le",
            ])
            .arg(&out)
            .env("LMM_WORK_DIR", &fixture.work)
            .output()
            .expect("the fake")
            .status;
        assert_eq!(status.code(), Some(0), "{mode} {setting}");
    }
}

#[test]
fn what_the_host_reports_or_leaves_undone_is_an_error_and_the_last_file_stays() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let call = "effects('stereo.wav', ['Comp'], output='x.wav', timeout=1)";
    fixture.value(&module, call);
    let before = fs::read(fixture.shared.join("x.wav")).expect("sound");
    for (mode, expected) in HOST_FAILURES {
        fixture.mode(mode);
        let why = fixture.refusal(&module, call, "RenderError");
        assert!(why.contains(expected), "{mode}: {why}");
        assert!(!fixture.exchanged(".lmm-x.wav"), "{mode}");
        assert_eq!(
            fs::read(fixture.shared.join("x.wav")).expect("sound"),
            before,
            "{mode}"
        );
    }
}

#[test]
fn a_source_that_is_missing_cut_or_wrong_is_refused() {
    let fixture = Fixture::new();
    let module = fixture.module();
    let whole = fs::read(fixture.shared.join("stereo.wav")).expect("sound");
    // Coupée entre deux paquets : elle se lit sans erreur, seul son en-tête dit qu'il en manque.
    fs::write(fixture.shared.join("cut.wav"), &whole[..44 + 40_960]).expect("cut");
    fs::write(fixture.shared.join("cut.flac"), b"fLaC fake").expect("flac");
    fs::write(fixture.shared.join("text.wav"), b"not a sound").expect("text");
    fixture.sound("none.wav", 2, 0.0);
    fixture.sound("six.wav", 6, 0.1);
    for (source, expected) in [
        ("absent.wav", "is not a file"),
        ("cut.wav", "is truncated: its header announces"),
        ("cut.flac", "is truncated: 3.0 s announced"),
        ("text.wav", "ffprobe cannot read"),
        ("none.wav", "no sound sample"),
        ("six.wav", "has 6 channels"),
    ] {
        let call = format!("effects('{source}', ['Comp'], output='out.wav')");
        let why = fixture.refusal(&module, &call, "RenderError");
        assert!(why.contains(expected), "{source}: {why}");
    }
    assert!(fixture.launches().is_empty() && !fixture.exchanged("out.wav"));
    // `/usr` est monté en lecture dans le bac : l'hôte dit qu'il ne peut pas écrire.
    let why = fixture.refusal(
        &module,
        "effects('stereo.wav', ['Comp'], output='/usr/lmm-probe.wav')",
        "RenderError",
    );
    assert!(why.contains("ended with code"), "{why}");
}

#[test]
fn a_silent_or_full_scale_output_is_a_warning() {
    let fixture = Fixture::new();
    let module = fixture.module();
    for (mode, expected) in [("silent", "output is silent"), ("clipped", "full scale")] {
        fixture.mode(mode);
        let made = fixture.value(&module, "effects('stereo.wav', ['Comp'], output='a.wav')");
        assert!(
            made["warnings"][0]
                .as_str()
                .expect("warning")
                .contains(expected),
            "{mode}: {made}"
        );
    }
}

#[test]
fn the_script_receives_the_names_of_the_engine() {
    let fixture = Fixture::new();
    let seen = fixture.value(
        &fixture.module(),
        "' '.join(sorted(n for n in globals() if n not in ('__name__', '__builtins__', 'json', 'os')))",
    );
    assert_eq!(seen, "RenderError effects measure plugins settings shared");
}

#[test]
fn a_missing_program_makes_the_engine_unavailable() {
    for missing in ["application", "probe", "list", "info"] {
        let fixture = Fixture::new();
        let module = fixture.module_without(Some(missing));
        match module.execute("pass\n", 30, &fixture.work) {
            Err(ModuleError::Unavailable(reason)) => {
                assert!(reason.contains("absent"), "{missing}: {reason}");
            }
            other => panic!("{missing}: the script ran: {other:?}"),
        }
        assert!(!module.health().connected, "{missing}");
    }
}
