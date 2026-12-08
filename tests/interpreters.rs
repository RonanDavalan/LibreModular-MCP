//! Les moteurs `bash`, `lua`, `nodejs` et `ruby` contre un faux exécutable.
//!
//! Pourquoi ce module existe
//! Aucun de ces interpréteurs n'est requis pour vérifier ce que le Hub fait d'eux : la description
//! est la vraie, seul le programme est remplacé par un interpréteur de commandes qui exécute le
//! script. Le bac, les limites, la ligne de commande et la lecture des réponses sont ceux du Hub.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::binary::BINARY;
use common::hub::{Session, build, config};
use libremodular_mcp::config::Limits;
use libremodular_mcp::engines::{Catalog, CliSpec, Connection, Engine};
use libremodular_mcp::modules::inkscape::{InkscapeModule, TRACEBACK_BYTES, default_paths};
use libremodular_mcp::modules::{ExecReply, Module, ModuleError};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

const INTERPRETERS: [(&str, &str, &str); 4] = [
    ("bash", "bash", "Bash"),
    ("lua", "lua", "Lua"),
    ("nodejs", "javascript", "Node.js"),
    ("ruby", "ruby", "ruby"),
];

fn engine(name: &str) -> (&'static Engine, &'static CliSpec) {
    let engine = Catalog::embedded().get(name).expect(name);
    match &engine.connection {
        Connection::Cli(cli) => (engine, cli),
        other => panic!("{name} is not a cli engine: {other:?}"),
    }
}

struct Setup {
    base: tempfile::TempDir,
    work: PathBuf,
    shared: PathBuf,
    fake: PathBuf,
}

fn private_directory(path: &Path) {
    fs::create_dir_all(path).expect("directory");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("mode");
}

/// Un faux interpréteur : il note ses arguments et exécute le script avec `/bin/sh` ; appelé sans
/// script, il donne la version sous le préfixe que la description attend.
fn fake_interpreter(path: &Path, cli: &CliSpec) {
    let text = format!(
        "#!/bin/sh\n\
         for last in \"$@\"; do :; done\n\
         case \"$last\" in\n\
         *-{script}) printf '%s\\n' \"$@\" > \"$LMM_WORK_DIR/arguments\"; exec /bin/sh \"$last\" ;;\n\
         *) echo '{prefix} 9.8.7' ;;\n\
         esac\n",
        script = cli.script_name,
        prefix = cli.version.prefix,
    );
    fs::write(path, text).expect("fake interpreter");
    fs::set_permissions(path, fs::Permissions::from_mode(0o700)).expect("mode");
}

fn setup(cli: &CliSpec) -> Setup {
    let base = common::private_tempdir();
    let work = base.path().join("work");
    let shared = base.path().join("shared");
    private_directory(&work);
    private_directory(&shared);
    let fake = base.path().join("fake-interpreter");
    fake_interpreter(&fake, cli);
    Setup {
        base,
        work,
        shared,
        fake,
    }
}

fn module_with(name: &'static str, application: &Path, shared: &Path) -> InkscapeModule {
    let (_, cli) = engine(name);
    let mut paths = default_paths(cli);
    paths.insert("application".to_owned(), application.to_path_buf());
    InkscapeModule::from_engine(
        name,
        cli,
        paths,
        Limits::default(),
        vec![("HOME".into(), "/home/alice".into())],
        Arc::new(HubWorkFiles),
    )
    .with_exchange_dir(Some(shared.to_path_buf()))
    .with_sandbox(Arc::new(Sandbox::new(BINARY.into())))
}

fn run(module: &InkscapeModule, setup: &Setup, script: &str) -> ExecReply {
    module
        .execute(script, 30, &setup.work)
        .unwrap_or_else(|error| panic!("execute: {error}"))
}

#[test]
fn each_description_declares_its_language_and_a_usage_note() {
    for (name, language, _) in INTERPRETERS {
        let (engine, _) = engine(name);
        assert_eq!(engine.language.as_str(), language, "{name}");
        assert_eq!(engine.family.as_str(), "interpreter", "{name}");
    }
    for engine in Catalog::embedded().engines() {
        if let Connection::Cli(cli) = &engine.connection {
            let usage = cli.usage.as_deref().unwrap_or_default();
            assert!(usage.contains("LMM_RESULT"), "{}: {usage}", engine.name);
            assert!(usage.contains("LMM_SHARED_DIR"), "{}: {usage}", engine.name);
        }
    }
}

#[test]
fn the_version_is_read_from_the_program_of_the_description() {
    for (name, _, _) in INTERPRETERS {
        let setup = setup(engine(name).1);
        let health = module_with(name, &setup.fake, &setup.shared).health();
        assert!(health.connected, "{name}");
        assert_eq!(health.app_version.as_deref(), Some("9.8.7"), "{name}");
    }
}

#[test]
fn the_script_reaches_the_program_with_its_directories_and_returns_a_value() {
    for (name, _, _) in INTERPRETERS {
        let (_, cli) = engine(name);
        let setup = setup(cli);
        let module = module_with(name, &setup.fake, &setup.shared);
        let reply = run(
            &module,
            &setup,
            "echo hello\n\
             printf 'LMM_RESULT: [\"%s\",\"%s\"]\\n' \"$LMM_WORK_DIR\" \"$LMM_SHARED_DIR\"\n",
        );
        assert!(reply.ok, "{name}: {reply:?}");
        assert_eq!(reply.stdout, "hello\n", "{name}");
        assert_eq!(
            reply.result,
            json!([setup.work.to_str(), setup.shared.to_str()]),
            "{name}"
        );
        let arguments = fs::read_to_string(setup.work.join("arguments")).expect("arguments");
        let arguments: Vec<&str> = arguments.lines().collect();
        let script = arguments.last().expect("script");
        assert!(script.ends_with(&cli.script_name), "{name}: {script}");
        assert!(!Path::new(script).exists(), "{name}: the script stayed");
        let options = &arguments[..arguments.len() - 1];
        match name {
            "bash" => assert_eq!(options, ["--noprofile", "--norc"]),
            _ => assert!(options.is_empty(), "{name}: {options:?}"),
        }
    }
}

/// Sans ce réglage, `import numpy` ne finit pas sous la limite d'espace d'adressage dès que la
/// machine a beaucoup de processeurs.
#[test]
fn every_script_process_starts_openblas_with_one_thread() {
    for (name, _, _) in INTERPRETERS {
        let setup = setup(engine(name).1);
        let module = module_with(name, &setup.fake, &setup.shared);
        let reply = run(
            &module,
            &setup,
            "printf 'LMM_RESULT: \"%s\"\\n' \"$OPENBLAS_NUM_THREADS\"\n",
        );
        assert!(reply.ok, "{name}: {reply:?}");
        assert_eq!(reply.result, json!("1"), "{name}");
    }
}

#[test]
fn a_failed_process_gives_its_code_and_the_end_of_its_error_output() {
    for (name, _, _) in INTERPRETERS {
        let setup = setup(engine(name).1);
        let module = module_with(name, &setup.fake, &setup.shared);
        let reply = run(
            &module,
            &setup,
            "echo 'LMM_RESULT: 1'\necho 'line 1: broken' >&2\nexit 3\n",
        );
        assert!(!reply.ok, "{name}: {reply:?}");
        assert_eq!(reply.result, Value::Null, "{name}");
        assert_eq!(reply.error["type"], "ProcessError", "{name}");
        assert_eq!(
            reply.error["message"], "the process exited with code 3",
            "{name}"
        );
        assert_eq!(reply.error["traceback"], "line 1: broken\n", "{name}");
        assert_eq!(reply.stderr, "line 1: broken\n", "{name}");
    }
}

#[test]
fn a_signal_is_named_and_an_error_line_of_another_protocol_is_only_text() {
    let setup = setup(engine("bash").1);
    let module = module_with("bash", &setup.fake, &setup.shared);
    let forged = "LMM_ERROR: {\"type\":\"Forged\",\"message\":\"x\",\"traceback\":\"y\"}";
    let reply = run(
        &module,
        &setup,
        &format!("echo '{forged}' >&2\nkill -TERM $$\n"),
    );
    assert_eq!(reply.error["type"], "ProcessError", "{reply:?}");
    assert_eq!(
        reply.error["message"], "the process was ended by signal 15 (SIGTERM)",
        "{reply:?}"
    );
    assert_eq!(reply.error["traceback"], format!("{forged}\n"));
}

#[test]
fn the_trace_is_the_bounded_end_of_a_long_error_output_even_past_the_output_limit() {
    let setup = setup(engine("ruby").1);
    let (_, cli) = engine("ruby");
    let mut paths = default_paths(cli);
    paths.insert("application".to_owned(), setup.fake.clone());
    let limits = Limits {
        max_output_bytes: 4096,
        ..Limits::default()
    };
    let module = InkscapeModule::from_engine(
        "ruby",
        cli,
        paths,
        limits,
        Vec::new(),
        Arc::new(HubWorkFiles),
    )
    .with_sandbox(Arc::new(Sandbox::new(BINARY.into())));
    let reply = run(
        &module,
        &setup,
        "i=0\nwhile [ $i -lt 4000 ]; do echo \"noise $i\" >&2; i=$((i+1)); done\n\
         echo 'the cause' >&2\nexit 1\n",
    );
    let trace = reply.error["traceback"].as_str().expect("trace");
    assert!(trace.ends_with("the cause\n"), "{trace:?}");
    assert!(trace.len() <= TRACEBACK_BYTES, "{}", trace.len());
    assert!(
        trace.starts_with("noise "),
        "a whole first line: {trace:.40}"
    );
    assert!(reply.stderr.starts_with("noise 0\n"));
}

/// Node.js réserve bien plus d'adresses qu'il ne prend de mémoire : sa borne est celle des données,
/// les autres moteurs gardent celle de l'espace d'adressage.
#[test]
fn each_engine_bounds_the_memory_its_description_chooses() {
    const TWO_GIB_IN_KIB: &str = "2097152";
    for (name, _, _) in INTERPRETERS {
        let setup = setup(engine(name).1);
        let module = module_with(name, &setup.fake, &setup.shared);
        // `ulimit` de `/bin/sh` compte en Kio.
        let reply = run(&module, &setup, "ulimit -v\nulimit -d\nulimit -n\n");
        let seen: Vec<&str> = reply.stdout.lines().collect();
        let expected = if name == "nodejs" {
            ["unlimited", TWO_GIB_IN_KIB, "256"]
        } else {
            [TWO_GIB_IN_KIB, "unlimited", "256"]
        };
        assert_eq!(seen, expected, "{name}: {reply:?}");
    }
}

/// L'amorce est écrite en Python, qui ignore `SIGPIPE` et `SIGXFSZ` : un programme qu'elle lance
/// ne doit pas en hériter, sinon `commande | head` écrit une erreur au lieu de s'arrêter.
#[test]
fn the_program_does_not_inherit_ignored_signals() {
    let setup = setup(engine("bash").1);
    let module = module_with("bash", &setup.fake, &setup.shared);
    let reply = run(&module, &setup, "grep '^SigIgn:' /proc/self/status\n");
    let mask = reply
        .stdout
        .split_whitespace()
        .nth(1)
        .and_then(|text| u64::from_str_radix(text, 16).ok())
        .unwrap_or_else(|| panic!("no mask: {reply:?}"));
    for signal in [13_u32, 25] {
        assert_eq!(mask & (1 << (signal - 1)), 0, "signal {signal} ignored");
    }
}

#[test]
fn a_missing_program_makes_the_engine_unavailable_and_runs_nothing() {
    for (name, _, _) in INTERPRETERS {
        let setup = setup(engine(name).1);
        let absent = setup.base.path().join("absent");
        let module = module_with(name, &absent, &setup.shared);
        assert!(!module.health().connected, "{name}");
        for outcome in [
            module.execute("echo ran\n", 10, &setup.work).map(drop),
            module
                .state(&setup.base.path().join("capture.png"), &setup.work)
                .map(drop),
        ] {
            match outcome {
                Err(ModuleError::Unavailable(reason)) => {
                    assert!(reason.contains("is not installed"), "{name}: {reason}");
                    assert!(reason.contains("absent"), "{name}: {reason}");
                }
                other => panic!("{name} answered: {other:?}"),
            }
        }
        assert_eq!(fs::read_dir(&setup.work).expect("list").count(), 0);
    }
}

// --- par le Hub : artefacts, note d'usage et derniers fichiers ------------------------------

fn paths_of(list: &Value) -> Vec<String> {
    list.as_array()
        .expect("a list")
        .iter()
        .map(|file| file["path"].as_str().expect("path").to_owned())
        .collect()
}

#[test]
fn the_hub_names_the_files_of_each_call_and_the_latest_ones() {
    let setup = setup(engine("lua").1);
    let base = setup.base.path().join("hub");
    private_directory(&base);
    let volatile = base.join("run").join("libremodular-mcp");
    let work = volatile.join("work").join("lua");
    let shared = volatile.join("shared");
    let module = module_with("lua", &setup.fake, &shared);
    let hub = build(
        &base,
        config("[apps.lua]\nenabled = true\n"),
        vec![("lua".to_owned(), Arc::new(module) as Arc<dyn Module>)],
    );
    let mut session = Session::start(hub.server.clone());

    let first = session.execute(
        "lua",
        "printf 'abc' > \"$LMM_WORK_DIR/made.txt\"\n\
         mkdir \"$LMM_SHARED_DIR/deep\"\n\
         printf 'a,b\\n' > \"$LMM_SHARED_DIR/deep/passed.csv\"\n\
         ln -s /etc/ld.so.cache \"$LMM_WORK_DIR/link\"\n",
    );
    assert_eq!(first["status"], "ok", "{first}");
    assert_eq!(first["truncated"], false, "{first}");
    let made = work.join("made.txt");
    let arguments = work.join("arguments");
    let passed = shared.join("deep").join("passed.csv");
    let listed = paths_of(&first["artifacts"]);
    for expected in [&made, &passed, &arguments] {
        assert!(listed.iter().any(|p| Path::new(p) == expected), "{first}");
    }
    assert_eq!(listed.len(), 3, "a link is not listed: {first}");
    assert!(
        first["artifacts"]
            .as_array()
            .expect("list")
            .contains(&json!({"path": made.to_str(), "size": 3, "type": "text/plain"})),
        "{first}"
    );

    // Rien d'autre que la note des arguments, réécrite à chaque appel, n'a changé.
    let second = session.execute("lua", "true\n");
    assert_eq!(
        paths_of(&second["artifacts"]),
        vec![arguments.to_string_lossy().into_owned()],
        "{second}"
    );

    let failed = session.execute(
        "lua",
        // Le noyau date les écritures à quelques millisecondes près : celle-ci vient après.
        "sleep 0.05\nprintf 'abcdef' > \"$LMM_WORK_DIR/made.txt\"\nexit 1\n",
    );
    assert_eq!(failed["status"], "error", "{failed}");
    assert!(
        paths_of(&failed["artifacts"])
            .iter()
            .any(|p| Path::new(p) == made),
        "{failed}"
    );

    let state = session.state("lua");
    assert_eq!(state["connected"], true, "{state}");
    assert_eq!(state["app_version"], "9.8.7", "{state}");
    assert_eq!(state["state"], json!({}), "{state}");
    assert!(
        state["usage"].as_str().is_some_and(|u| u.contains("Lua")),
        "{state}"
    );
    let latest = paths_of(&state["files"]);
    assert_eq!(Path::new(&latest[0]), made, "the newest first: {state}");
    assert_eq!(latest.len(), 3, "{state}");

    let refused = session.execute("ruby", "true\n");
    assert_eq!(refused["status"], "refused", "{refused}");
    assert_eq!(refused["artifacts"], json!([]), "{refused}");
}
