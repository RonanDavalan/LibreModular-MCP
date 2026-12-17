//! Les moteurs `rawtherapee` et `darktable` contre de faux programmes : ce que le Hub garantit à une image
//! développée.
//!
//! Pourquoi ce module existe
//! Les deux programmes sortent à zéro pour des résultats faux : RawTherapee écarte un réglage qu'il ne connaît
//! pas et remplace une valeur de liste, darktable ignore un module inconnu et peut ne rien écrire. Chaque faux
//! programme se conduit comme le vrai, selon le mode que le test écrit dans le répertoire de travail ; les
//! contre-preuves le montrent sortir à zéro, et les tests disent que le moteur refuse avec la raison.
//! Aucun des deux programmes n'est requis ; les moteurs réels sont essayés par le pilote du projet.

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

/// L'en-tête d'une image de la taille et du format demandés, que le moteur relit.
const FAKE_HEAD: &str = r##"#!/usr/bin/python3
import json, os, re, struct, sys

args = sys.argv[1:]
work = os.environ.get("LMM_WORK_DIR", os.getcwd())
mode_file = os.path.join(work, "mode")
mode = open(mode_file, encoding="utf-8").read().strip() if os.path.isfile(mode_file) else "ok"


def note(name, **said):
    with open(os.path.join(work, name + ".log"), "a", encoding="utf-8") as log:
        log.write(json.dumps(dict(said, args=args)) + "\n")


def image(path, width, height, bits, packet=b""):
    extension = os.path.splitext(path)[1]
    if extension == ".png":
        data = b"\x89PNG\r\n\x1a\n" + struct.pack(">I4sIIBBBBBI", 13, b"IHDR", width, height, bits, 2, 0, 0, 0, 0)
        data += struct.pack(">I4s", len(packet), b"iTXt") + packet + bytes(4)
    elif extension == ".tif":
        data = struct.pack("<2sHIH", b"II", 42, 8, 3)
        for tag, value in ((256, width), (257, height), (258, bits)):
            data += struct.pack("<HHII", tag, 4, 1, value)
        data += packet
    else:
        app1 = b"\xff\xe1" + struct.pack(">H", len(packet) + 2) + packet if packet else b""
        data = b"\xff\xd8" + app1 + b"\xff\xc0" + struct.pack(">HBHHB3s", 11, bits, height, width, 1, bytes(3))
        data += b"\xff\xd9"
    with open(path, "wb") as out:
        out.write(data)
"##;

/// Le faux `rawtherapee-cli` : il connaît deux sections, écrit à côté de l'image le profil qu'il a appliqué.
const FAKE_RAWTHERAPEE: &str = r##"
import configparser

KNOWN = {"Exposure": {"Compensation": "0", "CurveMode": "Standard"}, "MetaData": {"Mode": "1"},
         "Resize": {"Enabled": "false", "AppliesTo": "", "Method": "", "DataSpecified": "3", "Width": "8000",
                    "Height": "5000", "AllowUpscaling": "false"}}
note("rawtherapee")
if "-O" not in args:
    sys.exit(2)
out, bits, applied = args[args.index("-O") + 1], 8, {name: dict(keys) for name, keys in KNOWN.items()}
for place, word in enumerate(args):
    if word == "-p":
        layer = configparser.RawConfigParser()
        layer.optionxform = str
        layer.read(args[place + 1], encoding="utf-8")
        for section in layer.sections():
            for key, value in layer.items(section):
                if key in applied.get(section, {}):
                    applied[section][key] = "Standard" if key == "CurveMode" and value != "Perceptual" else value
    if word.startswith("-b"):
        bits = int(word[2:])
if mode == "fail":
    print("Error loading file: %s" % args[-1])
    sys.exit(254)
if mode == "nofile":
    sys.exit(0)
width, height = int(applied["Resize"]["Width"]), int(applied["Resize"]["Height"])
if applied["Resize"]["Enabled"] == "true":
    height = width * 5 // 8
image(out, width, height, 8 if mode == "shallow" else bits)
with open(out + ".pp3", "w", encoding="utf-8") as handle:
    for section, keys in applied.items():
        handle.write("[%s]\n" % section + "".join("%s=%s\n" % item for item in keys.items()) + "\n")
"##;

/// Le faux `darktable-cli` : il applique les modules qu'il connaît, les note dans l'image et sort à zéro.
const FAKE_DARKTABLE: &str = r##"
KNOWN = ("exposure", "filmicrgb", "sigmoid", "vignette", "crop", "velvia")
note("darktable", threads=os.environ.get("OMP_NUM_THREADS"))
source, history, out = args[:3]
with open(history, encoding="utf-8") as handle:
    asked = re.findall(r"<rdf:li [^>]*/>", handle.read())
if mode == "nofile":
    print("[imageio] could not export")
    sys.exit(0)
items = [item for item in asked if re.search(r'operation="(\w+)"', item).group(1) in KNOWN]
if mode == "altered":
    items = [re.sub(r'params="\w\w', 'params="7f', item) for item in items]
items.append('<rdf:li darktable:operation="flip" darktable:enabled="1" darktable:modversion="2" '
             'darktable:params="ffffffff"/>')
packet = ('<x:xmpmeta xmlns:x="adobe:ns:meta/"><rdf:RDF xmlns:rdf="http://www.w3.org/1999/02/22-rdf-syntax-ns#">'
          '<rdf:Description xmlns:darktable="http://darktable.sf.net/"><darktable:history><rdf:Seq>%s</rdf:Seq>'
          '</darktable:history></rdf:Description></rdf:RDF></x:xmpmeta>' % "".join(items)).encode()
width, height = 8000, 5000
if "--width" in args:
    width = int(args[args.index("--width") + 1])
    height = width * 5 // 8
bits = 8
for word in args:
    if word.startswith("plugins/imageio/format/%s/bpp=" % ("png" if out.endswith(".png") else "tiff")):
        bits = int(word.rsplit("=", 1)[1]) if not out.endswith(".jpg") else 8
image(out, width, height, bits, packet)
"##;

struct Fixture {
    base: tempfile::TempDir,
    work: PathBuf,
    shared: PathBuf,
}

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

impl Fixture {
    fn new() -> Fixture {
        let base = common::private_tempdir();
        let root = base.path();
        for name in ["work", "shared", "home", "profiles", "styles"] {
            private_directory(&root.join(name));
        }
        for (name, body) in [
            ("rawtherapee", FAKE_RAWTHERAPEE),
            ("darktable", FAKE_DARKTABLE),
        ] {
            let path = root.join(name);
            fs::write(&path, format!("{FAKE_HEAD}{body}")).expect("fake");
            fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).expect("mode");
        }
        fs::write(
            root.join("profiles/Auto-Matched Curve - ISO Low.pp3"),
            "[Exposure]\nCompensation=0.1\n",
        )
        .expect("profile");
        fs::write(root.join("shared/photo.cr3"), "raw").expect("photo");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            base,
        }
    }

    fn module(&self, engine: &str) -> InkscapeModule {
        let mut paths = default_paths(cli(engine));
        paths.insert("application".to_owned(), self.base.path().join(engine));
        let (key, folder) = if engine == "rawtherapee" {
            ("profiles", "profiles")
        } else {
            ("styles", "styles")
        };
        paths.insert(key.to_owned(), self.base.path().join(folder));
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

    fn run(&self, module: &InkscapeModule, source: &str) -> ExecReply {
        module
            .execute(&format!("import json, os\n{source}\n"), 30, &self.work)
            .expect("execute")
    }

    fn value(&self, module: &InkscapeModule, call: &str) -> Value {
        let reply = self.run(
            module,
            &format!("print('LMM_RESULT: ' + json.dumps({call}))"),
        );
        assert!(reply.ok, "{reply:?}");
        reply.result
    }

    fn refusal(&self, module: &InkscapeModule, call: &str) -> String {
        let reply = self.run(module, call);
        assert!(!reply.ok, "{call}: {reply:?}");
        reply.error["message"].as_str().expect("message").to_owned()
    }

    fn mode(&self, mode: &str) {
        fs::write(self.work.join("mode"), mode).expect("mode");
    }

    fn launches(&self, name: &str) -> Vec<Value> {
        fs::read_to_string(self.work.join(format!("{name}.log")))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("a log line"))
            .collect()
    }

    /// Les fichiers du répertoire d'échange, sans la photographie.
    fn produced(&self) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(&self.shared)
            .expect("shared")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| name != "photo.cr3")
            .collect();
        names.sort();
        names
    }
}

#[test]
fn rawtherapee_stacks_its_layers_and_reads_back_what_was_applied() {
    let fixture = Fixture::new();
    let module = fixture.module("rawtherapee");
    let made = fixture.value(
        &module,
        "develop('photo.cr3', 'a.jpg', settings={'Exposure': {'Compensation': 0.5}}, long_edge=1600)",
    );
    assert_eq!(
        (made["format"].as_str(), made["width"].as_u64()),
        (Some("JPEG"), Some(1600)),
        "{made}"
    );
    let args = fixture.launches("rawtherapee")[0]["args"].clone();
    let layers: Vec<&str> = args
        .as_array()
        .expect("args")
        .iter()
        .filter_map(Value::as_str)
        .filter(|word| word.ends_with(".pp3") && !word.contains(".lmm-"))
        .collect();
    assert!(
        layers[0].ends_with("Auto-Matched Curve - ISO Low.pp3")
            && layers[1].ends_with("layer0.pp3")
            && layers[2].ends_with("layer1.pp3"),
        "{layers:?}"
    );
    for (name, bits) in [("b.png", 16), ("c.tif", 16), ("d.tif", 8)] {
        let made = fixture.value(
            &module,
            &format!("develop('photo.cr3', '{name}', bits={bits})"),
        );
        assert_eq!(made["depth_bits"], json!(bits), "{made}");
    }
    assert_eq!(fixture.produced(), ["a.jpg", "b.png", "c.tif", "d.tif"]);
}

#[test]
fn rawtherapee_settings_it_drops_or_replaces_are_refused_and_nothing_is_written() {
    let fixture = Fixture::new();
    // Contre-épreuve : le faux, comme le vrai, sort à zéro pour une clé qu'il ne connaît pas.
    let profile = fixture.work.join("typo.pp3");
    fs::write(&profile, "[Exposure]\nCompansation=1\n").expect("profile");
    let status = Command::new(fixture.base.path().join("rawtherapee"))
        .args(["-p", profile.to_str().expect("path"), "-O"])
        .arg(fixture.work.join("alone.jpg"))
        .env("LMM_WORK_DIR", &fixture.work)
        .status()
        .expect("the fake");
    assert!(status.success());

    let module = fixture.module("rawtherapee");
    for (call, expected) in [
        (
            "develop('photo.cr3', 'a.jpg', settings={'Exposure': {'Compansation': 1}})",
            "[Exposure] Compansation is not a setting",
        ),
        (
            "develop('photo.cr3', 'a.jpg', settings={'Nope': {'X': 1}})",
            "[Nope] X is not a setting",
        ),
        (
            "develop('photo.cr3', 'a.jpg', settings={'Exposure': {'CurveMode': 'Banana'}})",
            "was not taken: Standard was applied",
        ),
        (
            "open('k.pp3', 'w').write('[Exposure]\\nOther=1\\n')\n\
             develop('photo.cr3', 'a.jpg', profiles=[os.path.abspath('k.pp3')])",
            "[Exposure] Other is not a setting",
        ),
        (
            "develop('photo.cr3', 'a.jpg', profiles=['nothing'])",
            "neither a bundled profile",
        ),
        (
            "develop('absent.cr3', 'a.jpg')",
            "is not a file this script can see",
        ),
        ("develop('photo.cr3', 'a.bmp')", "output is a .jpg"),
        ("develop('photo.cr3', 'a.jpg', bits=16)", "bits is 8"),
    ] {
        let said = fixture.refusal(&module, call);
        assert!(said.contains(expected), "{call}: {said}");
    }
    for (mode, expected) in [
        ("fail", "Error loading file"),
        ("nofile", "ended with code 0"),
    ] {
        fixture.mode(mode);
        let said = fixture.refusal(&module, "develop('photo.cr3', 'a.jpg')");
        assert!(said.contains(expected), "{mode}: {said}");
    }
    fixture.mode("shallow");
    let said = fixture.refusal(&module, "develop('photo.cr3', 'a.png', bits=16)");
    assert!(said.contains("a 16-bit PNG was asked"), "{said}");
    assert!(fixture.produced().is_empty(), "{:?}", fixture.produced());
}

#[test]
fn darktable_writes_the_style_then_the_settings_and_keeps_every_thread() {
    let fixture = Fixture::new();
    let module = fixture.module("darktable");
    fs::write(
        fixture.shared.join("s.dtstyle"),
        "<darktable_style><style>\
         <plugin><num>2</num><module>2</module><operation>velvia</operation><op_params>0000c8410000803f</op_params>\
         <enabled>1</enabled></plugin>\
         <plugin><num>1</num><module>6</module><operation>exposure</operation><op_params>00</op_params>\
         <enabled>1</enabled></plugin></style></darktable_style>",
    )
    .expect("style");
    let made = fixture.value(
        &module,
        "(os.environ.__setitem__('OMP_NUM_THREADS', '4'), develop('photo.cr3', 'a.jpg', \
         style=os.path.join(os.environ['LMM_SHARED_DIR'], 's.dtstyle'), \
         settings={'sigmoid': {'contrast': 2.0}}, long_edge=1600))[1]",
    );
    assert_eq!(
        made["history"],
        json!(["exposure", "velvia", "sigmoid", "flip"]),
        "{made}"
    );
    // Avec moins de fils que de processeurs, darktable laisse le reste de l'image noir.
    assert_eq!(fixture.launches("darktable")[0]["threads"], Value::Null);

    for name in ["b.jpg", "b.png"] {
        let made = fixture.value(
            &module,
            &format!("develop('photo.cr3', '{name}', metadata=False, long_edge=600)"),
        );
        assert_eq!(made["width"], json!(600), "{made}");
        let data = fs::read(fixture.shared.join(name)).expect("image");
        assert!(!data.windows(8).any(|part| part == b"xmpmeta "), "{name}");
        assert!(!data.windows(8).any(|part| part == b"<x:xmpme"), "{name}");
    }
}

#[test]
fn darktable_entries_it_does_not_apply_are_refused_and_nothing_is_written() {
    let fixture = Fixture::new();
    let module = fixture.module("darktable");
    for (call, expected) in [
        // `bloom` s'écrit, mais le faux ne le connaît pas : il l'ignore et sort à zéro.
        (
            "develop('photo.cr3', 'a.jpg', settings={'bloom': {}})",
            "did not apply bloom",
        ),
        (
            "develop('photo.cr3', 'a.jpg', settings={'nothing': {}})",
            "not a module",
        ),
        (
            "develop('photo.cr3', 'a.jpg', settings={'exposure': {'ev': 1}})",
            "has no field",
        ),
        (
            "develop('photo.cr3', 'a.jpg', settings={'exposure': {'exposure': 40}})",
            "from -18 to 18",
        ),
        (
            "develop('photo.cr3', 'a.jpg', settings={'crop': {'left': 0.5, 'right': 0.55}})",
            "at least a tenth",
        ),
        (
            "develop('photo.cr3', 'a.jpg', style='nothing')",
            "neither a shipped style",
        ),
        (
            "develop('photo.cr3', 'a.tif', metadata=False)",
            "metadata=False",
        ),
        (
            "develop('photo.cr3', 'a.jpg', xmp='photo.cr3', settings={})",
            "give it alone",
        ),
        ("develop('photo.cr3', 'a$x.jpg')", "holds '$'"),
    ] {
        let said = fixture.refusal(&module, call);
        assert!(said.contains(expected), "{call}: {said}");
    }
    for (mode, expected) in [
        ("altered", "did not apply exposure"),
        ("nofile", "wrote no image"),
    ] {
        fixture.mode(mode);
        let said = fixture.refusal(
            &module,
            "develop('photo.cr3', 'a.jpg', settings={'exposure': {'exposure': 1.0}})",
        );
        assert!(said.contains(expected), "{mode}: {said}");
    }
    assert!(fixture.produced().is_empty(), "{:?}", fixture.produced());
}
