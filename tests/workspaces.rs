//! Plusieurs clients, chacun avec son propre Hub, sur le même domicile et le même répertoire
//! d'exécution.
//!
//! Pourquoi ce module existe
//! En transport stdio chaque client lance son Hub : la concurrence est entre processus, et rien de
//! ce qu'un test dans un seul processus observe ne la montre. Trois vrais binaires travaillent donc
//! en même temps : aucun ne doit exécuter le script d'un autre, écrire dans le document d'un autre,
//! ni se prendre une application.
//!
//! Le programme d'un script `cli` est fixé par le code et aucun réglage ne le change : sa lenteur
//! vient d'un `usercustomize.py` posé dans le domicile jetable, qui retient l'interpréteur avant
//! qu'il lise le script, jusqu'à ce que les trois soient arrivés.

#![cfg(unix)]

#[macro_use]
mod common;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::binary::{Layout, McpProcess, command, layout, prepare};
use common::fake_bridge::{FakeBridge, HelloMode, Reply, handler};
use common::{FILE_TOKEN, private_tempdir};
use serde_json::{Value, json};

const HUBS: usize = 3;

// --- la disposition commune ---------------------------------------------------------------

/// L'interpréteur d'un script attend, avant de le lire, que `HUBS` interpréteurs soient là ; il ne
/// le fait que tant que le fichier `on` existe.
fn slow_the_interpreter(home: &Path, barrier: &Path) {
    let asked = Command::new("/usr/bin/python3")
        .env_clear()
        .env("HOME", home)
        .args(["-c", "import site; print(site.USER_SITE)"])
        .output()
        .expect("python3 is required");
    let site = PathBuf::from(String::from_utf8_lossy(&asked.stdout).trim());
    assert!(site.starts_with(home), "{site:?}");
    fs::create_dir_all(&site).expect("user site");
    let text = format!(
        r#"import os, pathlib, time
barrier = pathlib.Path({barrier:?})
if (barrier / "on").exists():
    (barrier / ("arrived-%d" % os.getpid())).write_text("")
    end = time.monotonic() + 8
    while len(list(barrier.glob("arrived-*"))) < {HUBS} and time.monotonic() < end:
        time.sleep(0.02)
"#
    );
    fs::write(site.join("usercustomize.py"), text).expect("usercustomize");
}

fn configuration(port: u16) -> String {
    format!("[apps.inkscape]\nenabled = true\n[apps.gimp]\nenabled = true\nport = {port}\n")
}

type CaptureDirs = Arc<Mutex<Vec<PathBuf>>>;

/// Un pont à une seule place, lent, qui renvoie le script reçu et note où on lui demande d'écrire
/// une capture.
fn slow_bridge(captures: &CaptureDirs) -> FakeBridge {
    let seen = Arc::clone(captures);
    FakeBridge::start_telling_busy(
        FILE_TOKEN,
        HelloMode::Normal,
        handler(move |request| {
            if request["type"] == "state" {
                let path = PathBuf::from(request["capture_path"].as_str().unwrap_or(""));
                if let Some(parent) = path.parent() {
                    seen.lock().expect("captures").push(parent.to_path_buf());
                }
                return Reply::Json(
                    json!({"ok": true, "state": {}, "screenshot": null, "warnings": []}),
                );
            }
            Reply::Late(
                Duration::from_millis(600),
                json!({"ok": true, "stdout": request["script"], "stderr": "", "result": null,
                       "error": null}),
            )
        }),
    )
}

// --- les scripts --------------------------------------------------------------------------

/// Ajoute un calque au nom du client dans le document, et rend ce que le script a vu.
fn drawing_script(who: &str) -> String {
    format!(
        r#"import json, os
from pathlib import Path
document = Path(os.environ["LMM_DOCUMENT"])
layer = '<g inkscape:groupmode="layer" id="{who}" inkscape:label="{who}"/>\n'
document.write_text(document.read_text().replace("</svg>", layer + "</svg>"))
print("LMM_RESULT: " + json.dumps({{
    "who": "{who}",
    "work": os.environ["LMM_WORK_DIR"],
    "shared": os.environ.get("LMM_SHARED_DIR"),
}}))
"#
    )
}

fn execute_arguments(target: &str, script: &str) -> Value {
    json!({"target_app": target, "script_content": script})
}

fn labels(state: &Value) -> Vec<String> {
    state["state"]["layers"]
        .as_array()
        .map(|layers| {
            layers
                .iter()
                .filter_map(|layer| layer["label"].as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

fn start_hub(layout: &Layout) -> McpProcess {
    McpProcess::start(command(layout, true))
}

// --- les trois Hubs -----------------------------------------------------------------------

/// Le mode `cli` : trois scripts en même temps, puis le document de chacun.
fn check_the_documents(hubs: &mut [McpProcess], barrier: &Path, problems: &mut Vec<String>) {
    fs::write(barrier.join("on"), "").expect("barrier");
    for (index, hub) in hubs.iter_mut().enumerate() {
        let script = drawing_script(&format!("client{index}"));
        hub.send_call("execute_script", execute_arguments("inkscape", &script));
    }
    let answers: Vec<Value> = hubs.iter_mut().map(McpProcess::receive_call).collect();
    fs::remove_file(barrier.join("on")).expect("barrier off");
    let mut work = BTreeSet::new();
    let mut shared = BTreeSet::new();
    for (index, answer) in answers.iter().enumerate() {
        let mine = format!("client{index}");
        if answer["status"] != "ok" || answer["result"]["who"] != mine.as_str() {
            problems.push(format!(
                "cli: {mine} did not get the result of its own script: status {}, result {}, \
                 error {}",
                answer["status"], answer["result"], answer["error"]["message"]
            ));
        }
        work.extend(answer["result"]["work"].as_str().map(str::to_owned));
        if let Some(path) = answer["result"]["shared"].as_str() {
            if !Path::new(path).is_dir() {
                problems.push(format!("cli: the exchange directory {path} does not exist"));
            }
            shared.insert(path.to_owned());
        }
    }
    if work.len() != HUBS {
        problems.push(format!("cli: the work directories are {work:?}"));
    }
    if shared.len() != HUBS {
        problems.push(format!("cli: the exchange directories are {shared:?}"));
    }
    for (index, hub) in hubs.iter_mut().enumerate() {
        let mine = format!("client{index}");
        let state = hub.call("get_state", json!({"target_app": "inkscape"}));
        if labels(&state) != ["Layer 1".to_owned(), mine.clone()] {
            problems.push(format!(
                "cli: the document of {mine} holds {:?}",
                labels(&state)
            ));
        }
    }
}

/// Le mode `tcp` : des scripts en même temps, puis chacun à son tour pendant que les autres
/// restent ouverts sans rien faire.
fn check_the_application(
    hubs: &mut [McpProcess],
    captures: &CaptureDirs,
    problems: &mut Vec<String>,
) {
    for (index, hub) in hubs.iter_mut().enumerate() {
        let script = format!("client = {index}");
        hub.send_call("execute_script", execute_arguments("gimp", &script));
    }
    let answers: Vec<Value> = hubs.iter_mut().map(McpProcess::receive_call).collect();
    let mut served = 0;
    for (index, answer) in answers.iter().enumerate() {
        match answer["status"].as_str() {
            Some("ok") if answer["stdout"] == format!("client = {index}").as_str() => served += 1,
            Some("busy") => {}
            _ => problems.push(format!(
                "tcp, at once: client{index} answered {} {} {}",
                answer["status"], answer["stdout"], answer["reason"]
            )),
        }
    }
    if served == 0 {
        problems.push("tcp, at once: no script ran".to_owned());
    }
    for (index, hub) in hubs.iter_mut().enumerate() {
        let script = format!("client = {index}");
        let answer = hub.call("execute_script", execute_arguments("gimp", &script));
        if answer["status"] != "ok" || answer["stdout"] != script.as_str() {
            problems.push(format!(
                "tcp, in turn: client{index} answered {} {}",
                answer["status"], answer["reason"]
            ));
        }
        hub.call("get_state", json!({"target_app": "gimp"}));
    }
    let dirs: BTreeSet<PathBuf> = captures.lock().expect("captures").iter().cloned().collect();
    if dirs.len() != HUBS {
        problems.push(format!("tcp: the capture directories are {dirs:?}"));
    }
}

#[test]
fn three_hubs_neither_run_nor_write_nor_hold_what_belongs_to_another() {
    let base = private_tempdir();
    let layout = layout(base.path());
    let barrier = common::fresh(base.path());
    slow_the_interpreter(&layout.home, &barrier);
    let captures: CaptureDirs = Arc::default();
    let bridge = slow_bridge(&captures);
    prepare(&layout, FILE_TOKEN, &configuration(bridge.port()));
    let mut hubs: Vec<McpProcess> = (0..HUBS).map(|_| start_hub(&layout)).collect();
    let mut problems = Vec::new();
    check_the_documents(&mut hubs, &barrier, &mut problems);
    check_the_application(&mut hubs, &captures, &mut problems);
    for hub in hubs {
        hub.finish();
    }
    // Un client seul retrouve le premier atelier, donc son document.
    let mut alone = start_hub(&layout);
    let state = alone.call("get_state", json!({"target_app": "inkscape"}));
    if labels(&state) != ["Layer 1".to_owned(), "client0".to_owned()] {
        problems.push(format!("restart: a lone client finds {:?}", labels(&state)));
    }
    alone.finish();
    assert!(problems.is_empty(), "\n{}", problems.join("\n"));
}

// --- l'atelier nommé ----------------------------------------------------------------------

fn named(layout: &Layout, name: &str) -> Command {
    let mut command = command(layout, true);
    command.env("LIBREMODULAR_WORKSPACE", name);
    command
}

fn work_directory_of(hub: &mut McpProcess) -> String {
    let answer = hub.call(
        "execute_script",
        execute_arguments("inkscape", &drawing_script("named")),
    );
    assert_eq!(answer["status"], "ok", "{answer}");
    answer["result"]["work"].as_str().expect("work").to_owned()
}

/// Ce que le binaire dit quand il refuse de démarrer.
fn refusal_of(mut command: Command) -> String {
    let output = command.output().expect("run the Hub");
    assert!(!output.status.success(), "the Hub started");
    String::from_utf8_lossy(&output.stderr).into_owned()
}

#[test]
fn a_named_workspace_is_kept_and_refused_to_a_second_hub() {
    let base = private_tempdir();
    let layout = layout(base.path());
    prepare(&layout, FILE_TOKEN, "[apps.inkscape]\nenabled = true\n");
    let runtime = layout.runtime.join("libremodular-mcp");
    let mut writer = McpProcess::start(named(&layout, "letters"));
    let work = work_directory_of(&mut writer);
    assert_eq!(
        Path::new(&work),
        runtime.join("workspaces/letters/work/inkscape")
    );
    let refused = refusal_of(named(&layout, "letters"));
    assert!(refused.contains("letters"), "{refused}");
    // Sans nom, le premier atelier reste libre : les chemins sont ceux d'un client seul.
    let mut first = start_hub(&layout);
    assert_eq!(
        Path::new(&work_directory_of(&mut first)),
        runtime.join("work/inkscape")
    );
    // Le nom « 1 » désigne ce premier atelier, déjà pris.
    refusal_of(named(&layout, "1"));
    first.finish();
    writer.finish();
    let mut again = McpProcess::start(named(&layout, "letters"));
    assert_eq!(
        work_directory_of(&mut again),
        work,
        "the name is found again"
    );
    again.finish();
}

#[test]
fn a_workspace_name_that_is_not_a_plain_name_is_refused() {
    let base = private_tempdir();
    let layout = layout(base.path());
    prepare(&layout, FILE_TOKEN, "");
    for name in ["../up", "a/b", ".", "with space", &"x".repeat(33)] {
        let refused = refusal_of(named(&layout, name));
        assert!(
            refused.contains("LIBREMODULAR_WORKSPACE"),
            "{name}: {refused}"
        );
    }
    assert!(!layout.runtime.join("up").exists());
}
