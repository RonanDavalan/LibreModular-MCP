//! Les travaux en arrière-plan : lancés par `execute_script`, suivis par `get_state("job:<id>")`.
//!
//! Pourquoi ce module existe
//! Un rendu plus long que le délai ordinaire doit rendre son résultat sans bloquer les autres appels,
//! sous les mêmes contrôles qu'un appel ordinaire, en nombre borné, et ne rien laisser derrière le Hub.
//! La description des moteurs est la vraie ; seul leur programme est un interpréteur de commandes.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::binary::{BINARY, McpProcess, command, layout, prepare};
use common::fake_bridge::{FakeBridge, HelloMode, Reply, handler};
use common::hub::{Session, TestHub, build, config};
use common::{FAKE_TOKEN, FILE_TOKEN, private_tempdir};
use libremodular_mcp::config::Config;
use libremodular_mcp::engines::{Catalog, Connection};
use libremodular_mcp::modules::Module;
use libremodular_mcp::modules::inkscape::{InkscapeModule, default_paths};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::Sandbox;
use serde_json::{Value, json};

/// Le module d'un moteur décrit, dont le programme est `/bin/sh` : appelé sans script, il donne une
/// version sous le préfixe que la description attend.
fn shell_module(base: &Path, name: &'static str, config: &Config) -> (String, Arc<dyn Module>) {
    let engine = Catalog::embedded().get(name).expect(name);
    let Connection::Cli(cli) = &engine.connection else {
        panic!("{name} is not a cli engine");
    };
    let fake = base.join(format!("fake-{name}"));
    let text = format!(
        "#!/bin/sh\n\
         for last in \"$@\"; do :; done\n\
         case \"$last\" in\n\
         *-{script}) exec /bin/sh \"$last\" ;;\n\
         *) echo '{prefix} 9.8.7' ;;\n\
         esac\n",
        script = cli.script_name,
        prefix = cli.version.prefix,
    );
    fs::write(&fake, text).expect("fake interpreter");
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).expect("mode");
    let mut paths = default_paths(cli);
    paths.insert("application".to_owned(), fake);
    let exchange = base.join("run").join("libremodular-mcp").join("shared");
    let module = InkscapeModule::from_engine(
        name,
        cli,
        paths,
        *config.limits(),
        Vec::new(),
        Arc::new(HubWorkFiles),
    )
    .with_exchange_dir(Some(exchange))
    .with_sandbox(Arc::new(Sandbox::new(BINARY.into())));
    (name.to_owned(), Arc::new(module))
}

struct Shells {
    _base: tempfile::TempDir,
    hub: TestHub,
    session: Session,
}

/// Un Hub qui active `bash` et `lua`, sous les réglages `hub_keys` de la section `[hub]`.
fn shells(hub_keys: &str) -> Shells {
    let base = private_tempdir();
    let config = config(&format!(
        "[hub]\n{hub_keys}\n[apps.bash]\nenabled = true\n[apps.lua]\nenabled = true\n"
    ));
    let modules = ["bash", "lua"]
        .map(|name| shell_module(base.path(), name, &config))
        .to_vec();
    let hub = build(base.path(), config, modules);
    let session = Session::start(hub.server.clone());
    Shells {
        _base: base,
        hub,
        session,
    }
}

fn launch(session: &mut Session, target: &str, script: &str) -> Value {
    session.call(
        "execute_script",
        json!({"target_app": target, "script_content": script, "background": true}),
    )
}

fn job_id(launched: &Value) -> String {
    assert_eq!(launched["status"], "running", "{launched}");
    launched["job"].as_str().expect("a job").to_owned()
}

fn read(session: &mut Session, job: &str) -> Value {
    session.state(&format!("job:{job}"))
}

/// Interroge le travail jusqu'à ce qu'il ne tourne plus.
fn wait(session: &mut Session, job: &str) -> Value {
    let deadline = Instant::now() + Duration::from_secs(30);
    loop {
        let answer = read(session, job);
        if answer["status"] != "running" {
            return answer;
        }
        assert!(Instant::now() < deadline, "the job never ended: {answer}");
        thread::sleep(Duration::from_millis(50));
    }
}

const SLOW: &str = "sleep 3\n\
                    echo made > \"$LMM_SHARED_DIR/made.txt\"\n\
                    echo before the result\n\
                    echo 'LMM_RESULT: [1, 2]'\n";

#[test]
fn a_job_outlives_the_ordinary_delay_and_gives_its_result_and_files() {
    let mut shells = shells("default_timeout_s = 1");
    let session = &mut shells.session;

    // Le même script, au premier plan, dépasse le délai ordinaire.
    let direct = session.execute("bash", SLOW);
    assert_eq!(direct["status"], "timeout", "{direct}");

    let sent = Instant::now();
    let launched = launch(session, "bash", SLOW);
    assert!(sent.elapsed() < Duration::from_secs(1), "{launched}");
    let job = job_id(&launched);
    assert_eq!(launched["app"], "bash", "{launched}");
    assert_eq!(launched["artifacts"], json!([]), "{launched}");

    // D'autres appels passent pendant le travail ; la cible qui le mène répond qu'elle est occupée.
    let running = read(session, &job);
    assert_eq!(running["status"], "running", "{running}");
    assert_eq!(running["job"], job.as_str(), "{running}");
    assert_eq!(running["app"], "bash", "{running}");
    assert_eq!(running["result"], Value::Null, "{running}");
    let other = session.execute("lua", "echo 'LMM_RESULT: 7'\n");
    assert_eq!(other["status"], "ok", "{other}");
    assert_eq!(other["result"], 7, "{other}");
    let listing = session.state("hub");
    assert_eq!(listing["connected"], true, "{listing}");
    let same = session.execute("bash", "echo not run\n");
    assert_eq!(same["status"], "busy", "{same}");
    let again = launch(session, "bash", "echo not run\n");
    assert_eq!(again["status"], "busy", "{again}");
    assert!(again.get("job").is_none(), "{again}");
    let state = session.state("bash");
    assert_eq!(state["connected"], true, "{state}");
    assert_eq!(state["state"], Value::Null, "{state}");

    let done = wait(session, &job);
    assert_eq!(done["status"], "ok", "{done}");
    assert_eq!(done["job"], job.as_str(), "{done}");
    assert_eq!(done["stdout"], "before the result\n", "{done}");
    assert_eq!(done["result"], json!([1, 2]), "{done}");
    assert!(done["duration_ms"].as_u64() >= Some(3000), "{done}");
    let files: Vec<&str> = done["artifacts"]
        .as_array()
        .expect("artifacts")
        .iter()
        .map(|file| file["path"].as_str().expect("path"))
        .collect();
    assert_eq!(files.len(), 1, "{done}");
    assert!(files[0].ends_with("/shared/made.txt"), "{done}");
    // Le résultat reste lisible, et la cible est libre.
    assert_eq!(read(session, &job), done);
    assert_eq!(session.execute("bash", "true\n")["status"], "ok");
}

#[test]
fn a_failed_job_gives_the_error_of_its_process() {
    let mut shells = shells("");
    let session = &mut shells.session;
    let job = job_id(&launch(session, "bash", "echo broken >&2\nexit 3\n"));
    let done = wait(session, &job);
    assert_eq!(done["status"], "error", "{done}");
    assert_eq!(done["error"]["type"], "ProcessError", "{done}");
    assert_eq!(done["error"]["traceback"], "broken\n", "{done}");
}

#[test]
fn a_job_is_ended_at_the_delay_of_the_configuration() {
    let mut shells = shells("default_timeout_s = 1\nbackground_timeout_s = 2");
    let session = &mut shells.session;
    let job = job_id(&launch(session, "bash", "sleep 20\n"));
    let sent = Instant::now();
    let done = wait(session, &job);
    assert_eq!(done["status"], "timeout", "{done}");
    assert!(done["reason"].is_string(), "{done}");
    assert!(sent.elapsed() < Duration::from_secs(10), "{done}");
    assert_eq!(session.execute("bash", "true\n")["status"], "ok");
}

/// Le temps processeur d'un travail suit son délai, sur tous les processeurs : un rendu à plusieurs
/// fils n'est pas coupé avant le délai.
#[test]
fn the_processor_time_of_a_job_follows_its_delay() {
    let mut shells = shells("default_timeout_s = 7\nbackground_timeout_s = 90");
    let session = &mut shells.session;
    let script = "echo \"LMM_RESULT: $(ulimit -t)\"\n";
    assert_eq!(session.execute("bash", script)["result"], 7);
    let job = job_id(&launch(session, "bash", script));
    let processors = thread::available_parallelism().expect("processors").get();
    assert_eq!(wait(session, &job)["result"], 90 * processors);
}

/// La description d'un moteur raccourcit le délai de ses travaux ; elle ne passe jamais au-dessus de
/// la configuration.
#[test]
fn the_description_of_an_engine_may_shorten_the_delay_of_its_jobs() {
    const DESCRIPTION: &str = r#"schema = 1
name = "brief"
order = 1000
family = "interpreter"
domain = "script"
language = "python"
description = "A made-up engine whose jobs are short."
package = "python3"
tried = []
mode = "cli"

[cli]
script_name = "brief.py"
background_timeout_s = 2

[cli.paths]
interpreter = "/usr/bin/python3"

[cli.run]
program = "interpreter"
args = ["-c", "{file:python.run.py}", "{script}", "{cpu_seconds}", "{memory_bytes}", "{open_files}"]

[cli.version]
program = "interpreter"
args = ["--version"]
prefix = "Python"

[cli.sandbox]
read = ["/usr", "/bin", "/lib", "/lib64"]
processes = 64
"#;
    let catalog = Catalog::extended(&[("brief.toml", DESCRIPTION)]).expect("catalog");
    for (configured, delay) in [(60, 2), (1, 1)] {
        let text = format!(
            "[hub]\ndefault_timeout_s = 1\nbackground_timeout_s = {configured}\n\
             [apps.brief]\nenabled = true\n"
        );
        let config = Config::from_bytes_with(catalog, text.as_bytes()).expect("configuration");
        let base = private_tempdir();
        let hub = build(base.path(), config, Vec::new());
        let mut session = Session::start(hub.server.clone());
        let job = job_id(&launch(
            &mut session,
            "brief",
            "import time\ntime.sleep(20)\n",
        ));
        let done = wait(&mut session, &job);
        assert_eq!(done["status"], "timeout", "{done}");
        let ended = done["duration_ms"].as_u64().expect("duration");
        assert!(
            (delay * 1000..delay * 1000 + 900).contains(&ended),
            "configured {configured}: {done}"
        );
    }
}

/// Un moteur dont la description dit que son programme occupe tous les processeurs reçoit, au premier
/// plan aussi, le temps processeur de son délai sur chacun : sinon le système le coupe bien avant.
#[test]
fn an_engine_that_runs_on_every_processor_gets_that_processor_time_for_a_direct_call() {
    const DESCRIPTION: &str = r#"schema = 1
name = "wide"
order = 1000
family = "interpreter"
domain = "script"
language = "python"
description = "A made-up engine whose program runs on every processor."
package = "python3"
tried = []
mode = "cli"

[cli]
script_name = "wide.py"
every_processor = true

[cli.paths]
interpreter = "/usr/bin/python3"

[cli.run]
program = "interpreter"
args = ["-c", "{file:python.run.py}", "{script}", "{cpu_seconds}", "{memory_bytes}", "{open_files}"]

[cli.version]
program = "interpreter"
args = ["--version"]
prefix = "Python"

[cli.sandbox]
read = ["/usr", "/bin", "/lib", "/lib64"]
processes = 64
"#;
    let catalog = Catalog::extended(&[("wide.toml", DESCRIPTION)]).expect("catalog");
    let text = b"[hub]\ndefault_timeout_s = 7\n[apps.wide]\nenabled = true\n";
    let config = Config::from_bytes_with(catalog, text).expect("configuration");
    let base = private_tempdir();
    let hub = build(base.path(), config, Vec::new());
    let mut session = Session::start(hub.server.clone());
    let script = "import json, resource\n\
                  print('LMM_RESULT: ' + json.dumps(resource.getrlimit(resource.RLIMIT_CPU)[0]))\n";
    let processors = thread::available_parallelism().expect("processors").get();
    assert_eq!(session.execute("wide", script)["result"], 7 * processors);
}

/// POV-Ray rend sur un fil par processeur : son temps processeur les compte tous, et ses réserves de
/// mémoire par fil restent sous l'espace d'adressage du bac.
#[test]
fn the_description_of_povray_fits_a_machine_with_many_processors() {
    let engine = Catalog::embedded().get("povray").expect("povray");
    let Connection::Cli(cli) = &engine.connection else {
        panic!("povray is not a cli engine");
    };
    assert!(cli.every_processor);
    assert!(
        cli.env.iter().any(|(name, _)| name == "MALLOC_ARENA_MAX"),
        "{:?}",
        cli.env
    );
    let catalog = Catalog::embedded();
    let mut declaring: Vec<&str> = catalog
        .engines()
        .iter()
        .filter(|engine| matches!(&engine.connection, Connection::Cli(cli) if cli.every_processor))
        .map(|engine| engine.name.as_str())
        .collect();
    declaring.sort_unstable();
    assert_eq!(
        declaring,
        [
            "darktable",
            "ffmpeg",
            "gmic",
            "godot",
            "imagemagick",
            "kicad",
            "piper",
            "povray",
            "prusaslicer",
            "pymol",
            "rawtherapee",
            "reaper",
            "stellarium"
        ],
        "only an engine measured to need it declares it"
    );
}

#[test]
fn a_description_whose_job_delay_is_zero_is_refused() {
    let text = include_str!("../engines/bash.toml")
        .replacen("name = \"bash\"", "name = \"zero\"", 1)
        .replacen("order = ", "order = 10", 1)
        .replacen("[cli]\n", "[cli]\nbackground_timeout_s = 0\n", 1);
    let error = Catalog::extended(&[("zero.toml", text.leak())]).expect_err("zero");
    assert!(
        error.reason.contains("cli.background_timeout_s is zero"),
        "{}",
        error.reason
    );
}

#[test]
fn the_number_of_running_jobs_is_bounded_by_the_configuration() {
    let mut shells = shells("max_background_jobs = 1");
    let session = &mut shells.session;
    let first = job_id(&launch(session, "bash", "sleep 2\n"));
    let second = launch(session, "lua", "echo not run\n");
    assert_eq!(second["status"], "busy", "{second}");
    assert!(
        second["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("hub.max_background_jobs")),
        "{second}"
    );
    // La borne ne vaut que pour les travaux.
    assert_eq!(session.execute("lua", "true\n")["status"], "ok");
    assert_eq!(wait(session, &first)["status"], "ok");
    let third = job_id(&launch(session, "lua", "true\n"));
    assert_ne!(third, first);
    assert_eq!(wait(session, &third)["status"], "ok");
}

#[test]
fn a_bound_of_zero_refuses_every_job() {
    let mut shells = shells("max_background_jobs = 0");
    let answer = launch(&mut shells.session, "bash", "true\n");
    assert_eq!(answer["status"], "refused", "{answer}");
    assert!(
        answer["reason"]
            .as_str()
            .is_some_and(|reason| reason.contains("hub.max_background_jobs")),
        "{answer}"
    );
}

#[test]
fn the_oldest_finished_job_is_forgotten_past_the_bound() {
    let mut shells = shells("");
    let session = &mut shells.session;
    let mut jobs = Vec::new();
    for _ in 0..33 {
        let job = job_id(&launch(session, "bash", "true\n"));
        assert_eq!(wait(session, &job)["status"], "ok");
        jobs.push(job);
    }
    assert_eq!(read(session, &jobs[0])["status"], "refused");
    assert_eq!(read(session, &jobs[1])["status"], "ok");
    assert_eq!(read(session, &jobs[32])["status"], "ok");
}

#[test]
fn an_unknown_job_is_refused() {
    let mut shells = shells("");
    for asked in ["job:", "job:absent", "job:../bash"] {
        let answer = shells.session.state(asked);
        assert_eq!(answer["status"], "refused", "{answer}");
        assert_eq!(answer["app"], asked, "{answer}");
        assert!(answer["reason"].is_string(), "{answer}");
    }
    // Un travail n'est pas une cible d'exécution.
    let answer = shells.session.execute("job:absent", "true\n");
    assert_eq!(answer["status"], "refused", "{answer}");
}

#[test]
fn a_job_passes_the_same_checks_as_a_direct_call() {
    let mut shells = shells("max_script_bytes = 1024");
    let session = &mut shells.session;
    for (target, script, reason) in [
        ("gimp", "true\n".to_owned(), "target"),
        ("bash", "#".repeat(1025), "1024"),
    ] {
        let answer = launch(session, target, &script);
        assert_eq!(answer["status"], "refused", "{answer}");
        assert!(answer.get("job").is_none(), "{answer}");
        assert!(
            answer["reason"]
                .as_str()
                .is_some_and(|r| r.contains(reason)),
            "{answer}"
        );
    }
}

/// Une application jointe par un pont n'exécute qu'un script à la fois : elle refuse tout travail, et
/// rien ne lui est envoyé.
#[test]
fn an_application_joined_by_a_bridge_takes_no_job() {
    let script_reply = |_: &Value| Reply::Json(json!({"ok": true}));
    let gimp = FakeBridge::start(FAKE_TOKEN, HelloMode::Normal, handler(script_reply));
    let office = FakeBridge::start(FAKE_TOKEN, HelloMode::Libreoffice, handler(script_reply));
    let base = private_tempdir();
    let hub = build(
        base.path(),
        config(&format!(
            "[apps.gimp]\nenabled = true\nport = {}\n\
             [apps.libreoffice-calc]\nenabled = true\nbridge_port = {}\n",
            gimp.port(),
            office.port()
        )),
        Vec::new(),
    );
    let mut session = Session::start(hub.server.clone());
    for target in ["gimp", "libreoffice-calc"] {
        let answer = launch(&mut session, target, "x = 1");
        assert_eq!(answer["status"], "refused", "{answer}");
        assert!(answer.get("job").is_none(), "{answer}");
        let reason = answer["reason"].as_str().expect("reason");
        assert!(reason.contains("one script at a time"), "{reason}");
        assert!(reason.contains("without background"), "{reason}");
    }
    assert_eq!(gimp.requests() + office.requests(), 0);
    // Sans le paramètre, ou avec lui à faux, l'appel est l'appel ordinaire.
    let answer = session.call(
        "execute_script",
        json!({"target_app": "gimp", "script_content": "x = 1", "background": false}),
    );
    assert_eq!(answer["status"], "ok", "{answer}");
    assert!(answer.get("job").is_none(), "{answer}");
}

#[test]
fn the_journal_has_a_line_at_the_launch_and_one_at_the_end() {
    let mut shells = shells("");
    let session = &mut shells.session;
    let script = "sleep 1\n";
    let job = job_id(&launch(session, "bash", script));
    wait(session, &job);
    let rows = shells.hub.audit_rows();
    let of_the_job: Vec<&Value> = rows
        .iter()
        .filter(|row| row["tool"] == "execute_script" && row["job"] == job.as_str())
        .collect();
    assert_eq!(of_the_job.len(), 2, "{rows:?}");
    let (launched, ended) = (of_the_job[0], of_the_job[1]);
    assert_eq!(launched["status"], "running", "{launched}");
    assert_eq!(ended["status"], "ok", "{ended}");
    for line in [launched, ended] {
        assert_eq!(line["target_app"], "bash", "{line}");
        assert_eq!(line["script_bytes"], script.len(), "{line}");
        assert_eq!(line["script_sha256"], launched["script_sha256"], "{line}");
        assert_eq!(line["guard"], "isolated", "{line}");
    }
    assert!(ended["duration_ms"].as_u64() >= Some(1000), "{ended}");
    assert_eq!(ended["output_bytes"], Value::Null, "{ended}");
    // La lecture d'un travail se journalise comme tout appel ; un appel ordinaire ne porte pas la clé.
    let reading = rows
        .iter()
        .find(|row| row["tool"] == "get_state")
        .expect("a reading");
    assert_eq!(reading["target_app"], format!("job:{job}"), "{reading}");
    session.execute("bash", "true\n");
    let last = shells.hub.audit_rows().pop().expect("a line");
    assert!(last.get("job").is_none(), "{last}");
}

#[test]
fn a_job_is_not_launched_when_the_journal_cannot_be_written() {
    let mut shells = shells("");
    fs::create_dir_all(&shells.hub.audit_path).expect("a directory where the journal goes");
    let answer = launch(
        &mut shells.session,
        "bash",
        "touch \"$LMM_SHARED_DIR/ran\"\n",
    );
    assert_eq!(answer["status"], "refused", "{answer}");
    thread::sleep(Duration::from_millis(500));
    assert!(!shells.hub.volatile.join("shared/ran").exists());
}

// --- le Hub emporte ses travaux ---------------------------------------------------------

const BEAT: &str = "while :; do echo x >> \"$LMM_SHARED_DIR/beat\"; sleep 0.05; done\n";

fn size(path: &Path) -> u64 {
    fs::metadata(path).map_or(0, |metadata| metadata.len())
}

/// Lance `BEAT` en arrière-plan sur le vrai binaire, arrête le Hub par `stop`, et vérifie que le
/// script ne bat plus. Rend le journal.
fn stopped_with_the_hub(stop: impl FnOnce(McpProcess)) -> Vec<Value> {
    let base = private_tempdir();
    let layout = layout(base.path());
    prepare(&layout, FILE_TOKEN, "[apps.bash]\nenabled = true\n");
    let mut hub = McpProcess::start(command(&layout, true));
    let launched = hub.call(
        "execute_script",
        json!({"target_app": "bash", "script_content": BEAT, "background": true}),
    );
    job_id(&launched);
    let beat = layout.runtime.join("libremodular-mcp/shared/beat");
    let deadline = Instant::now() + Duration::from_secs(10);
    while size(&beat) < 6 {
        assert!(Instant::now() < deadline, "the job does not run");
        thread::sleep(Duration::from_millis(20));
    }
    stop(hub);
    thread::sleep(Duration::from_millis(500));
    let after = size(&beat);
    thread::sleep(Duration::from_millis(500));
    assert_eq!(size(&beat), after, "the job outlived the Hub");
    fs::read_to_string(layout.state.join("libremodular-mcp/audit.jsonl"))
        .expect("journal")
        .lines()
        .map(|line| serde_json::from_str(line).expect("journal line"))
        .collect()
}

#[test]
fn a_job_ends_with_the_session_and_the_journal_says_so() {
    let rows = stopped_with_the_hub(|hub| {
        let (output, _) = hub.finish();
        assert!(output.status.success(), "{output:?}");
    });
    let statuses: Vec<&str> = rows
        .iter()
        .filter_map(|row| row["status"].as_str())
        .collect();
    assert_eq!(statuses, ["running", "stopped"], "{rows:?}");
    assert_eq!(rows[1]["job"], rows[0]["job"], "{rows:?}");
}

#[test]
fn a_job_does_not_survive_a_hub_that_is_killed() {
    stopped_with_the_hub(McpProcess::kill);
}
