//! Le moteur `pdf` contre un faux interpréteur : ce que le Hub garantit à des formulaires.
//!
//! Pourquoi ce module existe
//! Un formulaire porte des données personnelles : le journal ne doit en recevoir aucune, et une
//! copie faite avec les droits de l'original ne doit pas bloquer l'atelier. Ni pypdf ni Poppler ne
//! sont requis ; le moteur réel est essayé par le pilote du projet.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};
use std::path::Path;
use std::sync::Arc;

use common::binary::BINARY;
use common::hub::{Session, build, config};
use libremodular_mcp::config::Limits;
use libremodular_mcp::engines::{Catalog, CliSpec, Connection};
use libremodular_mcp::modules::inkscape::{InkscapeModule, default_paths};
use libremodular_mcp::modules::{Module, ModuleError};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::json;

/// Des valeurs de formulaire reconnaissables, accents compris.
const VALUES: [&str; 3] = [
    "Zoé-Factice-Çœur",
    "1 85 12 99 999 999",
    "12 allée des Frênes",
];

fn script_with_values() -> String {
    format!(
        "values = {{'nom': '{}', 'numero': '{}', 'adresse': '{}'}}\nprint(values)\n",
        VALUES[0], VALUES[1], VALUES[2]
    )
}

fn cli() -> &'static CliSpec {
    match &Catalog::embedded().get("pdf").expect("pdf").connection {
        Connection::Cli(cli) => cli,
        other => panic!("pdf is not a cli engine: {other:?}"),
    }
}

fn leaked_values(journal: &str) -> Vec<&'static str> {
    VALUES
        .into_iter()
        .filter(|value| journal.contains(value))
        .collect()
}

/// Les appels que le journal reçoit pour `target`, le texte des scripts demandé par l'opérateur.
fn journal_after(apps: &str, target: &str) -> (String, Vec<serde_json::Value>) {
    let base = common::private_tempdir();
    let hub = build(
        base.path(),
        config(&format!("[security]\naudit_script_text = true\n{apps}")),
        Vec::new(),
    );
    let mut session = Session::start(hub.server.clone());
    for background in [false, true] {
        session.request(
            "tools/call",
            json!({"name": "execute_script", "arguments": {
                "target_app": target, "script_content": script_with_values(), "background": background}}),
        );
    }
    session.state(target);
    // La fin d'un travail écrit sa ligne : l'arrêt la fait écrire si elle ne l'est pas encore.
    hub.server.shutdown();
    (hub.audit_text(), hub.audit_rows())
}

#[test]
fn no_value_of_a_form_reaches_the_journal_even_when_scripts_are_journaled() {
    let (journal, rows) = journal_after("[apps.pdf]\nenabled = true\n", "pdf");
    assert!(rows.len() >= 3, "{journal}");
    assert_eq!(leaked_values(&journal), Vec::<&str>::new(), "{journal}");
    assert!(!journal.contains("script_text"), "{journal}");
    assert!(rows[0]["script_sha256"].is_string(), "{journal}");
}

#[test]
fn a_refused_call_to_a_pdf_engine_that_is_not_enabled_keeps_its_values_too() {
    let (journal, rows) = journal_after("[apps.python]\nenabled = true\n", "pdf");
    assert_eq!(rows[0]["status"], "refused", "{journal}");
    assert_eq!(leaked_values(&journal), Vec::<&str>::new(), "{journal}");
}

/// La contre-preuve : la même recherche trouve les valeurs dans le journal d'un autre moteur.
#[test]
fn counter_proof_the_same_search_finds_the_values_of_another_engine() {
    let (journal, _) = journal_after("[apps.python]\nenabled = true\n", "python");
    assert_eq!(leaked_values(&journal), VALUES, "{journal}");
}

fn private_directory(path: &Path) {
    fs::create_dir_all(path).expect("directory");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("mode");
}

/// Le module du moteur, dont l'interpréteur est remplacé par un shell qui exécute le script.
fn module(base: &Path) -> InkscapeModule {
    let fake = base.join("fake-interpreter");
    fs::write(
        &fake,
        "#!/bin/sh\n\
         for argument in \"$@\"; do case \"$argument\" in */lmm-call-*) exec /bin/sh \"$argument\" ;; esac; done\n\
         echo 'pypdf 9.8.7'\n",
    )
    .expect("fake interpreter");
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).expect("mode");
    let mut paths = default_paths(cli());
    paths.insert("interpreter".to_owned(), fake.clone());
    paths.insert("renderer".to_owned(), fake);
    InkscapeModule::from_engine(
        "pdf",
        cli(),
        paths,
        Limits::default(),
        Vec::new(),
        Arc::new(HubWorkFiles),
    )
    .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
}

fn mode_of(path: &Path) -> u32 {
    fs::symlink_metadata(path)
        .expect("metadata")
        .permissions()
        .mode()
        & 0o777
}

#[test]
fn a_copy_that_keeps_the_rights_of_the_original_is_made_private_again() {
    let base = common::private_tempdir();
    let work = base.path().join("work");
    private_directory(&work);
    let module = module(base.path());
    // Le script réussit puis échoue : le document est repris dans les deux cas.
    for end in ["exit 0", "exit 1"] {
        let reply = module
            .execute(&format!("chmod 644 \"$LMM_DOCUMENT\"\n{end}\n"), 30, &work)
            .expect("execute");
        assert_eq!(reply.ok, end == "exit 0", "{reply:?}");
        assert_eq!(mode_of(&work.join("current.pdf")), 0o600, "{end}");
    }
}

#[test]
fn a_document_replaced_by_a_link_is_left_alone_and_then_refused() {
    let base = common::private_tempdir();
    let work = base.path().join("work");
    private_directory(&work);
    let outside = base.path().join("outside");
    fs::write(&outside, "kept").expect("outside");
    fs::set_permissions(&outside, fs::Permissions::from_mode(0o644)).expect("mode");
    let module = module(base.path());
    module.execute("true\n", 30, &work).expect("execute");
    fs::remove_file(work.join("current.pdf")).expect("remove");
    symlink(&outside, work.join("current.pdf")).expect("link");
    match module.execute("true\n", 30, &work) {
        Err(ModuleError::Unavailable(reason)) => {
            assert!(reason.contains("working document"), "{reason}");
        }
        other => panic!("a linked document was used: {other:?}"),
    }
    assert_eq!(mode_of(&outside), 0o644);
}

#[test]
fn a_missing_renderer_makes_the_engine_unavailable() {
    let base = common::private_tempdir();
    let work = base.path().join("work");
    private_directory(&work);
    let mut paths = default_paths(cli());
    paths.insert("renderer".to_owned(), base.path().join("no-pdftoppm"));
    let module = InkscapeModule::from_engine(
        "pdf",
        cli(),
        paths,
        Limits::default(),
        Vec::new(),
        Arc::new(HubWorkFiles),
    )
    .with_sandbox(Arc::new(Sandbox::new(BINARY.into())));
    match module.execute("pass\n", 30, &work) {
        Err(ModuleError::Unavailable(reason)) => {
            assert!(reason.contains("no-pdftoppm"), "{reason}");
        }
        other => panic!("the script ran: {other:?}"),
    }
    assert!(!module.health().connected);
}

/// Le module d'un moteur Python réel, dans son bac, sans que pypdf ni reportlab soient requis.
fn real_python(name: &'static str, base: &Path) -> InkscapeModule {
    let spec = match &Catalog::embedded().get(name).expect(name).connection {
        Connection::Cli(cli) => cli,
        other => panic!("{name} is not a cli engine: {other:?}"),
    };
    let mut paths = default_paths(spec);
    if paths.contains_key("renderer") {
        paths.insert("renderer".to_owned(), base.join("fake-renderer"));
        fs::write(base.join("fake-renderer"), "").expect("fake renderer");
    }
    InkscapeModule::from_engine(
        name,
        spec,
        paths,
        Limits::default(),
        Vec::new(),
        Arc::new(HubWorkFiles),
    )
    .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
}

#[test]
fn the_script_of_the_pdf_engine_alone_receives_the_overlay() {
    let base = common::private_tempdir();
    for (name, expected) in [("pdf", "True"), ("python", "False")] {
        let work = base.path().join(name);
        private_directory(&work);
        let reply = real_python(name, base.path())
            .execute("print('Overlay' in globals())\n", 30, &work)
            .expect("execute");
        assert!(reply.ok, "{name}: {reply:?}");
        assert_eq!(reply.stdout.trim(), expected, "{name}");
    }
}

/// Pour chaque rotation d'une page recadrée, un point du calque porté sur la page se relit au même
/// endroit dans le repère de la page affichée.
#[test]
fn the_overlay_lands_where_the_page_is_read_when_it_is_cropped_and_turned() {
    let base = common::private_tempdir();
    let work = base.path().join("pdf");
    private_directory(&work);
    let script = r#"
class Box:
    def __init__(self, *sides):
        self.left, self.bottom, self.right, self.top = sides

class Page:
    mediabox = Box(10, 20, 610, 820)
    cropbox = Box(60, 80, 560, 770)
    def __init__(self, rotation):
        self.rotation = rotation

definitions = Overlay.size.__globals__
for rotation in (0, 90, 180, 270, -90, 450):
    page = Page(rotation)
    width, height = definitions["size_of"](page)
    assert (width, height) == ((690, 500) if rotation % 180 else (500, 690)), (rotation, width, height)
    a, b, c, d, e, f = definitions["placement"](page)
    _, shown, turn = definitions["frame"](page)
    for u, v in ((0, 0), (width, 0), (0, height), (30, 40)):
        x, y = a * u + c * v + e, b * u + d * v + f
        assert definitions["turned"](x, y, shown, turn) == (u, height - v), (rotation, u, v)
    expected = {0: (50, 50), 90: (60, 50), 180: (50, 60), 270: (50, 50)}[turn]
    assert definitions["shown_origin"](page) == expected, (rotation, definitions["shown_origin"](page))
print("placed")
"#;
    let reply = real_python("pdf", base.path())
        .execute(script, 30, &work)
        .expect("execute");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(reply.stdout.trim(), "placed");
}

/// Un calque préparé et jamais enregistré se dit quand le script finit bien, et ne cache pas
/// l'erreur d'un script qui échoue.
#[test]
fn an_unsaved_overlay_is_told_and_never_hides_the_error_of_a_script() {
    let base = common::private_tempdir();
    let work = base.path().join("pdf");
    private_directory(&work);
    let module = real_python("pdf", base.path());
    let pending = "sheet = Overlay.__new__(Overlay)\nsheet.path = 'form'\n\
                   sheet._pending = {1: []}\nOverlay.sheets.append(sheet)\n";
    let reply = module.execute(pending, 30, &work).expect("execute");
    assert!(reply.ok, "{reply:?}");
    assert!(reply.stderr.contains("save() was not called"), "{reply:?}");
    let reply = module
        .execute(&format!("{pending}raise KeyError('kept')\n"), 30, &work)
        .expect("execute");
    assert_eq!(reply.error["type"], "KeyError", "{reply:?}");
}
