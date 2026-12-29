//! Upload results of the last days, in `upload_tests.toml` next to the settings.

use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mumina_protocol::PROBE_VERSION;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use super::measure::HIGHEST_BPS;
use crate::settings::write_user_private;

pub const FILE_NAME: &str = "upload_tests.toml";

/// How long a result is good for.
pub const VALID_FOR: Duration = Duration::from_secs(7 * 24 * 3_600);
/// Clocks are corrected by a little now and then.
const CLOCK_SLACK: Duration = Duration::from_secs(120);
const KEPT: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Measured {
    pub upload_bps: u64,
    /// Seconds since 1970.
    pub at: u64,
}

impl Measured {
    #[must_use]
    pub fn now(upload_bps: u64) -> Self {
        Self {
            upload_bps,
            at: unix(SystemTime::now()),
        }
    }

    /// `None` when it is too old, from the future, or no rate that a test can return.
    #[must_use]
    pub fn age(&self, now: SystemTime) -> Option<Duration> {
        let now = unix(now);
        if self.at > now + CLOCK_SLACK.as_secs() || !(1..=HIGHEST_BPS).contains(&self.upload_bps) {
            return None;
        }
        let age = Duration::from_secs(now.saturating_sub(self.at));
        (age <= VALID_FOR).then_some(age)
    }
}

fn unix(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Entry {
    /// Salted hash of server and network path. Says nothing to whoever reads the file.
    key: String,
    version: u16,
    #[serde(flatten)]
    measured: Measured,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Results {
    salt: String,
    #[serde(default)]
    tests: Vec<Entry>,
}

impl Results {
    /// Starts empty when there is no readable file.
    #[must_use]
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|raw| toml::from_str::<Self>(&raw).ok())
            .filter(|results| results.salt.len() >= 32)
            .unwrap_or_else(|| Self {
                salt: hex::encode(mumina_crypto::random_bytes::<16>()),
                tests: Vec::new(),
            })
    }

    fn key(&self, server: &[u8; 32], endpoint: &str, route: &str) -> String {
        let mut hash = Sha256::new();
        for part in [
            self.salt.as_bytes(),
            server,
            endpoint.as_bytes(),
            route.as_bytes(),
        ] {
            hash.update((part.len() as u64).to_le_bytes());
            hash.update(part);
        }
        hex::encode(&hash.finalize()[..16])
    }

    #[must_use]
    pub fn find(
        &self,
        server: &[u8; 32],
        endpoint: &str,
        route: &str,
        now: SystemTime,
    ) -> Option<Measured> {
        let key = self.key(server, endpoint, route);
        self.tests
            .iter()
            .find(|entry| entry.key == key && entry.version == PROBE_VERSION)
            .map(|entry| entry.measured)
            .filter(|measured| measured.age(now).is_some())
    }

    /// Replace the result for this path, and drop what is no longer good.
    pub fn store(
        &mut self,
        server: &[u8; 32],
        endpoint: &str,
        route: &str,
        measured: Measured,
        now: SystemTime,
    ) {
        let key = self.key(server, endpoint, route);
        self.tests.retain(|entry| {
            entry.key != key && entry.version == PROBE_VERSION && entry.measured.age(now).is_some()
        });
        self.tests.insert(
            0,
            Entry {
                key,
                version: PROBE_VERSION,
                measured,
            },
        );
        self.tests.truncate(KEPT);
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let rendered = toml::to_string(self).map_err(std::io::Error::other)?;
        write_user_private(path, rendered.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVER: [u8; 32] = [7; 32];

    #[test]
    fn a_result_counts_for_a_week_on_the_same_way_to_the_same_server() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join(FILE_NAME);
        let now = SystemTime::now();
        let mut results = Results::load(&path);
        let measured = Measured::now(15_000_000);
        results.store(&SERVER, "host:7474", "home", measured, now);
        results.save(&path).expect("save");

        let raw = std::fs::read_to_string(&path).expect("file");
        assert!(!raw.contains("home") && !raw.contains("host"), "{raw}");
        let results = Results::load(&path);
        let find = |server: &[u8; 32], endpoint, route, at| {
            results.find(server, endpoint, route, at).is_some()
        };
        assert_eq!(
            results.find(&SERVER, "host:7474", "home", now),
            Some(measured)
        );
        assert!(!find(&[8; 32], "host:7474", "home", now));
        assert!(!find(&SERVER, "other:7474", "home", now));
        assert!(!find(&SERVER, "host:7474", "vpn", now));
        let week = VALID_FOR - Duration::from_secs(5);
        assert!(find(&SERVER, "host:7474", "home", now + week));
        let more = VALID_FOR + Duration::from_secs(5);
        assert!(!find(&SERVER, "host:7474", "home", now + more));
        // The clock was set back.
        assert!(!find(&SERVER, "host:7474", "home", now - week));
    }

    #[test]
    fn a_new_result_replaces_a_faster_old_one_and_the_file_stays_small() {
        let mut results = Results::load(Path::new("/nonexistent/upload_tests.toml"));
        let now = SystemTime::now();
        for bps in [50_000_000, 4_000_000] {
            results.store(&SERVER, "a", "home", Measured::now(bps), now);
        }
        let found = results.find(&SERVER, "a", "home", now).expect("found");
        assert_eq!(found.upload_bps, 4_000_000);
        for i in 0..40 {
            results.store(&SERVER, "a", &format!("net {i}"), Measured::now(1), now);
        }
        assert_eq!(results.tests.len(), KEPT);
    }

    #[test]
    fn made_up_and_broken_files_are_ignored() {
        let dir = tempfile::tempdir().expect("dir");
        let path = dir.path().join(FILE_NAME);
        for raw in ["not toml [", "salt = \"short\"", ""] {
            std::fs::write(&path, raw).expect("write");
            assert!(Results::load(&path).tests.is_empty());
        }
        let too_fast = Measured::now(HIGHEST_BPS + 1);
        assert_eq!(too_fast.age(SystemTime::now()), None);
        assert_eq!(Measured::now(0).age(SystemTime::now()), None);
    }
}
