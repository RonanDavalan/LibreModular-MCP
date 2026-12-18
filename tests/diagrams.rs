//! Les moteurs `drawio` et `dia` contre de faux programmes.
//!
//! Pourquoi ce module existe
//! draw.io et Dia sortent à zéro et rendent un fichier pour presque tout dessin faux : une flèche sans cible, une
//! forme sans géométrie, un type d'objet inconnu, un dossier de sortie absent. L'amorce lit le dessin avant de le
//! confier au programme et relit ce qu'il a écrit ; les faux jouent ces cas et notent les arguments, l'environnement et
//! le dessin qu'ils reçoivent ; la description, les amorces et le bac sont les vrais.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::Arc;

use common::binary::BINARY;
use libremodular_mcp::config::Limits;
use libremodular_mcp::engines::{Catalog, CliSpec, Connection};
use libremodular_mcp::modules::inkscape::{InkscapeModule, default_paths};
use libremodular_mcp::modules::{ExecReply, Module};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

const FAKE_DRAWIO: &str = include_str!("fixtures/drawio/drawio");
const FAKE_DIA: &str = include_str!("fixtures/dia/dia");

const CELLS: &str = r#"<mxCell id="a" value="Read" style="rounded=1;" vertex="1" parent="1"><mxGeometry x="10" y="10" width="80" height="40" as="geometry"/></mxCell>
<mxCell id="b" value="Write" style="rounded=1;" vertex="1" parent="1"><mxGeometry x="200" y="10" width="80" height="40" as="geometry"/></mxCell>
<mxCell id="e" edge="1" parent="1" source="a" target="b"><mxGeometry relative="1" as="geometry"/></mxCell>"#;
const COMPRESSED: &str = "jZDBDsIgDIafpncED95R58WHIKEZJCALorK3l9DOZYclHkj6f+X/mxaUjnXIZnL3ZDGAuoDSOaVCVawaQwApvAV1BilFeyCvO91D74rJZHyUfwyGDG8TXkjk5hlhLlh3YzvizAFTxJLn9mUx0FQxb+XH2+IInRg59KPjzCMz8yQ9/nLXDVrBSyxyPVbvbW75BQ==";

fn drawing(cells: &str) -> String {
    format!(
        r#"<mxfile><diagram name="Page-1"><mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/>{cells}</root></mxGraphModel></diagram></mxfile>"#
    )
}

fn dia_object(id: &str, kind: &str, extra: &str) -> String {
    format!(
        r##"<dia:object type="{kind}" version="0" id="{id}"><dia:attribute name="obj_bb"><dia:rectangle val="1,1;5,3"/></dia:attribute>{extra}</dia:object>"##
    )
}

fn dia(objects: &str) -> String {
    format!(
        r#"<?xml version="1.0" encoding="UTF-8"?><dia:diagram xmlns:dia="http://www.lysator.liu.se/~alla/dia/"><dia:layer name="Background" visible="true" active="true">{objects}</dia:layer></dia:diagram>"#
    )
}

struct Engine {
    name: &'static str,
    program: &'static str,
    fake: &'static str,
    files: [&'static str; 3],
}

const DRAWIO: Engine = Engine {
    name: "drawio",
    program: "drawio",
    fake: FAKE_DRAWIO,
    files: ["drawio.pdf", "drawio.png", "drawio.svg"],
};
const DIA: Engine = Engine {
    name: "dia",
    program: "dia",
    fake: FAKE_DIA,
    files: ["dia.pdf", "dia.png", "dia.svg"],
};

fn cli(name: &str) -> &'static CliSpec {
    match &Catalog::embedded().get(name).expect("engine").connection {
        Connection::Cli(cli) => cli,
        other => panic!("{name} is not a cli engine: {other:?}"),
    }
}

struct Fixture {
    engine: &'static Engine,
    base: tempfile::TempDir,
    work: PathBuf,
    shared: PathBuf,
}

impl Fixture {
    fn new(engine: &'static Engine) -> Fixture {
        let base = common::private_tempdir();
        let root = base.path();
        for name in ["work", "shared", "home", "install"] {
            fs::create_dir(root.join(name)).expect("directory");
            fs::set_permissions(root.join(name), fs::Permissions::from_mode(0o700)).expect("mode");
        }
        let program = root.join("install").join(engine.program);
        fs::write(&program, engine.fake).expect("fake");
        fs::set_permissions(&program, fs::Permissions::from_mode(0o700)).expect("mode");
        Fixture {
            work: root.join("work"),
            shared: root.join("shared"),
            engine,
            base,
        }
    }

    fn module(&self, mode: &str) -> InkscapeModule {
        let root = self.base.path();
        let mut paths = default_paths(cli(self.engine.name));
        paths.insert(
            "application".to_owned(),
            root.join("install").join(self.engine.program),
        );
        let read = [root.join("install").display().to_string()];
        fs::write(root.join("install/mode"), mode).expect("mode");
        InkscapeModule::from_engine(
            self.engine.name,
            cli(self.engine.name),
            paths,
            Limits::default(),
            vec![
                ("HOME".into(), root.join("home").into_os_string()),
                ("LMM_CANARY".into(), "secret".into()),
                ("DISPLAY".into(), ":0".into()),
            ],
            Arc::new(HubWorkFiles),
        )
        .with_exchange_dir(Some(self.shared.clone()))
        .with_sandbox(Arc::new(Sandbox::new(BINARY.into()).with_roots(&read, &[])))
    }

    fn run(&self, mode: &str, source: &str) -> ExecReply {
        self.module(mode)
            .execute(source, 60, &self.work)
            .expect("execute")
    }

    fn state(&self) -> Value {
        self.module("ok")
            .state(&self.base.path().join("capture.png"), &self.work)
            .expect("state")
            .state
    }

    fn noted(&self) -> Vec<Value> {
        fs::read_to_string(self.work.join("fake.log"))
            .unwrap_or_default()
            .lines()
            .map(|line| serde_json::from_str(line).expect("line"))
            .collect()
    }

    fn names(&self, directory: &PathBuf) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(directory)
            .expect("directory")
            .map(|entry| {
                entry
                    .expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .into_owned()
            })
            .filter(|name| name != "fake.log" && name != "render.json")
            .collect();
        names.sort();
        names
    }

    fn shared_names(&self) -> Vec<String> {
        self.names(&self.shared)
    }

    /// Le dessin est refusé avant le lancement, avec `expected` dans l'erreur ; les fichiers précédents restent.
    fn refused(&self, source: &str, expected: &str) {
        let before = self.noted().len();
        let reply = self.run("ok", source);
        let said = format!("{} {}", reply.error, reply.stderr);
        assert!(!reply.ok, "the drawing is drawn: {source}");
        assert!(said.contains(expected), "{expected:?} is not in {said}");
        assert_eq!(
            self.noted().len(),
            before,
            "the program was started for {source}"
        );
    }
}

fn said(reply: &ExecReply) -> String {
    format!("{} {}", reply.error, reply.stderr)
}

fn args(call: &Value) -> Vec<&str> {
    call["args"]
        .as_array()
        .expect("args")
        .iter()
        .map(|arg| arg.as_str().expect("text"))
        .collect()
}

#[test]
fn a_draw_io_diagram_is_exported_three_times_without_window_and_without_chromiums_own_sandbox() {
    let fixture = Fixture::new(&DRAWIO);
    assert_eq!(fixture.state(), json!({"render": null, "document": null}));
    let source = drawing(CELLS);
    let reply = fixture.run("ok", &source);
    assert!(reply.ok, "{}", said(&reply));
    assert_eq!(fixture.shared_names(), DRAWIO.files);
    assert_eq!(reply.result["shapes"], 2, "{}", reply.result);
    assert_eq!(
        reply.result["files"],
        json!(["drawio.png", "drawio.svg", "drawio.pdf"])
    );
    let noted = fixture.noted();
    assert_eq!(
        noted
            .iter()
            .map(|call| call["kind"].as_str().expect("kind"))
            .collect::<Vec<_>>(),
        ["svg", "pdf", "png"]
    );
    for call in &noted {
        let flags = args(call);
        for flag in [
            "--no-sandbox",
            "--ozone-platform=headless",
            "--disable-gpu",
            "--export",
            "--normalize",
        ] {
            assert!(flags.contains(&flag), "{flag} is missing: {flags:?}");
        }
        assert_eq!(call["source"], source);
        assert_eq!(call["fsize"], 256 * 1024 * 1024);
        let env = &call["env"];
        assert_eq!(env["DISPLAY"], Value::Null, "{env}");
        assert_eq!(env["XDG_RUNTIME_DIR"], Value::Null, "{env}");
    }
    let png = args(&noted[2]);
    assert!(
        png.windows(2).any(|pair| pair == ["--scale", "2"]),
        "{png:?}"
    );
    assert!(
        png.windows(2).any(|pair| pair == ["--border", "16"]),
        "{png:?}"
    );
    let pdf = args(&noted[1]);
    assert!(
        pdf.contains(&"--all-pages") && pdf.contains(&"--crop"),
        "{pdf:?}"
    );
    let state = fixture.state();
    assert_eq!(state["render"]["width"], 200, "{state}");
    assert_eq!(state["render"]["changed"], false);
    assert_eq!(
        state["document"],
        json!({"pages": 1, "shapes": 2, "connectors": 1, "warnings": []})
    );
}

#[test]
fn a_large_draw_io_diagram_is_drawn_at_its_own_size_and_a_compressed_page_is_read() {
    let fixture = Fixture::new(&DRAWIO);
    let wide = CELLS.replace(r#"x="200""#, r#"x="2900""#);
    assert!(fixture.run("ok", &drawing(&wide)).ok);
    let png = args(&fixture.noted()[2])
        .iter()
        .map(|arg| (*arg).to_owned())
        .collect::<Vec<_>>();
    assert!(
        png.windows(2).any(|pair| pair == ["--scale", "1.347"]),
        "{png:?}"
    );
    let compressed = format!(r#"<mxfile><diagram name="C">{COMPRESSED}</diagram></mxfile>"#);
    let reply = fixture.run("ok", &compressed);
    assert!(reply.ok, "{}", said(&reply));
    assert_eq!(fixture.state()["document"]["shapes"], 1);
    let pages = format!(
        r#"<mxfile><diagram name="A">{0}</diagram><diagram name="B">{0}</diagram></mxfile>"#,
        r#"<mxGraphModel><root><mxCell id="0"/><mxCell id="1" parent="0"/><mxCell id="a" value="x" vertex="1" parent="1"><mxGeometry width="10" height="10" as="geometry"/></mxCell></root></mxGraphModel>"#
    );
    assert!(fixture.run("pages2", &pages).ok);
    assert_eq!(fixture.state()["document"]["pages"], 2);
}

#[test]
fn a_draw_io_diagram_that_would_be_drawn_wrong_is_refused_before_the_program_starts() {
    let fixture = Fixture::new(&DRAWIO);
    assert!(fixture.run("ok", &drawing(CELLS)).ok);
    let png = fs::read(fixture.shared.join("drawio.png")).expect("png");
    let cases: Vec<(String, &str)> = vec![
        (
            drawing(&CELLS.replace(r#"target="b""#, r#"target="zz""#)),
            "target='zz', which is no cell",
        ),
        (
            drawing(&CELLS.replace(r#"source="a" target="b""#, "")),
            "has neither source=",
        ),
        (
            drawing(&CELLS.replace(
                r#"<mxGeometry x="10" y="10" width="80" height="40" as="geometry"/>"#,
                "",
            )),
            "has no <mxGeometry",
        ),
        (
            drawing(&CELLS.replace(r#"id="b""#, r#"id="a""#)),
            "the id 'a' is used twice",
        ),
        (
            drawing(&CELLS.replace(r#"parent="1""#, r#"parent="9""#)),
            "parent '9', which does not exist",
        ),
        (
            drawing(&CELLS.replace(
                r#"rounded=1;"#,
                "shape=image;image=https://example.invalid/x.png;",
            )),
            "only a data: URI is drawn",
        ),
        (
            drawing(&CELLS.replace(
                r#"value="Read""#,
                r#"value="&lt;img src=&quot;file:///etc/passwd&quot;&gt;""#,
            )),
            "loads 'file:///etc/passwd'",
        ),
        (
            drawing(&CELLS.replace(r#"value="Read""#, r#"value="&lt;iframe src=x&gt;""#)),
            "holds a <iframe> tag",
        ),
        (
            drawing(&CELLS.replace(r#"width="80" height="40""#, r#"width="80" height="forty""#)),
            "the height of shape 'a' is 'forty'",
        ),
        (
            drawing(&CELLS.replace(r#"x="200""#, r#"x="900000""#)),
            "more than the 8000 the engine draws",
        ),
        (
            drawing(&CELLS.replace(r#"x="200""#, r#"x="nan""#)),
            "not a finite number",
        ),
        (
            drawing(CELLS).replace(r#"<mxCell id="1" parent="0"/>"#, ""),
            "cell 'a' has parent '1', which does not exist",
        ),
        (
            drawing(CELLS).replace(r#"<mxCell id="0"/>"#, ""),
            "needs the root cell",
        ),
        (drawing(""), "has no shape and no connector"),
        (
            drawing(&CELLS.replace(r#"width="80" height="40""#, r#"width="-80" height="40""#)),
            "shape 'a' has a negative size",
        ),
        (
            drawing(r#"<mxCell parent="1" vertex="1"/>"#),
            "a cell has no id",
        ),
        (
            r#"<mxfile><diagram name="x"><mxGraphModel/></diagram></mxfile>"#.to_owned(),
            "has no <root>",
        ),
        (
            r#"<mxfile><diagram name="x">  </diagram></mxfile>"#.to_owned(),
            "page 'x' of the diagram is empty",
        ),
        (
            format!("<!DOCTYPE mxfile [<!ENTITY a \"b\">]>{}", drawing(CELLS)),
            "declares a DOCTYPE",
        ),
        (
            "<mxfile><diagram><oops".to_owned(),
            "is not well-formed XML",
        ),
        ("hello world".to_owned(), "is not well-formed XML"),
        ("<svg/>".to_owned(), "the root element is <svg>"),
        ("<mxfile/>".to_owned(), "has no <diagram> page"),
        (
            "<mxfile><diagram name=\"x\">%%%</diagram></mxfile>".to_owned(),
            "neither XML nor draw.io's compressed form",
        ),
        ("  \n".to_owned(), "The diagram is empty"),
    ];
    for (source, expected) in &cases {
        fixture.refused(source, expected);
        assert_eq!(
            fs::read(fixture.shared.join("drawio.png")).expect("png"),
            png,
            "{expected}"
        );
    }
    assert_eq!(fixture.shared_names(), DRAWIO.files);
}

#[test]
fn what_draw_io_does_wrong_after_a_good_diagram_is_said_and_leaves_no_file() {
    let fixture = Fixture::new(&DRAWIO);
    assert!(fixture.run("ok", &drawing(CELLS)).ok);
    for (mode, expected) in [
        (
            "fail",
            "could not export the SVG (code 1): Error: Export failed:",
        ),
        ("silent", "could not export the SVG (code 0)"),
        ("empty", "could not export the SVG (code 0)"),
        ("killed", "draw.io was ended by SIGTRAP"),
        ("badpng", "draw.io wrote a PNG that is not one"),
    ] {
        let reply = fixture.run(mode, &drawing(CELLS));
        assert!(!reply.ok, "{mode}");
        let text = said(&reply);
        assert!(text.contains(expected), "{expected:?} is not in {text}");
        assert!(
            !text.contains("Fontconfig"),
            "the noise of Electron is not repeated: {text}"
        );
        assert_eq!(fixture.shared_names(), DRAWIO.files, "{mode}");
    }
    let reply = fixture.run("onlypng", &drawing(CELLS));
    assert!(!reply.ok);
    assert!(
        said(&reply).contains("Unknown export format: svg"),
        "{}",
        said(&reply)
    );
    assert_eq!(fixture.shared_names(), DRAWIO.files);
}

#[test]
fn a_dia_diagram_is_exported_three_times_without_window() {
    let fixture = Fixture::new(&DIA);
    assert_eq!(fixture.state(), json!({"render": null, "document": null}));
    let line = dia_object(
        "O2",
        "Standard - Line",
        r#"<dia:connections><dia:connection handle="0" to="O0" connection="4"/><dia:connection handle="1" to="O1" connection="3"/></dia:connections>"#,
    );
    let source = dia(&format!(
        "{}{}{}",
        dia_object("O0", "Flowchart - Box", ""),
        dia_object("O1", "Flowchart - Box", ""),
        line
    ));
    let reply = fixture.run("ok", &source);
    assert!(reply.ok, "{}", said(&reply));
    assert_eq!(fixture.shared_names(), DIA.files);
    let noted = fixture.noted();
    assert_eq!(
        noted
            .iter()
            .map(|call| call["kind"].as_str().expect("kind"))
            .collect::<Vec<_>>(),
        ["svg", "pdf", "png"]
    );
    for call in &noted {
        let flags = args(call);
        assert_eq!(flags.first(), Some(&"-n"), "{flags:?}");
        assert_eq!(call["source"], source);
        assert_eq!(call["fsize"], 256 * 1024 * 1024);
        assert_eq!(call["env"]["DISPLAY"], Value::Null);
    }
    assert_eq!(
        reply.stderr, "",
        "the packaging warning of Debian is not repeated"
    );
    let state = fixture.state();
    assert_eq!(state["render"]["width"], 625, "{state}");
    assert_eq!(
        state["document"],
        json!({"pages": 1, "shapes": 2, "connectors": 1, "warnings": []})
    );
    assert!(
        fixture
            .run("warn", &source)
            .stderr
            .contains("typically too big")
    );
    assert_eq!(
        fixture.state()["document"]["warnings"]
            .as_array()
            .expect("warnings")
            .len(),
        1
    );
}

#[test]
fn the_pdf_of_dia_is_scaled_to_one_page_unless_the_diagram_chose_its_paper() {
    let fixture = Fixture::new(&DIA);
    let objects = dia_object("O0", "Flowchart - Box", "");
    let plain = dia(&objects).replace("<dia:layer", r##"<dia:diagramdata><dia:attribute name="background"><dia:color val="#ffffff"/></dia:attribute></dia:diagramdata><dia:layer"##);
    assert!(fixture.run("ok", &plain).ok);
    let noted = fixture.noted();
    let by_kind = |kind: &str| {
        noted.iter().find(|call| call["kind"] == kind).expect(kind)["source"]
            .as_str()
            .expect("source")
            .to_owned()
    };
    assert_eq!(by_kind("svg"), plain);
    assert_eq!(by_kind("png"), plain);
    let staged = by_kind("pdf");
    assert!(
        staged.contains(r#"name="paper""#)
            && staged.contains(r#"name="is_portrait"><dia:boolean val="false""#),
        "landscape: {staged}"
    );
    assert!(
        staged.contains(r#"name="scaling"><dia:real val="1.0000""#),
        "a small drawing is not enlarged: {staged}"
    );
    assert!(
        !fixture
            .names(&fixture.work)
            .iter()
            .any(|name| name.starts_with(".lmm-")),
        "the staged copy is removed"
    );
    // Un dessin de 100 cm sur 10 est réduit à la place d'une page A4 en paysage.
    let wide = plain.replace("1,1;5,3", "1,1;101,11");
    assert!(fixture.run("ok", &wide).ok);
    let calls = fixture.noted();
    let pdf = calls
        .iter()
        .rev()
        .find(|call| call["kind"] == "pdf")
        .expect("pdf")["source"]
        .as_str()
        .expect("source")
        .to_owned();
    assert!(
        pdf.contains(r#"name="scaling"><dia:real val="0.2646""#),
        "27 cm * 0.98 / 100 cm: {pdf}"
    );
    // Un dessin qui a choisi son papier le garde.
    let chosen = plain.replace("</dia:diagramdata>", r#"<dia:attribute name="paper"><dia:composite type="paper"/></dia:attribute></dia:diagramdata>"#);
    assert!(fixture.run("ok", &chosen).ok);
    let calls = fixture.noted();
    let pdf = calls
        .iter()
        .rev()
        .find(|call| call["kind"] == "pdf")
        .expect("pdf")["source"]
        .as_str()
        .expect("source")
        .to_owned();
    assert_eq!(pdf, chosen);
}

#[test]
fn a_dia_diagram_that_would_be_drawn_wrong_is_refused_before_the_program_starts() {
    let fixture = Fixture::new(&DIA);
    let box_ = dia_object("O0", "Flowchart - Box", "");
    assert!(fixture.run("ok", &dia(&box_)).ok);
    let far = dia_object("O1", "Flowchart - Box", "").replace("5,3", "900000,3");
    let picture = |file: &str| {
        dia_object(
            "O1",
            "Standard - Image",
            &format!(
                r##"<dia:attribute name="file"><dia:string>#{file}#</dia:string></dia:attribute>"##
            ),
        )
    };
    let floating = dia_object(
        "O1",
        "Standard - Line",
        r#"<dia:connections><dia:connection handle="0" to="O9" connection="4"/></dia:connections>"#,
    );
    let placed = |id: &str, x: f64| {
        dia_object(
            id,
            "Flowchart - Box",
            &format!(
                r#"<dia:attribute name="elem_corner"><dia:point val="{x},1"/></dia:attribute><dia:attribute name="elem_width"><dia:real val="4"/></dia:attribute><dia:attribute name="elem_height"><dia:real val="2"/></dia:attribute>"#
            ),
        )
    };
    let joined = |end: &str| {
        dia_object(
            "O2",
            "Standard - Line",
            &format!(
                r#"<dia:attribute name="conn_endpoints"><dia:point val="5,2"/><dia:point val="{end}"/></dia:attribute><dia:connections><dia:connection handle="0" to="O0" connection="4"/><dia:connection handle="1" to="O1" connection="3"/></dia:connections>"#
            ),
        )
    };
    assert!(
        fixture
            .run(
                "ok",
                &dia(&format!(
                    "{}{}{}",
                    placed("O0", 1.0),
                    placed("O1", 9.0),
                    joined("9,2")
                ))
            )
            .ok
    );
    let cases: Vec<(String, &str)> = vec![
        (
            dia(&format!(
                "{}{}{}",
                placed("O0", 1.0),
                placed("O1", 9.0),
                joined("9,6")
            )),
            "object 'O2' ends at 9,6, but connection point 3 of 'O1' is at 9,2",
        ),
        (
            dia(&format!("{box_}{floating}")),
            "connected to 'O9', which is no object",
        ),
        (
            dia(&format!("{box_}{}", box_.replace("Flowchart", "Standard"))),
            "the id 'O0' is used twice",
        ),
        (
            dia(&format!("{box_}{far}")),
            "more than the 600 the engine draws",
        ),
        (
            dia(&format!("{box_}{}", picture("/etc/passwd"))),
            "shows the image file '/etc/passwd'",
        ),
        (
            dia(&format!("{box_}{}", picture("../../etc/passwd"))),
            "only a file of the work or exchange directory",
        ),
        (dia(""), "has no <dia:object>"),
        (
            dia(&box_.replace(r#" id="O0""#, "")),
            "has no id or no type",
        ),
        (
            dia(&format!(
                "{box_}{}",
                dia_object(
                    "O1",
                    "Standard - Line",
                    r#"<dia:connections><dia:connection handle="x" to="O0" connection="4"/></dia:connections>"#
                )
            )),
            "without a numeric handle and connection",
        ),
        (
            dia(&box_.replace("1,1;5,3", "1,1")),
            "has an obj_bb that is not",
        ),
        (
            dia(&box_)
                .replace("<dia:layer", "<dia:nolayer")
                .replace("</dia:layer>", "</dia:nolayer>"),
            "has no <dia:layer",
        ),
        (
            dia(&box_).replace("dia:diagram", "diagram"),
            "the root element is",
        ),
        (
            format!("<!DOCTYPE a [<!ENTITY b \"c\">]>{}", dia(&box_)),
            "declares a DOCTYPE",
        ),
        ("<dia:diagram".to_owned(), "is not well-formed XML"),
        ("".to_owned(), "The diagram is empty"),
    ];
    for (source, expected) in &cases {
        fixture.refused(source, expected);
    }
    assert_eq!(fixture.shared_names(), DIA.files);
}

#[test]
fn what_dia_leaves_out_or_does_wrong_is_said_and_leaves_no_file() {
    let fixture = Fixture::new(&DIA);
    let source = dia(&dia_object("O0", "Flowchart - Box", ""));
    assert!(fixture.run("ok", &source).ok);
    for (mode, expected) in [
        ("badpng", "Dia wrote a PNG that is not one"),
        (
            "unknown",
            "does not know the object types 'Nope - Thing', 'Other - Thing'",
        ),
        ("fail", "could not export the SVG (code 1)"),
        (
            "silent",
            "could not export the SVG (code 0): Warning: Import:",
        ),
        ("killed", "Dia was ended by SIGABRT"),
    ] {
        let reply = fixture.run(mode, &source);
        assert!(!reply.ok, "{mode}");
        let text = said(&reply);
        assert!(text.contains(expected), "{expected:?} is not in {text}");
        assert_eq!(fixture.shared_names(), DIA.files, "{mode}");
        assert!(
            !fixture
                .names(&fixture.shared)
                .iter()
                .any(|name| name.starts_with(".lmm-")),
            "{mode}"
        );
    }
}
