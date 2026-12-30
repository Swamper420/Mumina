//! Folders for files on their way to the server: edited videos and copies without hidden data.
//! They can be as large as a film, so they go to the app's cache and not to `/tmp`, which many
//! Linux systems keep in memory.

use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, SystemTime};

use directories::ProjectDirs;
use tempfile::TempDir;

/// Left behind by a crash. Nothing that is still being sent is this old.
const STALE: Duration = Duration::from_secs(7 * 24 * 3600);

/// A new folder that disappears when it is dropped.
pub(crate) fn folder() -> io::Result<TempDir> {
    static SWEEP: Once = Once::new();
    let base = base();
    SWEEP.call_once(|| sweep(&base, SystemTime::now()));
    fs::create_dir_all(&base)
        .and_then(|()| TempDir::new_in(&base))
        .or_else(|_| TempDir::new())
}

fn base() -> PathBuf {
    // Android has only one place for this, and the app points the temp folder at it.
    let cache = ProjectDirs::from("org", "mumina", "Mumina")
        .filter(|_| cfg!(not(target_os = "android")))
        .map(|dirs| dirs.cache_dir().to_path_buf());
    cache.unwrap_or_else(std::env::temp_dir).join("outgoing")
}

fn sweep(base: &Path, now: SystemTime) {
    let Ok(entries) = fs::read_dir(base) else {
        return;
    };
    for entry in entries.flatten() {
        let old = entry
            .metadata()
            .and_then(|m| m.modified())
            .is_ok_and(|at| now.duration_since(at).is_ok_and(|age| age > STALE));
        if old && let Err(e) = fs::remove_dir_all(entry.path()) {
            tracing::debug!("could not remove an old temporary folder: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_old_leftovers_are_swept() {
        let base = tempfile::tempdir().unwrap();
        let left = base.path().join("a");
        fs::create_dir(&left).unwrap();
        fs::write(left.join("clip.mp4"), b"x").unwrap();
        sweep(base.path(), SystemTime::now());
        assert!(left.exists());
        sweep(base.path(), SystemTime::now() + STALE + STALE);
        assert!(!left.exists());
    }

    #[test]
    fn folders_go_away() {
        let folder = folder().unwrap();
        let path = folder.path().to_owned();
        assert!(path.is_dir());
        drop(folder);
        assert!(!path.exists());
    }
}
