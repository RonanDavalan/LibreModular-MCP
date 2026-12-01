//! Les travaux en arrière-plan d'un Hub : leur nombre, leur état et la ligne de journal de leur fin.
//!
//! Pourquoi ce module existe
//! Un script plus long que l'appel qui le lance doit rester suivi : le modèle revient lire sa
//! réponse. Un travail ne tient qu'en mémoire et finit avec le Hub qui l'a lancé ; le journal dit sa
//! fin même quand c'est l'arrêt du Hub qui la cause.

use std::collections::VecDeque;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Instant;

use serde_json::Value;

use crate::audit::{AuditEntry, AuditLog};

/// Ce qui précède l'identifiant d'un travail dans la cible de `get_state`.
pub const TARGET_PREFIX: &str = "job:";
/// Les travaux terminés dont la réponse reste lisible ; au-delà, le plus ancien est oublié.
pub const MAX_FINISHED_JOBS: usize = 32;
/// Le statut du journal pour un travail que l'arrêt du Hub a interrompu.
const STOPPED: &str = "stopped";

/// Pourquoi aucun travail ne peut être lancé.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refusal {
    /// La configuration les refuse tous.
    Disabled,
    /// La borne est atteinte.
    Full(usize),
}

/// Ce qu'un travail a à dire à qui le lit.
pub enum Reading {
    Running {
        app: String,
        elapsed_ms: u64,
    },
    /// La réponse du script, telle qu'elle doit passer par le point de sortie.
    Finished(Value),
}

struct Job {
    id: String,
    started: Instant,
    /// La ligne de journal du lancement, que celle de la fin reprend.
    entry: AuditEntry,
    answer: Option<Value>,
}

#[derive(Default)]
struct Inner {
    launched: u64,
    jobs: Vec<Job>,
    /// Les identifiants des travaux terminés, le plus ancien d'abord.
    finished: VecDeque<String>,
    stopped: bool,
}

impl Inner {
    fn running(&self) -> usize {
        self.jobs.iter().filter(|job| job.answer.is_none()).count()
    }

    fn job(&mut self, id: &str) -> Option<&mut Job> {
        self.jobs.iter_mut().find(|job| job.id == id)
    }
}

/// Les travaux d'un Hub.
pub struct Jobs {
    limit: usize,
    inner: Mutex<Inner>,
}

/// Une place prise parmi les travaux. Abandonnée avant la fin de son travail sans avoir été
/// confiée à un fil, elle est rendue.
pub struct Slot {
    jobs: Arc<Jobs>,
    id: String,
    kept: bool,
}

impl Slot {
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Le travail part : la place reste prise jusqu'à [`Jobs::finish`].
    pub fn keep(mut self) -> String {
        self.kept = true;
        self.id.clone()
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        if !self.kept {
            self.jobs.lock().jobs.retain(|job| job.id != self.id);
        }
    }
}

impl Jobs {
    /// Au plus `limit` travaux tournent à la fois.
    #[must_use]
    pub fn new(limit: usize) -> Arc<Jobs> {
        Arc::new(Jobs {
            limit,
            inner: Mutex::default(),
        })
    }

    /// Un fil qui a paniqué n'ôte pas aux autres la liste, que chaque opération laisse cohérente.
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Prend une place pour le travail que `entry` décrit.
    ///
    /// # Erreurs
    /// [`Refusal`] quand aucune place n'est libre.
    pub fn reserve(self: &Arc<Jobs>, entry: AuditEntry) -> Result<Slot, Refusal> {
        if self.limit == 0 {
            return Err(Refusal::Disabled);
        }
        let mut inner = self.lock();
        if inner.running() >= self.limit {
            return Err(Refusal::Full(self.limit));
        }
        inner.launched += 1;
        // Le numéro du processus distingue les travaux de ce Hub de ceux d'un Hub précédent.
        let id = format!("{:x}-{}", std::process::id(), inner.launched);
        inner.jobs.push(Job {
            id: id.clone(),
            started: Instant::now(),
            entry,
            answer: None,
        });
        Ok(Slot {
            jobs: Arc::clone(self),
            id,
            kept: false,
        })
    }

    /// Garde la réponse d'un travail et écrit la ligne de sa fin. Sans effet sur un Hub qui s'arrête,
    /// dont [`Jobs::stop`] a déjà écrit la ligne.
    pub fn finish(&self, id: &str, status: &str, answer: Value, audit: &AuditLog) {
        let mut inner = self.lock();
        if inner.stopped {
            return;
        }
        let Some(job) = inner.job(id) else {
            return;
        };
        record_end(job, status, audit);
        job.answer = Some(answer);
        inner.finished.push_back(id.to_owned());
        if inner.finished.len() > MAX_FINISHED_JOBS
            && let Some(oldest) = inner.finished.pop_front()
        {
            inner.jobs.retain(|job| job.id != oldest);
        }
    }

    /// Le Hub s'arrête : écrit la fin de chaque travail qui tourne encore. Leurs processus meurent
    /// avec le Hub.
    pub fn stop(&self, audit: &AuditLog) {
        let mut inner = self.lock();
        if inner.stopped {
            return;
        }
        inner.stopped = true;
        for job in inner.jobs.iter().filter(|job| job.answer.is_none()) {
            record_end(job, STOPPED, audit);
        }
    }

    /// Le travail `id`, s'il tourne ou si sa réponse est encore gardée.
    #[must_use]
    pub fn read(&self, id: &str) -> Option<Reading> {
        let mut inner = self.lock();
        let job = inner.job(id)?;
        Some(match &job.answer {
            Some(answer) => Reading::Finished(answer.clone()),
            None => Reading::Running {
                app: job.entry.target_app.clone().unwrap_or_default(),
                elapsed_ms: elapsed_ms(job.started),
            },
        })
    }
}

/// La durée écoulée depuis `started`, en millisecondes.
#[must_use]
pub fn elapsed_ms(started: Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

fn record_end(job: &Job, status: &str, audit: &AuditLog) {
    let entry = AuditEntry {
        status: Some(status.to_owned()),
        duration_ms: Some(elapsed_ms(job.started)),
        ..job.entry.clone()
    };
    if let Err(error) = audit.record_job(&entry, &job.id, None) {
        eprintln!("libremodular-mcp: {error}");
    }
}
