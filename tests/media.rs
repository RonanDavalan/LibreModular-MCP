//! Les moteurs `ffmpeg`, `imagemagick` et `sox` contre de faux programmes : ce que le Hub garantit à un fichier
//! produit.
//!
//! Pourquoi ce module existe
//! Les trois programmes sortent à zéro pour des résultats faux : une suite d'images à trou, une image
//! illisible ou d'une autre taille, un découpage qui ne laisse rien, un format autre que l'extension, plusieurs
//! fichiers au lieu d'un, une entrée tronquée, un son vide. Un script recevrait un succès. Chaque faux programme
//! se conduit comme le vrai, selon le mode que le test écrit dans le fichier `mode` du répertoire de travail ;
//! les contre-preuves le montrent sortir à zéro, et les tests disent que le moteur refuse avec la raison.
//! Aucun des trois programmes n'est requis ; les moteurs réels sont essayés par le pilote du projet.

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

/// Ce que tous les faux programmes font : noter leur lancement et lire le mode.
const FAKE_HEAD: &str = r##"#!/usr/bin/python3
import array, json, math, os, re, sys, time, wave

args = sys.argv[1:]
work = os.environ.get("LMM_WORK_DIR", os.getcwd())
mode_file = os.path.join(work, "mode")
mode = open(mode_file, encoding="utf-8").read().strip() if os.path.isfile(mode_file) else "ok"


def note(name):
    with open(os.path.join(work, name + ".log"), "a", encoding="utf-8") as log:
        log.write(json.dumps(args) + "\n")


def say(*lines):
    sys.stderr.write("\n".join(lines) + "\n")


def stop_modes():
    if mode == "fail":
        say("boom")
        sys.exit(3)
    if mode == "hang":
        time.sleep(60)
"##;

/// Le faux `ffmpeg` : un « média » est le JSON que le faux `ffprobe` rend. Comme le vrai, il s'arrête au premier
/// trou d'une suite numérotée et sort à zéro.
const FAKE_FFMPEG: &str = r##"
note("ffmpeg")
stop_modes()
out = args[-1]
frames = 24
inputs = [args[i + 1] for i, word in enumerate(args) if word == "-i"]
if inputs and "%" in inputs[0]:
    frames = 0
    while os.path.isfile(inputs[0] % (frames + 1)):
        frames += 1
video = {"codec_type": "video", "codec_name": "h264", "width": 640, "height": 360, "pix_fmt": "yuv420p",
         "avg_frame_rate": "24/1", "duration": str(frames / 24), "nb_frames": str(frames)}
media = {"streams": [video], "format": {"format_name": "mov,mp4", "duration": str(frames / 24), "size": "1000"}}
say("[aist#1:0] [warning] Guessed Channel Layout: stereo for %s" % out)
if mode == "broken":
    say("[png @ 0x55aa] [error] chunk too big")
elif mode == "resized":
    say("[graph @ 0x55aa] [warning] Changing video frame properties on the fly is not supported by all filters.")
elif mode == "empty":
    say("[out#0/mp4 @ 0x55aa] [warning] Output file is empty, nothing was encoded")
    media = {"streams": [], "format": {"format_name": "mov,mp4", "size": "261"}}
elif mode == "noframe":
    video["nb_frames"] = "0"
elif mode == "unfiltered":
    say("[af#0:0 @ 0x55aa] [warning] No filtered frames for output stream, trying to initialize anyway.")
if mode != "nofile":
    with open(out, "w", encoding="utf-8") as handle:
        json.dump(media, handle)
"##;

const FAKE_FFPROBE: &str = r##"
try:
    with open(args[-1], encoding="utf-8") as handle:
        print(json.dumps(json.load(handle)))
except (OSError, ValueError):
    say("%s: Invalid data found when processing input" % args[-1])
    sys.exit(1)
"##;

/// Le faux `magick` : une « image » est la ligne qu'`identify` en rend, une par image contenue.
const FAKE_MAGICK: &str = r##"
FORMATS = {".png": "PNG", ".jpg": "JPEG", ".gif": "GIF"}


def image(path, kind, size="640|360"):
    with open(path, "w", encoding="utf-8") as handle:
        handle.write("%s|%s|8|sRGB|Undefined\n" % (kind, size))


if args[0] == "identify":
    try:
        text = open(args[-1], encoding="utf-8").read()
    except (OSError, UnicodeDecodeError):
        text = ""
    if text.count("|") < 5:
        say("identify: no decode delegate `%s' @ error/constitute.c" % args[-1])
        sys.exit(1)
    sys.stdout.write(text)
    sys.exit(0)
note("magick")
stop_modes()
out = args[-1]
if args[0] == "compare":
    if mode == "compare-fails":
        say("compare: unable to open image @ error/blob.c/OpenBlob/3723.")
        sys.exit(2)
    if out != "null:":
        image(out, "PNG")
    sys.stderr.write("9363.08 (0.142871)")
    sys.exit(1)
stem, extension = os.path.splitext(out)
kind = FORMATS.get(extension, "PNG")
if mode == "fallback":
    image(out, "PNG")
elif mode == "several":
    image(stem + "-0" + extension, kind)
    image(stem + "-1" + extension, kind)
elif mode == "errorline":
    say("magick: corrupt image `%s' @ error/png.c/ReadPNGImage/4176." % out)
    image(out, kind)
elif mode != "nofile":
    image(out, kind)
"##;

/// Le faux `sox` : il écrit de vrais WAV, que la mesure du moteur lit. Son « FLAC » est un texte que seul le
/// faux sait décoder.
const FAKE_SOX: &str = r##"
def sound(path, seconds, amplitude, width=2, rate=48000):
    count = round(seconds * rate)
    values = array.array("h" if width == 2 else "i")
    for i in range(count):
        value = max(-1.0, min(1.0, amplitude * math.sin(2 * math.pi * 1000 * i / rate)))
        value = int(value * ((1 << (8 * width - 1)) - 1))
        values.extend((value, value))
    with wave.open(path, "wb") as handle:
        handle.setnchannels(2)
        handle.setsampwidth(width)
        handle.setframerate(rate)
        handle.writeframes(values.tobytes())


if args[0] == "--info":
    head = open(args[2], "rb").read(44)
    if head[:4] == b"RIFF":
        print("wav" if args[1] == "-t" else int.from_bytes(head[34:36], "little"))
    elif head[:4] == b"fLaC":
        print("flac" if args[1] == "-t" else 24)
    else:
        say("sox FAIL formats: can't open input file `%s'" % args[2])
        sys.exit(2)
    sys.exit(0)
if args[0] == "-D":
    sound(args[-1], 1.0, 0.25, width=4)
    sys.exit(0)
note("sox")
stop_modes()
out = next(word for word in args if os.path.basename(word).startswith(".lmm-"))
if out.endswith(".flac"):
    open(out, "wb").write(b"fLaC fake")
elif mode == "truncated":
    say("sox WARN wav: Premature EOF on .wav input file")
    sound(out, 0.1, 0.5)
elif mode == "empty":
    say("sox WARN trim: Last 1 position(s) not reached (audio shorter than expected).")
    sound(out, 0.0, 0.5)
elif mode == "clipped":
    say("sox WARN gain: gain clipped 960 samples; decrease volume? %s" % out)
    sound(out, 1.0, 2.0)
elif mode != "nofile":
    sound(out, 1.0, 0.5)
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

fn fake(path: &Path, body: &str) {
    fs::write(path, format!("{FAKE_HEAD}{body}")).expect("fake");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("mode");
}

/// Ce qu'un moteur voit sur la machine d'essai : les faux programmes, un atelier et un répertoire d'échange.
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
        fake(&root.join("ffmpeg"), FAKE_FFMPEG);
        fake(&root.join("ffprobe"), FAKE_FFPROBE);
        fake(&root.join("magick"), FAKE_MAGICK);
        fake(&root.join("sox"), FAKE_SOX);
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn program(&self, engine: &str) -> PathBuf {
        let name = if engine == "imagemagick" {
            "magick"
        } else {
            engine
        };
        self.base.path().join(name)
    }

    fn module_without(&self, engine: &str, missing: Option<&str>) -> InkscapeModule {
        let mut paths = default_paths(cli(engine));
        paths.insert("application".to_owned(), self.program(engine));
        if engine == "ffmpeg" {
            paths.insert("probe".to_owned(), self.base.path().join("ffprobe"));
        }
        if let Some(missing) = missing {
            paths.insert(missing.to_owned(), self.base.path().join("absent"));
        }
        let name: &'static str = &Catalog::embedded().get(engine).expect("engine").name;
        let home = self.base.path().join("home");
        InkscapeModule::from_engine(
            name,
            cli(engine),
            paths,
            Limits::default(),
            vec![("HOME".into(), home.into_os_string())],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
    }

    fn module(&self, engine: &str) -> InkscapeModule {
        self.module_without(engine, None)
    }

    fn run(&self, module: &InkscapeModule, source: &str) -> ExecReply {
        module
            .execute(&format!("import json, os\n{source}\n"), 30, &self.work)
            .expect("execute")
    }

    /// La valeur de l'appel `call`, qui doit réussir.
    fn value(&self, module: &InkscapeModule, call: &str) -> Value {
        let reply = self.run(module, &returning(call));
        assert!(reply.ok, "{reply:?}");
        reply.result
    }

    /// Le message du `RenderError` ou du `ValueError` que l'appel `call` lève.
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

    /// Les arguments de chaque lancement du programme `name`.
    fn launches(&self, name: &str) -> Vec<Vec<String>> {
        fs::read_to_string(self.work.join(format!("{name}.log")))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a log line"))
            .collect()
    }

    /// Lance le faux programme seul, hors du Hub : son code de sortie.
    fn alone(&self, program: &str, mode: &str, arguments: &[&str]) -> Option<i32> {
        self.mode(mode);
        Command::new(self.base.path().join(program))
            .args(arguments)
            .current_dir(&self.work)
            .env("LMM_WORK_DIR", &self.work)
            .output()
            .expect("the fake")
            .status
            .code()
    }

    /// Les noms du répertoire d'échange.
    fn exchanged(&self) -> Vec<String> {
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

    fn sequence(&self, numbers: impl IntoIterator<Item = u32>) {
        private_directory(&self.shared.join("frames"));
        for number in numbers {
            fs::write(self.shared.join(format!("frames/f_{number:04}.png")), "x").expect("frame");
        }
    }
}

fn returning(call: &str) -> String {
    format!("print('LMM_RESULT: ' + json.dumps({call}))")
}

fn words(value: &[String]) -> Vec<&str> {
    value.iter().map(String::as_str).collect()
}

const ASSEMBLY: &str =
    "ffmpeg('-framerate', 24, '-i', shared('frames/f_%04d.png'), output='film.mp4')";

#[test]
fn ffmpeg_receives_the_words_of_the_script_and_the_file_is_probed_before_it_takes_its_name() {
    let fixture = Fixture::new();
    let module = fixture.module("ffmpeg");
    assert_eq!(fixture.state(&module), json!({"render": null}));
    fixture.sequence(1..=48);
    let made = fixture.value(
        &module,
        "ffmpeg('-framerate', 24, '-i', shared('frames/f_%04d.png'), output='film.mp4', \
         width=640, height=360, duration=2.0, frames=48)",
    );
    let film = fixture.shared.join("film.mp4");
    assert_eq!(made["path"], film.to_str().expect("path"), "{made}");
    assert_eq!(made["duration_s"], json!(2.0));
    assert_eq!(made["streams"][0]["width"], 640);
    assert_eq!(made["streams"][0]["frames"], 48);
    assert_eq!(made["streams"][0]["fps"], json!(24.0));
    // Les messages parlent du nom demandé, et sans adresse mémoire.
    let warning = made["warnings"][0].as_str().expect("warning");
    assert!(
        warning.ends_with("/shared/film.mp4") && !warning.contains(".lmm-"),
        "{warning}"
    );
    let launches = fixture.launches("ffmpeg");
    let args = words(&launches[0]);
    assert_eq!(
        &args[..12],
        [
            "-hide_banner",
            "-nostdin",
            "-nostats",
            "-loglevel",
            "level+warning",
            "-xerror",
            "-y",
            "-framerate",
            "24",
            "-reinit_filter",
            "0",
            "-i"
        ]
    );
    assert!(args[13].ends_with("/shared/.lmm-film.mp4"), "{args:?}");
    assert_eq!(args.len(), 14);
    assert_eq!(fixture.exchanged(), ["film.mp4", "frames"]);

    let state = fixture.state(&module);
    assert_eq!(state["render"]["changed"], false, "{state}");
    assert_eq!(state["render"]["duration_s"], json!(2.0));
    // Le fichier est relu tel qu'il est.
    let text = fs::read_to_string(&film).expect("film");
    fs::write(&film, text.replace("640", "320")).expect("rewrite");
    let changed = fixture.state(&module);
    assert_eq!(changed["render"]["changed"], true, "{changed}");
    assert_eq!(changed["render"]["streams"][0]["width"], 320);
    fs::write(&film, "not a media").expect("break");
    let broken = fixture.state(&module);
    assert!(
        broken["render"]["error"]
            .as_str()
            .is_some_and(|error| error.contains("ffprobe cannot read")),
        "{broken}"
    );
    fs::remove_file(&film).expect("remove");
    let gone = fixture.state(&module);
    assert!(
        gone["render"]["error"]
            .as_str()
            .is_some_and(|error| error.contains("no longer there")),
        "{gone}"
    );
}

#[test]
fn a_choice_of_the_script_on_frame_changes_is_kept() {
    let fixture = Fixture::new();
    let module = fixture.module("ffmpeg");
    fixture.value(
        &module,
        "ffmpeg('-reinit_filter', 1, '-i', 'a.mp4', output='b.mp4')",
    );
    let args = fixture.launches("ffmpeg").remove(0);
    assert_eq!(args.iter().filter(|a| *a == "-reinit_filter").count(), 1);
}

#[test]
fn a_choice_made_for_one_input_leaves_the_others_protected() {
    let fixture = Fixture::new();
    let module = fixture.module("ffmpeg");
    fixture.value(
        &module,
        "ffmpeg('-reinit_filter', 1, '-i', 'a.mp4', '-i', 'b.mp4', output='c.mp4')",
    );
    let args = fixture.launches("ffmpeg").remove(0);
    let from = args
        .iter()
        .position(|a| a == "-reinit_filter")
        .expect("choice");
    assert_eq!(
        words(&args[from..from + 8]),
        [
            "-reinit_filter",
            "1",
            "-i",
            "a.mp4",
            "-reinit_filter",
            "0",
            "-i",
            "b.mp4"
        ],
        "{args:?}"
    );
}

#[test]
fn a_verbosity_that_would_hide_the_messages_is_refused() {
    let fixture = Fixture::new();
    let module = fixture.module("ffmpeg");
    for word in ["-v", "-loglevel"] {
        let call = format!("ffmpeg('{word}', 'error', '-i', 'a.mp4', output='b.mp4')");
        let why = fixture.refusal(&module, &call, "ValueError");
        assert!(why.contains(word), "{why}");
    }
    assert!(fixture.launches("ffmpeg").is_empty());
    let module = fixture.module("sox");
    for word in ["-V1", "-V", "-V0"] {
        let call = format!("sox('{word}', 'a.wav', output='b.wav')");
        let why = fixture.refusal(&module, &call, "ValueError");
        assert!(why.contains(word), "{why}");
    }
    assert!(fixture.launches("sox").is_empty());
}

#[test]
fn a_gap_beyond_the_frames_asked_is_not_read() {
    let fixture = Fixture::new();
    let module = fixture.module("ffmpeg");
    fixture.sequence((1..=3).chain(10..=10));
    fixture.value(
        &module,
        "ffmpeg('-i', shared('frames/f_%04d.png'), '-frames:v', 3, output='a.mp4')",
    );
    for options in ["'-frames:v', 4", "'-vf', 'framestep=2', '-frames:v', 3"] {
        let call = format!("ffmpeg('-i', shared('frames/f_%04d.png'), {options}, output='a.mp4')");
        let why = fixture.refusal(&module, &call, "RenderError");
        assert!(why.contains("f_0004.png is missing"), "{why}");
    }
}

#[test]
fn a_sequence_with_a_gap_is_refused_before_ffmpeg_runs() {
    let fixture = Fixture::new();
    let module = fixture.module("ffmpeg");
    fixture.sequence((1..=9).chain(12..=19));
    let why = fixture.refusal(&module, ASSEMBLY, "RenderError");
    assert!(
        why.contains("f_0010.png is missing while f_0019.png exists"),
        "{why}"
    );
    assert!(fixture.launches("ffmpeg").is_empty());
    // Le numéro de départ que le script donne est celui qui est contrôlé.
    let from_twelve =
        "ffmpeg('-start_number', 12, '-i', shared('frames/f_%04d.png'), output='film.mp4')";
    fixture.value(&module, from_twelve);
    // Contre-preuve : le programme seul s'arrête au trou et sort à zéro.
    let pattern = fixture.shared.join("frames/f_%04d.png");
    let out = fixture.work.join("alone.mp4");
    let code = fixture.alone(
        "ffmpeg",
        "ok",
        &[
            "-i",
            pattern.to_str().expect("path"),
            out.to_str().expect("path"),
        ],
    );
    assert_eq!(code, Some(0));
    assert!(
        fs::read_to_string(out)
            .expect("out")
            .contains("\"nb_frames\": \"9\"")
    );
}

/// Les modes où le faux `ffmpeg` rend un résultat faux, avec ce que le refus doit dire.
const FFMPEG_FAILURES: [(&str, &str); 8] = [
    ("broken", "chunk too big"),
    ("resized", "change of size or pixel format"),
    ("empty", "nothing was encoded"),
    ("noframe", "nothing was encoded"),
    ("nofile", "wrote no file"),
    ("unfiltered", "nothing was encoded"),
    ("fail", "ended with code 3: boom"),
    ("hang", "did not finish in 1 seconds"),
];

#[test]
fn counter_proof_ffmpeg_ends_with_code_0_for_each_wrong_result() {
    let fixture = Fixture::new();
    for (mode, _) in &FFMPEG_FAILURES[..6] {
        let out = fixture.work.join(format!("{mode}.mp4"));
        let code = fixture.alone("ffmpeg", mode, &["-i", "a", out.to_str().expect("path")]);
        assert_eq!(code, Some(0), "{mode}");
    }
}

#[test]
fn what_ffmpeg_reports_or_leaves_undone_is_an_error_and_the_last_file_stays() {
    let fixture = Fixture::new();
    let module = fixture.module("ffmpeg");
    let call = "ffmpeg('-i', 'a.mp4', output='film.mp4', timeout=1)";
    fixture.value(&module, call);
    let before = fs::read(fixture.shared.join("film.mp4")).expect("film");
    for (mode, expected) in FFMPEG_FAILURES {
        fixture.mode(mode);
        let why = fixture.refusal(&module, call, "RenderError");
        assert!(why.contains(expected), "{mode}: {why}");
        assert_eq!(fixture.exchanged(), ["film.mp4"], "{mode}");
        assert_eq!(
            fs::read(fixture.shared.join("film.mp4")).expect("film"),
            before,
            "{mode}"
        );
    }
}

#[test]
fn a_file_left_under_the_hidden_name_is_not_taken_for_a_render() {
    let fixture = Fixture::new();
    for (engine, call, name, content) in [
        (
            "ffmpeg",
            "ffmpeg('-i', 'a', output='x.mp4')",
            ".lmm-x.mp4",
            "{\"streams\": [{}], \"format\": {}}",
        ),
        (
            "imagemagick",
            "magick('a.png', output='x.png')",
            ".lmm-x.png",
            "PNG|1|1|8|sRGB|Undefined\n",
        ),
        ("sox", "sox('a.wav', output='x.wav')", ".lmm-x.wav", "RIFF"),
    ] {
        let module = fixture.module(engine);
        fs::write(fixture.shared.join(name), content).expect("leftover");
        fixture.mode("nofile");
        let why = fixture.refusal(&module, call, "RenderError");
        assert!(why.contains("wrote no file"), "{engine}: {why}");
        assert!(fixture.exchanged().is_empty(), "{engine}");
    }
}

#[test]
fn an_expectation_that_is_not_met_is_refused() {
    let fixture = Fixture::new();
    let module = fixture.module("ffmpeg");
    for (expectation, said) in [
        ("width=1920", "width 1920 asked, 640 produced"),
        ("height=1080", "height 1080 asked, 360 produced"),
        ("frames=25", "25 frames asked, 24 produced"),
        ("duration=1.2", "a duration of 1.2 s asked, 1.0 s produced"),
    ] {
        let call = format!("ffmpeg('-i', 'a', output='film.mp4', {expectation})");
        let why = fixture.refusal(&module, &call, "RenderError");
        assert!(why.contains(said), "{why}");
        assert!(fixture.exchanged().is_empty(), "{expectation}");
    }
    // Une image près : la durée d'un conteneur n'est pas exacte à la milliseconde.
    fixture.value(
        &module,
        "ffmpeg('-i', 'a', output='film.mp4', duration=1.04)",
    );
}

#[test]
fn an_output_or_an_argument_that_is_not_one_is_refused_before_anything_runs() {
    let fixture = Fixture::new();
    for (engine, call, said) in [
        (
            "ffmpeg",
            "ffmpeg('-i', 'a', output='film')",
            "has no extension",
        ),
        (
            "ffmpeg",
            "ffmpeg('-i', 'a', output='f_%04d.png')",
            "one plain file name",
        ),
        (
            "ffmpeg",
            "ffmpeg('-i', 'a', output=None)",
            "the name of the file",
        ),
        (
            "ffmpeg",
            "ffmpeg('-i', ['a'], output='x.mp4')",
            "a text, a number or a path",
        ),
        (
            "imagemagick",
            "magick('a.png', output='x.xyz')",
            "not one this engine writes",
        ),
        (
            "imagemagick",
            "magick('a.png', output='png:x.png')",
            "one plain file name",
        ),
        (
            "sox",
            "sox('a.wav', output='x.wav', effects='gain -3')",
            "not one text",
        ),
        (
            "sox",
            "sox('a.wav', True, output='x.wav')",
            "a text, a number or a path",
        ),
    ] {
        let module = fixture.module(engine);
        let why = fixture.refusal(&module, call, "ValueError");
        assert!(why.contains(said), "{call}: {why}");
    }
    for program in ["ffmpeg", "magick", "sox"] {
        assert!(fixture.launches(program).is_empty(), "{program}");
    }
}

#[test]
fn magick_writes_to_the_exchange_directory_and_the_image_is_identified() {
    let fixture = Fixture::new();
    let module = fixture.module("imagemagick");
    let made = fixture.value(
        &module,
        "magick('a.png', '-resize', '50%', output='small.png', width=640, height=360)",
    );
    assert_eq!(made["format"], "PNG", "{made}");
    assert_eq!(made["width"], 640);
    assert_eq!(made["height"], 360);
    assert_eq!(made["images"], 1);
    assert_eq!(made["alpha"], false);
    let args = fixture.launches("magick").remove(0);
    assert_eq!(&words(&args)[..3], ["a.png", "-resize", "50%"]);
    assert!(args[3].ends_with("/shared/.lmm-small.png"), "{args:?}");
    assert_eq!(fixture.exchanged(), ["small.png"]);
    let state = fixture.state(&module);
    assert_eq!(state["render"]["changed"], false, "{state}");
    assert_eq!(state["render"]["format"], "PNG");
    fs::write(
        fixture.shared.join("small.png"),
        "JPEG|10|20|8|sRGB|Blend\n",
    )
    .expect("replace");
    let changed = fixture.state(&module);
    assert_eq!(changed["render"]["changed"], true, "{changed}");
    assert_eq!(changed["render"]["width"], 10);
    assert_eq!(changed["render"]["alpha"], true);
    let why = fixture.refusal(
        &module,
        "magick('a.png', output='small.png', width=1)",
        "RenderError",
    );
    assert!(why.contains("width 1 asked, 640 produced"), "{why}");
}

const MAGICK_FAILURES: [(&str, &str); 6] = [
    ("fallback", "wrote PNG under the extension .jpg"),
    ("several", "2 images came out"),
    ("errorline", "corrupt image"),
    ("nofile", "wrote no file"),
    ("fail", "ended with code 3: boom"),
    ("hang", "did not finish in 1 seconds"),
];

#[test]
fn counter_proof_magick_ends_with_code_0_for_each_wrong_result() {
    let fixture = Fixture::new();
    for (mode, _) in &MAGICK_FAILURES[..4] {
        let out = fixture.work.join(format!("{mode}.jpg"));
        let code = fixture.alone("magick", mode, &["a.png", out.to_str().expect("path")]);
        assert_eq!(code, Some(0), "{mode}");
    }
}

#[test]
fn what_magick_reports_or_leaves_undone_is_an_error_and_the_last_file_stays() {
    let fixture = Fixture::new();
    let module = fixture.module("imagemagick");
    let call = "magick('a.png', output='x.jpg', timeout=1)";
    fixture.value(&module, call);
    for (mode, expected) in MAGICK_FAILURES {
        fixture.mode(mode);
        let why = fixture.refusal(&module, call, "RenderError");
        assert!(why.contains(expected), "{mode}: {why}");
        assert_eq!(fixture.exchanged(), ["x.jpg"], "{mode}");
        assert!(
            fs::read_to_string(fixture.shared.join("x.jpg"))
                .expect("image")
                .starts_with("JPEG"),
            "{mode}"
        );
    }
}

#[test]
fn compare_gives_a_figure_for_two_images_of_the_same_size_only() {
    let fixture = Fixture::new();
    let module = fixture.module("imagemagick");
    for (name, size) in [
        ("a.png", "640|360"),
        ("b.png", "640|360"),
        ("c.png", "320|180"),
    ] {
        fs::write(
            fixture.shared.join(name),
            format!("PNG|{size}|8|sRGB|Undefined\n"),
        )
        .expect("image");
    }
    let measured = fixture.value(&module, "compare(shared('a.png'), shared('b.png'))");
    assert_eq!(
        measured,
        json!({"metric": "RMSE", "value": 9363.08, "normalized": 0.142871, "same": false, "output": null})
    );
    let marked = fixture.value(
        &module,
        "compare(shared('a.png'), shared('b.png'), metric='AE', output='diff.png', fuzz='5%')",
    );
    assert_eq!(
        marked["output"],
        fixture.shared.join("diff.png").to_str().expect("path")
    );
    let launched = fixture.launches("magick");
    assert_eq!(
        &words(&launched[1])[..5],
        ["compare", "-metric", "AE", "-fuzz", "5%"]
    );
    let sizes = fixture.refusal(
        &module,
        "compare(shared('a.png'), shared('c.png'))",
        "RenderError",
    );
    assert!(sizes.contains("640x360 and 320x180"), "{sizes}");
    let metric = fixture.refusal(&module, "compare('a', 'b', metric='XX')", "ValueError");
    assert!(metric.contains("metric is one of"), "{metric}");
    assert_eq!(fixture.launches("magick").len(), 2);
    fixture.mode("compare-fails");
    let failed = fixture.refusal(
        &module,
        "compare(shared('a.png'), shared('b.png'))",
        "RenderError",
    );
    assert!(failed.contains("ended with code 2"), "{failed}");
}

#[test]
fn sox_receives_its_effects_after_the_output_and_the_file_is_measured() {
    let fixture = Fixture::new();
    let module = fixture.module("sox");
    let made = fixture.value(
        &module,
        "sox('a.wav', '-b', 16, output='cut.wav', effects=['trim', 0, 1], duration=1.0)",
    );
    assert_eq!(made["format"], "wav", "{made}");
    assert_eq!(made["duration_s"], json!(1.0));
    assert_eq!(made["sample_rate"], 48000);
    assert_eq!(made["bits"], 16);
    assert_eq!(made["channels"][1]["peak_dbfs"], json!(-6.02), "{made}");
    assert_eq!(made["channels"][0]["rms_dbfs"], json!(-9.03));
    let args = fixture.launches("sox").remove(0);
    assert_eq!(&words(&args)[..4], ["-V2", "a.wav", "-b", "16"]);
    assert!(args[4].ends_with("/shared/.lmm-cut.wav"), "{args:?}");
    assert_eq!(&words(&args)[5..], ["trim", "0", "1"]);
    assert_eq!(fixture.exchanged(), ["cut.wav"]);
    let state = fixture.state(&module);
    assert_eq!(state["render"]["changed"], false, "{state}");
    assert_eq!(state["render"]["channels"], made["channels"]);
    let long = fixture.refusal(
        &module,
        "sox('a.wav', output='cut.wav', duration=2)",
        "RenderError",
    );
    assert!(
        long.contains("a duration of 2 s asked, 1.0 s produced"),
        "{long}"
    );
}

#[test]
fn a_format_the_measure_does_not_read_is_decoded_first_and_keeps_its_depth() {
    let fixture = Fixture::new();
    let module = fixture.module("sox");
    let made = fixture.value(&module, "sox('a.wav', output='a.flac')");
    assert_eq!(made["format"], "flac", "{made}");
    assert_eq!(made["bits"], 24);
    assert_eq!(made["channels"][0]["peak_dbfs"], json!(-12.04), "{made}");
    // Le fichier décodé pour la mesure ne reste pas.
    assert!(!fixture.work.join(".lmm-measure.wav").exists());
    let read = fixture.value(&module, "measure(shared('a.flac'))");
    assert_eq!(read["duration_s"], json!(1.0));
    assert_eq!(fixture.state(&module)["render"]["format"], "flac");
}

#[test]
fn clipping_is_a_warning_and_the_measure_counts_it() {
    let fixture = Fixture::new();
    let module = fixture.module("sox");
    fixture.mode("clipped");
    let made = fixture.value(&module, "sox('a.wav', output='loud.wav')");
    let warning = made["warnings"][0].as_str().expect("warning");
    assert!(
        warning.contains("clipped") && warning.ends_with("/shared/loud.wav"),
        "{warning}"
    );
    assert!(
        made["channels"][0]["full_scale_samples"]
            .as_u64()
            .is_some_and(|count| count > 0),
        "{made}"
    );
}

const SOX_FAILURES: [(&str, &str); 5] = [
    ("truncated", "end of an input too soon"),
    ("empty", "no sound sample"),
    ("nofile", "wrote no file"),
    ("fail", "ended with code 3: boom"),
    ("hang", "did not finish in 1 seconds"),
];

#[test]
fn counter_proof_sox_ends_with_code_0_for_each_wrong_result() {
    let fixture = Fixture::new();
    for (mode, _) in &SOX_FAILURES[..3] {
        let out = fixture.work.join(".lmm-alone.wav");
        let code = fixture.alone("sox", mode, &["a.wav", out.to_str().expect("path")]);
        assert_eq!(code, Some(0), "{mode}");
    }
}

#[test]
fn what_sox_reports_or_leaves_undone_is_an_error_and_the_last_file_stays() {
    let fixture = Fixture::new();
    let module = fixture.module("sox");
    let call = "sox('a.wav', output='x.wav', timeout=1)";
    fixture.value(&module, call);
    let before = fs::read(fixture.shared.join("x.wav")).expect("sound");
    for (mode, expected) in SOX_FAILURES {
        fixture.mode(mode);
        let why = fixture.refusal(&module, call, "RenderError");
        assert!(why.contains(expected), "{mode}: {why}");
        assert_eq!(fixture.exchanged(), ["x.wav"], "{mode}");
        assert_eq!(
            fs::read(fixture.shared.join("x.wav")).expect("sound"),
            before,
            "{mode}"
        );
    }
}

#[test]
fn each_script_receives_the_names_of_its_engine_and_the_memory_of_its_description() {
    let fixture = Fixture::new();
    for (engine, names, gib) in [
        ("ffmpeg", "RenderError ffmpeg probe shared", 8_u64),
        (
            "imagemagick",
            "RenderError compare identify magick shared",
            2,
        ),
        ("sox", "RenderError measure shared sox", 2),
    ] {
        let module = fixture.module(engine);
        let seen = fixture.value(
            &module,
            "[' '.join(sorted(n for n in globals() if n not in ('__name__', '__builtins__', 'json', 'os'))), \
             __import__('resource').getrlimit(__import__('resource').RLIMIT_AS)[0]]",
        );
        assert_eq!(seen, json!([names, gib << 30]), "{engine}");
    }
}

#[test]
fn a_memory_bound_outside_its_range_is_refused() {
    for (gib, accepted) in [(1, false), (2, true), (16, true), (17, false)] {
        let text = include_str!("../engines/sox.toml")
            .replacen("name = \"sox\"", "name = \"bound\"", 1)
            .replacen("order = ", "order = 10", 1)
            .replacen("[cli]\n", &format!("[cli]\nmemory_gib = {gib}\n"), 1);
        // Les fichiers embarqués que la description nomme restent ceux du produit.
        let read = Catalog::extended(&[("bound.toml", text.leak())]);
        match read {
            Ok(_) => assert!(accepted, "{gib}"),
            Err(error) => assert!(
                !accepted && error.reason.contains("cli.memory_gib"),
                "{gib}: {}",
                error.reason
            ),
        }
    }
}

#[test]
fn the_policy_of_imagemagick_is_part_of_its_sandbox() {
    assert!(
        cli("imagemagick")
            .sandbox
            .read
            .iter()
            .any(|path| path == "/etc/ImageMagick-7")
    );
}

#[test]
fn a_missing_program_makes_the_engine_unavailable() {
    for (engine, missing) in [
        ("ffmpeg", "application"),
        ("ffmpeg", "probe"),
        ("imagemagick", "application"),
        ("sox", "application"),
    ] {
        let fixture = Fixture::new();
        let module = fixture.module_without(engine, Some(missing));
        match module.execute("pass\n", 30, &fixture.work) {
            Err(ModuleError::Unavailable(reason)) => {
                assert!(reason.contains("absent"), "{engine}: {reason}");
            }
            other => panic!("{engine} {missing}: the script ran: {other:?}"),
        }
        assert!(!module.health().connected, "{engine}");
    }
}

#[test]
fn an_output_that_cannot_be_written_is_told_by_the_engine_not_by_a_python_error() {
    let fixture = Fixture::new();
    for (engine, function, extension) in [
        ("ffmpeg", "ffmpeg", "mp4"),
        ("imagemagick", "magick", "png"),
        ("sox", "sox", "wav"),
    ] {
        let module = fixture.module(engine);
        // `/usr` est monté en lecture dans le bac : le programme lui-même dit qu'il ne peut pas écrire.
        let call = format!("{function}('a', output='/usr/lmm-probe.{extension}')");
        let refused = fixture.refusal(&module, &call, "RenderError");
        assert!(refused.contains("ended with code"), "{engine}: {refused}");
        let call = format!("{function}('a', output='absent/x.{extension}')");
        let missing = fixture.refusal(&module, &call, "ValueError");
        assert!(missing.contains("does not exist"), "{engine}: {missing}");
    }
}
