//! What happens by itself: measuring, automatic backups, and updates while nobody is in voice.

use std::sync::atomic::Ordering;
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use mumina_protocol::{UpdateMode, UpdateStatus};
use tracing::{info, warn};

use super::updates::Action;
use super::usage::{SAMPLE_EVERY, presence};
use super::{BY_ITSELF, Owner, backup, blocking};
use crate::config::ServerError;
use crate::store::unix_now_ms;

const SAMPLES_PER_SAVE: u64 = 6;
const SAMPLES_PER_UPDATE_LOOK: u64 = 3;
/// Every half hour, for the first time after five minutes.
const SAMPLES_PER_BACKUP_LOOK: u64 = 180;
const FIRST_BACKUP_LOOK: u64 = 30;
/// Nobody has to have been in voice for this long. Someone may only be reconnecting.
const QUIET_FOR: Duration = Duration::from_secs(120);
/// An update that did not work out is tried again after this long.
const RETRY_AFTER: Duration = Duration::from_secs(6 * 60 * 60);
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

/// Decides when the server may update itself.
#[derive(Default)]
pub(super) struct IdleWatch {
    quiet_since: Option<Instant>,
    tried: Option<(String, Instant)>,
}

#[derive(Debug, PartialEq, Eq)]
enum Next {
    Wait,
    Install,
    /// Somebody joined a voice channel before the updater got to it.
    Withdraw,
}

impl IdleWatch {
    fn next(
        &mut self,
        mode: UpdateMode,
        in_voice: bool,
        status: &UpdateStatus,
        now: Instant,
    ) -> Next {
        if in_voice {
            self.quiet_since = None;
        } else {
            self.quiet_since.get_or_insert(now);
        }
        let Some(latest) = &status.latest else {
            return Next::Wait;
        };
        let mine = self.tried.as_ref().is_some_and(|(v, _)| v == latest);
        if status.in_progress {
            if in_voice && mine {
                self.tried = None;
                return Next::Withdraw;
            }
            return Next::Wait;
        }
        let quiet = self
            .quiet_since
            .is_some_and(|since| now.duration_since(since) >= QUIET_FOR);
        let recently = self
            .tried
            .as_ref()
            .is_some_and(|(v, at)| v == latest && now.duration_since(*at) < RETRY_AFTER);
        if mode != UpdateMode::WhenIdle
            || !quiet
            || recently
            || !status.update_available
            || status.rolled_back
        {
            return Next::Wait;
        }
        self.tried = Some((latest.clone(), now));
        Next::Install
    }
}

impl Owner {
    /// Runs until the task is aborted.
    pub(crate) async fn do_chores(self: Arc<Self>) {
        let mut tick = tokio::time::interval(SAMPLE_EVERY);
        tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
        for n in 0..=u64::MAX {
            tick.tick().await;
            self.usage.sample(&*self.state.read().await);
            if n % SAMPLES_PER_SAVE == SAMPLES_PER_SAVE - 1 {
                self.save_usage().await;
            }
            if n % SAMPLES_PER_UPDATE_LOOK == 0 {
                self.look_after_updates().await;
            }
            if n % SAMPLES_PER_BACKUP_LOOK == FIRST_BACKUP_LOOK
                && let Err(error) = self.back_up_if_due().await
            {
                warn!(%error, "the automatic backup failed");
            }
        }
    }

    /// Write down what was measured. Also called before the server stops.
    pub(crate) async fn save_usage(&self) {
        if let Err(error) = self.store.save_usage(self.usage.take_pending()).await {
            warn!(%error, "could not save the usage statistics");
        }
    }

    async fn back_up_if_due(&self) -> Result<(), ServerError> {
        let config = self.config.get();
        let every = u64::from(config.backups.every_days) * DAY_MS;
        if every == 0 {
            return Ok(());
        }
        let backups = blocking(move || backup::list(&config.data_dir)).await?;
        let now = u64::try_from(unix_now_ms()).unwrap_or(0);
        let due = backups
            .iter()
            .find(|b| b.automatic)
            .is_none_or(|last| now.saturating_sub(last.created_at_ms) >= every);
        if due {
            self.back_up(true).await?;
        }
        Ok(())
    }

    pub(super) async fn update_status(self: &Arc<Self>) -> UpdateStatus {
        let owner = Arc::clone(self);
        blocking(move || Ok(owner.updates.status()))
            .await
            .unwrap_or_default()
    }

    async fn look_after_updates(self: &Arc<Self>) {
        let status = self.update_status().await;
        if !status.in_progress && self.updating.swap(false, Ordering::Relaxed) {
            // Still running, so nothing was installed.
            self.accounts.withdraw_notice().await;
        }
        let in_voice = presence(&*self.state.read().await).in_voice > 0;
        let next = self
            .idle
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .next(
                self.config.get().updates.mode,
                in_voice,
                &status,
                Instant::now(),
            );
        let done = match next {
            Next::Wait => Ok(()),
            Next::Install => self.install_updates(BY_ITSELF.into(), &status).await,
            Next::Withdraw => {
                info!("somebody joined a voice channel, so the update waits");
                self.request(Action::None).await
            }
        };
        if let Err(error) = done {
            warn!(%error, "could not start the update");
        }
    }

    pub(super) async fn request(self: &Arc<Self>, action: Action) -> Result<(), ServerError> {
        let owner = Arc::clone(self);
        blocking(move || owner.updates.ask(action)).await
    }

    /// Back up, tell everyone and ask the updater to install the newest release.
    pub(super) async fn install_updates(
        self: &Arc<Self>,
        who: String,
        status: &UpdateStatus,
    ) -> Result<(), ServerError> {
        if self.config.get().backups.before_updates {
            self.back_up(true).await.map_err(|e| {
                ServerError::Store(format!("Not updating, because the backup failed: {e}"))
            })?;
        }
        self.request(Action::Install).await?;
        let version = status.latest.as_deref().unwrap_or("the newest release");
        self.store
            .log_change(who, vec![format!("Update to {version} started")])
            .await;
        self.updating.store(true, Ordering::Relaxed);
        self.accounts
            .announce(
                "The server is being updated and restarts in a moment.",
                None,
            )
            .await;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn updates_wait_until_voice_has_been_quiet() {
        let start = Instant::now();
        let at = |secs| start + Duration::from_secs(secs);
        let idle = UpdateMode::WhenIdle;
        let ready = UpdateStatus {
            latest: Some("2.0.0".into()),
            update_available: true,
            ..UpdateStatus::default()
        };
        let running = UpdateStatus {
            in_progress: true,
            ..ready.clone()
        };
        let mut watch = IdleWatch::default();
        assert_eq!(watch.next(idle, true, &ready, at(0)), Next::Wait);
        assert_eq!(watch.next(idle, false, &ready, at(500)), Next::Wait);
        assert_eq!(watch.next(idle, true, &ready, at(560)), Next::Wait);
        assert_eq!(watch.next(idle, false, &ready, at(600)), Next::Wait);
        let manual = UpdateMode::Manual;
        assert_eq!(watch.next(manual, false, &ready, at(800)), Next::Wait);
        assert_eq!(watch.next(idle, false, &ready, at(800)), Next::Install);
        assert_eq!(watch.next(idle, false, &running, at(810)), Next::Wait);
        assert_eq!(watch.next(idle, true, &running, at(820)), Next::Withdraw);
        assert_eq!(watch.next(idle, true, &running, at(830)), Next::Wait);
        assert_eq!(watch.next(idle, false, &ready, at(900)), Next::Wait);
        assert_eq!(watch.next(idle, false, &ready, at(1100)), Next::Install);
        assert_eq!(
            watch.next(idle, false, &ready, at(1200)),
            Next::Wait,
            "it failed"
        );
        let later = at(1200) + RETRY_AFTER;
        assert_eq!(watch.next(idle, false, &ready, later), Next::Install);
        let bad = UpdateStatus {
            rolled_back: true,
            latest: Some("3.0.0".into()),
            ..ready
        };
        assert_eq!(watch.next(idle, false, &bad, later), Next::Wait);
    }

    #[test]
    fn a_request_made_by_hand_is_not_withdrawn() {
        let status = UpdateStatus {
            latest: Some("2.0.0".into()),
            update_available: true,
            in_progress: true,
            ..UpdateStatus::default()
        };
        let mut watch = IdleWatch::default();
        let next = watch.next(UpdateMode::WhenIdle, true, &status, Instant::now());
        assert_eq!(next, Next::Wait);
    }
}
