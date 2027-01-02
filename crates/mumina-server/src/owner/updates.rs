//! Asking `mumina-update`, which runs as root, for updates.
//!
//! The server cannot replace itself, and must not be able to. All it does is write one line to a
//! file: that it wants to decide when updates are installed, and what it asks for now. The updater
//! reads that line, installs nothing but the newest signed release, and reports in `status.json`.
//! The other half is `crates/mumina-update/src/control.rs`.

use std::fs;
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};

use mumina_protocol::UpdateStatus;
use serde::Deserialize;

use crate::config::ServerError;
use crate::store::unix_now_ms;

/// A request the updater has not answered for this long is given up.
const REQUEST_TIMEOUT_MS: u64 = 45 * 60 * 1000;
const MAX_STATUS_BYTES: u64 = 64 * 1024;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Action {
    None,
    Check,
    Install,
}

impl Action {
    const fn word(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Check => "check",
            Self::Install => "install",
        }
    }
}

/// The number tells requests apart. It is the time in unix milliseconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Request {
    id: u64,
    action: Action,
}

impl Request {
    fn parse(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        if words.next()? != "managed" {
            return None;
        }
        let id = words.next()?.parse().ok()?;
        let word = words.next()?;
        let action = [Action::None, Action::Check, Action::Install]
            .into_iter()
            .find(|a| a.word() == word)?;
        Some(Self { id, action })
    }
}

/// What the updater writes. Unknown fields are left alone, so the two can differ in version.
#[derive(Debug, Default, Deserialize)]
#[serde(default)]
struct Report {
    checked_ms: u64,
    latest: Option<String>,
    server: Option<String>,
    bot: Option<String>,
    /// Releases that did not start and were rolled back.
    bad: Vec<String>,
    /// The last request it has dealt with.
    handled: u64,
    /// It found this server's request file.
    managed: bool,
    error: Option<String>,
}

pub(crate) struct Updates {
    file: PathBuf,
    report: PathBuf,
    /// Held while the request file is written.
    request: Mutex<Request>,
}

impl Updates {
    pub(crate) fn new(data_dir: PathBuf, status_dir: PathBuf) -> Self {
        let file = data_dir.join("update").join("request");
        // A request from before a restart may still be waiting for the updater.
        let request = fs::read_to_string(&file)
            .ok()
            .and_then(|line| Request::parse(&line));
        let known = request.is_some();
        let updates = Self {
            file,
            report: status_dir.join("status.json"),
            request: Mutex::new(request.unwrap_or(Request {
                id: 0,
                action: Action::None,
            })),
        };
        if !known && let Err(error) = updates.ask(Action::None) {
            tracing::warn!(%error, "could not write the update request file");
        }
        updates
    }

    /// Replace the last request. Blocking.
    pub(crate) fn ask(&self, action: Action) -> Result<(), ServerError> {
        let mut request = self.request.lock().unwrap_or_else(PoisonError::into_inner);
        let now = u64::try_from(unix_now_ms()).unwrap_or(0);
        let next = Request {
            id: now.max(request.id.saturating_add(1)),
            action,
        };
        if let Some(dir) = self.file.parent() {
            fs::create_dir_all(dir)?;
        }
        let staged = self.file.with_extension("new");
        fs::write(&staged, format!("managed {} {}\n", next.id, action.word()))?;
        fs::rename(&staged, &self.file)?;
        *request = next;
        Ok(())
    }

    fn read_report(&self) -> Option<Report> {
        if fs::metadata(&self.report).ok()?.len() > MAX_STATUS_BYTES {
            return None;
        }
        serde_json::from_slice(&fs::read(&self.report).ok()?).ok()
    }

    /// Blocking.
    pub(crate) fn status(&self) -> UpdateStatus {
        let running = env!("CARGO_PKG_VERSION");
        let Some(report) = self.read_report() else {
            return UpdateStatus {
                server_version: Some(running.into()),
                ..UpdateStatus::default()
            };
        };
        let request = *self.request.lock().unwrap_or_else(PoisonError::into_inner);
        let now = u64::try_from(unix_now_ms()).unwrap_or(0);
        let open = request.action != Action::None && request.id > report.handled;
        let waited_too_long = now.saturating_sub(request.id) > REQUEST_TIMEOUT_MS;
        // Without a bundle, somebody built the server here and updates it themselves. The first
        // update of the updater would replace it.
        let behind = |version: Option<&str>| {
            let (Some(have), Some(latest)) = (version, report.latest.as_deref()) else {
                return false;
            };
            parse_version(have) < parse_version(latest)
        };
        let server_behind = report.server.is_some() && behind(Some(running));
        let error = if !report.managed {
            Some(format!(
                "mumina-update does not look at this server's requests. Add --control-file {} to \
                 mumina-update.service.",
                self.file.display()
            ))
        } else if open && waited_too_long {
            Some("mumina-update did not answer. Is mumina-update.timer running?".into())
        } else {
            report.error
        };
        UpdateStatus {
            updater_found: true,
            last_check_ms: (report.checked_ms > 0).then_some(report.checked_ms),
            rolled_back: report
                .latest
                .as_ref()
                .is_some_and(|latest| report.bad.contains(latest)),
            update_available: server_behind || behind(report.bot.as_deref()),
            latest: report.latest,
            server_version: Some(running.into()),
            bot_version: report.bot,
            in_progress: open && !waited_too_long && report.managed,
            last_error: error,
        }
    }
}

/// `1.2.3` as numbers. Anything else compares as the oldest.
fn parse_version(text: &str) -> Option<[u64; 3]> {
    let mut numbers = text.split('-').next()?.split('.').map(str::parse);
    let mut next = || numbers.next()?.ok();
    Some([next()?, next()?, next()?])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn requests_are_tracked_until_the_updater_reports_them_done() {
        let dir = std::env::temp_dir().join(format!("mumina-updates-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let updates = Updates::new(dir.clone(), dir.clone());
        let line = || fs::read_to_string(dir.join("update/request")).unwrap();
        assert!(line().starts_with("managed ") && line().ends_with(" none\n"));
        assert!(!updates.status().updater_found);

        let report = |handled: u64, latest: &str| {
            let text = format!(
                r#"{{"checked_ms":5,"latest":"{latest}","server":"1.0.0","bot":"99.0.0",
                    "bad":["99.0.1"],"handled":{handled},"managed":true,"later":1}}"#
            );
            fs::write(dir.join("status.json"), text).unwrap();
        };
        report(0, "99.0.0");
        updates.ask(Action::Install).unwrap();
        assert!(line().ends_with(" install\n"));
        let status = updates.status();
        assert!(status.in_progress && status.update_available && !status.rolled_back);

        // The server restarts while it waits.
        let updates = Updates::new(dir.clone(), dir.clone());
        assert!(updates.status().in_progress);
        report(u64::MAX, "99.0.1");
        let status = updates.status();
        assert!(!status.in_progress && status.rolled_back);
        report(0, env!("CARGO_PKG_VERSION"));
        assert!(!updates.status().update_available);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn odd_request_files_are_not_requests() {
        let parsed = Request::parse("managed 12 check\n").expect("valid");
        assert_eq!((parsed.id, parsed.action), (12, Action::Check));
        for odd in ["", "managed", "managed x check", "managed 1 rm", "1 check"] {
            assert_eq!(Request::parse(odd), None, "{odd}");
        }
        assert!(parse_version("10.2.0") > parse_version("10.1.9"));
        assert_eq!(parse_version("10.2.0-rc.1"), Some([10, 2, 0]));
        assert_eq!(parse_version("ten"), None);
    }
}
