//! Tests de `apps list`, `apps enable` et `apps disable`.
//!
//! Pourquoi ce module existe
//! L'opérateur qui veut que le modèle touche LibreOffice et GIMP et rien d'autre doit pouvoir le
//! dire en trois commandes, sans perdre sa configuration, et voir le Hub refuser le reste.

#![cfg_attr(windows, allow(unused_imports, dead_code, unused_variables))]

#[macro_use]
mod common;

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::fs;
use std::path::Path;

use common::binary::{McpProcess, command, layout, prepare};
#[cfg(unix)]
use common::mode_of;
use common::{private_tempdir, write_file};
use libremodular_mcp::apps::apps_report;
use libremodular_mcp::cli::run_with;
use libremodular_mcp::config::{self, Config, Paths, load};
use libremodular_mcp::security::check_target;
use serde_json::json;

fn paths_in(base: &Path) -> Paths {
    let overrides: BTreeMap<&str, OsString> = BTreeMap::from([
        ("HOME", OsString::from(base)),
        ("LIBREMODULAR_CONFIG_DIR", base.join("c").into_os_string()),
        ("LIBREMODULAR_STATE_DIR", base.join("s").into_os_string()),
    ]);
    config::resolve_paths(|name| overrides.get(name).cloned()).expect("paths")
}

fn run(paths: &Paths, args: &[&str]) -> (u8, String, String) {
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let mut all = vec![OsString::from("libremodular-mcp")];
    all.extend(args.iter().map(OsString::from));
    let code = run_with(all, &mut out, &mut err, &|| Ok(paths.clone()));
    (
        code,
        String::from_utf8(out).expect("utf-8"),
        String::from_utf8(err).expect("utf-8"),
    )
}

fn fresh(base: &Path) -> Paths {
    let paths = paths_in(base);
    let (code, _, err) = run(&paths, &["init"]);
    assert_eq!(code, 0, "{err}");
    paths
}

fn config_text(paths: &Paths) -> String {
    fs::read_to_string(paths.config_file()).expect("configuration")
}

#[cfg(unix)]
fn v021() -> &'static str {
    include_str!("fixtures/config-0.2.1.toml")
}

/// Le Hub refuse un chemin qui n'est pas absolu pour Windows : le fichier garde sa forme, ses
/// chemins prennent un lecteur.
#[cfg(windows)]
fn v021() -> &'static str {
    static TEXT: std::sync::OnceLock<String> = std::sync::OnceLock::new();
    TEXT.get_or_init(|| {
        include_str!("fixtures/config-0.2.1.toml").replace("/home/alice/", "C:/Users/alice/")
    })
}

fn with_021(base: &Path) -> Paths {
    let paths = fresh(base);
    write_file(&paths.config_file(), 0o600, v021());
    paths
}

#[test]
fn enabling_an_unknown_name_is_refused_and_the_valid_names_are_said() {
    let base = private_tempdir();
    let paths = fresh(base.path());
    let before = config_text(&paths);
    let (code, out, err) = run(&paths, &["apps", "enable", "photoshop"]);
    assert_ne!(code, 0);
    assert!(out.is_empty(), "{out}");
    assert!(err.contains("photoshop"), "{err}");
    for valid in ["gimp", "libreoffice-writer", "inkscape", "python"] {
        assert!(err.contains(valid), "{valid} missing from: {err}");
    }
    assert_eq!(config_text(&paths), before);
    let (code, _, err) = run(&paths, &["apps", "disable", "photoshop"]);
    assert_ne!(code, 0);
    assert!(err.contains("photoshop"), "{err}");
}

#[test]
fn enabling_changes_one_line_and_keeps_every_comment_and_the_order() {
    let base = private_tempdir();
    let paths = with_021(base.path());
    let (code, out, err) = run(&paths, &["apps", "enable", "krita"]);
    assert_eq!(code, 0, "{err}");
    assert!(out.contains("krita"), "{out}");
    let after = config_text(&paths);
    let changed: Vec<(&str, &str)> = v021()
        .lines()
        .zip(after.lines())
        .filter(|(before, now)| before != now)
        .collect();
    assert_eq!(changed, [("enabled = false", "enabled = true")]);
    assert_eq!(v021().lines().count(), after.lines().count());
    assert!(after.contains("# My own note: the Hub is for the family computer"));
    assert!(after.contains("# Writer and Calc, started by libremodular-launch"));
    let config = load(&paths.config_file()).expect("still valid");
    assert!(config.active_names().contains(&"krita"));
}

#[test]
fn disabling_changes_one_line_and_a_second_disable_changes_nothing() {
    let base = private_tempdir();
    let paths = with_021(base.path());
    let (code, _, err) = run(&paths, &["apps", "disable", "python"]);
    assert_eq!(code, 0, "{err}");
    let after = config_text(&paths);
    let changed: Vec<(&str, &str)> = v021()
        .lines()
        .zip(after.lines())
        .filter(|(before, now)| before != now)
        .collect();
    assert_eq!(changed, [("enabled = true", "enabled = false")]);
    let (code, out, _) = run(&paths, &["apps", "disable", "python"]);
    assert_eq!(code, 0);
    assert!(out.contains("already"), "{out}");
    assert_eq!(config_text(&paths), after);
}

#[test]
fn a_section_without_an_enabled_line_gets_one_and_an_absent_section_is_added() {
    let base = private_tempdir();
    let paths = with_021(base.path());
    let (code, _, err) = run(&paths, &["apps", "enable", "libreoffice-calc"]);
    assert_eq!(code, 0, "{err}");
    let (code, _, err) = run(&paths, &["apps", "enable", "lua"]);
    assert_eq!(code, 0, "{err}");
    let config = load(&paths.config_file()).expect("valid");
    assert!(config.active_names().contains(&"libreoffice-calc"));
    assert!(config.active_names().contains(&"lua"));
    let text = config_text(&paths);
    assert_eq!(text.matches("[apps.lua]").count(), 1);
    assert_eq!(text.matches("[apps.libreoffice-calc]").count(), 1);
    assert!(text.starts_with("# LibreModular-MCP configuration."));
}

#[cfg(unix)]
#[test]
fn the_file_is_replaced_whole_in_mode_600_and_no_other_file_is_left() {
    let base = private_tempdir();
    let paths = fresh(base.path());
    let inode = |path: &Path| {
        use std::os::unix::fs::MetadataExt;
        fs::metadata(path).expect("stat").ino()
    };
    let before = inode(&paths.config_file());
    let (code, _, err) = run(&paths, &["apps", "enable", "gimp"]);
    assert_eq!(code, 0, "{err}");
    assert_ne!(inode(&paths.config_file()), before, "written in place");
    assert_eq!(mode_of(&paths.config_file()), 0o600);
    let mut names: Vec<String> = fs::read_dir(&paths.config_dir)
        .expect("directory")
        .map(|entry| {
            entry
                .expect("entry")
                .file_name()
                .to_string_lossy()
                .into_owned()
        })
        .collect();
    names.sort();
    assert_eq!(names, ["config.toml", "token"]);
}

#[cfg(unix)]
#[test]
fn a_linked_or_loose_configuration_is_refused_and_left_alone() {
    let base = private_tempdir();
    let paths = fresh(base.path());
    fs::set_permissions(
        paths.config_file(),
        std::os::unix::fs::PermissionsExt::from_mode(0o644),
    )
    .expect("loosen");
    let before = config_text(&paths);
    let (code, _, err) = run(&paths, &["apps", "enable", "gimp"]);
    assert_ne!(code, 0);
    assert!(err.contains("configuration"), "{err}");
    assert_eq!(config_text(&paths), before);
}

#[test]
fn an_invalid_configuration_is_refused_and_left_alone() {
    let base = private_tempdir();
    let paths = fresh(base.path());
    write_file(&paths.config_file(), 0o600, "[apps.gimp\nenabled = true\n");
    let (code, _, err) = run(&paths, &["apps", "enable", "krita"]);
    assert_ne!(code, 0);
    assert!(err.contains("configuration"), "{err}");
    assert_eq!(config_text(&paths), "[apps.gimp\nenabled = true\n");
}

#[test]
fn without_a_configuration_the_command_says_to_run_init() {
    let base = private_tempdir();
    let paths = paths_in(base.path());
    let (code, _, err) = run(&paths, &["apps", "enable", "gimp"]);
    assert_ne!(code, 0);
    assert!(err.contains("init"), "{err}");
    assert!(!paths.config_file().exists());
    let (code, out, _) = run(&paths, &["apps", "list"]);
    assert_eq!(code, 0);
    assert!(out.contains("gimp") && out.contains("disabled"), "{out}");
}

#[test]
fn list_says_enabled_disabled_or_enabled_with_the_program_missing() {
    let config = Config::from_bytes(v021().as_bytes()).expect("valid");
    let report = apps_report(&config, &|engine| {
        if engine.name == "gimp" {
            Some(false)
        } else {
            Some(true)
        }
    });
    let line = |name: &str| {
        report
            .lines()
            .find(|line| line.split_whitespace().next() == Some(name))
            .unwrap_or_else(|| panic!("{name} missing from: {report}"))
            .to_owned()
    };
    assert!(line("gimp").contains("enabled") && line("gimp").contains("program not found"));
    assert!(line("libreoffice-writer").contains("enabled"));
    assert!(!line("libreoffice-writer").contains("not found"));
    assert!(line("krita").contains("disabled"));
    assert!(line("libreoffice-calc").contains("disabled"));
    assert_eq!(
        report
            .lines()
            .filter(|line| line.split_whitespace().nth(1) == Some("disabled"))
            .count(),
        config.apps().len() - config.active_names().len()
    );
}

#[test]
fn list_reads_the_file_it_is_given_and_changes_nothing() {
    let base = private_tempdir();
    let paths = with_021(base.path());
    let (code, out, err) = run(&paths, &["apps", "list"]);
    assert_eq!(code, 0, "{err}");
    assert!(
        out.lines()
            .any(|l| l.starts_with("gimp") && l.contains("enabled"))
    );
    assert!(
        out.lines()
            .any(|l| l.starts_with("krita") && l.contains("disabled"))
    );
    assert_eq!(config_text(&paths), v021());
}

#[test]
fn a_configuration_of_0_2_1_gives_the_same_decisions_after_a_round_trip() {
    let config = Config::from_bytes(v021().as_bytes()).expect("a 0.2.1 file loads");
    let expected = ["gimp", "libreoffice-writer", "python", "bash"];
    assert_eq!(
        config.active_names(),
        ["gimp", "libreoffice-writer", "python", "bash"]
    );
    for name in expected {
        assert!(check_target(name, config.active_names()).is_ok(), "{name}");
    }
    for name in ["krita", "blender", "inkscape", "libreoffice-calc", "lua"] {
        assert!(check_target(name, config.active_names()).is_err(), "{name}");
    }
    assert_eq!(config.limits().max_timeout_s, 120);
    let base = private_tempdir();
    let paths = with_021(base.path());
    run(&paths, &["apps", "enable", "krita"]);
    run(&paths, &["apps", "disable", "krita"]);
    assert_eq!(config_text(&paths), v021());
    let again = load(&paths.config_file()).expect("valid");
    assert_eq!(again, config);
}

#[cfg(unix)]
#[test]
fn the_example_of_a_new_installation_enables_nothing_and_the_first_start_says_how() {
    let base = private_tempdir();
    let dirs = layout(base.path());
    let first = McpProcess::start(command(&dirs, true));
    let (output, _) = first.finish();
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(said.contains("apps enable"), "{said}");
    assert!(said.contains("nothing is enabled"), "{said}");
    let file = dirs.config.join("libremodular-mcp").join("config.toml");
    let config = load(&file).expect("example configuration");
    assert!(config.active_names().is_empty());
    let second = McpProcess::start(command(&dirs, true));
    let (output, _) = second.finish();
    let said = String::from_utf8_lossy(&output.stderr).into_owned();
    assert!(!said.contains("apps enable"), "{said}");
}

fn names_in_hub(session: &mut McpProcess) -> Vec<String> {
    let listing = session.call("get_state", json!({"target_app": "hub"}));
    listing["state"]["modules"]
        .as_array()
        .expect("modules")
        .iter()
        .map(|module| module["name"].as_str().expect("name").to_owned())
        .collect()
}

#[cfg(unix)]
#[test]
fn a_disabled_target_is_absent_from_the_hub_and_refused_with_the_operators_reason() {
    let base = private_tempdir();
    let dirs = layout(base.path());
    prepare(
        &dirs,
        common::FILE_TOKEN,
        "[apps.python]\nenabled = true\n[apps.bash]\nenabled = true\n",
    );
    let mut disable = command(&dirs, true);
    disable.args(["apps", "disable", "python"]);
    assert!(disable.output().expect("run").status.success());
    let mut session = McpProcess::start(command(&dirs, true));
    assert_eq!(names_in_hub(&mut session), ["bash"]);
    let ran = session.call(
        "execute_script",
        json!({"target_app": "python", "script_content": "print(1)"}),
    );
    assert_eq!(ran["status"], "refused", "{ran}");
    let reason = ran["reason"].as_str().expect("reason");
    assert!(
        reason.contains("python") && reason.contains("disabled") && reason.contains("operator"),
        "{reason}"
    );
    assert!(reason.contains("bash"), "{reason}");
    let state = session.call("get_state", json!({"target_app": "python"}));
    assert_eq!(state["connected"], false, "{state}");
    assert!(
        state["warnings"].to_string().contains("disabled"),
        "{state}"
    );
    let unknown = session.call(
        "execute_script",
        json!({"target_app": "photoshop", "script_content": "print(1)"}),
    );
    let reason = unknown["reason"].as_str().expect("reason");
    assert!(!reason.contains("disabled by the operator"), "{reason}");
    let (output, _) = session.finish();
    assert!(output.status.success());
}

#[cfg(unix)]
#[test]
fn the_hub_reads_the_configuration_only_when_it_starts() {
    let base = private_tempdir();
    let dirs = layout(base.path());
    prepare(&dirs, common::FILE_TOKEN, "[apps.bash]\nenabled = true\n");
    let mut session = McpProcess::start(command(&dirs, true));
    assert_eq!(names_in_hub(&mut session), ["bash"]);
    let mut enable = command(&dirs, true);
    enable.args(["apps", "enable", "python"]);
    assert!(enable.output().expect("run").status.success());
    let file = dirs.config.join("libremodular-mcp").join("config.toml");
    assert!(
        fs::read_to_string(&file)
            .expect("file")
            .contains("[apps.python]")
    );
    assert_eq!(
        names_in_hub(&mut session),
        ["bash"],
        "running Hub unchanged"
    );
    let ran = session.call(
        "execute_script",
        json!({"target_app": "python", "script_content": "print(1)"}),
    );
    assert_eq!(ran["status"], "refused", "{ran}");
    let (output, _) = session.finish();
    assert!(output.status.success());
    let mut next = McpProcess::start(command(&dirs, true));
    assert_eq!(names_in_hub(&mut next), ["python", "bash"]);
    let (output, _) = next.finish();
    assert!(output.status.success());
}
