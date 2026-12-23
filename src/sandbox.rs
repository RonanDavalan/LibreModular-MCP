//! Le bac des moteurs en processus : bubblewrap dehors, Landlock et seccomp dedans.
//!
//! Pourquoi ce module existe
//! Un moteur en processus exécute le texte du modèle avec un interpréteur complet : analyser ce texte
//! n'arrête qu'une maladresse. Chaque processus d'un tel moteur tourne donc dans des espaces de noms
//! où seuls les chemins déclarés existent, sans réseau, et dont rien ne survit. Le Hub se relance
//! ensuite dedans (commande cachée `sandbox`) pour poser ce que bubblewrap ne pose pas : la borne du
//! nombre de processus, Landlock quand le noyau le permet, et un filtre seccomp qui ferme les prises
//! locales et le trousseau de clés, que les espaces de noms ne séparent pas. Aucune voie ne lance un
//! moteur hors du bac : s'il ne peut pas être monté, l'appelant reçoit la raison.

// Ailleurs que sous Linux il ne reste que les types et le refus : le reste n'a pas d'appelant.
#![cfg_attr(not(target_os = "linux"), allow(dead_code, unused_imports))]

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::modules::ProcessSpec;
use crate::security;

/// Le programme qui monte le bac. Un chemin fixe : aucun réglage ni `PATH` ne le change.
pub const BWRAP: &str = "/usr/bin/bwrap";
/// La commande cachée par laquelle le Hub se relance dans le bac.
pub const LAUNCHER_COMMAND: &str = "sandbox";
/// Où le Hub est monté dans le bac pour s'y relancer.
const LAUNCHER_MOUNT: &str = "/.libremodular-mcp";
/// La taille de chaque système de fichiers en mémoire du bac : domicile jetable, `/tmp`, `/dev/shm`.
const TMPFS_BYTES: u64 = 256 * 1024 * 1024;
/// Les systèmes de fichiers du noyau : ce ne sont pas des fichiers de l'opérateur, et les monter
/// montrerait les processus et les périphériques de la machine.
const KERNEL_TREES: [&str; 3] = ["/proc", "/sys", "/dev"];
/// Le domicile jetable quand `HOME` ne désigne aucun répertoire qu'on puisse recouvrir.
const FALLBACK_HOME: &str = "/tmp/home";

/// Ce qu'une commande d'un moteur voit des fichiers.
#[derive(Debug, Clone, Default)]
pub struct Access {
    /// Les chemins du système et les programmes du moteur, en lecture.
    pub system: Vec<PathBuf>,
    /// L'atelier du moteur, en écriture.
    pub work_dir: Option<PathBuf>,
    pub exchange_dir: Option<PathBuf>,
    /// Le répertoire d'échange est inscriptible.
    pub exchange_writable: bool,
    /// Un fichier existant que la commande doit remplir.
    pub output: Option<PathBuf>,
    pub operator: OperatorRoots,
    /// La borne du nombre de processus et de fils.
    pub processes: u32,
    /// Les fichiers de la carte graphique sont montés : le script atteint son pilote dans le noyau.
    pub gpu: bool,
}

/// Ce que la commande reçoit des répertoires que l'opérateur déclare.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum OperatorRoots {
    /// Aucun : la commande de version d'un programme du système ne lit rien de l'opérateur.
    #[default]
    Hidden,
    /// Tous en lecture : l'état et l'aperçu d'un document qui peut y renvoyer.
    Readable,
    /// `read_roots` en lecture, `extra_write_roots` en écriture : le script.
    AsDeclared,
}

/// Un bac prêt à l'emploi : ce que la configuration de l'opérateur lui donne.
#[derive(Debug, Clone)]
pub struct Sandbox {
    bwrap: PathBuf,
    launcher: PathBuf,
    read_roots: Vec<PathBuf>,
    write_roots: Vec<PathBuf>,
    protected: Vec<PathBuf>,
}

impl Sandbox {
    /// Un bac sans répertoire de l'opérateur. `launcher` est le binaire du Hub.
    #[must_use]
    pub fn new(launcher: PathBuf) -> Sandbox {
        Sandbox {
            bwrap: PathBuf::from(BWRAP),
            launcher,
            read_roots: Vec::new(),
            write_roots: Vec::new(),
            protected: Vec::new(),
        }
    }

    /// Le même bac avec un autre programme pour le monter, contrôlé comme `/usr/bin/bwrap`.
    #[must_use]
    pub fn with_program(mut self, bwrap: PathBuf) -> Sandbox {
        self.bwrap = bwrap;
        self
    }

    /// Le même bac avec `read_roots` et `extra_write_roots`.
    #[must_use]
    pub fn with_roots(mut self, read: &[String], write: &[String]) -> Sandbox {
        self.read_roots = read.iter().map(PathBuf::from).collect();
        self.write_roots = write.iter().map(PathBuf::from).collect();
        self
    }

    /// Le même bac, qui ne montre jamais ces répertoires : ceux du jeton, de la configuration et du
    /// journal.
    #[must_use]
    pub fn with_protected(mut self, directories: Vec<PathBuf>) -> Sandbox {
        self.protected = directories;
        self
    }

    /// La commande qui exécute `spec` dans le bac. Sans programme dans `spec`, la commande monte le
    /// bac, y pose les restrictions et s'arrête : c'est l'épreuve que le bac peut être monté.
    ///
    /// # Erreurs
    /// Pourquoi aucun bac ne peut être monté.
    #[cfg(target_os = "linux")]
    pub fn wrap(&self, spec: &ProcessSpec, access: &Access) -> Result<ProcessSpec, String> {
        security::check_trusted_file(&self.bwrap)
            .map_err(|why| format!("bubblewrap cannot be trusted: {why}"))?;
        if security::runs_as_root() {
            return Err("the Hub runs as root, whose process count cannot be bounded".to_owned());
        }
        let mut env = spec.env.clone();
        let home = disposable_home(&mut env);
        let plan = Plan::new(self, access, &home)?;
        let mut args: Vec<OsString> = [
            "--unshare-user",
            "--unshare-ipc",
            "--unshare-pid",
            "--unshare-net",
            "--unshare-uts",
            "--unshare-cgroup-try",
            "--disable-userns",
            "--die-with-parent",
            "--new-session",
        ]
        .iter()
        .map(OsString::from)
        .collect();
        plan.mount_arguments(&mut args);
        push(&mut args, "--ro-bind", &[&self.launcher]);
        args.push(LAUNCHER_MOUNT.into());
        push(&mut args, "--remount-ro", &[Path::new("/dev")]);
        if !plan.binds_root() {
            push(&mut args, "--remount-ro", &[Path::new("/")]);
        }
        push(&mut args, "--chdir", &[&spec.current_dir]);
        args.push("--".into());
        args.push(LAUNCHER_MOUNT.into());
        args.push(LAUNCHER_COMMAND.into());
        args.push("--processes".into());
        args.push(access.processes.to_string().into());
        plan.rule_arguments(&mut args);
        args.push("--".into());
        if !spec.program.as_os_str().is_empty() {
            args.push(spec.program.clone().into_os_string());
            args.extend(spec.args.iter().cloned());
        }
        Ok(ProcessSpec {
            program: self.bwrap.clone(),
            args,
            current_dir: PathBuf::from("/"),
            env,
        })
    }

    /// Ailleurs que sous Linux aucun bac n'existe.
    ///
    /// # Erreurs
    /// Toujours.
    #[cfg(not(target_os = "linux"))]
    pub fn wrap(&self, _: &ProcessSpec, _: &Access) -> Result<ProcessSpec, String> {
        Err("this engine runs only inside the sandbox, which this system does not have".to_owned())
    }
}

#[cfg(target_os = "linux")]
fn push(args: &mut Vec<OsString>, option: &str, paths: &[&Path]) {
    args.push(option.into());
    args.extend(paths.iter().map(|path| path.as_os_str().to_owned()));
}

/// Les fichiers d'une carte graphique sous `dev` : ceux du rendu direct et ceux du pilote de NVIDIA.
///
/// # Erreurs
/// Aucun n'existe.
#[cfg(target_os = "linux")]
fn graphics_devices(dev: &Path) -> Result<Vec<PathBuf>, String> {
    let entries = std::fs::read_dir(dev)
        .map_err(|why| format!("the graphics card cannot be looked for: {why}"))?;
    let mut devices: Vec<PathBuf> = entries
        .filter_map(Result::ok)
        .filter(|entry| {
            let name = entry.file_name();
            let name = name.to_string_lossy();
            name == "dri" || name.starts_with("nvidia")
        })
        .map(|entry| entry.path())
        .collect();
    if devices.is_empty() {
        return Err("gpu is set but this machine has no graphics device".to_owned());
    }
    devices.sort();
    Ok(devices)
}

/// Ce que le pilote lit sous `sys` pour reconnaître la carte : ses modules, les périphériques PCI et
/// leurs classes de rendu. Le reste de `/sys` n'est pas montré.
#[cfg(target_os = "linux")]
fn graphics_trees(sys: &Path) -> Vec<PathBuf> {
    let named = |directory: &str, prefix: &'static str| {
        std::fs::read_dir(sys.join(directory))
            .into_iter()
            .flatten()
            .filter_map(Result::ok)
            .filter(move |entry| entry.file_name().to_string_lossy().starts_with(prefix))
            .map(|entry| entry.path())
    };
    let mut trees: Vec<PathBuf> = named("module", "nvidia")
        .chain(named("devices", "pci"))
        .chain(["bus/pci", "class/drm", "dev/char"].map(|tree| sys.join(tree)))
        .filter(|tree| tree.exists())
        .collect();
    trees.sort();
    trees
}

/// Dit si un répertoire déclaré, ses liens suivis, désigne des fichiers et non un système du noyau.
#[cfg(target_os = "linux")]
fn is_operator_files(root: &Path) -> bool {
    security::resolved_path(root)
        .is_ok_and(|real| !KERNEL_TREES.iter().any(|tree| real.starts_with(tree)))
}

/// Le répertoire que le bac recouvre d'un système de fichiers vide, à la même adresse que le vrai
/// domicile pour que `~` désigne les mêmes chemins ; `env` est corrigé quand `HOME` n'en donne pas.
#[cfg(target_os = "linux")]
fn disposable_home(env: &mut Vec<(OsString, OsString)>) -> PathBuf {
    let given = env
        .iter()
        .find(|(name, _)| name == "HOME")
        .map(|(_, value)| PathBuf::from(value))
        .filter(|path| path.is_absolute() && path.parent().is_some());
    given.unwrap_or_else(|| {
        env.retain(|(name, _)| name != "HOME");
        env.push(("HOME".into(), FALLBACK_HOME.into()));
        PathBuf::from(FALLBACK_HOME)
    })
}

/// Une opération sur le système de fichiers du bac.
#[cfg(target_os = "linux")]
#[derive(Debug, Clone, PartialEq, Eq)]
enum Mount {
    Tmpfs,
    Proc,
    Dev,
    /// Un périphérique de l'hôte, à la même adresse.
    Device,
    Link(PathBuf),
    ReadOnly(PathBuf),
    Writable(PathBuf),
}

#[cfg(target_os = "linux")]
impl Mount {
    /// À la même profondeur, ce qui est déclaré recouvre ce qui est jetable, et l'écriture la lecture.
    fn rank(&self) -> u8 {
        match self {
            Mount::Tmpfs | Mount::Proc | Mount::Dev | Mount::Device => 0,
            Mount::Link(_) => 1,
            Mount::ReadOnly(_) => 2,
            Mount::Writable(_) => 3,
        }
    }
}

/// Les montages d'un bac, puis les répertoires qu'on recouvre pour ne jamais les montrer.
#[cfg(target_os = "linux")]
#[derive(Debug, Default)]
struct Plan {
    mounts: Vec<(PathBuf, Mount)>,
    masks: Vec<PathBuf>,
}

#[cfg(target_os = "linux")]
impl Plan {
    fn new(sandbox: &Sandbox, access: &Access, home: &Path) -> Result<Plan, String> {
        // Un répertoire protégé qu'on ne sait pas situer ne peut pas être caché : pas de bac.
        let mut protected = Vec::new();
        let mut links = Vec::new();
        for directory in sandbox
            .protected
            .iter()
            .filter(|directory| directory.exists())
        {
            protected.push(security::resolved_path(directory).map_err(|why| why.to_string())?);
            links.extend(security::links_on_the_way(directory).map_err(|why| why.to_string())?);
        }
        // Un lien qu'un script pourrait remplacer élargirait de même un répertoire déclaré : le bac
        // suivant monterait ce que le nouveau lien désigne.
        if access.operator != OperatorRoots::Hidden {
            for root in sandbox.read_roots.iter().chain(&sandbox.write_roots) {
                links.extend(security::links_on_the_way(root).map_err(|why| why.to_string())?);
            }
        }
        let mut plan = Plan::default();
        plan.add(PathBuf::from("/proc"), Mount::Proc);
        plan.add(PathBuf::from("/dev"), Mount::Dev);
        plan.add(PathBuf::from("/dev/shm"), Mount::Tmpfs);
        plan.add(PathBuf::from("/tmp"), Mount::Tmpfs);
        plan.add(home.to_path_buf(), Mount::Tmpfs);
        if access.gpu {
            for device in graphics_devices(Path::new("/dev"))? {
                plan.add(device, Mount::Device);
            }
            for tree in graphics_trees(Path::new("/sys")) {
                plan.add(tree.clone(), Mount::ReadOnly(tree));
            }
        }
        let mut system_trees: Vec<&Path> = Vec::new();
        let mut system: Vec<&PathBuf> = access.system.iter().collect();
        system.sort_by_key(|path| path.components().count());
        for path in system {
            if system_trees.iter().any(|tree| path.starts_with(tree)) {
                continue;
            }
            if let Some(target) = security::link_target(path) {
                plan.add(path.clone(), Mount::Link(target));
                plan.bind(path, &protected, false, false);
            } else {
                plan.bind(path, &protected, false, true);
                if path.is_dir() {
                    system_trees.push(path);
                }
            }
        }
        if access.operator != OperatorRoots::Hidden {
            let writable = access.operator == OperatorRoots::AsDeclared;
            for root in sandbox
                .read_roots
                .iter()
                .filter(|root| is_operator_files(root))
            {
                plan.bind(root, &protected, false, true);
            }
            for root in sandbox
                .write_roots
                .iter()
                .filter(|root| is_operator_files(root))
            {
                plan.bind(root, &protected, writable, true);
            }
            // Un répertoire déclaré qui contient le domicile le montre tel qu'il est.
            plan.mounts.retain(|(destination, mount)| {
                let declared = sandbox.read_roots.iter().chain(&sandbox.write_roots);
                !(*mount == Mount::Tmpfs
                    && destination == home
                    && declared.into_iter().any(|root| {
                        root != home && root.parent().is_some() && home.starts_with(root)
                    }))
            });
        }
        if let Some(dir) = &access.work_dir {
            plan.bind(dir, &protected, true, true);
        }
        if let Some(dir) = &access.exchange_dir {
            plan.bind(dir, &protected, access.exchange_writable, true);
        }
        if let Some(file) = &access.output {
            plan.bind(file, &protected, true, true);
        }
        plan.drop_covered_links();
        plan.refuse_replaceable(&links)?;
        plan.hide(&protected);
        // Un parent avant ses enfants, pour qu'un montage plus précis ne soit pas recouvert.
        plan.mounts.sort_by(|(a, first), (b, second)| {
            (a.components().count(), first.rank(), a).cmp(&(
                b.components().count(),
                second.rank(),
                b,
            ))
        });
        plan.mounts.dedup();
        Ok(plan)
    }

    fn add(&mut self, destination: PathBuf, mount: Mount) {
        self.mounts.push((destination, mount));
    }

    /// Monte un chemin de l'hôte à son adresse réelle, et à l'adresse déclarée quand elle diffère.
    /// Un chemin absent, la racine entière et un chemin situé sous un répertoire protégé ne sont pas
    /// montés.
    fn bind(&mut self, declared: &Path, protected: &[PathBuf], writable: bool, at_declared: bool) {
        if !declared.exists() {
            return;
        }
        let Ok(real) = security::resolved_path(declared) else {
            return;
        };
        if real.parent().is_none() || protected.iter().any(|hidden| real.starts_with(hidden)) {
            return;
        }
        let mount = |source: &Path| {
            if writable {
                Mount::Writable(source.to_path_buf())
            } else {
                Mount::ReadOnly(source.to_path_buf())
            }
        };
        self.add(real.clone(), mount(&real));
        if at_declared && declared != real {
            self.add(declared.to_path_buf(), mount(&real));
        }
    }

    /// Un lien qu'un montage apporte déjà n'est pas recréé : avant sa version 0.9, bubblewrap le
    /// refuse.
    fn drop_covered_links(&mut self) {
        let mounted: Vec<PathBuf> = self
            .mounts
            .iter()
            .filter(|(_, mount)| matches!(mount, Mount::ReadOnly(_) | Mount::Writable(_)))
            .map(|(destination, _)| destination.clone())
            .collect();
        self.mounts.retain(|(destination, mount)| {
            !(matches!(mount, Mount::Link(_))
                && mounted
                    .iter()
                    .any(|tree| tree != destination && destination.starts_with(tree)))
        });
    }

    /// Un lien symbolique posé dans un montage inscriptible, sur le chemin d'un répertoire protégé ou
    /// déclaré, peut être remplacé par un script : le Hub lirait au démarrage suivant la configuration
    /// que le script aurait mise là, ou monterait ce qu'il aurait désigné. Aucun montage ne retient un
    /// lien : le bac est alors refusé.
    fn refuse_replaceable(&self, links: &[PathBuf]) -> Result<(), String> {
        let replaceable = links.iter().find(|link| {
            self.mounts.iter().any(|(_, mount)| {
                matches!(mount, Mount::Writable(source)
                    if *link != source && link.starts_with(source))
            })
        });
        replaceable.map_or(Ok(()), |link| {
            Err(format!(
                "a directory a script may write holds a symbolic link, {}, on the way to a \
                 declared directory or to the Hub's configuration, token or journal",
                link.display()
            ))
        })
    }

    /// Recouvre chaque répertoire protégé partout où un montage le ferait voir. Sous un montage
    /// inscriptible, chaque répertoire intermédiaire devient aussi un point de montage : sans cela un
    /// script déplacerait un parent et mettrait à la place une configuration de son choix.
    fn hide(&mut self, protected: &[PathBuf]) {
        let mut pins = Vec::new();
        for (destination, mount) in &self.mounts {
            let (source, writable) = match mount {
                Mount::ReadOnly(source) => (source, false),
                Mount::Writable(source) => (source, true),
                _ => continue,
            };
            for hidden in protected {
                let Ok(below) = hidden.strip_prefix(source) else {
                    continue;
                };
                self.masks.push(destination.join(below));
                if writable {
                    let mut step = PathBuf::new();
                    for part in below.parent().unwrap_or(Path::new("")).components() {
                        step.push(part);
                        pins.push((destination.join(&step), source.join(&step)));
                    }
                }
            }
        }
        for (destination, source) in pins {
            self.add(destination, Mount::Writable(source));
        }
        self.masks.sort();
        self.masks.dedup();
    }

    fn binds_root(&self) -> bool {
        self.mounts
            .iter()
            .any(|(destination, _)| destination.parent().is_none())
    }

    fn mount_arguments(&self, args: &mut Vec<OsString>) {
        let size = OsString::from(TMPFS_BYTES.to_string());
        for (destination, mount) in &self.mounts {
            match mount {
                Mount::Tmpfs => {
                    args.extend([OsString::from("--size"), size.clone()]);
                    push(args, "--tmpfs", &[destination]);
                }
                Mount::Proc => push(args, "--proc", &[destination]),
                Mount::Dev => push(args, "--dev", &[destination]),
                Mount::Device => push(args, "--dev-bind", &[destination, destination]),
                Mount::Link(target) => push(args, "--symlink", &[target, destination]),
                Mount::ReadOnly(source) => push(args, "--ro-bind", &[source, destination]),
                Mount::Writable(source) => push(args, "--bind", &[source, destination]),
            }
        }
        for mask in &self.masks {
            push(args, "--tmpfs", &[mask]);
            push(args, "--remount-ro", &[mask]);
        }
    }

    /// Les mêmes droits, dits à Landlock : la seconde barrière suit la première.
    fn rule_arguments(&self, args: &mut Vec<OsString>) {
        for (destination, mount) in &self.mounts {
            let option = match mount {
                Mount::ReadOnly(_) | Mount::Proc => "--read",
                Mount::Writable(_) | Mount::Tmpfs | Mount::Dev | Mount::Device => "--write",
                Mount::Link(_) => continue,
            };
            push(args, option, &[destination]);
        }
    }
}

/// Pose, dans le processus en cours, ce que bubblewrap ne pose pas. Appelée dans le bac, juste avant
/// que le processus soit remplacé par le programme du moteur.
///
/// # Erreurs
/// Une restriction qui ne peut pas être posée : le programme ne doit alors pas démarrer.
#[cfg(target_os = "linux")]
pub fn restrict(processes: u32, read: &[PathBuf], write: &[PathBuf]) -> Result<(), String> {
    keep_standard_streams_only()?;
    bound_processes(processes)?;
    landlock_rules(read, write)?;
    syscall_filter()
}

/// Vrai quand le Hub qui a demandé ce bac est mort. Il tient ouvert le bout d'écriture du tube
/// donné en entrée, sans jamais y écrire : une fin de fichier dit qu'il n'existe plus. Un Hub tué
/// pendant que bubblewrap s'installe échappe à `--die-with-parent`, pas à cette lecture. Une entrée
/// qui n'est pas un tube ne dit rien.
#[cfg(target_os = "linux")]
#[must_use]
pub fn caller_is_gone() -> bool {
    use nix::fcntl::{FcntlArg, OFlag, fcntl};
    use std::io::Read as _;
    use std::os::unix::fs::FileTypeExt as _;

    std::fs::metadata("/proc/self/fd/0").is_ok_and(|entry| entry.file_type().is_fifo())
        && fcntl(0, FcntlArg::F_SETFL(OFlag::O_NONBLOCK)).is_ok()
        && matches!(std::io::stdin().read(&mut [0]), Ok(0))
}

/// Ailleurs aucun bac n'existe, donc aucun appelant à surveiller.
#[cfg(not(target_os = "linux"))]
#[must_use]
pub fn caller_is_gone() -> bool {
    false
}

/// Marque pour fermeture tout descripteur autre que les trois flux standard. bubblewrap transmet
/// ceux qu'il reçoit : un descripteur que le client du Hub a laissé ouvert donnerait au script un
/// fichier ou une prise de l'extérieur, qu'aucun montage ni aucune règle ne reprend.
#[cfg(target_os = "linux")]
fn keep_standard_streams_only() -> Result<(), String> {
    use nix::errno::Errno;
    use nix::fcntl::{FcntlArg, FdFlag, fcntl};

    let refused =
        |why: &dyn std::fmt::Display| format!("cannot close inherited descriptors: {why}");
    for entry in std::fs::read_dir("/proc/self/fd").map_err(|why| refused(&why))? {
        let name = entry.map_err(|why| refused(&why))?.file_name();
        let Some(number) = name.to_str().and_then(|text| text.parse::<i32>().ok()) else {
            continue;
        };
        if number <= 2 {
            continue;
        }
        match fcntl(number, FcntlArg::F_SETFD(FdFlag::FD_CLOEXEC)) {
            Ok(_) | Err(Errno::EBADF) => {}
            Err(why) => return Err(refused(&why)),
        }
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn bound_processes(processes: u32) -> Result<(), String> {
    use rustix::process::{Resource, Rlimit, getrlimit, setrlimit};
    let hard = getrlimit(Resource::Nproc).maximum;
    let bound = hard.map_or(u64::from(processes), |hard| hard.min(u64::from(processes)));
    setrlimit(
        Resource::Nproc,
        Rlimit {
            current: Some(bound),
            maximum: Some(bound),
        },
    )
    .map_err(|why| format!("cannot bound the number of processes: {why}"))
}

/// La seconde barrière : les mêmes chemins, aucune connexion TCP, aucun signal ni prise abstraite
/// vers l'extérieur du domaine, ce qui ferme aussi le processus de garde de bubblewrap. Un noyau
/// sans Landlock la laisse de côté ; un noyau plus ancien en applique ce qu'il connaît.
#[cfg(target_os = "linux")]
fn landlock_rules(read: &[PathBuf], write: &[PathBuf]) -> Result<(), String> {
    use landlock::{
        ABI, Access as _, AccessFs, AccessNet, PathBeneath, PathFd, Ruleset, RulesetAttr,
        RulesetCreatedAttr, Scope,
    };
    let version = ABI::V6;
    let refused = |why: &dyn std::fmt::Display| format!("cannot apply Landlock: {why}");
    let mut rules = Ruleset::default()
        .handle_access(AccessFs::from_all(version))
        .and_then(|set| set.handle_access(AccessNet::from_all(version)))
        .and_then(|set| set.scope(Scope::from_all(version)))
        .and_then(Ruleset::create)
        .map_err(|why| refused(&why))?;
    let granted = [
        (read, AccessFs::from_read(version)),
        (write, AccessFs::from_all(version)),
    ];
    for (paths, rights) in granted {
        for path in paths {
            let Ok(opened) = PathFd::new(path) else {
                continue;
            };
            rules = rules
                .add_rule(PathBeneath::new(opened, rights))
                .map_err(|why| refused(&why))?;
        }
    }
    rules.restrict_self().map(drop).map_err(|why| refused(&why))
}

/// Ce que ni les espaces de noms ni Landlock ne ferment : une prise locale posée dans un répertoire
/// monté (elle donnerait la main à un service de la session), les familles de prises qui ignorent
/// l'espace de noms réseau, le trousseau de clés du noyau, et `io_uring`, qui contourne le filtre.
#[cfg(target_os = "linux")]
fn syscall_filter() -> Result<(), String> {
    use seccompiler::{
        BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
        SeccompRule,
    };
    use std::collections::BTreeMap;

    let refused = |why: &dyn std::fmt::Display| format!("cannot apply seccomp: {why}");
    // Les constantes de `libc` sont petites et positives.
    let word = |value: i32| u64::from(value.unsigned_abs());
    let argument = |index: u8, operator: SeccompCmpOp, value: u64| {
        SeccompCondition::new(index, SeccompCmpArgLen::Dword, operator, value)
            .map_err(|why| refused(&why))
    };
    let rule = |conditions: Vec<SeccompCondition>| {
        SeccompRule::new(conditions).map_err(|why| refused(&why))
    };
    let mut rules: BTreeMap<i64, Vec<SeccompRule>> = BTreeMap::new();
    // Les seules familles que l'espace de noms réseau sépare et dont un programme a l'usage.
    let separated = [libc::AF_INET, libc::AF_INET6, libc::AF_NETLINK]
        .into_iter()
        .map(|family| argument(0, SeccompCmpOp::Ne, word(family)))
        .collect::<Result<Vec<_>, _>>()?;
    rules.insert(libc::SYS_socket, vec![rule(separated)?]);
    // Une paire de prises reste permise, sauf en datagrammes : une telle prise peut viser une adresse.
    let kind_mask = 0xf;
    let datagrams = [libc::SOCK_DGRAM, libc::SOCK_RAW]
        .into_iter()
        .map(|kind| {
            rule(vec![
                argument(0, SeccompCmpOp::Eq, word(libc::AF_UNIX))?,
                argument(1, SeccompCmpOp::MaskedEq(kind_mask), word(kind))?,
            ])
        })
        .collect::<Result<Vec<_>, _>>()?;
    rules.insert(libc::SYS_socketpair, datagrams);
    for number in [
        libc::SYS_keyctl,
        libc::SYS_add_key,
        libc::SYS_request_key,
        libc::SYS_io_uring_setup,
    ] {
        rules.insert(number, Vec::new());
    }
    // Un noyau qui active l'ABI x32 accepte les mêmes appels sous des numéros marqués d'un bit, que
    // le contrôle d'architecture laisse passer.
    if cfg!(target_arch = "x86_64") {
        let marked: Vec<_> = rules
            .iter()
            .map(|(number, conditions)| (number | 0x4000_0000, conditions.clone()))
            .collect();
        rules.extend(marked);
    }
    let architecture = std::env::consts::ARCH
        .try_into()
        .map_err(|why| refused(&why))?;
    let filter: BpfProgram = SeccompFilter::new(
        rules,
        SeccompAction::Allow,
        SeccompAction::Errno(libc::EPERM.unsigned_abs()),
        architecture,
    )
    .and_then(TryInto::try_into)
    .map_err(|why| refused(&why))?;
    seccompiler::apply_filter(&filter).map_err(|why| refused(&why))
}

/// Ailleurs que sous Linux la commande cachée n'a rien à poser et refuse.
///
/// # Erreurs
/// Toujours.
#[cfg(not(target_os = "linux"))]
pub fn restrict(_: u32, _: &[PathBuf], _: &[PathBuf]) -> Result<(), String> {
    Err("no sandbox on this system".to_owned())
}
