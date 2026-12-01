//! Les ponts Python vus du Hub : leur propre suite de tests, les ponts générés de GIMP, Krita et
//! Blender pilotés de bout en bout par le module `tcp` du Hub, et le pont LibreOffice piloté par les
//! trois cibles LibreOffice du Hub.
//!
//! Pourquoi ce module existe
//! `cargo test` est la seule commande qui prouve que le produit fonctionne. Elle doit exécuter les
//! tests Python des ponts, échouer quand Python manque au lieu d'ignorer, et montrer que le client du
//! Hub et un vrai fichier de pont se comprennent.

#![cfg_attr(windows, allow(unused_imports, dead_code, unused_variables))]

#[macro_use]
mod common;

use std::fs;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::mpsc::{self, Receiver};
use std::time::{Duration, Instant};

use common::{FILE_TOKEN, Verdict, must_fail, must_pass, write_file};
use libremodular_mcp::config::{Config, Limits};
use libremodular_mcp::modules::{Module, ModuleError, TcpModule};
use libremodular_mcp::protocol::BridgeConnector;
use libremodular_mcp::registry::Registry;
use libremodular_mcp::security::Token;
use serde_json::json;

const ROOT: &str = env!("CARGO_MANIFEST_DIR");
const LISTENING: &str = "LMM bridge listening on 127.0.0.1:";

fn generated(name: &str) -> PathBuf {
    Path::new(ROOT).join("bridges").join("generated").join(name)
}

#[test]
fn the_python_tests_of_the_bridges_pass() {
    let output = Command::new(common::python())
        .args(["-m", "unittest", "discover", "-s", "tests/bridges", "-v"])
        .current_dir(ROOT)
        .env("PYTHONDONTWRITEBYTECODE", "1")
        .env_remove("LIBREMODULAR_BRIDGE_PORT")
        .env_remove("LIBREMODULAR_TOKEN_PATH")
        .stdin(Stdio::null())
        .output()
        .unwrap_or_else(|error| panic!("python3 is required to test the bridges: {error}"));
    let report = String::from_utf8_lossy(&output.stderr);
    assert!(
        output.status.success(),
        "the Python tests of the bridges failed:\n{report}"
    );
    let ran = report
        .lines()
        .find_map(|line| line.strip_prefix("Ran "))
        .and_then(|rest| rest.split_whitespace().next())
        .and_then(|count| count.parse::<u32>().ok())
        .unwrap_or(0);
    assert!(ran > 0, "no Python test was found:\n{report}");
    assert!(!report.contains(FILE_TOKEN));
}

/// Un pont qui tourne comme un programme Python ; il est tué quand il est abandonné, quelle que
/// soit la conclusion du test.
struct BridgeProcess {
    child: Child,
    port: u16,
    lines: Receiver<String>,
}

impl BridgeProcess {
    fn start(bridge_file: &Path, token_file: &Path) -> Result<BridgeProcess, String> {
        BridgeProcess::start_with(bridge_file, token_file, &[])
    }

    /// `flags` va à `python3` avant le fichier du pont. L'environnement est exactement les cinq variables
    /// posées plus bas : rien d'autre de la machine n'atteint le pont.
    fn start_with(
        bridge_file: &Path,
        token_file: &Path,
        flags: &[&str],
    ) -> Result<BridgeProcess, String> {
        let mut command = Command::new(common::python());
        command
            .args(flags)
            .arg(bridge_file)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap_or_default())
            .env("PYTHONDONTWRITEBYTECODE", "1")
            .env("LIBREMODULAR_BRIDGE_PORT", "0")
            .env("LIBREMODULAR_TOKEN_PATH", token_file)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped());
        // Python ne démarre pas sous Windows sans la racine du système.
        #[cfg(windows)]
        if let Some(root) = std::env::var_os("SystemRoot") {
            command.env("SystemRoot", root);
        }
        let mut child = command
            .spawn()
            .map_err(|error| format!("python3 is required: {error}"))?;
        let stderr = child.stderr.take();
        let (sender, lines) = mpsc::channel();
        let mut process = BridgeProcess {
            child,
            port: 0,
            lines,
        };
        let stderr = stderr.ok_or("the bridge has no error stream")?;
        std::thread::spawn(move || {
            for line in BufReader::new(stderr).lines() {
                let Ok(line) = line else { break };
                if sender.send(line).is_err() {
                    break;
                }
            }
        });
        let deadline = Instant::now() + Duration::from_secs(20);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            let line = process
                .lines
                .recv_timeout(remaining)
                .map_err(|_| "the bridge never said where it listens".to_owned())?;
            ensure!(!line.contains(FILE_TOKEN), "the bridge printed the token");
            if let Some(port) = line.strip_prefix(LISTENING) {
                process.port = port
                    .trim()
                    .parse()
                    .map_err(|_| format!("bad line {line}"))?;
                return Ok(process);
            }
        }
    }

    /// Tout ce que le pont a écrit sur son flux d'erreur depuis la ligne d'écoute.
    fn said(&self) -> Vec<String> {
        self.lines.try_iter().collect()
    }
}

impl Drop for BridgeProcess {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Le module propre du Hub doit atteindre le pont de `app`, exécuter un script, recevoir en retour
/// une trace d'appels Python, lire l'état et le sonder. Un `python3` ordinaire n'est pas l'application,
/// qu'elle soit installée ou non : le pont rapporte soit que son API manque, soit la lit directement sans
/// attendre une boucle principale. Chaque échec nomme son étape.
fn check_the_hub_drives_the_bridge(bridge_file: &Path, app: &'static str) -> Verdict {
    let base = common::private_tempdir();
    let token_file = base.path().join("token");
    write_file(&token_file, 0o600, FILE_TOKEN);
    let work_dir = common::fresh(base.path());
    let captures = common::fresh(base.path());
    let bridge = BridgeProcess::start(bridge_file, &token_file)?;
    let token = Token::new(FILE_TOKEN).map_err(|error| error.to_string())?;
    let connector = BridgeConnector::new(app, bridge.port, token, Limits::default());
    let shared_dir = common::fresh(base.path());
    let module = TcpModule::new(connector.clone(), Duration::from_secs(10))
        .with_exchange_dir(Some(shared_dir.clone()));
    let outcome = (|| -> Verdict {
        let health = module.health();
        if !health.connected {
            // Laisser au pont le temps de remarquer la connexion fermée et de libérer sa place unique, puis
            // demander à la poignée de main elle-même ce qui n'allait pas.
            std::thread::sleep(Duration::from_millis(300));
            let why = connector
                .connect()
                .err()
                .map(|error| error.to_string())
                .unwrap_or_default();
            return Err(format!("health: the bridge is not reachable ({why})"));
        }
        ensure!(
            health.app_version.is_some() && health.bridge_version.as_deref() == Some("2"),
            "health: {health:?}"
        );
        let without_api = health.app_version.as_deref() == Some("unknown");
        let script = "print('hello from the bridge')\nresult = {'sum': 1 + 2, 'dir': LMM_WORK_DIR, 'shared': LMM_SHARED_DIR}";
        let reply = module
            .execute(script, 10, &work_dir)
            .map_err(|error| format!("execute: {error}"))?;
        ensure!(reply.ok, "the script failed: {reply:?}");
        ensure!(reply.stdout == "hello from the bridge\n", "{reply:?}");
        ensure!(
            reply.result
                == json!({"sum": 3, "dir": work_dir.to_string_lossy(),
                          "shared": shared_dir.to_string_lossy()}),
            "{reply:?}"
        );
        let reply = module
            .execute("x = 1\ny = undefined_name\n", 10, &work_dir)
            .map_err(|error| format!("execute with an error: {error}"))?;
        ensure!(!reply.ok, "a NameError was reported as success");
        ensure!(reply.error["type"] == "NameError", "{reply:?}");
        let traceback = reply.error["traceback"].as_str().unwrap_or_default();
        ensure!(
            traceback.contains("File \"<libremodular>\", line 2, in <module>"),
            "{traceback}"
        );
        let state = module
            .state(&captures.join(format!("{app}-e2e.png")), &work_dir)
            .map_err(|error| format!("state: {error}"))?;
        ensure!(state.state.is_object(), "state: not an object: {state:?}");
        ensure!(
            state.screenshot.is_none(),
            "state: unexpected capture {state:?}"
        );
        ensure!(
            state.app_version == health.app_version,
            "state: version {state:?}"
        );
        let missing_api = state
            .warnings
            .iter()
            .any(|warning| warning.contains("cannot be imported"));
        if without_api {
            ensure!(
                state.state == json!({}) && missing_api,
                "state without the API: {state:?}"
            );
        } else {
            ensure!(!missing_api, "state with the API: {state:?}");
        }
        Ok(())
    })();
    module.close();
    let said = bridge.said();
    ensure!(
        !said.iter().any(|line| line.contains(FILE_TOKEN)),
        "the bridge printed the token"
    );
    outcome
}

const BRIDGES: [(&str, &str); 3] = [
    ("gimp", "gimp_bridge.py"),
    ("krita", "krita_bridge.py"),
    ("blender", "blender_bridge.py"),
];

#[test]
fn the_hub_tcp_module_drives_the_generated_gimp_bridge() {
    must_pass(check_the_hub_drives_the_bridge(
        &generated("gimp_bridge.py"),
        "gimp",
    ));
}

#[test]
fn the_hub_tcp_module_drives_the_generated_krita_bridge() {
    must_pass(check_the_hub_drives_the_bridge(
        &generated("krita_bridge.py"),
        "krita",
    ));
}

#[test]
fn the_hub_tcp_module_drives_the_generated_blender_bridge() {
    must_pass(check_the_hub_drives_the_bridge(
        &generated("blender_bridge.py"),
        "blender",
    ));
}

#[test]
fn counter_proof_a_bridge_whose_hello_lacks_the_protocol_is_refused() {
    let base = common::private_tempdir();
    let line = "            \"protocol\": PROTOCOL_VERSION,\n";
    for (app, name) in BRIDGES {
        let text = fs::read_to_string(generated(name)).expect("generated bridge");
        assert_eq!(
            text.matches(line).count(),
            1,
            "the defect must change one place"
        );
        let defective = base
            .path()
            .join(format!("{app}_bridge_without_protocol.py"));
        fs::write(&defective, text.replacen(line, "", 1)).expect("write the defective bridge");
        must_fail(check_the_hub_drives_the_bridge(&defective, app));
    }
}

#[test]
fn counter_proof_a_bridge_on_the_port_of_another_application_is_refused() {
    must_fail(check_the_hub_drives_the_bridge(
        &generated("krita_bridge.py"),
        "blender",
    ));
}

/// Le vrai pont généré, tenu par un client, dit au module d'un autre Hub qu'il est occupé : ni
/// absent, ni injoignable.
#[test]
fn a_held_generated_bridge_is_busy_to_the_module_and_still_connected() {
    let base = common::private_tempdir();
    let token_file = base.path().join("token");
    write_file(&token_file, 0o600, FILE_TOKEN);
    let bridge = BridgeProcess::start(&generated("gimp_bridge.py"), &token_file).expect("bridge");
    let token = Token::new(FILE_TOKEN).expect("token");
    let connector = BridgeConnector::new("gimp", bridge.port, token, Limits::default());
    let holder = connector.connect().expect("the first client");
    let module = TcpModule::new(connector.clone(), Duration::from_secs(5));
    let answer = module.execute("x = 1", 5, base.path());
    assert!(matches!(answer, Err(ModuleError::Busy)), "{answer:?}");
    let state = module.state(&base.path().join("x.png"), base.path());
    assert!(matches!(state, Err(ModuleError::Busy)), "{state:?}");
    assert!(module.health().connected);
    holder.close();
    std::thread::sleep(Duration::from_millis(300));
    let answer = module.execute("x = 1", 5, base.path()).expect("free again");
    assert!(answer.ok, "{answer:?}");
}

// --- le pont LibreOffice, sans LibreOffice ------------------------------------------

const LIBREOFFICE_TARGETS: [&str; 3] = [
    "libreoffice-writer",
    "libreoffice-calc",
    "libreoffice-impress",
];

/// `python3 -S` démarre sans le module `site`, de sorte que les paquets que le système installe pour
/// lui, `uno` compris, restent introuvables, quelle que soit la machine. Le contrôle s'en assure d'abord,
/// puis pilote chacune des trois cibles du Hub contre le fichier du pont, en nommant l'étape qui a échoué.
fn check_the_hub_reaches_the_libreoffice_bridge_without_libreoffice(bridge_file: &Path) -> Verdict {
    let probe = Command::new(common::python())
        .args(["-S", "-c", "import uno"])
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap_or_default())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .map_err(|error| format!("python3 is required: {error}"))?;
    ensure!(
        !probe.success(),
        "setup: `python3 -S` can import uno, the environment is not the one described"
    );
    let base = common::private_tempdir();
    let token_file = base.path().join("token");
    write_file(&token_file, 0o600, FILE_TOKEN);
    let work_dir = common::fresh(base.path());
    let captures = common::fresh(base.path());
    let bridge = BridgeProcess::start_with(bridge_file, &token_file, &["-S"])?;
    let token = Token::new(FILE_TOKEN).map_err(|error| error.to_string())?;
    let configuration = Config::from_bytes(
        format!(
            "[apps.libreoffice-writer]\nenabled = true\nbridge_port = {port}\n\
             [apps.libreoffice-calc]\nenabled = true\nbridge_port = {port}\n\
             [apps.libreoffice-impress]\nenabled = true\nbridge_port = {port}\n",
            port = bridge.port
        )
        .as_bytes(),
    )
    .map_err(|error| error.to_string())?;
    let registry = Registry::from_config(&configuration, &token);
    let outcome = (|| -> Verdict {
        for target in LIBREOFFICE_TARGETS {
            let module = registry
                .get(target)
                .ok_or_else(|| format!("{target}: not in the registry"))?;
            let health = module.health();
            ensure!(
                health.connected,
                "{target}: health: the bridge is not reachable"
            );
            ensure!(
                health.app_version.as_deref() == Some("unknown")
                    && health.bridge_version.as_deref() == Some("2"),
                "{target}: health: {health:?}"
            );
            let state = module
                .state(&captures.join(format!("{target}.png")), &work_dir)
                .map_err(|error| format!("{target}: state: {error}"))?;
            ensure!(
                state.state == json!({}),
                "{target}: state without LibreOffice: {state:?}"
            );
            ensure!(
                state
                    .warnings
                    .iter()
                    .any(|warning| warning.contains("cannot be imported")),
                "{target}: state warnings: {:?}",
                state.warnings
            );
            ensure!(
                state.screenshot.is_none(),
                "{target}: unexpected capture {state:?}"
            );
            let reply = module
                .execute("result = 1", 10, &work_dir)
                .map_err(|error| format!("{target}: execute: {error}"))?;
            ensure!(
                !reply.ok,
                "{target}: a script ran without LibreOffice: {reply:?}"
            );
            ensure!(
                reply.error["type"] == "LibreOfficeUnavailable",
                "{target}: execute error: {reply:?}"
            );
        }
        Ok(())
    })();
    registry.close_all();
    let said = bridge.said();
    ensure!(
        !said.iter().any(|line| line.contains(FILE_TOKEN)),
        "the bridge printed the token"
    );
    outcome
}

#[test]
fn the_hub_drives_the_generated_libreoffice_bridge_for_its_three_targets_without_libreoffice() {
    must_pass(
        check_the_hub_reaches_the_libreoffice_bridge_without_libreoffice(&generated(
            "uno_bridge.py",
        )),
    );
}

#[test]
fn counter_proof_a_libreoffice_bridge_announcing_another_application_is_refused() {
    let base = common::private_tempdir();
    let text = fs::read_to_string(generated("uno_bridge.py")).expect("generated bridge");
    let line = "    app = \"libreoffice\"\n";
    assert_eq!(
        text.matches(line).count(),
        1,
        "the defect must change one place"
    );
    let defective = base.path().join("uno_bridge_as_gimp.py");
    fs::write(&defective, text.replacen(line, "    app = \"gimp\"\n", 1)).expect("write");
    must_fail(check_the_hub_reaches_the_libreoffice_bridge_without_libreoffice(&defective));
}

// --- le pont de JACK, sans PipeWire ---------------------------------------------------

#[cfg(unix)]
const FAKE_PIPEWIRE: &str = "tests/fixtures/pipewire";

#[cfg(unix)]
/// Les faux `pw-link` et `pw-dump` copiés dans `directory` (mode 700) avec un graphe de trois ports : une
/// sortie de métronome, l'entrée et la sortie d'un retard. Rend leurs deux chemins.
fn install_fake_pipewire(directory: &Path) -> (PathBuf, PathBuf) {
    let graph = json!([
        {"id": 10, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "metro"}}},
        {"id": 11, "type": "PipeWire:Interface:Node", "info": {"props": {"node.name": "jack_delay"}}},
        {"id": 20, "type": "PipeWire:Interface:Port", "info": {"props": {
            "node.id": 10, "port.name": "120_bpm", "port.direction": "out",
            "format.dsp": "32 bit float mono audio"}}},
        {"id": 21, "type": "PipeWire:Interface:Port", "info": {"props": {
            "node.id": 11, "port.name": "in", "port.direction": "in",
            "format.dsp": "32 bit float mono audio"}}},
        {"id": 22, "type": "PipeWire:Interface:Port", "info": {"props": {
            "node.id": 11, "port.name": "out", "port.direction": "out",
            "format.dsp": "32 bit float mono audio"}}},
    ]);
    fs::write(directory.join("graph.json"), graph.to_string()).expect("graph");
    let mut copies = Vec::new();
    for name in ["pw-link", "pw-dump"] {
        let target = directory.join(name);
        fs::copy(Path::new(ROOT).join(FAKE_PIPEWIRE).join(name), &target).expect("fake program");
        fs::set_permissions(&target, std::os::unix::fs::PermissionsExt::from_mode(0o700))
            .expect("mode 700");
        copies.push(target);
    }
    (copies.remove(0), copies.remove(0))
}

#[cfg(unix)]
/// Le texte du pont généré de JACK dont les deux programmes sont ceux de `programs`.
fn jack_bridge_over(programs: &(PathBuf, PathBuf), into: &Path) -> PathBuf {
    let text = fs::read_to_string(generated("jack_bridge.py")).expect("generated bridge");
    let mut changed = text;
    for (old, new) in [
        ("PW_LINK = \"/usr/bin/pw-link\"\n", &programs.0),
        ("PW_DUMP = \"/usr/bin/pw-dump\"\n", &programs.1),
    ] {
        assert_eq!(
            changed.matches(old).count(),
            1,
            "the program is named once: {old}"
        );
        let name = old.split(' ').next().expect("name");
        changed = changed.replacen(
            old,
            &format!("{name} = {:?}\n", new.display().to_string()),
            1,
        );
    }
    let file = into.join("jack_bridge_over_fake_programs.py");
    fs::write(&file, changed).expect("write the bridge");
    file
}

#[cfg(unix)]
/// La cible `jack` du Hub, pilotée contre un pont généré dont les programmes sont de faux : la version, les
/// ports et les liaisons de l'état, une liaison posée puis retirée et relue, un refus qui nomme ses deux
/// ports, un nom que `pw-link` lirait comme une option, un serveur qui ne répond pas. Chaque échec nomme
/// son étape.
fn check_the_hub_drives_the_jack_bridge(
    bridge_of: impl Fn(&Path, &(PathBuf, PathBuf)) -> PathBuf,
) -> Verdict {
    let base = common::private_tempdir();
    let token_file = base.path().join("token");
    write_file(&token_file, 0o600, FILE_TOKEN);
    let work_dir = common::fresh(base.path());
    let captures = common::fresh(base.path());
    let pipewire = common::fresh(base.path());
    let programs = install_fake_pipewire(&pipewire);
    let bridge_file = bridge_of(base.path(), &programs);
    let bridge = BridgeProcess::start(&bridge_file, &token_file)?;
    let token = Token::new(FILE_TOKEN).map_err(|error| error.to_string())?;
    let configuration = Config::from_bytes(
        format!("[apps.jack]\nenabled = true\nport = {}\n", bridge.port).as_bytes(),
    )
    .map_err(|error| error.to_string())?;
    let registry = Registry::from_config(&configuration, &token);
    let outcome = (|| -> Verdict {
        let module = registry.get("jack").ok_or("jack: not in the registry")?;
        let health = module.health();
        ensure!(health.connected, "health: the bridge is not reachable");
        ensure!(
            health.app_version.as_deref() == Some("1.4.2")
                && health.bridge_version.as_deref() == Some("2"),
            "health: {health:?}"
        );
        let state_now = || {
            module
                .state(&captures.join("jack.png"), &work_dir)
                .map_err(|error| format!("state: {error}"))
        };
        let state = state_now()?;
        ensure!(
            state.state
                == json!({
                    "ports": [
                        {"name": "jack_delay:in", "direction": "input", "type": "audio", "physical": false},
                        {"name": "jack_delay:out", "direction": "output", "type": "audio", "physical": false},
                        {"name": "metro:120_bpm", "direction": "output", "type": "audio", "physical": false},
                    ],
                    "links": [],
                    "skipped_ports": 0,
                    "skipped_links": 0,
                }),
            "state: {state:?}"
        );
        ensure!(
            state.warnings.is_empty() && state.screenshot.is_none(),
            "{state:?}"
        );
        let linked = json!([{"output": "metro:120_bpm", "input": "jack_delay:in"}]);
        let reply = module
            .execute(
                "connect('metro:120_bpm', 'jack_delay:in')\nresult = links()",
                10,
                &work_dir,
            )
            .map_err(|error| format!("connect: {error}"))?;
        ensure!(reply.ok && reply.result == linked, "connect: {reply:?}");
        ensure!(
            state_now()?.state["links"] == linked,
            "the state does not show the link"
        );
        let refused = module
            .execute(
                "x = 1\nconnect('metro:120_bpm', 'jack_delay:in')",
                10,
                &work_dir,
            )
            .map_err(|error| format!("a second connect: {error}"))?;
        ensure!(
            !refused.ok && refused.error["type"] == "LinkRefused",
            "{refused:?}"
        );
        let message = refused.error["message"].as_str().unwrap_or_default();
        ensure!(
            message.contains("metro:120_bpm")
                && message.contains("jack_delay:in")
                && message.contains("File exists"),
            "the refusal does not name its two ports in English: {message}"
        );
        let traceback = refused.error["traceback"].as_str().unwrap_or_default();
        ensure!(
            traceback.contains("File \"<libremodular>\", line 2, in <module>"),
            "{traceback}"
        );
        let removed = module
            .execute(
                "disconnect('metro:120_bpm', 'jack_delay:in')\nresult = links()",
                10,
                &work_dir,
            )
            .map_err(|error| format!("disconnect: {error}"))?;
        ensure!(
            removed.ok && removed.result == json!([]),
            "disconnect: {removed:?}"
        );
        ensure!(
            state_now()?.state["links"] == json!([]),
            "the state still shows the link"
        );
        let option = module
            .execute("connect('-d', 'jack_delay:in')", 10, &work_dir)
            .map_err(|error| format!("an option as a name: {error}"))?;
        ensure!(
            !option.ok && option.error["type"] == "ValueError",
            "{option:?}"
        );
        let calls = fs::read_to_string(pipewire.join("calls.jsonl")).unwrap_or_default();
        ensure!(
            !calls.contains("\"-d\", \"jack_delay:in\""),
            "pw-link received an option"
        );
        ensure!(!calls.contains(FILE_TOKEN), "a program received the token");
        fs::write(pipewire.join("dump-mode"), "down").map_err(|error| error.to_string())?;
        let down = module
            .execute("result = ports()", 10, &work_dir)
            .map_err(|error| format!("a server that is down: {error}"))?;
        ensure!(
            !down.ok && down.error["type"] == "JackUnavailable",
            "{down:?}"
        );
        let state = state_now()?;
        ensure!(
            state.state == json!({})
                && state.warnings.iter().any(|w| w.contains("JackUnavailable")),
            "state of a server that is down: {state:?}"
        );
        Ok(())
    })();
    registry.close_all();
    let said = bridge.said();
    ensure!(
        !said.iter().any(|line| line.contains(FILE_TOKEN)),
        "the bridge printed the token"
    );
    outcome
}

#[cfg(unix)]
#[test]
fn the_hub_drives_the_generated_jack_bridge_over_fake_pipewire_programs() {
    must_pass(check_the_hub_drives_the_jack_bridge(|base, programs| {
        jack_bridge_over(programs, base)
    }));
}

#[cfg(unix)]
#[test]
fn counter_proof_a_jack_bridge_announcing_another_application_is_refused() {
    must_fail(check_the_hub_drives_the_jack_bridge(|base, programs| {
        let text = fs::read_to_string(jack_bridge_over(programs, base)).expect("bridge");
        let line = "    app = \"jack\"\n";
        assert_eq!(
            text.matches(line).count(),
            1,
            "the defect must change one place"
        );
        let defective = base.join("jack_bridge_as_gimp.py");
        fs::write(&defective, text.replacen(line, "    app = \"gimp\"\n", 1)).expect("write");
        defective
    }));
}
