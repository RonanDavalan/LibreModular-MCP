//! Le bac des moteurs en processus : sans lui rien ne s'exécute, avec lui la suite hostile passe.
//!
//! Pourquoi ce module existe
//! Un bac qui, faute de pouvoir se monter, laisserait le script partir ne protégerait rien. Ces tests
//! montrent que chaque manière de ne pas pouvoir le monter rend la cible injoignable avec sa raison,
//! sans qu'un processus du moteur démarre ; la suite hostile (`tests/sandbox/hostile.py`) attaque
//! ensuite le bac par le Hub réel.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;

use common::binary::BINARY;
use libremodular_mcp::config::Limits;
use libremodular_mcp::engines::{Catalog, CliSpec, Connection};
use libremodular_mcp::modules::inkscape::{InkscapeModule, default_paths};
use libremodular_mcp::modules::{Module, ModuleError, ProcessSpec};
use libremodular_mcp::registry::HubWorkFiles;
use libremodular_mcp::sandbox::{Access, Sandbox};

fn python_engine() -> &'static CliSpec {
    match &Catalog::embedded()
        .get("python")
        .expect("python")
        .connection
    {
        Connection::Cli(cli) => cli,
        other => panic!("python is not a cli engine: {other:?}"),
    }
}

struct Setup {
    base: tempfile::TempDir,
    work: PathBuf,
}

fn setup() -> Setup {
    let base = common::private_tempdir();
    let work = base.path().join("work");
    fs::create_dir(&work).expect("work");
    fs::set_permissions(&work, fs::Permissions::from_mode(0o700)).expect("mode");
    Setup { base, work }
}

fn module(sandbox: Option<Sandbox>) -> InkscapeModule {
    let cli = python_engine();
    let module = InkscapeModule::from_engine(
        "python",
        cli,
        default_paths(cli),
        Limits::default(),
        vec![("HOME".into(), "/home/alice".into())],
        Arc::new(HubWorkFiles),
    );
    match sandbox {
        Some(sandbox) => module.with_sandbox(Arc::new(sandbox)),
        None => module,
    }
}

fn program(directory: &Path, text: &str, mode: u32) -> PathBuf {
    let path = directory.join("faux-bwrap");
    fs::write(&path, text).expect("program");
    fs::set_permissions(&path, fs::Permissions::from_mode(mode)).expect("mode");
    path
}

/// La cible est injoignable avec une raison qui contient `why`, et le script n'a rien écrit.
fn check_unavailable(setup: &Setup, module: &InkscapeModule, why: &str) {
    let script = "import os\nopen(os.path.join(os.environ['LMM_WORK_DIR'], 'ran'), 'w').close()\n";
    for outcome in [
        module.execute(script, 10, &setup.work).map(drop),
        module
            .state(&setup.base.path().join("capture.png"), &setup.work)
            .map(drop),
    ] {
        match outcome {
            Err(ModuleError::Unavailable(reason)) => {
                assert!(reason.contains("only inside its sandbox"), "{reason}");
                assert!(reason.contains(why), "{reason}");
            }
            other => panic!("the engine answered: {other:?}"),
        }
    }
    assert!(!module.health().connected);
    assert!(!setup.work.join("ran").exists(), "the script ran");
}

#[test]
fn the_script_runs_when_the_sandbox_can_be_set_up() {
    let setup = setup();
    let module = module(Some(Sandbox::new(BINARY.into())));
    let reply = module
        .execute(
            "import os\nprint(os.getpid(), os.listdir('/home/alice'))\n",
            10,
            &setup.work,
        )
        .expect("execute");
    assert!(reply.ok, "{reply:?}");
    assert_eq!(
        reply.stdout, "2 []\n",
        "an own process space and an empty home"
    );
    assert!(module.health().connected);
}

/// Les arguments de bubblewrap d'un script dont le bac reçoit ou non la carte.
fn arguments(gpu: bool) -> Result<Vec<String>, String> {
    let spec = ProcessSpec {
        program: "/usr/bin/true".into(),
        args: Vec::new(),
        current_dir: "/".into(),
        env: Vec::new(),
    };
    let access = Access {
        processes: 16,
        gpu,
        ..Access::default()
    };
    let wrapped = Sandbox::new(BINARY.into()).wrap(&spec, &access)?;
    Ok(wrapped
        .args
        .iter()
        .map(|argument| argument.to_string_lossy().into_owned())
        .collect())
}

#[test]
fn the_sandbox_holds_no_device_of_the_machine_unless_the_card_is_asked_for() {
    let closed = arguments(false).expect("wrap");
    assert!(!closed.iter().any(|argument| argument == "--dev-bind"));
    assert!(!closed.iter().any(|argument| argument.starts_with("/sys")));
    let card = Path::new("/dev/dri").exists() || Path::new("/dev/nvidiactl").exists();
    match arguments(true) {
        Ok(open) => {
            assert!(card);
            let bound: Vec<&String> = open
                .windows(2)
                .filter(|pair| pair[0] == "--dev-bind")
                .map(|pair| &pair[1])
                .collect();
            assert!(!bound.is_empty());
            for device in bound {
                assert!(
                    device == "/dev/dri" || device.starts_with("/dev/nvidia"),
                    "{device}"
                );
            }
            assert!(!open.iter().any(|argument| argument == "/sys"));
        }
        Err(why) => {
            assert!(!card, "{why}");
            assert!(why.contains("no graphics device"), "{why}");
        }
    }
}

#[test]
fn a_module_without_a_sandbox_runs_nothing() {
    let setup = setup();
    check_unavailable(&setup, &module(None), "this Hub was given none");
}

#[test]
fn a_missing_bubblewrap_makes_the_engine_unavailable() {
    let setup = setup();
    let sandbox = Sandbox::new(BINARY.into()).with_program(setup.base.path().join("absent"));
    check_unavailable(
        &setup,
        &module(Some(sandbox)),
        "bubblewrap cannot be trusted",
    );
}

#[test]
fn a_bubblewrap_that_others_can_change_is_not_run() {
    let setup = setup();
    let witness = setup.base.path().join("started");
    let text = format!("#!/bin/sh\ntouch {}\n", witness.display());
    let path = program(setup.base.path(), &text, 0o722);
    let sandbox = Sandbox::new(BINARY.into()).with_program(path);
    check_unavailable(
        &setup,
        &module(Some(sandbox)),
        "bubblewrap cannot be trusted",
    );
    assert!(!witness.exists(), "the untrusted program was started");
}

#[test]
fn a_refusal_of_the_system_is_given_as_the_reason() {
    let setup = setup();
    let path = program(
        setup.base.path(),
        "#!/bin/sh\necho 'bwrap: setting up uid map: Permission denied' >&2\nexit 1\n",
        0o700,
    );
    let sandbox = Sandbox::new(BINARY.into()).with_program(path);
    check_unavailable(&setup, &module(Some(sandbox)), "setting up uid map");
}

#[test]
fn a_launcher_that_cannot_be_mounted_makes_the_engine_unavailable() {
    let setup = setup();
    let sandbox = Sandbox::new(setup.base.path().join("no-such-hub"));
    check_unavailable(&setup, &module(Some(sandbox)), "no-such-hub");
}

#[test]
fn a_declared_directory_that_contains_the_home_shows_it() {
    let setup = setup();
    let home = setup.base.path().join("people").join("alice");
    fs::create_dir_all(&home).expect("home");
    fs::write(home.join("notes"), "seen").expect("notes");
    let roots = [setup.base.path().join("people").display().to_string()];
    let cli = python_engine();
    let module = InkscapeModule::from_engine(
        "python",
        cli,
        default_paths(cli),
        Limits::default(),
        vec![("HOME".into(), home.clone().into_os_string())],
        Arc::new(HubWorkFiles),
    )
    .with_sandbox(Arc::new(
        Sandbox::new(BINARY.into()).with_roots(&roots, &[]),
    ));
    let reply = module
        .execute(
            "import os\nprint(open(os.path.expanduser('~/notes')).read())\n",
            10,
            &setup.work,
        )
        .expect("execute");
    assert_eq!(reply.stdout, "seen\n", "{reply:?}");
}

#[test]
fn a_declared_directory_that_does_not_exist_is_left_out() {
    let setup = setup();
    let roots = [setup.base.path().join("absent").display().to_string()];
    let module = module(Some(Sandbox::new(BINARY.into()).with_roots(&roots, &roots)));
    let reply = module
        .execute("print('ran')\n", 10, &setup.work)
        .expect("execute");
    assert_eq!(reply.stdout, "ran\n", "{reply:?}");
    assert!(!Path::new(&roots[0]).exists(), "nothing is created outside");
}

#[test]
fn the_hostile_scripts_are_all_stopped_through_the_real_hub() {
    let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/sandbox/hostile.py");
    let base = common::private_tempdir();
    let output = Command::new("/usr/bin/python3")
        .arg("-I")
        .arg(suite)
        .arg(BINARY)
        .arg("--base")
        .arg(base.path())
        .output()
        .expect("python3");
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
}

#[test]
fn the_kernel_file_systems_are_never_mounted_from_a_declared_directory() {
    let setup = setup();
    let roots = ["/proc".to_owned(), "/sys".to_owned(), "/dev".to_owned()];
    let module = module(Some(Sandbox::new(BINARY.into()).with_roots(&roots, &roots)));
    let reply = module
        .execute(
            "import os\nprint(len([n for n in os.listdir('/proc') if n.isdigit()]) < 5, \
             os.path.exists('/sys/kernel'), os.path.exists('/dev/kvm'))\n",
            10,
            &setup.work,
        )
        .expect("execute");
    assert_eq!(reply.stdout, "True False False\n", "{reply:?}");
}

/// Un Hub tué pendant que le bac se monte : son tube est fermé quand le lanceur arrive, et le
/// programme ne démarre pas. Un tube encore tenu le laisse démarrer, son entrée vide.
#[test]
fn a_sandbox_whose_hub_died_while_it_was_set_up_does_not_start_the_program() {
    use std::process::{Command, Stdio};
    let spec = ProcessSpec {
        program: "/usr/bin/sh".into(),
        args: vec!["-c".into(), "wc -c; echo started".into()],
        current_dir: "/".into(),
        env: Vec::new(),
    };
    let access = Access {
        processes: 16,
        system: ["/usr", "/bin", "/lib", "/lib64"].map(Into::into).to_vec(),
        ..Access::default()
    };
    let wrapped = Sandbox::new(BINARY.into())
        .wrap(&spec, &access)
        .expect("wrap");
    for alive in [false, true] {
        let mut child = Command::new(&wrapped.program)
            .args(&wrapped.args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .expect("start");
        // Le bout d'écriture tient lieu du Hub : le lâcher, c'est le tuer.
        let mut held = child.stdin.take();
        if !alive {
            held = None;
        }
        let finished = child.wait_with_output().expect("finish");
        drop(held);
        let said = String::from_utf8_lossy(&finished.stdout);
        if alive {
            assert_eq!(said, "0\nstarted\n", "{finished:?}");
        } else {
            assert_eq!(said, "", "{finished:?}");
            assert_eq!(finished.status.code(), Some(126), "{finished:?}");
        }
    }
}
