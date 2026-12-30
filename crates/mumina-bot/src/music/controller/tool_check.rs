//! Looking after `yt-dlp`, which songs are loaded with: warning people when it is missing or out of
//! date (YouTube changes break old versions), and replacing it when a SuperUser wants that.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mumina_protocol::{YtDlpStatus, clip_panel_text};
use tracing::{info, warn};

use super::MusicBotCore;
use super::panel_publish::PanelPublisher;
use crate::music::tool_update::{has_js_runtime, is_newer};

/// How often the version is read again, so the warning goes away once it was updated.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// How often a bot that updates `yt-dlp` by itself looks for a new release.
const UPDATE_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
/// How soon a finished session is noticed.
const TICK: Duration = Duration::from_secs(10);
/// `yt-dlp` itself calls a version old after this many days.
const OLD_AFTER_DAYS: u64 = 90;

/// `yt-dlp` runs YouTube's own scripts with it.
const NO_DENO: &str =
    "Deno is not installed on the bot's computer, so some songs from YouTube may not load.";

/// What the last look at `yt-dlp` found.
#[derive(Debug, Default)]
pub(super) struct ToolState {
    checked_at: Option<Instant>,
    updated_at: Option<Instant>,
    warning: Option<String>,
    status: YtDlpStatus,
}

/// Look after `yt-dlp` for as long as `session` lives.
pub(super) fn spawn_watch(core: Arc<MusicBotCore>, session: Weak<PanelPublisher>) {
    tokio::spawn(async move {
        while session.strong_count() > 0 {
            core.update_tool_when_due().await;
            core.check_tool_when_due().await;
            tokio::time::sleep(TICK).await;
        }
    });
}

impl MusicBotCore {
    async fn check_tool_when_due(&self) {
        let checked_at = self.tool.lock().await.checked_at;
        if checked_at.is_none_or(|t| t.elapsed() >= CHECK_EVERY) {
            self.check_tool().await;
        }
    }

    async fn check_tool(&self) {
        self.tool.lock().await.checked_at = Some(Instant::now());
        let today = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() / 86_400);
        let updater = self.manager.as_ref().map(|m| m.updater());
        let own_copy = || updater.is_some_and(|u| u.installed().is_some());

        let mut version = self.resolver.version().await;
        if let Err(err) = &version
            && own_copy()
            && let Some(old) = updater.and_then(|u| u.roll_back())
        {
            warn!(error = %err, "yt-dlp stopped working; going back to the copy before");
            self.resolver.use_tool(old);
            version = self.resolver.version().await;
        }
        let has_js_runtime = has_js_runtime().await;
        let warning = match &version {
            Ok(version) => version
                .as_deref()
                .and_then(|v| age_warning(v, today, self.manager.is_some()))
                .or_else(|| (!has_js_runtime).then(|| NO_DENO.to_string())),
            Err(err) => Some(clip_panel_text(&format!(
                "New songs can't be loaded, because yt-dlp does not run on the bot's computer: {err}"
            ))),
        };

        let mut tool = self.tool.lock().await;
        if let Some(text) = warning
            .as_ref()
            .filter(|w| tool.warning.as_ref() != Some(*w))
        {
            warn!("{text}");
        }
        tool.warning = warning;
        tool.status.managed = own_copy();
        tool.status.has_js_runtime = has_js_runtime;
        tool.status.version = version.ok().flatten();
    }

    pub(super) async fn tool_warning(&self) -> Option<String> {
        self.tool.lock().await.warning.clone()
    }

    pub(super) async fn tool_status(&self) -> YtDlpStatus {
        if self.tool.lock().await.checked_at.is_none() {
            self.check_tool().await;
        }
        self.tool.lock().await.status.clone()
    }

    /// Ask which release is the newest. Returns it when it is newer than what the bot runs.
    pub(super) async fn look_for_update(&self) -> Result<Option<String>, String> {
        let Some(manager) = &self.manager else {
            return Ok(None);
        };
        let latest = manager.updater().latest().await;
        let current = self.tool_status().await.version;
        let mut tool = self.tool.lock().await;
        tool.status.error = latest.as_ref().err().cloned();
        let latest = latest?;
        tool.status.latest = Some(latest.clone());
        Ok(current
            .is_none_or(|v| is_newer(&latest, &v))
            .then_some(latest))
    }

    /// Install the newest release, unless the bot runs it already.
    pub(super) async fn update_tool(&self) -> Result<(), String> {
        let _one = self.updating_tool.lock().await;
        let (Some(version), Some(manager)) = (self.look_for_update().await?, &self.manager) else {
            return Ok(());
        };
        let installed = manager.updater().install(&version).await;
        self.tool.lock().await.status.error = installed.as_ref().err().cloned();
        self.resolver.use_tool(installed?);
        info!(%version, "yt-dlp was updated");
        self.check_tool().await;
        Ok(())
    }

    async fn update_tool_when_due(&self) {
        let wanted = self
            .manager
            .as_ref()
            .is_some_and(|m| m.settings().update_ytdlp);
        if !wanted {
            return;
        }
        {
            let mut tool = self.tool.lock().await;
            if tool.updated_at.is_some_and(|t| t.elapsed() < UPDATE_EVERY) {
                return;
            }
            tool.updated_at = Some(Instant::now());
        }
        if let Err(err) = self.update_tool().await {
            warn!(error = %err, "yt-dlp could not be updated");
        }
    }
}

/// What to tell people about `version` ("2026.12.12", nightly builds add a time), if it is old.
fn age_warning(version: &str, today: u64, from_the_app: bool) -> Option<String> {
    let mut parts = version.trim().split('.').map(|p| p.parse::<u64>().ok());
    let released = days_since_epoch(parts.next()??, parts.next()??, parts.next()??)?;
    let days = today.checked_sub(released)?;
    (days >= OLD_AFTER_DAYS).then(|| {
        let how = if from_the_app {
            "A SuperUser can update it in the server settings"
        } else {
            "Update it on the bot's computer"
        };
        format!(
            "yt-dlp is {} months old. {how}, or songs may stop loading.",
            days / 30
        )
    })
}

/// Days from 1970-01-01 to a date of the Gregorian calendar.
fn days_since_epoch(year: u64, month: u64, day: u64) -> Option<u64> {
    if !(1970..=9999).contains(&year) || !(1..=12).contains(&month) || !(1..=31).contains(&day) {
        return None;
    }
    // Years start in March, so that the leap day comes last.
    let (y, m) = if month > 2 {
        (year, month - 3)
    } else {
        (year - 1, month + 9)
    };
    let days = y * 365 + y / 4 - y / 100 + y / 400 + (m * 153 + 2) / 5 + day - 1;
    days.checked_sub(719_468)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dates_count_days() {
        assert_eq!(days_since_epoch(1970, 1, 1), Some(0));
        assert_eq!(days_since_epoch(2000, 2, 29), Some(11_016));
        assert_eq!(days_since_epoch(2000, 3, 1), Some(11_017));
        assert_eq!(days_since_epoch(2026, 12, 29), Some(20_816));
        assert_eq!(days_since_epoch(2026, 13, 1), None);
    }

    #[test]
    fn only_old_versions_are_worth_a_warning() {
        let today = days_since_epoch(2026, 12, 29).expect("date");
        let old = age_warning("2026.08.20", today, false).expect("old");
        assert!(old.starts_with("yt-dlp is 4 months old."), "{old}");
        assert!(
            age_warning("2026.09.30\n", today, false).is_some(),
            "90 days"
        );
        assert!(
            age_warning("2025.01.01.232959", today, true).is_some(),
            "nightly"
        );
        for fine in ["2026.10.01", "2026.12.12", "2027.01.05", "unknown", ""] {
            assert_eq!(age_warning(fine, today, false), None, "{fine}");
        }
    }
}
