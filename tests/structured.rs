//! Le résultat structuré des deux outils, à côté de leur texte, et les schémas qui le décrivent.
//!
//! Pourquoi ce module existe
//! Un programme du client lit `structuredContent` là où le modèle lit le texte : les deux doivent dire
//! la même chose, jeton retiré et tailles bornées, refus compris. Un client strict rejette une réponse
//! qui ne suit pas le schéma déclaré : chaque forme de réponse est confrontée à ce schéma.

#![cfg_attr(windows, allow(unused_imports, dead_code, unused_variables))]

#[macro_use]
mod common;

use std::path::Path;

use common::fake_bridge::{FakeBridge, HelloMode, Reply, handler};
use common::hub::{Session, TestHub, build, config, config_for};
use common::{FAKE_TOKEN, Verdict, must_fail, must_pass};
use serde_json::{Map, Value, json};

const TOOLS: [&str; 2] = ["execute_script", "get_state"];

/// Les mots de schéma que les schémas déclarés emploient ; le validateur ci-dessous les comprend tous.
const WORDS: [&str; 7] = [
    "type",
    "description",
    "properties",
    "required",
    "items",
    "anyOf",
    "enum",
];

/// Confronte une valeur à un schéma fait des seuls mots de [`WORDS`]. Un objet décrit par `properties`
/// ne porte aucune clé qu'elles ne nomment pas : une clé ajoutée à une réponse doit entrer au schéma.
fn conforms(value: &Value, schema: &Value, at: &str) -> Verdict {
    let Some(schema) = schema.as_object() else {
        return Err(format!("{at}: the schema is not an object"));
    };
    if let Some(kind) = schema.get("type").and_then(Value::as_str) {
        let fits = match kind {
            "object" => value.is_object(),
            "array" => value.is_array(),
            "string" => value.is_string(),
            "boolean" => value.is_boolean(),
            "integer" => value.is_u64() || value.is_i64(),
            "null" => value.is_null(),
            other => return Err(format!("{at}: unknown type {other}")),
        };
        ensure!(fits, "{at}: {value} is not of type {kind}");
    }
    if let Some(allowed) = schema.get("enum").and_then(Value::as_array) {
        ensure!(
            allowed.contains(value),
            "{at}: {value} is not one of {allowed:?}"
        );
    }
    if let Some(branches) = schema.get("anyOf").and_then(Value::as_array) {
        ensure!(
            branches
                .iter()
                .any(|branch| conforms(value, branch, at).is_ok()),
            "{at}: {value} matches no branch"
        );
    }
    if let Some(object) = value.as_object() {
        for key in schema
            .get("required")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
        {
            let key = key.as_str().unwrap_or("");
            ensure!(object.contains_key(key), "{at}: {key} is missing");
        }
        if let Some(properties) = schema.get("properties").and_then(Value::as_object) {
            for (key, item) in object {
                let Some(property) = properties.get(key) else {
                    return Err(format!("{at}: {key} is not described"));
                };
                conforms(item, property, &format!("{at}.{key}"))?;
            }
        }
    }
    if let (Some(items), Some(list)) = (schema.get("items"), value.as_array()) {
        for (index, item) in list.iter().enumerate() {
            conforms(item, items, &format!("{at}[{index}]"))?;
        }
    }
    Ok(())
}

/// Les schémas que `tools/list` donne, par nom d'outil.
fn schemas(session: &mut Session) -> Map<String, Value> {
    let answer = session.request("tools/list", json!({}));
    answer["result"]["tools"]
        .as_array()
        .expect("tools")
        .iter()
        .map(|tool| {
            (
                tool["name"].as_str().expect("name").to_owned(),
                tool["outputSchema"].clone(),
            )
        })
        .collect()
}

/// Un seul contenu texte, dont l'objet égale le résultat structuré ; la réponse n'est pas une erreur
/// du protocole et suit le schéma déclaré. Rend cet objet.
fn same_twice(response: &Value, schema: &Value) -> Result<Value, String> {
    let result = &response["result"];
    ensure!(result["isError"] == false, "isError: {response}");
    let content = result["content"].as_array().ok_or("no content")?;
    ensure!(content.len() == 1, "{} contents", content.len());
    let text = content[0]["text"].as_str().ok_or("no text")?;
    let parsed: Value = serde_json::from_str(text).map_err(|error| error.to_string())?;
    let structured = result
        .get("structuredContent")
        .ok_or_else(|| format!("no structuredContent in {response}"))?;
    ensure!(
        *structured == parsed,
        "text {parsed} differs from {structured}"
    );
    conforms(structured, schema, "answer")?;
    Ok(parsed)
}

struct Asked {
    session: Session,
    schemas: Map<String, Value>,
}

impl Asked {
    fn new(hub: &TestHub) -> Asked {
        let mut session = Session::start(hub.server.clone());
        let schemas = schemas(&mut session);
        Asked { session, schemas }
    }

    fn call(&mut self, tool: &str, arguments: Value) -> Value {
        let response = self
            .session
            .request("tools/call", json!({"name": tool, "arguments": arguments}));
        same_twice(&response, &self.schemas[tool]).unwrap_or_else(|error| panic!("{error}"))
    }

    fn execute(&mut self, target: &str, script: &str) -> Value {
        self.call(
            "execute_script",
            json!({"target_app": target, "script_content": script}),
        )
    }

    fn state(&mut self, target: &str) -> Value {
        self.call("get_state", json!({"target_app": target}))
    }
}

/// Un pont qui répond selon le script : une réussite avec résultat, une erreur, une sortie longue, le
/// jeton répété.
fn scripted_bridge() -> FakeBridge {
    FakeBridge::start(
        FAKE_TOKEN,
        HelloMode::Normal,
        handler(|request| {
            if request["type"] == "state" {
                return Reply::Json(json!({"ok": true, "state": {"images": []},
                    "screenshot": null, "warnings": ["nothing is open"]}));
            }
            Reply::Json(match request["script"].as_str().unwrap_or("") {
                "fail" => json!({"ok": false, "stdout": "", "stderr": "", "result": null,
                    "error": {"type": "NameError", "message": "no x", "traceback": "line 1"}}),
                "long" => json!({"ok": true, "stdout": "a".repeat(5000),
                    "result": vec!["b".repeat(100); 100]}),
                "token" => json!({"ok": true, "stdout": FAKE_TOKEN,
                    "result": {FAKE_TOKEN: [FAKE_TOKEN]}}),
                _ => json!({"ok": true, "stdout": "hello\n", "stderr": "",
                    "result": {"layers": 2, "ratio": 0.5, "names": ["a", null]}}),
            })
        }),
    )
}

fn free_port() -> u16 {
    let listener =
        std::net::TcpListener::bind(std::net::SocketAddr::from(([127, 0, 0, 1], 0))).expect("bind");
    listener.local_addr().expect("address").port()
}

fn hub_with(base: &Path, bridge: &FakeBridge, extra: &str) -> TestHub {
    build(base, config_for("gimp", bridge.port(), extra), Vec::new())
}

#[test]
fn both_tools_declare_an_output_schema_rooted_in_an_object() {
    let base = common::private_tempdir();
    let hub = build(base.path(), config(""), Vec::new());
    let mut session = Session::start(hub.server.clone());
    let declared = schemas(&mut session);
    for tool in TOOLS {
        assert_eq!(
            declared[tool]["type"], "object",
            "{tool}: {}",
            declared[tool]
        );
        assert!(declared[tool]["properties"].is_object(), "{tool}");
    }
}

/// Chaque mot d'un schéma, à tous les niveaux, est de la liste fermée, et chaque type est un seul nom.
fn strict_problems(schema: &Value, at: &str, problems: &mut Vec<String>) {
    let Some(object) = schema.as_object() else {
        problems.push(format!("{at}: not an object"));
        return;
    };
    for (word, value) in object {
        let here = format!("{at}.{word}");
        match word.as_str() {
            "properties" => {
                for (name, property) in value.as_object().into_iter().flatten() {
                    strict_problems(property, &format!("{here}.{name}"), problems);
                }
            }
            "items" => strict_problems(value, &here, problems),
            "anyOf" => {
                for branch in value.as_array().into_iter().flatten() {
                    strict_problems(branch, &here, problems);
                }
            }
            "type" if !value.is_string() => problems.push(format!("{here}: {value}")),
            known if WORDS.contains(&known) => {}
            _ => problems.push(format!("{here}: unexpected word")),
        }
    }
}

#[test]
fn the_declared_schemas_use_only_the_words_a_strict_client_accepts() {
    let base = common::private_tempdir();
    let hub = build(base.path(), config(""), Vec::new());
    let mut session = Session::start(hub.server.clone());
    for (tool, schema) in schemas(&mut session) {
        let mut problems = Vec::new();
        strict_problems(&schema, &tool, &mut problems);
        assert!(problems.is_empty(), "{problems:?}");
        assert!(
            schema.to_string().is_ascii(),
            "{tool}: the schema is public text, in English"
        );
    }
}

#[test]
fn execute_script_gives_the_same_content_as_text_and_as_structured_result() {
    let base = common::private_tempdir();
    let bridge = scripted_bridge();
    let hub = hub_with(
        base.path(),
        &bridge,
        &format!("[apps.krita]\nenabled = true\nport = {}", free_port()),
    );
    let mut asked = Asked::new(&hub);
    let ok = asked.execute("gimp", "x = 1");
    assert_eq!(ok["status"], "ok", "{ok}");
    assert_eq!(ok["result"]["layers"], 2);
    let failed = asked.execute("gimp", "fail");
    assert_eq!(failed["status"], "error", "{failed}");
    assert_eq!(failed["error"]["type"], "NameError");
    let unknown = asked.execute("nothing", "x = 1");
    assert_eq!(unknown["status"], "refused", "{unknown}");
    let guarded = asked.execute("gimp", "import os\nos.remove('/etc/hostname')");
    assert_eq!(guarded["status"], "refused", "{guarded}");
    assert!(guarded["reason"].as_str().unwrap_or("").contains("G-1"));
    let large = asked.execute("gimp", &"#".repeat(300_000));
    assert_eq!(large["status"], "refused", "{large}");
    let absent = asked.execute("krita", "x = 1");
    assert_eq!(absent["status"], "unavailable", "{absent}");
}

#[test]
fn get_state_gives_the_same_content_as_text_and_as_structured_result() {
    let base = common::private_tempdir();
    let bridge = scripted_bridge();
    let hub = hub_with(
        base.path(),
        &bridge,
        &format!(
            "[apps.krita]\nenabled = true\nport = {}\n[apps.python]\nenabled = true",
            free_port()
        ),
    );
    let mut asked = Asked::new(&hub);
    let open = asked.state("gimp");
    assert_eq!(open["connected"], true, "{open}");
    assert_eq!(open["warnings"], json!(["nothing is open"]));
    let listing = asked.state("hub");
    assert_eq!(listing["content_origin"], "hub", "{listing}");
    let engine = asked.state("python");
    assert!(engine.get("app").is_some(), "{engine}");
    let unknown = asked.state("nothing");
    assert_eq!(unknown["connected"], false, "{unknown}");
    assert_eq!(unknown["state"], Value::Null);
    let absent = asked.state("krita");
    assert_eq!(absent["connected"], false, "{absent}");
}

/// Le lancement d'un travail, sa lecture pendant et après, un travail inconnu et le refus d'un pont :
/// chaque forme suit le schéma de son outil.
#[cfg(target_os = "linux")]
#[test]
fn a_background_job_follows_both_schemas_from_its_launch_to_its_result() {
    let base = common::private_tempdir();
    let bridge = scripted_bridge();
    let hub = hub_with(base.path(), &bridge, "[apps.python]\nenabled = true");
    let mut asked = Asked::new(&hub);
    let script = "import time\ntime.sleep(1)\nprint('LMM_RESULT: [3]')\n";
    let launch =
        |target: &str| json!({"target_app": target, "script_content": script, "background": true});
    let launched = asked.call("execute_script", launch("python"));
    assert_eq!(launched["status"], "running", "{launched}");
    let target = format!("job:{}", launched["job"].as_str().expect("job"));
    let running = asked.state(&target);
    assert_eq!(running["status"], "running", "{running}");
    let done = loop {
        let answer = asked.state(&target);
        if answer["status"] != "running" {
            break answer;
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    };
    assert_eq!(done["result"], json!([3]), "{done}");
    let unknown = asked.state("job:absent");
    assert_eq!(unknown["status"], "refused", "{unknown}");
    let bridged = asked.call("execute_script", launch("gimp"));
    assert_eq!(bridged["status"], "refused", "{bridged}");
    // Une réponse de travail privée d'une de ses clés ne suit aucune forme.
    let mut missing = done.clone();
    missing.as_object_mut().expect("object").remove("job");
    must_fail(conforms(&missing, &asked.schemas["get_state"], "get_state"));
}

#[test]
fn the_token_and_the_bounds_hold_in_the_structured_result() {
    let base = common::private_tempdir();
    let bridge = scripted_bridge();
    let hub = hub_with(base.path(), &bridge, "[hub]\nmax_output_bytes = 1024");
    let mut asked = Asked::new(&hub);
    let echoed = asked.execute("gimp", "token");
    assert!(!echoed.to_string().contains(FAKE_TOKEN), "{echoed}");
    assert_eq!(echoed["stdout"], "[redacted]");
    let long = asked.execute("gimp", "long");
    assert_eq!(long["truncated"], true, "{long}");
    assert_eq!(long["result"], "[truncated]");
    assert!(
        long["stdout"]
            .as_str()
            .unwrap_or("")
            .ends_with("[truncated]")
    );
}

#[test]
fn the_answer_given_when_none_can_be_built_follows_both_schemas() {
    let base = common::private_tempdir();
    let hub = build(base.path(), config(""), Vec::new());
    let mut session = Session::start(hub.server.clone());
    for (tool, schema) in schemas(&mut session) {
        let fallback = json!({"status": "refused", "reason": "the request could not be completed"});
        must_pass(conforms(&fallback, &schema, &tool));
    }
}

#[test]
fn counter_proof_a_defective_answer_is_rejected_by_the_declared_schema() {
    let base = common::private_tempdir();
    let bridge = scripted_bridge();
    let hub = hub_with(base.path(), &bridge, "");
    let mut asked = Asked::new(&hub);
    for (tool, answer) in [
        ("execute_script", asked.execute("gimp", "x = 1")),
        ("get_state", asked.state("gimp")),
    ] {
        let schema = asked.schemas[tool].clone();
        must_pass(conforms(&answer, &schema, tool));
        let mut undescribed = answer.clone();
        undescribed["extra"] = json!(1);
        let mut mistyped = answer.clone();
        mistyped["app"] = json!(5);
        let mut missing = answer.clone();
        missing.as_object_mut().expect("object").remove("app");
        for defective in [undescribed, mistyped, missing] {
            must_fail(conforms(&defective, &schema, tool));
        }
        // La comparaison du texte et du résultat structuré voit un écart.
        let twice = json!({"result": {"isError": false,
            "content": [{"type": "text", "text": answer.to_string()}],
            "structuredContent": answer}});
        must_pass(same_twice(&twice, &schema).map(|_| ()));
        let mut apart = twice.clone();
        apart["result"]["structuredContent"]["app"] = json!("other");
        must_fail(same_twice(&apart, &schema).map(|_| ()));
    }
}
