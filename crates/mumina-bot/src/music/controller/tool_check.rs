//! Warning people when `yt-dlp`, which songs are loaded with, is missing or out of date. YouTube
//! changes break old versions, and Mumina does not update it.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mumina_protocol::clip_panel_text;
use tracing::warn;

use super::MusicBotCore;
use super::panel_publish::PanelPublisher;

/// How often the version is read again, so the warning goes away once it was updated.
const CHECK_EVERY: Duration = Duration::from_secs(60 * 60);
/// How soon a finished session is noticed.
const TICK: Duration = Duration::from_secs(10);
/// `yt-dlp` itself calls a version old after this many days.
const OLD_AFTER_DAYS: u64 = 90;

/// What the last look at `yt-dlp` found.
#[derive(Debug, Default)]
pub(super) struct ToolState {
    checked_at: Option<Instant>,
    warning: Option<String>,
}

/// Look after `yt-dlp` for as long as `session` lives.
pub(super) fn spawn_watch(core: Arc<MusicBotCore>, session: Weak<PanelPublisher>) {
    tokio::spawn(async move {
        while session.strong_count() > 0 {
            core.check_tool().await;
            tokio::time::sleep(TICK).await;
        }
    });
}

impl MusicBotCore {
    async fn check_tool(&self) {
        {
            let mut tool = self.tool.lock().await;
            if tool.checked_at.is_some_and(|t| t.elapsed() < CHECK_EVERY) {
                return;
            }
            tool.checked_at = Some(Instant::now());
        }
        let today = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs() / 86_400);
        let warning = match self.resolver.version().await {
            Ok(version) => version.and_then(|v| age_warning(&v, today)),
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
    }

    pub(super) async fn tool_warning(&self) -> Option<String> {
        self.tool.lock().await.warning.clone()
    }
}

/// What to tell people about `version` ("2026.12.12", nightly builds add a time), if it is old.
fn age_warning(version: &str, today: u64) -> Option<String> {
    let mut parts = version.trim().split('.').map(|p| p.parse::<u64>().ok());
    let released = days_since_epoch(parts.next()??, parts.next()??, parts.next()??)?;
    let days = today.checked_sub(released)?;
    (days >= OLD_AFTER_DAYS).then(|| {
        format!(
            "yt-dlp is {} months old. Update it on the bot's computer, or songs may stop loading.",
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
        let old = age_warning("2026.08.20", today).expect("old");
        assert!(old.starts_with("yt-dlp is 4 months old."), "{old}");
        assert!(age_warning("2026.09.30\n", today).is_some(), "90 days");
        assert!(age_warning("2025.01.01.232959", today).is_some(), "nightly");
        for fine in ["2026.10.01", "2026.12.12", "2027.01.05", "unknown", ""] {
            assert_eq!(age_warning(fine, today), None, "{fine}");
        }
    }
}
