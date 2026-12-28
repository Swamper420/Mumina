//! Fixtures shared by the library tests.

use super::SavedSong;
use crate::music::cache::MusicCache;

pub(super) fn song(n: u32) -> SavedSong {
    SavedSong {
        canonical_key: Some(format!("youtube:song{n}")),
        source_url: format!("https://youtu.be/song{n}"),
        title: format!("Song {n}"),
        uploader: Some("Artist".into()),
        duration_ms: Some(60_000),
    }
}

/// A fresh cache in its own temp folder, removed when dropped.
pub(super) struct TempCache(std::path::PathBuf);

impl Drop for TempCache {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub(super) fn open(tag: &str) -> (TempCache, MusicCache) {
    let dir =
        std::env::temp_dir().join(format!("mumina-music-library-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cache = MusicCache::open(&dir, None).expect("open cache");
    (TempCache(dir), cache)
}
