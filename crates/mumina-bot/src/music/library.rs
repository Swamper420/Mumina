//! Play history and saved playlists, stored next to the song cache in `cache.db`.
//!
//! Both keep each song's metadata and link (not just its cache key), so they outlive cache
//! eviction: a song that was evicted is downloaded again when someone queues it.
//!
//! Like [`MusicCache`], every method is synchronous; reach them through [`AsyncMusicCache`],
//! which runs them on `spawn_blocking`.

use std::time::{SystemTime, UNIX_EPOCH};

use mumina_protocol::{MAX_PLAYLIST_NAME, MusicLibrarySort};
use rusqlite::{Connection, OptionalExtension, params};

use crate::BotError;
use crate::music::cache::{CachedTrack, MusicCache, sqlite_err};
use crate::music::downloader::AsyncMusicCache;
use crate::music::playlist::TrackEntry;

/// Plays remembered in the history (older ones are dropped).
pub const MAX_HISTORY_ROWS: i64 = 5_000;
/// Songs per saved playlist.
pub const MAX_PLAYLIST_ITEMS: usize = 1_000;
/// Saved playlists per bot.
pub const MAX_PLAYLISTS: i64 = 200;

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
    .map_err(sqlite_err)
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

/// One song of the local cache, for library listings.
#[derive(Debug, Clone, PartialEq)]
pub struct LibraryRow {
    pub track: CachedTrack,
    pub last_played_unix_ms: i64,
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

/// Trim a playlist name and check it.
pub fn clean_playlist_name(raw: &str) -> Result<String, BotError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(BotError::Rejected("give the playlist a name".into()));
    }
    if name.chars().count() > MAX_PLAYLIST_NAME {
        return Err(BotError::Rejected(format!(
            "playlist names are at most {MAX_PLAYLIST_NAME} characters"
        )));
    }
    if name.chars().any(char::is_control) {
        return Err(BotError::Rejected(
            "playlist names cannot contain control characters".into(),
        ));
    }
    Ok(name.to_string())
}

/// `LIKE` pattern matching `query` anywhere, with `%`, `_` and `\` taken literally.
fn like_pattern(query: &str) -> String {
    let mut out = String::with_capacity(query.len() + 2);
    out.push('%');
    for c in query.to_lowercase().chars() {
        if matches!(c, '%' | '_' | '\\') {
            out.push('\\');
        }
        out.push(c);
    }
    out.push('%');
    out
}

fn to_u32(v: i64) -> u32 {
    u32::try_from(v.max(0)).unwrap_or(u32::MAX)
}

const LIBRARY_COLUMNS: &str = "id, canonical_key, source_url, title, uploader, duration_ms,
     file_name, file_size_bytes, play_count, thumb_file_name, gain_db, last_played_at_unix";
const LIBRARY_FILTER: &str = "(?1 = '' OR lower(title) LIKE ?1 ESCAPE '\\'
     OR lower(COALESCE(uploader, '')) LIKE ?1 ESCAPE '\\'
     OR lower(source_url) LIKE ?1 ESCAPE '\\')";

impl MusicCache {
    // ---- history ----------------------------------------------------------------------------

    /// Remember that `song` started playing now.
    pub fn record_history(&self, song: &SavedSong, requested_by: &str) -> Result<(), BotError> {
        self.conn
            .execute(
                "INSERT INTO play_history (
                     canonical_key, source_url, title, uploader, duration_ms, requested_by,
                     played_at_unix_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    song.canonical_key,
                    song.source_url,
                    song.title,
                    song.uploader,
                    song.duration_ms.and_then(|d| i64::try_from(d).ok()),
                    requested_by,
                    now_ms(),
                ],
            )
            .map_err(sqlite_err)?;
        self.conn
            .execute(
                "DELETE FROM play_history WHERE id <= (
                     SELECT id FROM play_history ORDER BY id DESC LIMIT 1 OFFSET ?1
                 )",
                params![MAX_HISTORY_ROWS],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// Plays newest first, and how many there are.
    pub fn history_page(
        &self,
        offset: u32,
        limit: u16,
    ) -> Result<(Vec<HistoryRow>, u32), BotError> {
        let total: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM play_history", [], |r| r.get(0))
            .map_err(sqlite_err)?;
        let rows = self.query_history(
            "SELECT id, canonical_key, source_url, title, uploader, duration_ms, requested_by,
                    played_at_unix_ms
             FROM play_history ORDER BY id DESC LIMIT ?1 OFFSET ?2",
            params![i64::from(limit.max(1)), i64::from(offset)],
        )?;
        Ok((rows, to_u32(total)))
    }

    pub fn history_entry(&self, id: i64) -> Result<Option<HistoryRow>, BotError> {
        Ok(self
            .query_history(
                "SELECT id, canonical_key, source_url, title, uploader, duration_ms, requested_by,
                        played_at_unix_ms
                 FROM play_history WHERE id = ?1",
                params![id],
            )?
            .pop())
    }

    fn query_history(
        &self,
        sql: &str,
        args: impl rusqlite::Params,
    ) -> Result<Vec<HistoryRow>, BotError> {
        let raw: Vec<(i64, SavedSong, String, i64)> = {
            let mut stmt = self.conn.prepare(sql).map_err(sqlite_err)?;
            stmt.query_map(args, |r| {
                Ok((r.get(0)?, SavedSong::from_row(r, 1)?, r.get(6)?, r.get(7)?))
            })
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .collect()
        };
        raw.into_iter()
            .map(|(id, song, requested_by, played_at_unix_ms)| {
                let cached = self.cached_for(&song)?;
                Ok(HistoryRow {
                    id,
                    song,
                    requested_by,
                    played_at_unix_ms,
                    cached,
                })
            })
            .collect()
    }

    fn cached_for(&self, song: &SavedSong) -> Result<Option<CachedTrack>, BotError> {
        match &song.canonical_key {
            Some(key) => self.lookup_by_key(key),
            None => self.lookup_by_url(&song.source_url),
        }
    }

    // ---- library ----------------------------------------------------------------------------

    /// One page of saved songs matching `query` (title, artist or link), in `sort` order.
    pub fn library_page(
        &self,
        query: &str,
        sort: MusicLibrarySort,
        offset: u32,
        limit: u16,
    ) -> Result<LibraryPage, BotError> {
        let query = query.trim();
        let pattern = if query.is_empty() {
            String::new()
        } else {
            like_pattern(query)
        };
        let (total, total_bytes): (i64, i64) = self
            .conn
            .query_row(
                &format!(
                    "SELECT COUNT(*), COALESCE(SUM(file_size_bytes), 0) FROM tracks
                     WHERE {LIBRARY_FILTER}"
                ),
                params![pattern],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .map_err(sqlite_err)?;
        let order = match sort {
            MusicLibrarySort::Recent => "last_played_at_unix DESC, id DESC",
            MusicLibrarySort::MostPlayed => "play_count DESC, last_played_at_unix DESC, id DESC",
            MusicLibrarySort::Title => "title COLLATE NOCASE ASC, id ASC",
            MusicLibrarySort::Added => "added_at_unix DESC, id DESC",
        };
        let found: Vec<(CachedTrack, i64)> = {
            let mut stmt = self
                .conn
                .prepare(&format!(
                    "SELECT {LIBRARY_COLUMNS} FROM tracks WHERE {LIBRARY_FILTER}
                     ORDER BY {order} LIMIT ?2 OFFSET ?3"
                ))
                .map_err(sqlite_err)?;
            stmt.query_map(
                params![pattern, i64::from(limit.max(1)), i64::from(offset)],
                |r| Ok((self.row_to_track(r)?, r.get::<_, i64>(11)?)),
            )
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .collect()
        };
        let mut rows = Vec::with_capacity(found.len());
        for (track, last_played_unix) in found {
            if let Some(track) = self.verify_or_prune(Some(track))? {
                rows.push(LibraryRow {
                    track,
                    last_played_unix_ms: last_played_unix.saturating_mul(1000),
                });
            }
        }
        Ok(LibraryPage {
            rows,
            total: to_u32(total),
            total_bytes: u64::try_from(total_bytes).unwrap_or(0),
        })
    }

    // ---- playlists --------------------------------------------------------------------------

    pub fn list_playlists(&self) -> Result<Vec<PlaylistRow>, BotError> {
        self.query_playlists("1 = 1", params![])
    }

    pub fn playlist(&self, id: i64) -> Result<Option<PlaylistRow>, BotError> {
        Ok(self.query_playlists("p.id = ?1", params![id])?.pop())
    }

    fn query_playlists(
        &self,
        filter: &str,
        args: impl rusqlite::Params,
    ) -> Result<Vec<PlaylistRow>, BotError> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT p.id, p.name, p.created_by, p.updated_at_unix_ms,
                        COUNT(i.id), COALESCE(SUM(i.duration_ms), 0)
                 FROM playlists p LEFT JOIN playlist_items i ON i.playlist_id = p.id
                 WHERE {filter}
                 GROUP BY p.id ORDER BY p.name COLLATE NOCASE"
            ))
            .map_err(sqlite_err)?;
        let rows = stmt
            .query_map(args, |r| {
                Ok(PlaylistRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_by: r.get(2)?,
                    updated_at_unix_ms: r.get(3)?,
                    track_count: to_u32(r.get(4)?),
                    total_duration_ms: u64::try_from(r.get::<_, i64>(5)?).unwrap_or(0),
                })
            })
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    fn require_playlist(&self, id: i64) -> Result<PlaylistRow, BotError> {
        self.playlist(id)?
            .ok_or_else(|| BotError::Rejected("that playlist no longer exists".into()))
    }

    fn name_taken(&self, name: &str, except: Option<i64>) -> Result<bool, BotError> {
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM playlists WHERE name = ?1 COLLATE NOCASE",
                params![name],
                |r| r.get(0),
            )
            .optional()
            .map_err(sqlite_err)?;
        Ok(found.is_some_and(|id| Some(id) != except))
    }

    /// Create an empty playlist; returns its id.
    pub fn create_playlist(&self, name: &str, created_by: &str) -> Result<i64, BotError> {
        let name = clean_playlist_name(name)?;
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0))
            .map_err(sqlite_err)?;
        if count >= MAX_PLAYLISTS {
            return Err(BotError::Rejected(format!(
                "the bot already keeps {MAX_PLAYLISTS} playlists; delete one first"
            )));
        }
        if self.name_taken(&name, None)? {
            return Err(BotError::Rejected(format!(
                "a playlist named \"{name}\" already exists"
            )));
        }
        let now = now_ms();
        self.conn
            .execute(
                "INSERT INTO playlists (name, created_by, created_at_unix_ms, updated_at_unix_ms)
                 VALUES (?1, ?2, ?3, ?3)",
                params![name, created_by, now],
            )
            .map_err(sqlite_err)?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<(), BotError> {
        let name = clean_playlist_name(name)?;
        self.require_playlist(id)?;
        if self.name_taken(&name, Some(id))? {
            return Err(BotError::Rejected(format!(
                "a playlist named \"{name}\" already exists"
            )));
        }
        self.conn
            .execute(
                "UPDATE playlists SET name = ?1, updated_at_unix_ms = ?2 WHERE id = ?3",
                params![name, now_ms(), id],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// Delete a playlist and its songs; returns its name.
    pub fn delete_playlist(&self, id: i64) -> Result<String, BotError> {
        let row = self.require_playlist(id)?;
        self.conn
            .execute(
                "DELETE FROM playlist_items WHERE playlist_id = ?1",
                params![id],
            )
            .map_err(sqlite_err)?;
        self.conn
            .execute("DELETE FROM playlists WHERE id = ?1", params![id])
            .map_err(sqlite_err)?;
        Ok(row.name)
    }

    pub fn playlist_items(&self, id: i64) -> Result<Vec<PlaylistItemRow>, BotError> {
        self.query_items(
            "SELECT id, canonical_key, source_url, title, uploader, duration_ms
             FROM playlist_items WHERE playlist_id = ?1 ORDER BY position, id",
            params![id],
        )
    }

    pub fn playlist_item(
        &self,
        playlist_id: i64,
        item_id: i64,
    ) -> Result<Option<PlaylistItemRow>, BotError> {
        Ok(self
            .query_items(
                "SELECT id, canonical_key, source_url, title, uploader, duration_ms
                 FROM playlist_items WHERE playlist_id = ?1 AND id = ?2",
                params![playlist_id, item_id],
            )?
            .pop())
    }

    fn query_items(
        &self,
        sql: &str,
        args: impl rusqlite::Params,
    ) -> Result<Vec<PlaylistItemRow>, BotError> {
        let raw: Vec<(i64, SavedSong)> = {
            let mut stmt = self.conn.prepare(sql).map_err(sqlite_err)?;
            stmt.query_map(args, |r| Ok((r.get(0)?, SavedSong::from_row(r, 1)?)))
                .map_err(sqlite_err)?
                .filter_map(Result::ok)
                .collect()
        };
        raw.into_iter()
            .map(|(id, song)| {
                let cached = self.cached_for(&song)?;
                Ok(PlaylistItemRow { id, song, cached })
            })
            .collect()
    }

    /// Append `songs` to a playlist; returns how many were added.
    pub fn add_playlist_items(
        &self,
        id: i64,
        songs: &[SavedSong],
        added_by: &str,
    ) -> Result<usize, BotError> {
        let row = self.require_playlist(id)?;
        let have = row.track_count as usize;
        if have + songs.len() > MAX_PLAYLIST_ITEMS {
            return Err(BotError::Rejected(format!(
                "\"{}\" would exceed {MAX_PLAYLIST_ITEMS} songs",
                row.name
            )));
        }
        let tx = self.conn.unchecked_transaction().map_err(sqlite_err)?;
        let mut position: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM playlist_items WHERE playlist_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(sqlite_err)?;
        for song in songs {
            position += 1;
            tx.execute(
                "INSERT INTO playlist_items (
                     playlist_id, position, canonical_key, source_url, title, uploader,
                     duration_ms, added_by
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    position,
                    song.canonical_key,
                    song.source_url,
                    song.title,
                    song.uploader,
                    song.duration_ms.and_then(|d| i64::try_from(d).ok()),
                    added_by,
                ],
            )
            .map_err(sqlite_err)?;
        }
        tx.execute(
            "UPDATE playlists SET updated_at_unix_ms = ?1 WHERE id = ?2",
            params![now_ms(), id],
        )
        .map_err(sqlite_err)?;
        tx.commit().map_err(sqlite_err)?;
        Ok(songs.len())
    }

    /// Remove one song from a playlist; returns its title.
    pub fn remove_playlist_item(&self, playlist_id: i64, item_id: i64) -> Result<String, BotError> {
        let item = self
            .playlist_item(playlist_id, item_id)?
            .ok_or_else(|| BotError::Rejected("that song is no longer in the playlist".into()))?;
        self.conn
            .execute(
                "DELETE FROM playlist_items WHERE playlist_id = ?1 AND id = ?2",
                params![playlist_id, item_id],
            )
            .map_err(sqlite_err)?;
        self.conn
            .execute(
                "UPDATE playlists SET updated_at_unix_ms = ?1 WHERE id = ?2",
                params![now_ms(), playlist_id],
            )
            .map_err(sqlite_err)?;
        Ok(item.song.title)
    }
}

impl AsyncMusicCache {
    pub async fn record_history(
        &self,
        song: SavedSong,
        requested_by: String,
    ) -> Result<(), BotError> {
        self.run(move |c| c.record_history(&song, &requested_by))
            .await
    }

    pub async fn history_page(
        &self,
        offset: u32,
        limit: u16,
    ) -> Result<(Vec<HistoryRow>, u32), BotError> {
        self.run(move |c| c.history_page(offset, limit)).await
    }

    pub async fn history_entry(&self, id: i64) -> Result<Option<HistoryRow>, BotError> {
        self.run(move |c| c.history_entry(id)).await
    }

    pub async fn library_page(
        &self,
        query: String,
        sort: MusicLibrarySort,
        offset: u32,
        limit: u16,
    ) -> Result<LibraryPage, BotError> {
        self.run(move |c| c.library_page(&query, sort, offset, limit))
            .await
    }

    pub async fn list_playlists(&self) -> Result<Vec<PlaylistRow>, BotError> {
        self.run(MusicCache::list_playlists).await
    }

    pub async fn playlist(&self, id: i64) -> Result<Option<PlaylistRow>, BotError> {
        self.run(move |c| c.playlist(id)).await
    }

    pub async fn create_playlist(&self, name: String, created_by: String) -> Result<i64, BotError> {
        self.run(move |c| c.create_playlist(&name, &created_by))
            .await
    }

    pub async fn rename_playlist(&self, id: i64, name: String) -> Result<(), BotError> {
        self.run(move |c| c.rename_playlist(id, &name)).await
    }

    pub async fn delete_playlist(&self, id: i64) -> Result<String, BotError> {
        self.run(move |c| c.delete_playlist(id)).await
    }

    pub async fn playlist_items(&self, id: i64) -> Result<Vec<PlaylistItemRow>, BotError> {
        self.run(move |c| c.playlist_items(id)).await
    }

    pub async fn playlist_item(
        &self,
        playlist_id: i64,
        item_id: i64,
    ) -> Result<Option<PlaylistItemRow>, BotError> {
        self.run(move |c| c.playlist_item(playlist_id, item_id))
            .await
    }

    pub async fn add_playlist_items(
        &self,
        id: i64,
        songs: Vec<SavedSong>,
        added_by: String,
    ) -> Result<usize, BotError> {
        self.run(move |c| c.add_playlist_items(id, &songs, &added_by))
            .await
    }

    pub async fn remove_playlist_item(
        &self,
        playlist_id: i64,
        item_id: i64,
    ) -> Result<String, BotError> {
        self.run(move |c| c.remove_playlist_item(playlist_id, item_id))
            .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn song(n: u32) -> SavedSong {
        SavedSong {
            canonical_key: Some(format!("youtube:song{n}")),
            source_url: format!("https://youtu.be/song{n}"),
            title: format!("Song {n}"),
            uploader: Some("Artist".into()),
            duration_ms: Some(60_000),
        }
    }

    /// A fresh cache in its own temp folder, removed when dropped.
    struct TempCache(std::path::PathBuf);

    impl Drop for TempCache {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn open(tag: &str) -> (TempCache, MusicCache) {
        let dir =
            std::env::temp_dir().join(format!("mumina-music-library-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = MusicCache::open(&dir, None).expect("open cache");
        (TempCache(dir), cache)
    }

    #[test]
    fn history_is_newest_first_and_bounded() {
        let (_dir, cache) = open("history");
        for n in 0..3 {
            cache.record_history(&song(n), "Alice").expect("record");
        }
        let (rows, total) = cache.history_page(0, 2).expect("page");
        assert_eq!(total, 3);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].song.title, "Song 2");
        assert_eq!(rows[0].requested_by, "Alice");
        assert!(rows[0].cached.is_none(), "never downloaded");
        let (older, _) = cache.history_page(2, 50).expect("page 2");
        assert_eq!(older[0].song.title, "Song 0");
        let one = cache
            .history_entry(older[0].id)
            .expect("entry")
            .expect("some");
        assert_eq!(one.song, song(0));
    }

    #[test]
    fn playlists_round_trip_with_unique_names() {
        let (_dir, cache) = open("playlists");
        let id = cache
            .create_playlist("  Road Trip ", "Alice")
            .expect("create");
        assert!(matches!(
            cache.create_playlist("road trip", "Bob"),
            Err(BotError::Rejected(_))
        ));
        assert!(matches!(
            cache.create_playlist("   ", "Bob"),
            Err(BotError::Rejected(_))
        ));
        assert_eq!(
            cache
                .add_playlist_items(id, &[song(1), song(2), song(3)], "Alice")
                .expect("add"),
            3
        );
        let lists = cache.list_playlists().expect("list");
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].name, "Road Trip");
        assert_eq!(lists[0].track_count, 3);
        assert_eq!(lists[0].total_duration_ms, 180_000);

        let items = cache.playlist_items(id).expect("items");
        let titles: Vec<&str> = items.iter().map(|i| i.song.title.as_str()).collect();
        assert_eq!(titles, ["Song 1", "Song 2", "Song 3"]);
        assert_eq!(
            cache.remove_playlist_item(id, items[1].id).expect("remove"),
            "Song 2"
        );
        assert_eq!(cache.playlist_items(id).expect("items").len(), 2);

        let other = cache.create_playlist("Chill", "Bob").expect("create 2");
        assert!(matches!(
            cache.rename_playlist(other, "ROAD TRIP"),
            Err(BotError::Rejected(_))
        ));
        cache.rename_playlist(other, "Chill Beats").expect("rename");
        assert_eq!(cache.delete_playlist(id).expect("delete"), "Road Trip");
        assert!(cache.playlist(id).expect("lookup").is_none());
        assert!(cache.playlist_items(id).expect("items").is_empty());
        assert_eq!(cache.list_playlists().expect("list")[0].name, "Chill Beats");
    }

    #[test]
    fn library_filter_treats_wildcards_literally() {
        assert_eq!(like_pattern("100%_A"), "%100\\%\\_a%");
        let (_dir, cache) = open("library");
        let page = cache
            .library_page("50%", MusicLibrarySort::Title, 0, 10)
            .expect("page");
        assert_eq!(page.total, 0);
        assert!(page.rows.is_empty());
    }
}
