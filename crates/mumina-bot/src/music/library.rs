//! Play history, saved playlists and the queue, stored next to the song cache in `cache.db`.
//!
//! All of them keep each song's metadata and link (not just its cache key), so they outlive cache
//! eviction: a song that was evicted is downloaded again when someone queues it.
//!
//! Like [`MusicCache`], every method is synchronous; reach them through
//! [`AsyncMusicCache`](crate::music::AsyncMusicCache), which runs them on `spawn_blocking`.

mod artist_info;
mod async_api;
mod history;
mod playlist_kinds;
mod playlists;
mod queue;
mod releases;
mod search;
#[cfg(test)]
mod test_support;

use std::time::{SystemTime, UNIX_EPOCH};

use mumina_protocol::{MusicPlaylistKind, MusicReleaseInfo};
use rusqlite::Connection;

use crate::BotError;
use crate::music::cache::{CachedTrack, MusicCache, sqlite_err};
use crate::music::playlist::TrackEntry;

pub use artist_info::{cover_key_album, picture_key_artist};
pub use playlists::clean_playlist_name;
pub use queue::{QueuedSong, StoredQueue};
pub use releases::{SavedReleases, same_artist};

/// Plays remembered in the history (older ones are dropped).
pub const MAX_HISTORY_ROWS: i64 = 5_000;
/// Saved playlists per bot, albums, EPs and singles included. They are listed in one frame.
pub const MAX_PLAYLISTS: i64 = 1_500;

pub(super) fn create_library_tables(conn: &Connection) -> Result<(), BotError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS play_history (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             canonical_key TEXT,
             source_url TEXT NOT NULL,
             title TEXT NOT NULL,
             uploader TEXT,
             duration_ms INTEGER,
             requested_by TEXT NOT NULL DEFAULT '',
             played_at_unix_ms INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS playlists (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             name TEXT NOT NULL UNIQUE COLLATE NOCASE,
             created_by TEXT NOT NULL DEFAULT '',
             created_at_unix_ms INTEGER NOT NULL,
             updated_at_unix_ms INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS playlist_items (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             playlist_id INTEGER NOT NULL REFERENCES playlists(id) ON DELETE CASCADE,
             position INTEGER NOT NULL,
             canonical_key TEXT,
             source_url TEXT NOT NULL,
             title TEXT NOT NULL,
             uploader TEXT,
             duration_ms INTEGER,
             added_by TEXT NOT NULL DEFAULT ''
         );
         CREATE INDEX IF NOT EXISTS idx_playlist_items_order
             ON playlist_items(playlist_id, position);",
    )
    .map_err(sqlite_err)?;
    playlist_kinds::migrate(conn)?;
    queue::create_tables(conn)?;
    releases::create_tables(conn)?;
    artist_info::create_tables(conn)
}

/// What the bot remembers about a song: enough to queue it again, cached or not.
#[derive(Debug, Clone, PartialEq)]
pub struct SavedSong {
    pub canonical_key: Option<String>,
    pub source_url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_ms: Option<u64>,
}

impl SavedSong {
    #[must_use]
    pub fn from_entry(entry: &TrackEntry) -> Self {
        Self {
            canonical_key: entry.canonical_key.clone(),
            source_url: entry.source_url.clone(),
            title: entry.title.clone(),
            uploader: entry.uploader.clone(),
            duration_ms: entry.duration_ms,
        }
    }

    #[must_use]
    pub fn from_cached(track: &CachedTrack) -> Self {
        Self {
            canonical_key: Some(track.canonical_key.clone()),
            source_url: track.source_url.clone(),
            title: track.title.clone(),
            uploader: track.uploader.clone(),
            duration_ms: track.duration_ms,
        }
    }

    /// Stable identity (canonical key, else the link).
    #[must_use]
    pub fn key(&self) -> String {
        self.canonical_key
            .clone()
            .unwrap_or_else(|| self.source_url.clone())
    }

    fn from_row(row: &rusqlite::Row<'_>, first: usize) -> rusqlite::Result<Self> {
        Ok(Self {
            canonical_key: row.get(first)?,
            source_url: row.get(first + 1)?,
            title: row.get(first + 2)?,
            uploader: row.get(first + 3)?,
            duration_ms: row
                .get::<_, Option<i64>>(first + 4)?
                .and_then(|v| u64::try_from(v).ok()),
        })
    }
}

/// One play in the history, with the song's cache entry if it is still saved.
#[derive(Debug, Clone, PartialEq)]
pub struct HistoryRow {
    pub id: i64,
    pub song: SavedSong,
    pub requested_by: String,
    pub played_at_unix_ms: i64,
    pub cached: Option<CachedTrack>,
}

/// One song of the library: either cached on disk or saved in a playlist (not yet cached).
#[derive(Debug, Clone, PartialEq)]
pub enum LibraryRow {
    Cached {
        track: CachedTrack,
        last_played_unix_ms: i64,
    },
    PlaylistItem {
        /// Positive row id in `playlist_items` (exposed on the wire as `-item_id`).
        item_id: i64,
        song: SavedSong,
    },
}

/// A saved playlist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaylistRow {
    pub id: i64,
    pub name: String,
    pub created_by: String,
    pub track_count: u32,
    pub total_duration_ms: u64,
    pub updated_at_unix_ms: i64,
    pub kind: MusicPlaylistKind,
    /// Whose album or discography it is.
    pub artist: Option<String>,
    /// Songs whose covers stand for the playlist.
    pub cover_keys: Vec<String>,
    /// What is known about an album.
    pub release: MusicReleaseInfo,
    /// Thumbnail key of the artist's picture, if there is one.
    pub artist_key: Option<String>,
}

/// One song of a saved playlist, with its cache entry if it is saved.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaylistItemRow {
    pub id: i64,
    pub song: SavedSong,
    pub cached: Option<CachedTrack>,
}

/// A page of the library, with totals for everything that matched.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct LibraryPage {
    pub rows: Vec<LibraryRow>,
    pub total: u32,
    pub total_bytes: u64,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_millis()).unwrap_or(i64::MAX))
}

fn to_u32(v: i64) -> u32 {
    u32::try_from(v.max(0)).unwrap_or(u32::MAX)
}

impl MusicCache {
    fn cached_for(&self, song: &SavedSong) -> Result<Option<CachedTrack>, BotError> {
        match &song.canonical_key {
            Some(key) => self.lookup_by_key(key),
            None => self.lookup_by_url(&song.source_url),
        }
    }
}
