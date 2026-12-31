//! Answers `AdminRequest`s. Whether the account may ask is looked up in the database each time.

use std::sync::Arc;
use std::time::Duration;

use mumina_protocol::{
    AdminReply, AdminRequest, MAX_RESTART_DELAY_SECS, MAX_UNLISTED_PAGE, Problem, ServerOverview,
    ServerSettings, SessionId, Severity,
};
use tracing::{info, warn};

use super::updates::Action;
use super::usage::presence;
use super::{Owner, backup, blocking, problems, settings, system};
use crate::accounts::Change;
use crate::config::ServerError;
use crate::transport::{PeerRecv, PeerSend};

const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);
const MIB: u64 = 1024 * 1024;

pub(crate) async fn handle_admin_stream(
    mut send: PeerSend,
    mut recv: PeerRecv,
    session_id: SessionId,
    owner: Arc<Owner>,
) {
    let read = tokio::time::timeout(REQUEST_TIMEOUT, recv.read_cbor_frame::<AdminRequest>());
    let Ok(Ok(Some(request))) = read.await else {
        return;
    };
    let reply = match owner.answer(request, &mut recv, session_id).await {
        Ok(reply) => reply,
        Err(ServerError::Store(message)) => AdminReply::Failed { message },
        Err(error) => {
            warn!(session_id, %error, "a SuperUser request failed");
            AdminReply::Failed {
                message: format!("The server could not do that: {error}"),
            }
        }
    };
    let _ = send.write_cbor_frame(&reply).await;
    send.finish().await;
    send.wait_stopped(Duration::from_secs(5)).await;
}

pub(super) fn done(message: impl Into<String>) -> Result<AdminReply, ServerError> {
    Ok(AdminReply::Done {
        message: message.into(),
    })
}

impl Owner {
    async fn answer(
        self: &Arc<Self>,
        request: AdminRequest,
        recv: &mut PeerRecv,
        session_id: SessionId,
    ) -> Result<AdminReply, ServerError> {
        let who = self.accounts.require_superuser(session_id).await?;
        let log = |what: String| self.store.log_change(who.clone(), vec![what]);
        match request {
            AdminRequest::Overview => Ok(AdminReply::Overview(Box::new(self.overview().await?))),
            AdminRequest::Settings => self.settings().await,
            AdminRequest::SaveSettings { revision, settings } => {
                self.save_settings(revision, *settings, who).await?;
                self.settings().await
            }
            AdminRequest::Statistics {
                days,
                utc_offset_mins,
            } => {
                // Include the last minute.
                self.save_usage().await;
                let statistics = self.store.statistics(days, utc_offset_mins).await?;
                Ok(AdminReply::Statistics(statistics))
            }
            AdminRequest::Restart { delay_secs } => {
                let delay = delay_secs.min(MAX_RESTART_DELAY_SECS);
                info!(session_id, delay, "restart asked for");
                log(format!("Restart in {delay} seconds")).await;
                // Enough for this answer to arrive.
                let delay = Duration::from_secs(delay.into()).max(Duration::from_millis(500));
                self.restart_after(delay).await;
                done("Everyone was told that the server restarts.")
            }
            AdminRequest::CancelRestart => {
                if self.cancel_restart().await {
                    log("Restart cancelled".into()).await;
                    done("The server keeps running.")
                } else {
                    done("There was no restart to cancel.")
                }
            }
            AdminRequest::Backups => {
                let data_dir = self.config.get().data_dir.clone();
                let backups = blocking(move || backup::list(&data_dir)).await?;
                Ok(AdminReply::Backups(backups))
            }
            AdminRequest::CreateBackup => {
                let made = self.back_up(false).await?;
                log(format!("Backup {} made", made.name)).await;
                done("The backup is ready.")
            }
            AdminRequest::DeleteBackup { name } => {
                let data_dir = self.config.get().data_dir.clone();
                let deleted = name.clone();
                blocking(move || backup::delete(&data_dir, &deleted)).await?;
                log(format!("Backup {name} deleted")).await;
                done("The backup was deleted.")
            }
            AdminRequest::Unlisted => {
                let files = self.store.unlisted_files(self.files_in_use()).await?;
                Ok(AdminReply::Unlisted(files))
            }
            AdminRequest::DeleteUnlisted { mut media_ids } => {
                media_ids.truncate(MAX_UNLISTED_PAGE);
                let in_use = self.files_in_use();
                let (files, bytes) = self.store.delete_unlisted(media_ids, in_use).await?;
                let mib = bytes.div_ceil(MIB);
                info!(session_id, files, bytes, "unlisted files deleted");
                if files > 0 {
                    log(format!("{files} unlisted files deleted, {mib} MB freed")).await;
                }
                done(format!("Deleted {files} files and freed {mib} MB."))
            }
            AdminRequest::Changes { before } => {
                Ok(AdminReply::Changes(self.store.changes(before).await?))
            }
            AdminRequest::CheckForUpdates => {
                self.require_updater().await?;
                self.request(Action::Check).await?;
                done("Looking for updates.")
            }
            AdminRequest::InstallUpdates => {
                let status = self.require_updater().await?;
                if status.in_progress {
                    return Err(ServerError::Store(
                        "An update is already on its way.".into(),
                    ));
                }
                self.install_updates(who, &status).await?;
                done("The update was started.")
            }
            AdminRequest::Arcade => self.arcade_games().await,
            AdminRequest::InstallGame { bytes } => self.install_game(bytes, recv, session_id).await,
            AdminRequest::SwitchGame { id, on } => self.switch_game(id, on, who).await,
            AdminRequest::RemoveGame { id } => self.remove_game(id, who).await,
        }
    }

    async fn require_updater(
        self: &Arc<Self>,
    ) -> Result<mumina_protocol::UpdateStatus, ServerError> {
        let status = self.update_status().await;
        if status.updater_found {
            Ok(status)
        } else {
            Err(ServerError::Store(
                "Updates are not set up on this machine. docs/DEPLOYMENT.md §4.1 shows how to \
                 install mumina-update."
                    .into(),
            ))
        }
    }

    async fn settings(&self) -> Result<AdminReply, ServerError> {
        let (config, fingerprint) = (Arc::clone(&self.config), self.fingerprint.clone());
        let reply = blocking(move || Ok(config.reply(fingerprint))).await?;
        Ok(AdminReply::Settings(Box::new(reply)))
    }

    async fn save_settings(
        &self,
        revision: u64,
        wanted: ServerSettings,
        who: String,
    ) -> Result<(), ServerError> {
        let config = Arc::clone(&self.config);
        let (before, after) = blocking(move || {
            let (before, _) = config.save(revision, &wanted)?;
            let after = config.reply(String::new()).settings;
            Ok((before, after))
        })
        .await?;
        let changes = settings::describe_changes(&before, &after);
        if changes.is_empty() {
            return Ok(());
        }
        info!(%who, ?changes, "server settings changed");
        self.store.log_change(who, changes).await;

        {
            let mut state = self.state.write().await;
            state.set_max_users(after.max_users);
            state.max_share_kbps = after.max_screen_share_bitrate_kbps;
        }
        let limits = (after.max_upload_bytes, after.max_media_storage_bytes);
        self.store.set_limits(limits, after.memory).await?;
        self.arcade.switch(after.arcade);
        self.accounts.announce_capabilities().await;
        // Bots leave when they are not allowed anymore, and members lose sight of their invites.
        self.accounts.refresh(Change::Account).await;
        Ok(())
    }

    async fn overview(self: &Arc<Self>) -> Result<ServerOverview, ServerError> {
        let here = presence(&*self.state.read().await);
        let load = self.usage.load();
        let (database_bytes, media_bytes) = self.store.sizes().await?;
        let accounts = self.store.account_count().await?;
        let config = self.config.get();
        let update = self.update_status().await;
        let data_dir = config.data_dir.clone();
        let (disk, memory, memory_used) = blocking(move || {
            Ok((
                system::disk(&data_dir),
                system::memory(),
                system::own_memory(),
            ))
        })
        .await?;
        let mut out = ServerOverview {
            version: env!("CARGO_PKG_VERSION").into(),
            uptime_secs: self.started.elapsed().as_secs(),
            people_online: here.people,
            people_in_voice: here.in_voice,
            bots_online: here.bots,
            accounts,
            cpu_permille: load.cpu_permille,
            cpu_cores: system::cores(),
            memory_used,
            system_memory_total: memory.0,
            system_memory_available: memory.1,
            disk_free: disk.0,
            disk_total: disk.1,
            bytes_in_per_sec: load.bytes_in_per_sec,
            bytes_out_per_sec: load.bytes_out_per_sec,
            database_bytes,
            media_bytes,
            media_limit_bytes: config.max_media_storage_bytes,
            caches: self.store.cache_stats(database_bytes),
            problems: Vec::new(),
            restart_in_secs: self.restart_in_secs(),
            restart_needed: self.config.restart_needed(),
            update,
        };
        out.problems = current_problems(&out);
        out.problems.extend(problems::recent_problems());
        out.problems.sort_by_key(|p| p.severity);
        Ok(out)
    }
}

/// What is wrong right now, as far as the numbers show it.
fn current_problems(now: &ServerOverview) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut add = |severity, text: String| {
        out.push(Problem {
            severity,
            text,
            at_ms: None,
            count: 1,
        });
    };
    let gb = |bytes: u64| format!("{:.1} GB", bytes as f64 / (1024.0 * MIB as f64));
    if now.disk_total > 0 {
        let free = format!("Only {} are free on the server's disk.", gb(now.disk_free));
        if now.disk_free < 1024 * MIB {
            add(Severity::Error, free);
        } else if now.disk_free < now.disk_total / 20 {
            add(Severity::Warning, free);
        }
    }
    if now.media_limit_bytes > 0 && now.media_bytes >= now.media_limit_bytes / 10 * 9 {
        add(
            Severity::Warning,
            format!(
                "Uploads take {} of the {} they may. New ones are refused when it is full.",
                gb(now.media_bytes),
                gb(now.media_limit_bytes)
            ),
        );
    }
    if now.system_memory_total > 0 && now.system_memory_available < now.system_memory_total / 20 {
        add(
            Severity::Warning,
            "The server's machine is almost out of memory.".into(),
        );
    }
    let update = &now.update;
    if update.rolled_back {
        let version = update.latest.as_deref().unwrap_or("The newest release");
        add(
            Severity::Error,
            format!("{version} did not start, so the version before it was put back."),
        );
    }
    if let Some(error) = &update.last_error {
        add(Severity::Warning, format!("Updates: {error}"));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_full_disk_and_a_failed_update_are_problems() {
        let fine = ServerOverview {
            disk_total: 1000 * 1024 * MIB,
            disk_free: 500 * 1024 * MIB,
            media_limit_bytes: 100,
            media_bytes: 10,
            ..ServerOverview::default()
        };
        assert!(current_problems(&fine).is_empty());
        assert!(current_problems(&ServerOverview::default()).is_empty());
        let mut bad = fine;
        bad.disk_free = 100;
        bad.media_bytes = 95;
        bad.update.rolled_back = true;
        bad.update.latest = Some("9.9.9".into());
        let problems = current_problems(&bad);
        assert_eq!(problems.len(), 3);
        assert!(problems.iter().any(|p| p.text.starts_with("9.9.9 did not")));
    }
}
