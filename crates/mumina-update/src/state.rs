//! Small persistent state: when we last asked for a release, and releases that failed to start.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use semver::Version;
use serde::{Deserialize, Serialize};

use crate::{Bundle, Result, UpdateError};

const STATE_FILE: &str = "state.json";
const MAX_BAD_PER_BUNDLE: usize = 10;

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct UpdateState {
    /// Unix seconds of the last release check.
    #[serde(default)]
    pub last_check_unix: u64,
    /// Versions per bundle that were rolled back; they are not installed again.
    #[serde(default)]
    pub bad_versions: BTreeMap<String, Vec<String>>,
    /// Number of the last request of the server that was dealt with (`control::Request::id`).
    #[serde(default)]
    pub handled_request: u64,
}

impl UpdateState {
    /// Load the state, or start fresh if it is missing or unreadable.
    #[must_use]
    pub fn load(dir: &Path) -> Self {
        fs::read_to_string(dir.join(STATE_FILE))
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) -> Result<()> {
        fs::create_dir_all(dir).map_err(|e| UpdateError::io(dir, e))?;
        let path = dir.join(STATE_FILE);
        let tmp = dir.join(format!("{STATE_FILE}.tmp"));
        let json = serde_json::to_string_pretty(self).expect("state serializes");
        fs::write(&tmp, json).map_err(|e| UpdateError::io(&tmp, e))?;
        fs::rename(&tmp, &path).map_err(|e| UpdateError::io(&path, e))
    }

    #[must_use]
    pub fn is_bad(&self, bundle: Bundle, version: &Version) -> bool {
        self.bad_versions
            .get(bundle.label())
            .is_some_and(|list| list.iter().any(|v| *v == version.to_string()))
    }

    pub fn mark_bad(&mut self, bundle: Bundle, version: &Version) {
        let list = self
            .bad_versions
            .entry(bundle.label().to_owned())
            .or_default();
        let v = version.to_string();
        if !list.contains(&v) {
            list.push(v);
        }
        if list.len() > MAX_BAD_PER_BUNDLE {
            list.drain(..list.len() - MAX_BAD_PER_BUNDLE);
        }
    }
}

/// `$STATE_DIRECTORY` (set by systemd's `StateDirectory=`), else `/var/lib/mumina-update`.
#[must_use]
pub fn default_state_dir() -> PathBuf {
    std::env::var_os("STATE_DIRECTORY")
        .and_then(|dirs| {
            std::env::split_paths(&dirs)
                .next()
                .filter(|p| !p.as_os_str().is_empty())
        })
        .unwrap_or_else(|| PathBuf::from("/var/lib/mumina-update"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bad_versions_round_trip_and_cap() {
        let mut state = UpdateState::default();
        let v = Version::new(0, 6, 0);
        assert!(!state.is_bad(Bundle::Server, &v));
        state.mark_bad(Bundle::Server, &v);
        state.mark_bad(Bundle::Server, &v);
        assert!(state.is_bad(Bundle::Server, &v));
        assert!(!state.is_bad(Bundle::Bot, &v));
        for patch in 0..20 {
            state.mark_bad(Bundle::Bot, &Version::new(1, 0, patch));
        }
        assert_eq!(state.bad_versions["bot"].len(), MAX_BAD_PER_BUNDLE);
        assert!(state.is_bad(Bundle::Bot, &Version::new(1, 0, 19)));
        assert_eq!(state.bad_versions["server"].len(), 1);
    }
}
