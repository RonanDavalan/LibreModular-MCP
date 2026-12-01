//! Les schémas de sortie des deux outils.
//!
//! Pourquoi ce module existe
//! Un client dont le programme appelle les outils lit le résultat structuré d'après ces schémas, et un
//! client strict rejette une réponse qui ne les suit pas. Ils n'emploient que `type` (un seul nom),
//! `description`, `properties`, `required`, `items`, `anyOf` et `enum` : ni `$schema`, ni `format`,
//! ni type en liste, qu'un validateur strict d'un brouillon antérieur refuse. Ce que le client lit est
//! en anglais.

use std::sync::Arc;

use rmcp::model::JsonObject;
use serde_json::{Value, json};

fn text(description: &str) -> Value {
    json!({"type": "string", "description": description})
}

fn flag(description: &str) -> Value {
    json!({"type": "boolean", "description": description})
}

fn nullable_text(description: &str) -> Value {
    json!({"anyOf": [{"type": "string"}, {"type": "null"}], "description": description})
}

/// Une liste de fichiers, de la forme qu'`artifacts` et `files` partagent.
fn files(description: &str) -> Value {
    json!({
        "type": "array",
        "description": description,
        "items": {
            "type": "object",
            "properties": {
                "path": {"type": "string"},
                "size": {"type": "integer", "description": "Bytes."},
                "type": {"type": "string", "description": "Media type, from the extension."},
            },
            "required": ["path", "size", "type"],
        },
    })
}

/// La racine : un objet qui prend l'une des formes données, chacune par les clés qu'elle porte
/// toutes, ou celle de la réponse que le Hub rend quand il ne peut pas en construire une.
fn root(properties: Value, forms: &[&[&str]]) -> Arc<JsonObject> {
    let refusal: &[&str] = &["status", "reason"];
    let branches: Vec<Value> = forms
        .iter()
        .chain(std::iter::once(&refusal))
        .map(|required| json!({"type": "object", "required": required}))
        .collect();
    let schema = json!({
        "type": "object",
        "properties": properties,
        "anyOf": branches,
    });
    match schema {
        Value::Object(object) => Arc::new(object),
        _ => Arc::new(JsonObject::new()),
    }
}

/// Les statuts d'une réponse à un script.
const STATUSES: [&str; 7] = [
    "ok",
    "error",
    "timeout",
    "busy",
    "refused",
    "unavailable",
    "running",
];

/// Les clés que porte toute réponse à un script.
const SCRIPT_ANSWER: [&str; 9] = [
    "status",
    "app",
    "duration_ms",
    "stdout",
    "stderr",
    "result",
    "error",
    "artifacts",
    "truncated",
];

/// Le schéma de la réponse d'`execute_script`.
#[must_use]
pub fn execute_output() -> Arc<JsonObject> {
    let properties = json!({
        "status": {
            "type": "string",
            "enum": STATUSES,
        },
        "app": text("The target that was asked for."),
        "duration_ms": {"type": "integer"},
        "stdout": text("What the script printed."),
        "stderr": text("What the script wrote to its error output."),
        "result": {
            "description": "The value the script returned: any JSON value, null when there is none, \
                            the text [truncated] when it was too large.",
        },
        "error": {
            "description": "Null, or why the script failed.",
            "anyOf": [
                {"type": "null"},
                {
                    "type": "object",
                    "properties": {
                        "type": {"type": "string"},
                        "message": {"type": "string"},
                        "traceback": {"type": "string"},
                    },
                    "required": ["type", "message", "traceback"],
                },
            ],
        },
        "artifacts": files(
            "The files the call created or changed in the work and exchange directories."
        ),
        "truncated": flag("True when something was cut or left out."),
        "reason": text("Present when the Hub itself refused or could not run the script."),
        "job": text("Present for a background job: read it with get_state(\"job:<id>\")."),
    });
    root(properties, &[&SCRIPT_ANSWER])
}

/// Le schéma de la réponse de `get_state` : l'état d'une cible, ou la réponse d'un travail, qui est
/// celle d'`execute_script` avec `job`.
#[must_use]
pub fn state_output() -> Arc<JsonObject> {
    let properties = json!({
        "app": text("The target that was asked for."),
        "connected": flag("False when the target cannot be reached or was refused."),
        "app_version": nullable_text("Version of the application or engine; of the Hub for hub."),
        "bridge_version": nullable_text("Version of the bridge, for an application."),
        "captured_at": text("UTC time of the answer."),
        "state": {
            "description": "What the target describes, in a form that depends on the target; for hub, \
                            an object whose modules lists the configured targets; null without an \
                            answer, the text [truncated] when it was too large.",
        },
        "content_origin": {"type": "string", "enum": ["document", "hub"]},
        "screenshot": nullable_text("Path of a PNG file, or null."),
        "warnings": {"type": "array", "items": {"type": "string"}},
        "usage": nullable_text("For a cli target: how to write its scripts."),
        "files": files("For a cli target: the latest files of its work and exchange directories."),
        "truncated": flag("Present and true when something was cut."),
    });
    let state: &[&str] = &[
        "app",
        "connected",
        "app_version",
        "bridge_version",
        "captured_at",
        "state",
        "content_origin",
        "screenshot",
        "warnings",
    ];
    let mut job: Vec<&str> = vec!["job"];
    job.extend(SCRIPT_ANSWER);
    // Les clés d'un travail sont celles de la réponse à un script, décrites de la même façon.
    let mut properties = properties;
    if let (Value::Object(all), Some(Value::Object(script))) =
        (&mut properties, execute_output().get("properties").cloned())
    {
        for (key, property) in script {
            all.entry(key).or_insert(property);
        }
    }
    root(properties, &[state, &job])
}
