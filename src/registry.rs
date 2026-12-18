//! Les applications vers lesquelles le Hub peut router, construites depuis la configuration.
//!
//! Pourquoi ce module existe
//! Le modèle désigne une cible par un texte ; seul le nom exact d'une application que
//! l'opérateur a activée peut atteindre un module. Le module se construit d'après la description
//! de la cible : en ajouter une ne touche ni ce fichier, ni le serveur, ni le protocole.

use std::sync::{Arc, LazyLock};
use std::time::Duration;

use std::path::{Path, PathBuf};

use crate::config::{self, AppSettings, Config, Limits, Mode};
use crate::engines::{Catalog, CliSpec, Connection, Engine};
use crate::modules::inkscape::{
    INHERITED_VARIABLES, InkscapeModule, ProgramPaths, WorkFiles, default_paths,
};
use crate::modules::libreoffice::{self, LibreOfficeModule};
use crate::modules::{Module, SharedConnection, TcpModule, UnavailableModule, new_connection_slot};
use crate::protocol::BridgeConnector;
use crate::sandbox::Sandbox;
use crate::security::{self, Token};

/// Ce que les modules d'un registre ont en commun : le répertoire d'échange, le bac des moteurs en
/// processus, et les connexions que
/// plusieurs cibles d'un même pont partagent, créées une fois par registre (un pont ne sert qu'une
/// connexion à la fois, donc les cibles qu'il sert ne doivent pas en ouvrir chacune une).
#[derive(Default)]
struct SharedLinks {
    by_port: Vec<(u16, SharedConnection)>,
    exchange_dir: Option<PathBuf>,
    sandbox: Option<Arc<Sandbox>>,
}

impl SharedLinks {
    /// La connexion au pont sur `port`, créée par la première cible qui la demande.
    fn for_port(&mut self, port: u16) -> SharedConnection {
        if let Some((_, slot)) = self.by_port.iter().find(|(known, _)| *known == port) {
            return Arc::clone(slot);
        }
        let slot = new_connection_slot();
        self.by_port.push((port, Arc::clone(&slot)));
        slot
    }
}

/// Une application connue et la manière dont elle est jointe.
pub struct KnownApp {
    pub name: &'static str,
    pub mode: Mode,
}

/// Les applications dont ce binaire porte la description.
pub static KNOWN_APPS: LazyLock<Vec<KnownApp>> = LazyLock::new(|| {
    Catalog::embedded()
        .engines()
        .iter()
        .map(|engine| KnownApp {
            name: &engine.name,
            mode: engine.mode(),
        })
        .collect()
});

/// Sous Windows, qui n'a pas de bac, un moteur qui ne s'exécute que dans son bac n'est ni à chercher
/// ni à activer : le Hub refuse ses scripts, et le dit.
#[cfg(windows)]
#[must_use]
pub fn needs_the_sandbox(engine: &Engine) -> bool {
    matches!(&engine.connection, Connection::Cli(cli) if cli.windows.is_none())
}

/// Hors de Windows, tout moteur a son bac.
#[cfg(not(windows))]
#[must_use]
pub fn needs_the_sandbox(_engine: &Engine) -> bool {
    false
}

/// Dit si le programme d'un moteur est sur ce système ; `None` quand sa description n'en nomme pas
/// que ce système puisse porter.
#[must_use]
pub fn installed(engine: &Engine) -> Option<bool> {
    match &engine.connection {
        // Un programme que l'opérateur installe et déclare ne se cherche pas sans sa configuration.
        Connection::Cli(cli) if !cli.operator_paths.is_empty() => None,
        Connection::Cli(cli) => {
            let paths = default_paths(cli);
            Some(!paths.is_empty() && paths.values().all(|path| path.exists()))
        }
        Connection::Tcp { .. } | Connection::Uno { .. } => engine
            .program
            .as_deref()
            .filter(|_| cfg!(unix))
            .map(|program| Path::new(program).is_file()),
    }
}

/// Le seul nom que le pont d'une cible `tcp` peut annoncer est celui de la cible.
fn build_tcp(
    settings: &AppSettings,
    token: &Token,
    limits: &Limits,
    shared: &mut SharedLinks,
) -> Arc<dyn Module> {
    match settings.port {
        Some(port) => Arc::new(
            TcpModule::new(
                BridgeConnector::new(settings.name, port, token.clone(), *limits),
                Duration::from_secs(u64::from(limits.default_timeout_s)),
            )
            .with_exchange_dir(shared.exchange_dir.clone()),
        ),
        None => Arc::new(UnavailableModule::new(format!(
            "apps.{}.port is not set",
            settings.name
        ))),
    }
}

/// Le côté du Hub des fichiers avec lesquels travaille le module Inkscape : chaque
/// contrôle est celui du module de sécurité, le module ne fait que nommer les chemins.
#[derive(Debug, Clone, Copy, Default)]
pub struct HubWorkFiles;

impl WorkFiles for HubWorkFiles {
    fn ensure_document(&self, path: &Path, initial: &[u8]) -> Result<(), String> {
        security::ensure_private_file(path, initial).map_err(|error| error.to_string())
    }

    fn reclaim_document(&self, path: &Path) -> Result<(), String> {
        security::reclaim_private_file(path).map_err(|error| error.to_string())
    }

    fn write_script(&self, path: &Path, text: &[u8]) -> Result<(), String> {
        security::replace_private_file(path, text).map_err(|error| error.to_string())
    }
}

/// Un moteur en processus exécute un processus par script, avec les chemins de sa description et
/// les contrôles de fichiers du Hub ; il ne reçoit jamais le jeton.
fn build_cli(
    engine: &'static Engine,
    cli: &'static CliSpec,
    settings: &AppSettings,
    limits: &Limits,
    shared: &mut SharedLinks,
) -> Arc<dyn Module> {
    let mut paths: ProgramPaths = default_paths(cli);
    paths.extend(
        settings
            .paths
            .iter()
            .map(|(name, path)| (name.clone(), PathBuf::from(path))),
    );
    let module = InkscapeModule::from_engine(
        &engine.name,
        cli,
        paths,
        *limits,
        config::environment_values(&INHERITED_VARIABLES),
        Arc::new(HubWorkFiles),
    )
    .with_exchange_dir(shared.exchange_dir.clone())
    .with_gpu(settings.gpu);
    Arc::new(match &shared.sandbox {
        Some(sandbox) => module.with_sandbox(Arc::clone(sandbox)),
        None => module,
    })
}

/// Les cibles de LibreOffice atteignent un seul pont, que le Hub désigne par
/// `bridge_port` : il ne parle jamais UNO lui-même, c'est le pont qui le fait.
fn build_libreoffice(
    family: &'static str,
    settings: &AppSettings,
    token: &Token,
    limits: &Limits,
    shared: &mut SharedLinks,
) -> Arc<dyn Module> {
    let Some(port) = settings.bridge_port else {
        return Arc::new(UnavailableModule::new(format!(
            "apps.{}.bridge_port is not set",
            settings.name
        )));
    };
    Arc::new(
        LibreOfficeModule::new(
            BridgeConnector::new(libreoffice::BRIDGE_APP, port, token.clone(), *limits),
            Duration::from_secs(u64::from(limits.default_timeout_s)),
            family,
            shared.for_port(port),
        )
        .with_exchange_dir(shared.exchange_dir.clone()),
    )
}

struct Entry {
    name: &'static str,
    mode: Mode,
    engine: &'static Engine,
    module: Arc<dyn Module>,
}

/// Les applications activées et leurs modules. Rien d'autre ne peut être atteint.
pub struct Registry {
    entries: Vec<Entry>,
}

impl Registry {
    /// Un module par application activée, sans bac : les moteurs en processus y sont injoignables.
    #[must_use]
    pub fn from_config(config: &Config, token: &Token) -> Registry {
        Registry::with_modules(config, token, Vec::new())
    }

    /// Le registre de production : les scripts reçoivent le répertoire d'échange, et les moteurs en
    /// processus tournent dans `sandbox`, auquel s'ajoutent les répertoires de la configuration.
    #[must_use]
    pub fn from_config_isolated(
        config: &Config,
        token: &Token,
        exchange_dir: Option<PathBuf>,
        sandbox: Sandbox,
    ) -> Registry {
        Registry::build_all(config, token, Vec::new(), exchange_dir, Some(sandbox))
    }

    /// Comme [`Registry::from_config`], avec certains modules fournis par l'appelant.
    /// Un module injecté n'est utilisé que si la configuration active son application ;
    /// il ne peut jamais rendre atteignable une application désactivée.
    #[must_use]
    pub fn with_modules(
        config: &Config,
        token: &Token,
        injected: Vec<(String, Arc<dyn Module>)>,
    ) -> Registry {
        Registry::build_all(config, token, injected, None, None)
    }

    /// [`Registry::with_modules`] avec un bac pour les moteurs en processus.
    #[must_use]
    pub fn with_modules_isolated(
        config: &Config,
        token: &Token,
        injected: Vec<(String, Arc<dyn Module>)>,
        sandbox: Sandbox,
    ) -> Registry {
        Registry::build_all(config, token, injected, None, Some(sandbox))
    }

    fn build_all(
        config: &Config,
        token: &Token,
        mut injected: Vec<(String, Arc<dyn Module>)>,
        exchange_dir: Option<PathBuf>,
        sandbox: Option<Sandbox>,
    ) -> Registry {
        let mut entries = Vec::new();
        let security = config.security();
        let mut shared = SharedLinks {
            exchange_dir,
            sandbox: sandbox.map(|sandbox| {
                Arc::new(sandbox.with_roots(&security.read_roots, &security.extra_write_roots))
            }),
            ..SharedLinks::default()
        };
        for settings in config.apps().iter().filter(|app| app.enabled) {
            let given = injected
                .iter()
                .position(|(name, _)| name == settings.name)
                .map(|at| injected.swap_remove(at).1);
            let module =
                given.unwrap_or_else(|| build(settings, token, config.limits(), &mut shared));
            entries.push(Entry {
                name: settings.name,
                mode: settings.mode,
                engine: settings.engine,
                module,
            });
        }
        Registry { entries }
    }

    /// Les noms des applications activées, dans l'ordre de la configuration.
    #[must_use]
    pub fn names(&self) -> Vec<&'static str> {
        self.entries.iter().map(|entry| entry.name).collect()
    }

    /// Le module d'une application activée, par son nom exact.
    #[must_use]
    pub fn get(&self, name: &str) -> Option<Arc<dyn Module>> {
        self.entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| Arc::clone(&entry.module))
    }

    /// La description d'une application activée, par son nom exact.
    #[must_use]
    pub fn engine(&self, name: &str) -> Option<&'static Engine> {
        self.entries
            .iter()
            .find(|entry| entry.name == name)
            .map(|entry| entry.engine)
    }

    /// Les applications activées avec leur mode et leur module.
    pub fn iter(&self) -> impl Iterator<Item = (&'static str, Mode, Arc<dyn Module>)> + '_ {
        self.entries
            .iter()
            .map(|entry| (entry.name, entry.mode, Arc::clone(&entry.module)))
    }

    /// Libère chaque connexion. Aucune application n'est fermée.
    pub fn close_all(&self) {
        for entry in &self.entries {
            entry.module.close();
        }
    }
}

fn build(
    settings: &AppSettings,
    token: &Token,
    limits: &Limits,
    shared: &mut SharedLinks,
) -> Arc<dyn Module> {
    let engine = settings.engine;
    if settings.mode != engine.mode() {
        return Arc::new(UnavailableModule::new(format!(
            "mode {} is not supported for {}; use mode {}",
            settings.mode.as_str(),
            settings.name,
            engine.mode().as_str()
        )));
    }
    match &engine.connection {
        Connection::Tcp { .. } => build_tcp(settings, token, limits, shared),
        Connection::Uno {
            document_family, ..
        } => build_libreoffice(document_family, settings, token, limits, shared),
        Connection::Cli(cli) => build_cli(engine, cli, settings, limits, shared),
    }
}
