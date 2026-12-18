//! Choisir les cibles que le modèle peut toucher : `apps list`, `apps enable`, `apps disable`.
//!
//! Pourquoi ce module existe
//! Le Hub ne route que vers les cibles dont la section porte `enabled = true`. Pour que ce réglage
//! serve de garantie à l'opérateur, il doit se lire et se changer sans éditer le fichier à la main
//! et sans en perdre les commentaires ni l'ordre. Aucune dépendance de TOML qui conserve la mise en
//! forme n'est au `Cargo.lock` : la ligne `enabled` de la section est remplacée, puis le résultat est
//! relu par la même analyse que celle du Hub et comparé à l'ancien, cible par cible, avant d'être écrit.

use std::fmt::Write as _;
use std::io::Write;
use std::path::Path;

use clap::Subcommand;

use crate::config::{AppSettings, Config, MAX_CONFIG_BYTES, Paths};
use crate::engines::{Catalog, Engine};
use crate::registry;
use crate::security::{ControlAccess, SecurityError, open_control_file, read_control_file};

/// Les trois gestes de la commande.
#[derive(Subcommand)]
pub enum AppsAction {
    #[command(about = "Say which targets are enabled and which are not")]
    List,
    #[command(about = "Let the model use a target: set its `enabled` line to true")]
    Enable {
        #[arg(help = "The name of the target, as `apps list` prints it")]
        name: String,
    },
    #[command(about = "Keep the model away from a target: set its `enabled` line to false")]
    Disable {
        #[arg(help = "The name of the target, as `apps list` prints it")]
        name: String,
    },
}

/// Ce que la commande dit d'une cible : son nom, son état, et une remarque quand elle est activée
/// sans que son programme soit là.
#[must_use]
pub fn apps_report(config: &Config, installed: &dyn Fn(&Engine) -> Option<bool>) -> String {
    let mut lines = vec![format!("{:<22} {:<9} note", "name", "state")];
    for app in config.apps() {
        let note = if app.enabled && registry::needs_the_sandbox(app.engine) {
            "runs only inside its sandbox, which Windows does not have"
        } else if app.enabled && installed(app.engine) == Some(false) {
            "program not found on this machine"
        } else {
            ""
        };
        lines.push(
            format!(
                "{:<22} {:<9} {note}",
                app.name,
                if app.enabled { "enabled" } else { "disabled" }
            )
            .trim_end()
            .to_owned(),
        );
    }
    let enabled = config.active_names().len();
    lines.push(String::new());
    lines.push(format!(
        "{enabled} of {} targets enabled. Change one with: libremodular-mcp apps enable <name> | apps disable <name>",
        config.apps().len()
    ));
    lines.push(String::new());
    lines.join("\n")
}

/// Le texte de `text` où la ligne `enabled` de `[apps.<name>]` vaut `value` : seule cette ligne
/// change ; une section sans cette ligne la reçoit sous son en-tête, une section absente est ajoutée
/// à la fin.
#[must_use]
pub fn with_enabled(text: &str, name: &str, value: bool) -> String {
    let wanted = format!("apps.{name}");
    let new_value = if value { "true" } else { "false" };
    let newline = if text.contains("\r\n") { "\r\n" } else { "\n" };
    let mut result = String::with_capacity(text.len() + 32);
    let mut in_target = false;
    let mut found_section = false;
    let mut found_line = false;
    for line in text.split_inclusive('\n') {
        let body = line.trim_end_matches(['\r', '\n']);
        if let Some(header) = section_header(body) {
            if in_target && !found_line {
                found_line = true;
                insert_line(&mut result, new_value, newline);
            }
            in_target = header == wanted;
            found_section |= in_target;
            result.push_str(line);
            continue;
        }
        if in_target && !found_line && is_enabled_line(body) {
            found_line = true;
            result.push_str(&replace_value(body, new_value));
            result.push_str(line.get(body.len()..).unwrap_or(""));
            continue;
        }
        result.push_str(line);
    }
    if in_target && !found_line {
        if !result.ends_with('\n') {
            result.push_str(newline);
        }
        insert_line(&mut result, new_value, newline);
    } else if !found_section {
        if !result.is_empty() && !result.ends_with('\n') {
            result.push_str(newline);
        }
        if !result.is_empty() {
            result.push_str(newline);
        }
        let _ = write!(result, "[{wanted}]{newline}");
        insert_line(&mut result, new_value, newline);
    }
    result
}

fn insert_line(result: &mut String, value: &str, newline: &str) {
    if !result.is_empty() && !result.ends_with('\n') {
        result.push_str(newline);
    }
    let _ = write!(result, "enabled = {value}{newline}");
}

/// Le nom de la table qu'ouvre cette ligne, sans espaces, ou `None` quand ce n'est pas un en-tête.
fn section_header(body: &str) -> Option<String> {
    let trimmed = body.trim_start();
    if !trimmed.starts_with('[') || trimmed.starts_with("[[") {
        return None;
    }
    let end = trimmed.find(']')?;
    let inside = trimmed.get(1..end)?;
    Some(inside.chars().filter(|c| !c.is_whitespace()).collect())
}

fn is_enabled_line(body: &str) -> bool {
    body.trim_start()
        .strip_prefix("enabled")
        .is_some_and(|rest| rest.trim_start().starts_with('='))
}

/// La ligne `enabled = <ancienne valeur>` avec la nouvelle valeur ; ce qui suit la valeur (un
/// commentaire) reste.
fn replace_value(body: &str, value: &str) -> String {
    let Some(equal) = body.find('=') else {
        return body.to_owned();
    };
    let after = body.get(equal + 1..).unwrap_or("");
    let skipped = after.len() - after.trim_start().len();
    let rest = after.get(skipped..).unwrap_or("");
    let end = rest
        .find(|c: char| c.is_whitespace() || c == '#')
        .unwrap_or(rest.len());
    format!(
        "{}{}{value}{}",
        body.get(..=equal).unwrap_or(""),
        after.get(..skipped).unwrap_or(""),
        rest.get(end..).unwrap_or("")
    )
}

/// Les noms que la commande accepte.
fn valid_names() -> String {
    Catalog::embedded()
        .engines()
        .iter()
        .map(|engine| engine.name.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Ce qui empêche de changer la configuration.
#[derive(Debug)]
enum ChangeError {
    UnknownName(String),
    NoFile(String),
    Refused(String),
    Unchanged(String),
    Write(SecurityError),
}

impl std::fmt::Display for ChangeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ChangeError::UnknownName(name) => write!(
                f,
                "unknown application \"{name}\"; valid names: {}",
                valid_names()
            ),
            ChangeError::NoFile(file) => write!(
                f,
                "there is no configuration file at {file}; run `libremodular-mcp init` first"
            ),
            ChangeError::Refused(why) => write!(f, "the configuration file is refused: {why}"),
            ChangeError::Unchanged(name) => write!(
                f,
                "cannot change the `enabled` line of {name} without rewriting the file \
                 (the section is written in a form this command does not edit); \
                 the configuration file is unchanged, edit it by hand"
            ),
            ChangeError::Write(error) => write!(f, "cannot write the configuration file: {error}"),
        }
    }
}

/// Deux configurations qui ne diffèrent que par l'état de `name`.
fn differ_only_by(before: &Config, after: &Config, name: &str, value: bool) -> bool {
    before.limits() == after.limits()
        && before.background() == after.background()
        && before.security() == after.security()
        && before.apps().len() == after.apps().len()
        && before.apps().iter().zip(after.apps()).all(|(old, new)| {
            if old.name == name {
                new.enabled == value && same_but_enabled(old, new)
            } else {
                old == new
            }
        })
}

/// Deux réglages d'une cible qui ne diffèrent que par `enabled`.
fn same_but_enabled(old: &AppSettings, new: &AppSettings) -> bool {
    let mut copy = new.clone();
    copy.enabled = old.enabled;
    *old == copy
}

/// Écrit `text` dans un fichier neuf à côté de `file`, en mode 600, puis le renomme sur `file`.
fn replace_atomically(file: &Path, text: &str) -> Result<(), SecurityError> {
    let mut name = file
        .file_name()
        .map(|n| n.to_os_string())
        .unwrap_or_default();
    name.push(format!(".{}.new", std::process::id()));
    let staging = file.with_file_name(name);
    let mut handle = open_control_file(&staging, ControlAccess::CreateNew)?;
    let written = handle
        .write_all(text.as_bytes())
        .and_then(|()| handle.sync_all())
        .and_then(|()| std::fs::rename(&staging, file));
    if let Err(source) = written {
        let _ = std::fs::remove_file(&staging);
        return Err(SecurityError::Io {
            action: "replace",
            path: file.to_path_buf(),
            source,
        });
    }
    Ok(())
}

/// Ce que `change` a fait.
enum Changed {
    Already,
    Done,
}

fn change(paths: &Paths, name: &str, value: bool) -> Result<Changed, ChangeError> {
    if Catalog::embedded().get(name).is_none() {
        return Err(ChangeError::UnknownName(name.to_owned()));
    }
    let file = paths.config_file();
    let bytes = match read_control_file(&file, MAX_CONFIG_BYTES) {
        Ok(bytes) => bytes,
        Err(error) if error.is_not_found() => {
            return Err(ChangeError::NoFile(file.display().to_string()));
        }
        Err(error) => return Err(ChangeError::Refused(error.to_string())),
    };
    let before =
        Config::from_bytes(&bytes).map_err(|error| ChangeError::Refused(error.to_string()))?;
    if before.app(name).is_some_and(|app| app.enabled == value) {
        return Ok(Changed::Already);
    }
    let text =
        String::from_utf8(bytes).map_err(|_| ChangeError::Refused("not UTF-8".to_owned()))?;
    let edited = with_enabled(&text, name, value);
    let checked = Config::from_bytes(edited.as_bytes())
        .ok()
        .filter(|after| differ_only_by(&before, after, name, value));
    if checked.is_none() {
        return Err(ChangeError::Unchanged(name.to_owned()));
    }
    replace_atomically(&file, &edited).map_err(ChangeError::Write)?;
    Ok(Changed::Done)
}

/// Joue `apps list`, `apps enable` ou `apps disable` ; rend le code de sortie.
pub fn run_apps(
    paths: &Paths,
    action: &AppsAction,
    out: &mut dyn Write,
    err: &mut dyn Write,
) -> u8 {
    let (name, value) = match action {
        AppsAction::List => {
            return match crate::config::load(&paths.config_file()) {
                Ok(config) => {
                    let report = apps_report(&config, &registry::installed);
                    match out.write_all(report.as_bytes()) {
                        Ok(()) => 0,
                        Err(error) => {
                            let _ = writeln!(err, "error: cannot write the report: {error}");
                            1
                        }
                    }
                }
                Err(error) => {
                    let _ = writeln!(err, "error: {error}");
                    1
                }
            };
        }
        AppsAction::Enable { name } => (name, true),
        AppsAction::Disable { name } => (name, false),
    };
    let state = if value { "enabled" } else { "disabled" };
    match change(paths, name, value) {
        Ok(Changed::Already) => {
            let _ = writeln!(out, "{name} is already {state}; nothing changed");
            0
        }
        Ok(Changed::Done) => {
            let _ = writeln!(out, "{name}: {state} in {}", paths.config_file().display());
            let engine = Catalog::embedded().get(name);
            if value && engine.is_some_and(registry::needs_the_sandbox) {
                let _ = writeln!(
                    out,
                    "note: {name} runs only inside its sandbox, which Windows does not have: the Hub will refuse its scripts"
                );
            } else if value
                && engine.is_some_and(|engine| registry::installed(engine) == Some(false))
            {
                let _ = writeln!(
                    out,
                    "note: the program of {name} was not found on this machine"
                );
            }
            let _ = writeln!(
                out,
                "A Hub that is already running keeps its earlier choice: restart your MCP client for this to take effect."
            );
            0
        }
        Err(error) => {
            let _ = writeln!(err, "error: {error}");
            1
        }
    }
}
