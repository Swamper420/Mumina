//! Letting the server decide *when* its updates are installed.
//!
//! A server that wants to writes one line, `managed <number> <none|check|install>`, to a file in
//! its data folder. This program runs as root and the server does not, so the line can choose
//! between those three words and nothing else: never a version, an address or a path. It is only
//! read, never written or deleted, because the folder belongs to the server. What happened is
//! reported in `status.json` in this program's own folder.
//!
//! The other half is `crates/mumina-server/src/owner/updates.rs`.

use std::fs;
use std::io::Read;
use std::path::Path;

use semver::Version;
use serde::Serialize;

use crate::{Bundle, Result, UpdateError};

const STATUS_FILE: &str = "status.json";
/// Longer than any valid line.
const MAX_LINE_BYTES: u64 = 64;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Action {
    None,
    Check,
    Install,
}

/// The newest thing the server asked for. The number tells requests apart and only grows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Request {
    pub id: u64,
    pub action: Action,
}

impl Request {
    /// `None` when there is no server that wants to decide, or the file is not what it should be.
    #[must_use]
    pub fn read(path: &Path) -> Option<Self> {
        #[cfg(unix)]
        let file = {
            use std::os::unix::fs::OpenOptionsExt;
            let file = fs::OpenOptions::new()
                .read(true)
                .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
                .open(path)
                .ok()?;
            // Validate on the open descriptor to avoid TOCTOU races and blocking on FIFOs.
            if !file.metadata().ok()?.is_file() {
                return None;
            }
            file
        };
        #[cfg(not(unix))]
        let file = {
            if !fs::symlink_metadata(path).ok()?.is_file() {
                return None;
            }
            fs::File::open(path).ok()?
        };
        let mut line = String::new();
        file.take(MAX_LINE_BYTES).read_to_string(&mut line).ok()?;
        Self::parse(&line)
    }

    fn parse(line: &str) -> Option<Self> {
        let mut words = line.split_whitespace();
        if words.next()? != "managed" {
            return None;
        }
        let id = words.next()?.parse().ok()?;
        let action = match words.next()? {
            "none" => Action::None,
            "check" => Action::Check,
            "install" => Action::Install,
            _ => return None,
        };
        words.next().is_none().then_some(Self { id, action })
    }
}

/// Whether a run may install `latest` for `bundle`.
///
/// `request` is the one of a *running* server: a server that is down cannot ask for the update
/// that may repair it, so then updates install as if nobody wanted to decide.
#[must_use]
pub fn may_install(
    bundle: Bundle,
    request: Option<Request>,
    handled: u64,
    server: Option<&Version>,
    latest: &Version,
) -> bool {
    let Some(request) = request else {
        return true;
    };
    if request.action == Action::Install && request.id != u64::MAX && request.id > handled {
        return true;
    }
    // After a protocol change, the bots cannot connect until they are as new as the server.
    bundle == Bundle::Bot && server.is_some_and(|server| server >= latest)
}

/// What the server shows its owner.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Status {
    pub checked_ms: u64,
    pub latest: Option<String>,
    pub server: Option<String>,
    pub bot: Option<String>,
    /// Releases that did not start and were rolled back.
    pub bad: Vec<String>,
    /// The last request that was dealt with.
    pub handled: u64,
    pub managed: bool,
    pub error: Option<String>,
}

impl Status {
    /// Replace the report in `dir`, where everyone may read it.
    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|e| UpdateError::io(dir, e))?;
        let path = dir.join(STATUS_FILE);
        let staged = dir.join(format!("{STATUS_FILE}.tmp"));
        let json = serde_json::to_string_pretty(self).expect("status serializes");
        fs::write(&staged, json).map_err(|e| UpdateError::io(&staged, e))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&staged, fs::Permissions::from_mode(0o644))
                .map_err(|e| UpdateError::io(&staged, e))?;
        }
        fs::rename(&staged, &path).map_err(|e| UpdateError::io(&path, e))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_three_words_are_understood() {
        let parse = |line| Request::parse(line).map(|r| (r.id, r.action));
        assert_eq!(parse("managed 7 install\n"), Some((7, Action::Install)));
        assert_eq!(parse("managed 0 none"), Some((0, Action::None)));
        for odd in [
            "",
            "managed",
            "managed 7",
            "managed 7 install 9.9.9",
            "managed 7 https://example.org",
            "managed -1 check",
            "7 check",
        ] {
            assert_eq!(parse(odd), None, "{odd}");
        }
    }

    #[test]
    fn only_a_short_regular_file_is_read() {
        let dir = std::env::temp_dir().join(format!("mumina-control-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("request");
        assert_eq!(Request::read(&file), None, "missing");
        fs::write(&file, "managed 3 check\n").unwrap();
        assert_eq!(Request::read(&file).map(|r| r.id), Some(3));
        #[cfg(unix)]
        {
            let link = dir.join("link");
            std::os::unix::fs::symlink(&file, &link).unwrap();
            assert_eq!(Request::read(&link), None);
        }
        fs::write(&file, format!("managed 3 {}check", " ".repeat(100))).unwrap();
        assert_eq!(Request::read(&file), None, "cut off");
        assert_eq!(Request::read(&dir), None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn a_running_server_decides_and_the_bots_follow_it() {
        let latest = Version::new(2, 0, 0);
        let old = Version::new(1, 0, 0);
        let ask = |id, action| Some(Request { id, action });
        let server =
            |request, handled| may_install(Bundle::Server, request, handled, Some(&old), &latest);
        assert!(server(None, 0), "nobody wants to decide");
        assert!(!server(ask(5, Action::None), 0));
        assert!(!server(ask(5, Action::Check), 0));
        assert!(server(ask(5, Action::Install), 4));
        assert!(!server(ask(5, Action::Install), 5), "done already");

        let bot = |server| may_install(Bundle::Bot, ask(5, Action::None), 0, server, &latest);
        assert!(!bot(Some(&old)));
        assert!(bot(Some(&latest)), "or it could not connect anymore");
        assert!(!bot(None));
    }
}
