//! What a SuperUser does with the server itself: settings, statistics, backups, cleaning up,
//! restarts and updates (`StreamKind::ServerAdmin`, see `docs/adr/0025-superuser.md`).

mod arcade;
pub(crate) mod backup;
mod chores;
pub(crate) mod problems;
mod requests;
pub(crate) mod settings;
pub(crate) mod system;
mod updates;
mod usage;

use std::collections::HashSet;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mumina_protocol::BackupInfo;
use tokio::sync::{RwLock, watch};
use tokio::task::JoinHandle;
use tracing::info;

use crate::accounts::Accounts;
use crate::arcade::Arcade;
use crate::config::ServerError;
use crate::state::ServerState;
use crate::store::ServerStore;
use crate::watch_party::WatchPartyHub;

pub(crate) use requests::handle_admin_stream;
use settings::LiveConfig;
use updates::Updates;
use usage::Usage;

/// How the log names what the server does by itself.
const BY_ITSELF: &str = "Mumina";

/// Why [`crate::MuminaServer::run_until_stopped`] returned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stopped {
    /// Somebody stopped it from outside.
    Shutdown,
    /// A SuperUser asked for a restart: start again with the same configuration file.
    Restart,
}

pub(crate) struct Owner {
    config: Arc<LiveConfig>,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
    accounts: Arc<Accounts>,
    parties: Arc<WatchPartyHub>,
    arcade: Arcade,
    usage: Usage,
    updates: Updates,
    fingerprint: String,
    started: Instant,
    restart: watch::Sender<bool>,
    countdown: Mutex<Option<Countdown>>,
    /// One backup at a time.
    backing_up: tokio::sync::Mutex<()>,
    idle: Mutex<chores::IdleWatch>,
    /// People have been told that an update is coming.
    updating: AtomicBool,
}

struct Countdown {
    ends: Instant,
    task: JoinHandle<()>,
}

impl Drop for Countdown {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl Owner {
    pub(crate) fn new(
        config: Arc<LiveConfig>,
        state: Arc<RwLock<ServerState>>,
        store: ServerStore,
        accounts: Arc<Accounts>,
        parties: Arc<WatchPartyHub>,
        arcade: Arcade,
        fingerprint: String,
    ) -> Self {
        let current = config.get();
        Self {
            updates: Updates::new(current.data_dir.clone(), current.updates.status_dir.clone()),
            config,
            state,
            store,
            accounts,
            parties,
            arcade,
            usage: Usage::default(),
            fingerprint,
            started: Instant::now(),
            restart: watch::Sender::new(false),
            countdown: Mutex::default(),
            backing_up: tokio::sync::Mutex::default(),
            idle: Mutex::default(),
            updating: AtomicBool::new(false),
        }
    }

    /// Turns true when the server has to restart.
    pub(crate) fn restart_wanted(&self) -> watch::Receiver<bool> {
        self.restart.subscribe()
    }

    fn countdown(&self) -> MutexGuard<'_, Option<Countdown>> {
        self.countdown
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }

    /// Seconds until the restart somebody asked for.
    fn restart_in_secs(&self) -> Option<u32> {
        let left = self
            .countdown()
            .as_ref()?
            .ends
            .saturating_duration_since(Instant::now());
        u32::try_from(left.as_secs()).ok()
    }

    /// Tell everyone, and restart after `delay`.
    async fn restart_after(self: &Arc<Self>, delay: Duration) {
        let ends = Instant::now() + delay;
        let owner = Arc::clone(self);
        let task = tokio::spawn(async move {
            tokio::time::sleep(delay).await;
            info!("restarting because a SuperUser asked for it");
            owner.restart.send_replace(true);
        });
        *self.countdown() = Some(Countdown { ends, task });
        self.accounts
            .announce("The server is about to restart.", Some(ends))
            .await;
    }

    async fn cancel_restart(&self) -> bool {
        let running = self.countdown().take().is_some();
        if running {
            self.accounts.withdraw_notice().await;
        }
        running
    }

    async fn back_up(&self, automatic: bool) -> Result<BackupInfo, ServerError> {
        let _one = self.backing_up.lock().await;
        let config = Arc::clone(&self.config);
        let made = blocking(move || {
            let current = config.get();
            let made = backup::create(&current.data_dir, config.path(), automatic)?;
            if automatic {
                backup::prune(&current.data_dir, current.backups.keep)?;
            }
            Ok(made)
        })
        .await?;
        info!(name = %made.name, bytes = made.bytes, "backup made");
        Ok(made)
    }

    /// Files a watch party plays or will play, although their message may be gone.
    fn files_in_use(&self) -> HashSet<String> {
        self.parties
            .snapshot()
            .into_iter()
            .flat_map(|party| {
                let queued = party.queue.into_iter().map(|item| item.media.media_id);
                queued.chain([party.media.media_id]).collect::<Vec<_>>()
            })
            .collect()
    }
}

async fn blocking<T: Send + 'static>(
    action: impl FnOnce() -> Result<T, ServerError> + Send + 'static,
) -> Result<T, ServerError> {
    tokio::task::spawn_blocking(action)
        .await
        .map_err(|e| ServerError::Store(format!("the task failed: {e}")))?
}
