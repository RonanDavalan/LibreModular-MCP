//! Deux appels envoyés au même Hub avant la réponse au premier.
//!
//! Pourquoi ce module existe
//! Un client qui lance deux travaux sur deux applications attend qu'ils avancent ensemble. Seul le
//! recouvrement mesuré des deux exécutions, sur le vrai binaire, montre que le serveur ne les met
//! pas l'un derrière l'autre.

mod common;

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::binary::{McpProcess, command, layout, prepare};
use common::fake_bridge::{FakeBridge, HelloMode, Reply, handler};
use common::{FILE_TOKEN, private_tempdir};
use serde_json::json;

const SCRIPT_TIME: Duration = Duration::from_millis(800);

/// Quand chaque pont a reçu son script ; chacun répond `SCRIPT_TIME` plus tard.
type Starts = Arc<Mutex<Vec<Instant>>>;

fn slow_bridge(hello: HelloMode, starts: &Starts) -> FakeBridge {
    let starts = Arc::clone(starts);
    FakeBridge::start(
        FILE_TOKEN,
        hello,
        handler(move |_| {
            starts.lock().expect("starts").push(Instant::now());
            Reply::Late(SCRIPT_TIME, json!({"ok": true}))
        }),
    )
}

#[test]
fn two_calls_on_two_applications_run_at_the_same_time() {
    let base = private_tempdir();
    let layout = layout(base.path());
    let starts: Starts = Arc::default();
    let gimp = slow_bridge(HelloMode::Normal, &starts);
    let office = slow_bridge(HelloMode::Libreoffice, &starts);
    prepare(
        &layout,
        FILE_TOKEN,
        &format!(
            "[apps.gimp]\nenabled = true\nport = {}\n\
             [apps.libreoffice-writer]\nenabled = true\nbridge_port = {}\n",
            gimp.port(),
            office.port()
        ),
    );
    let mut hub = McpProcess::start(command(&layout, true));
    let sent = Instant::now();
    for target in ["gimp", "libreoffice-writer"] {
        hub.send_call(
            "execute_script",
            json!({"target_app": target, "script_content": "x = 1"}),
        );
    }
    let answers = [hub.receive_call(), hub.receive_call()];
    let total = sent.elapsed();
    for answer in &answers {
        assert_eq!(answer["status"], "ok", "{answer}");
    }
    let starts = starts.lock().expect("starts").clone();
    assert_eq!(starts.len(), 2);
    // Chaque script dure SCRIPT_TIME : le recouvrement est ce qui reste après le décalage des départs.
    let apart = starts[1].saturating_duration_since(starts[0]);
    let overlap = SCRIPT_TIME.saturating_sub(apart);
    println!("starts {apart:?} apart, overlap {overlap:?}, both answered after {total:?}");
    assert!(
        overlap > SCRIPT_TIME / 2,
        "the calls followed one another: starts {apart:?} apart"
    );
    assert!(total < SCRIPT_TIME * 2, "both took {total:?}");
    hub.finish();
}
