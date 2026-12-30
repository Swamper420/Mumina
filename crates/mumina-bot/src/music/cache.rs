//! Persistent local song cache (`cache.db` + `tracks/` folder) for `mumina-music-bot`.
//!
//! Songs downloaded once are indexed by canonical media key (e.g. `youtube:dQw4w9WgXcQ`) and by
//! normalized request URL so repeat requests play straight from local disk without hitting the
//! network or invoking `yt-dlp`.
//!
//! All methods are synchronous SQLite / filesystem operations; call them from
//! `tokio::task::spawn_blocking`.

use std::cell::Cell;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};

use crate::BotError;
use crate::music::thumb::normalize_thumbnail_512;

/// One song stored in the local music cache.
#[derive(Debug, Clone, PartialEq)]
pub struct CachedTrack {
    pub id: i64,
    pub canonical_key: String,
    pub source_url: String,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_ms: Option<u64>,
    pub file_path: PathBuf,
    pub file_size_bytes: u64,
    pub play_count: u64,
    /// Path to the locally cached 512px JPEG thumbnail, if available.
    pub thumb_path: Option<PathBuf>,
    /// Measured loudness normalization offset in dB (toward -14 dBFS, peak-protected).
    pub gain_db: Option<f32>,
}

/// Metadata supplied when saving a newly downloaded file into the cache.
#[derive(Debug, Clone)]
pub struct NewCachedTrack {
    pub canonical_key: String,
    pub source_url: String,
    pub requested_url: Option<String>,
    pub title: String,
    pub uploader: Option<String>,
    pub duration_ms: Option<u64>,
    pub gain_db: Option<f32>,
}

/// Summary of the local cache footprint.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct CacheStats {
    pub track_count: u64,
    pub total_bytes: u64,
    /// The configured size limit (`--max-cache-mb`), if any.
    pub limit_bytes: Option<u64>,
}

/// SQLite-indexed local song store.
pub struct MusicCache {
    root_dir: PathBuf,
    tracks_dir: PathBuf,
    thumbs_dir: PathBuf,
    pub(super) previews_dir: PathBuf,
    pub(super) tmp_dir: PathBuf,
    max_cache_bytes: Cell<Option<u64>>,
    pub(super) conn: Connection,
}

impl MusicCache {
    /// Open (or initialize) the cache database and folders under `root_dir`.
    pub fn open(root_dir: &Path, max_cache_bytes: Option<u64>) -> Result<Self, BotError> {
        let tracks_dir = root_dir.join("tracks");
        let thumbs_dir = root_dir.join("thumbs");
        let previews_dir = root_dir.join(crate::music::preview_cache::PREVIEWS_DIR_NAME);
        let tmp_dir = root_dir.join("tmp");
        fs::create_dir_all(&tracks_dir)?;
        fs::create_dir_all(&thumbs_dir)?;
        fs::create_dir_all(&previews_dir)?;
        fs::create_dir_all(&tmp_dir)?;

        // Clean up any abandoned partial downloads from a prior crash.
        if let Ok(entries) = fs::read_dir(&tmp_dir) {
            for entry in entries.flatten() {
                let _ = fs::remove_file(entry.path());
            }
        }

        let db_path = root_dir.join("cache.db");
        let conn = Connection::open(&db_path).map_err(sqlite_err)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;
             PRAGMA busy_timeout = 5000;
             PRAGMA temp_store = MEMORY;
             PRAGMA cache_size = -16000;
             PRAGMA mmap_size = 67108864;
             CREATE TABLE IF NOT EXISTS tracks (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 canonical_key TEXT NOT NULL UNIQUE,
                 source_url TEXT NOT NULL,
                 title TEXT NOT NULL,
                 uploader TEXT,
                 duration_ms INTEGER,
                 file_name TEXT NOT NULL,
                 file_size_bytes INTEGER NOT NULL,
                 added_at_unix INTEGER NOT NULL,
                 last_played_at_unix INTEGER NOT NULL,
                 play_count INTEGER NOT NULL DEFAULT 0,
                 thumb_file_name TEXT,
                 gain_db REAL
             );
             CREATE TABLE IF NOT EXISTS url_aliases (
                 normalized_url TEXT PRIMARY KEY,
                 canonical_key TEXT NOT NULL
                     REFERENCES tracks(canonical_key) ON DELETE CASCADE
             );
             CREATE TABLE IF NOT EXISTS bot_state (
                 key TEXT PRIMARY KEY,
                 value TEXT NOT NULL
             );
             CREATE INDEX IF NOT EXISTS idx_tracks_last_played
                 ON tracks(last_played_at_unix ASC);",
        )
        .map_err(sqlite_err)?;

        migrate_tracks_columns(&conn)?;
        crate::music::library::create_library_tables(&conn)?;
        crate::music::preview_cache::create_table(&conn)?;

        Ok(Self {
            root_dir: root_dir.to_path_buf(),
            tracks_dir,
            thumbs_dir,
            previews_dir,
            tmp_dir,
            max_cache_bytes: Cell::new(max_cache_bytes.filter(|&b| b > 0)),
            conn,
        })
    }

    #[must_use]
    pub fn root_dir(&self) -> &Path {
        &self.root_dir
    }

    #[must_use]
    pub fn tmp_dir(&self) -> &Path {
        &self.tmp_dir
    }

    /// Look up a cached track directly from a user-supplied URL (offline, <1 ms).
    ///
    /// Checks both offline canonical ID extraction (e.g. YouTube video IDs across `youtu.be`,
    /// `youtube.com/watch`, `music.youtube.com`, `shorts`) and exact normalized URL aliases.
    pub fn lookup_by_url(&self, url: &str) -> Result<Option<CachedTrack>, BotError> {
        if let Some(key) = extract_canonical_key_from_url(url)
            && let Some(track) = self.lookup_by_key(&key)?
        {
            return Ok(Some(track));
        }
        let norm = normalize_url(url);
        let mapped: Option<String> = self
            .conn
            .query_row(
                "SELECT canonical_key FROM url_aliases WHERE normalized_url = ?1",
                params![norm],
                |row| row.get(0),
            )
            .optional()
            .map_err(sqlite_err)?;
        if let Some(key) = mapped {
            return self.lookup_by_key(&key);
        }
        Ok(None)
    }

    /// Look up a cached track by its canonical key (e.g. `youtube:dQw4w9WgXcQ`).
    /// Auto-prunes stale rows whose local file was deleted externally.
    pub fn lookup_by_key(&self, canonical_key: &str) -> Result<Option<CachedTrack>, BotError> {
        let row = self
            .conn
            .query_row(
                "SELECT id, canonical_key, source_url, title, uploader, duration_ms,
                        file_name, file_size_bytes, play_count, thumb_file_name, gain_db
                 FROM tracks WHERE canonical_key = ?1",
                params![canonical_key],
                |r| self.row_to_track(r),
            )
            .optional()
            .map_err(sqlite_err)?;
        self.verify_or_prune(row)
    }

    /// Look up a cached track by its numeric local cache ID.
    pub fn lookup_by_id(&self, id: i64) -> Result<Option<CachedTrack>, BotError> {
        let row = self
            .conn
            .query_row(
                "SELECT id, canonical_key, source_url, title, uploader, duration_ms,
                        file_name, file_size_bytes, play_count, thumb_file_name, gain_db
                 FROM tracks WHERE id = ?1",
                params![id],
                |r| self.row_to_track(r),
            )
            .optional()
            .map_err(sqlite_err)?;
        self.verify_or_prune(row)
    }

    /// Move a completed download from `tmp_path` into the permanent `tracks/` directory,
    /// optionally scale and save its 512px JPEG thumbnail into `thumbs/`, index everything in
    /// SQLite, record URL aliases, and enforce `max_cache_bytes` (if configured).
    pub fn store_downloaded(
        &self,
        meta: &NewCachedTrack,
        tmp_path: &Path,
        thumb_tmp_path: Option<&Path>,
        protected_keys: &[String],
    ) -> Result<CachedTrack, BotError> {
        if !tmp_path.is_file() {
            return Err(BotError::Audio(format!(
                "downloaded file missing: {}",
                tmp_path.display()
            )));
        }
        let ext = tmp_path
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| {
                e.chars()
                    .filter(char::is_ascii_alphanumeric)
                    .take(8)
                    .collect::<String>()
                    .to_ascii_lowercase()
            })
            .filter(|e| !e.is_empty())
            .unwrap_or_else(|| "audio".to_string());

        let stem = safe_file_stem(&meta.canonical_key);
        let file_name = format!("{stem}.{ext}");
        let dest = self.tracks_dir.join(&file_name);

        // Remove any previous file with a different extension for this canonical key.
        if let Some(old_name) = self
            .conn
            .query_row(
                "SELECT file_name FROM tracks WHERE canonical_key = ?1",
                params![meta.canonical_key],
                |r| r.get::<_, String>(0),
            )
            .optional()
            .map_err(sqlite_err)?
            && old_name != file_name
        {
            let _ = fs::remove_file(self.tracks_dir.join(old_name));
        }

        move_file(tmp_path, &dest)?;
        let size = fs::metadata(&dest)?.len();
        let now = unix_now();

        let thumb_file_name = self.save_thumbnail_from_tmp(&stem, thumb_tmp_path);

        self.conn
            .execute(
                "INSERT INTO tracks (
                     canonical_key, source_url, title, uploader, duration_ms,
                     file_name, file_size_bytes, added_at_unix, last_played_at_unix, play_count,
                     thumb_file_name, gain_db
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?8, 0, ?9, ?10)
                 ON CONFLICT(canonical_key) DO UPDATE SET
                     source_url = excluded.source_url,
                     title = excluded.title,
                     uploader = COALESCE(excluded.uploader, tracks.uploader),
                     duration_ms = COALESCE(excluded.duration_ms, tracks.duration_ms),
                     file_name = excluded.file_name,
                     file_size_bytes = excluded.file_size_bytes,
                     last_played_at_unix = excluded.last_played_at_unix,
                     thumb_file_name = COALESCE(excluded.thumb_file_name, tracks.thumb_file_name),
                     gain_db = COALESCE(excluded.gain_db, tracks.gain_db)",
                params![
                    meta.canonical_key,
                    meta.source_url,
                    meta.title,
                    meta.uploader,
                    meta.duration_ms.map(|d| d as i64),
                    file_name,
                    size as i64,
                    now,
                    thumb_file_name,
                    meta.gain_db.map(f64::from),
                ],
            )
            .map_err(sqlite_err)?;

        self.record_url_alias(&meta.source_url, &meta.canonical_key)?;
        if let Some(req) = &meta.requested_url {
            self.record_url_alias(req, &meta.canonical_key)?;
        }

        if let Some(limit) = self.max_cache_bytes.get() {
            let mut keep: HashSet<&str> = protected_keys.iter().map(String::as_str).collect();
            keep.insert(meta.canonical_key.as_str());
            self.evict_lru_to_limit(limit, &keep)?;
        }

        self.lookup_by_key(&meta.canonical_key)?
            .ok_or_else(|| BotError::Audio("cached track vanished right after storing".into()))
    }

    /// Backfill loudness normalization gain and/or a 512px thumbnail on an already-cached track.
    pub fn update_track_enrichment(
        &self,
        canonical_key: &str,
        thumb_tmp_path: Option<&Path>,
        gain_db: Option<f32>,
    ) -> Result<Option<CachedTrack>, BotError> {
        let stem = safe_file_stem(canonical_key);
        let thumb_file_name = self.save_thumbnail_from_tmp(&stem, thumb_tmp_path);
        self.conn
            .execute(
                "UPDATE tracks
                 SET thumb_file_name = COALESCE(?1, thumb_file_name),
                     gain_db = COALESCE(?2, gain_db)
                 WHERE canonical_key = ?3",
                params![thumb_file_name, gain_db.map(f64::from), canonical_key],
            )
            .map_err(sqlite_err)?;
        self.lookup_by_key(canonical_key)
    }

    fn save_thumbnail_from_tmp(&self, stem: &str, tmp: Option<&Path>) -> Option<String> {
        let src = tmp?;
        if !src.is_file() {
            return None;
        }
        let thumb_name = format!("{stem}.jpg");
        let dst = self.thumbs_dir.join(&thumb_name);
        let ok = normalize_thumbnail_512(src, &dst).unwrap_or(false);
        let _ = fs::remove_file(src);
        ok.then_some(thumb_name)
    }

    /// Associate an additional request URL with an already-cached `canonical_key`.
    pub fn record_url_alias(&self, url: &str, canonical_key: &str) -> Result<(), BotError> {
        let norm = normalize_url(url);
        if norm.is_empty() {
            return Ok(());
        }
        self.conn
            .execute(
                "INSERT OR REPLACE INTO url_aliases (normalized_url, canonical_key)
                 VALUES (?1, ?2)",
                params![norm, canonical_key],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// Mark a track as played right now (updates LRU ordering and play count).
    pub fn record_play(&self, canonical_key: &str) -> Result<(), BotError> {
        self.conn
            .execute(
                "UPDATE tracks
                 SET last_played_at_unix = ?1, play_count = play_count + 1
                 WHERE canonical_key = ?2",
                params![unix_now(), canonical_key],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// List or search saved tracks (most recently played first).
    pub fn search(&self, query: Option<&str>, limit: usize) -> Result<Vec<CachedTrack>, BotError> {
        let limit = i64::try_from(limit.max(1)).unwrap_or(50);
        let mut results = Vec::new();
        let rows: Vec<CachedTrack> = match query.map(str::trim).filter(|q| !q.is_empty()) {
            Some(q) => {
                let pattern = format!("%{}%", q.to_lowercase());
                let mut stmt = self
                    .conn
                    .prepare(
                        "SELECT id, canonical_key, source_url, title, uploader, duration_ms,
                                file_name, file_size_bytes, play_count, thumb_file_name, gain_db
                         FROM tracks
                         WHERE lower(title) LIKE ?1
                            OR lower(COALESCE(uploader, '')) LIKE ?1
                            OR lower(source_url) LIKE ?1
                         ORDER BY last_played_at_unix DESC, id DESC
                         LIMIT ?2",
                    )
                    .map_err(sqlite_err)?;
                let iter = stmt
                    .query_map(params![pattern, limit], |r| self.row_to_track(r))
                    .map_err(sqlite_err)?;
                iter.filter_map(Result::ok).collect()
            }
            None => {
                let mut stmt = self
                    .conn
                    .prepare(
                        "SELECT id, canonical_key, source_url, title, uploader, duration_ms,
                                file_name, file_size_bytes, play_count, thumb_file_name, gain_db
                         FROM tracks
                         ORDER BY last_played_at_unix DESC, id DESC
                         LIMIT ?1",
                    )
                    .map_err(sqlite_err)?;
                let iter = stmt
                    .query_map(params![limit], |r| self.row_to_track(r))
                    .map_err(sqlite_err)?;
                iter.filter_map(Result::ok).collect()
            }
        };
        for track in rows {
            if let Some(valid) = self.verify_or_prune(Some(track))? {
                results.push(valid);
            }
        }
        Ok(results)
    }

    /// Return aggregate count and byte footprint of cached songs.
    pub fn stats(&self) -> Result<CacheStats, BotError> {
        self.conn
            .query_row(
                "SELECT COUNT(*), COALESCE(SUM(file_size_bytes), 0) FROM tracks",
                [],
                |r| {
                    Ok(CacheStats {
                        track_count: r.get::<_, i64>(0)?.max(0) as u64,
                        total_bytes: r.get::<_, i64>(1)?.max(0) as u64,
                        limit_bytes: self.max_cache_bytes.get(),
                    })
                },
            )
            .map_err(sqlite_err)
    }

    pub fn get_state(&self, key: &str) -> Result<Option<String>, BotError> {
        self.conn
            .query_row(
                "SELECT value FROM bot_state WHERE key = ?1",
                params![key],
                |r| r.get(0),
            )
            .optional()
            .map_err(sqlite_err)
    }

    pub fn set_state(&self, key: &str, value: &str) -> Result<(), BotError> {
        self.conn
            .execute(
                "INSERT OR REPLACE INTO bot_state (key, value) VALUES (?1, ?2)",
                params![key, value],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    pub(super) fn row_to_track(&self, row: &rusqlite::Row<'_>) -> rusqlite::Result<CachedTrack> {
        let file_name: String = row.get(6)?;
        let thumb_file: Option<String> = row.get(9)?;
        let thumb_path = thumb_file
            .map(|name| self.thumbs_dir.join(name))
            .filter(|p| p.is_file());
        let gain_db = row
            .get::<_, Option<f64>>(10)?
            .map(|v| v as f32)
            .filter(|v| v.is_finite());
        Ok(CachedTrack {
            id: row.get(0)?,
            canonical_key: row.get(1)?,
            source_url: row.get(2)?,
            title: row.get(3)?,
            uploader: row.get(4)?,
            duration_ms: row
                .get::<_, Option<i64>>(5)?
                .and_then(|v| u64::try_from(v).ok()),
            file_path: self.tracks_dir.join(file_name),
            file_size_bytes: row.get::<_, i64>(7)?.max(0) as u64,
            play_count: row.get::<_, i64>(8)?.max(0) as u64,
            thumb_path,
            gain_db,
        })
    }

    pub(super) fn verify_or_prune(
        &self,
        track: Option<CachedTrack>,
    ) -> Result<Option<CachedTrack>, BotError> {
        let Some(track) = track else {
            return Ok(None);
        };
        if track.file_path.is_file() {
            return Ok(Some(track));
        }
        if let Some(thumb) = &track.thumb_path {
            let _ = fs::remove_file(thumb);
        }
        // Self-heal: file was removed externally; purge DB row so next request re-downloads.
        self.conn
            .execute(
                "DELETE FROM tracks WHERE canonical_key = ?1",
                params![track.canonical_key],
            )
            .map_err(sqlite_err)?;
        Ok(None)
    }

    /// Take at most `limit` bytes from now on. Songs in `protected` stay in any case.
    pub fn set_limit(&self, limit: Option<u64>, protected: &[String]) -> Result<(), BotError> {
        self.max_cache_bytes.set(limit.filter(|&b| b > 0));
        match self.max_cache_bytes.get() {
            Some(limit) => {
                self.evict_lru_to_limit(limit, &protected.iter().map(String::as_str).collect())
            }
            None => Ok(()),
        }
    }

    fn evict_lru_to_limit(
        &self,
        max_bytes: u64,
        protected: &HashSet<&str>,
    ) -> Result<(), BotError> {
        let mut total = self.stats()?.total_bytes;
        if total <= max_bytes {
            return Ok(());
        }
        let candidates: Vec<(String, String, Option<String>, u64)> = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT canonical_key, file_name, thumb_file_name, file_size_bytes
                     FROM tracks
                     ORDER BY last_played_at_unix ASC, id ASC",
                )
                .map_err(sqlite_err)?;
            let iter = stmt
                .query_map([], |r| {
                    Ok((
                        r.get::<_, String>(0)?,
                        r.get::<_, String>(1)?,
                        r.get::<_, Option<String>>(2)?,
                        r.get::<_, i64>(3)?.max(0) as u64,
                    ))
                })
                .map_err(sqlite_err)?;
            iter.filter_map(Result::ok).collect()
        };
        for (key, file_name, thumb_name, size) in candidates {
            if total <= max_bytes {
                break;
            }
            if protected.contains(key.as_str()) {
                continue;
            }
            let _ = fs::remove_file(self.tracks_dir.join(file_name));
            if let Some(thumb) = thumb_name {
                let _ = fs::remove_file(self.thumbs_dir.join(thumb));
            }
            self.conn
                .execute("DELETE FROM tracks WHERE canonical_key = ?1", params![key])
                .map_err(sqlite_err)?;
            total = total.saturating_sub(size);
        }
        Ok(())
    }
}

fn migrate_tracks_columns(conn: &Connection) -> Result<(), BotError> {
    let mut existing = HashSet::new();
    {
        let mut stmt = conn
            .prepare("PRAGMA table_info(tracks)")
            .map_err(sqlite_err)?;
        let iter = stmt
            .query_map([], |r| r.get::<_, String>(1))
            .map_err(sqlite_err)?;
        for name in iter.flatten() {
            existing.insert(name);
        }
    }
    if !existing.contains("thumb_file_name") {
        conn.execute("ALTER TABLE tracks ADD COLUMN thumb_file_name TEXT", [])
            .map_err(sqlite_err)?;
    }
    if !existing.contains("gain_db") {
        conn.execute("ALTER TABLE tracks ADD COLUMN gain_db REAL", [])
            .map_err(sqlite_err)?;
    }
    Ok(())
}

pub(super) fn sqlite_err(err: rusqlite::Error) -> BotError {
    BotError::Audio(format!("music cache database error: {err}"))
}

pub(super) fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

fn move_file(src: &Path, dst: &Path) -> Result<(), BotError> {
    if fs::rename(src, dst).is_ok() {
        return Ok(());
    }
    // Cross-filesystem fallback.
    fs::copy(src, dst)?;
    let _ = fs::remove_file(src);
    Ok(())
}

/// Sanitize a canonical key into a safe filename stem (guaranteed flat, no path traversal).
#[must_use]
pub fn safe_file_stem(canonical_key: &str) -> String {
    let mut cleaned: String = canonical_key
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '-' || c == '_' {
                c
            } else {
                '_'
            }
        })
        .take(64)
        .collect();
    let digest = hex::encode(&Sha256::digest(canonical_key.as_bytes())[..8]);
    if cleaned.is_empty() {
        cleaned.push_str("track");
    }
    format!("{cleaned}_{digest}")
}

/// Normalize a URL for alias matching (lowercase scheme/host, strip fragment & tracking params).
#[must_use]
pub fn normalize_url(raw: &str) -> String {
    let trimmed = raw.trim();
    let without_frag = trimmed.split('#').next().unwrap_or(trimmed);
    let Some((scheme, rest)) = without_frag.split_once("://") else {
        return without_frag.to_string();
    };
    let (host_and_path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, path) = match host_and_path.find('/') {
        Some(idx) => (&host_and_path[..idx], &host_and_path[idx..]),
        None => (host_and_path, ""),
    };
    let clean_path = path.trim_end_matches('/');
    let mut kept_params: Vec<&str> = query
        .split('&')
        .filter(|p| !p.is_empty())
        .filter(|p| {
            let k = p.split('=').next().unwrap_or("").to_ascii_lowercase();
            !matches!(
                k.as_str(),
                "si" | "feature"
                    | "pp"
                    | "t"
                    | "time_continue"
                    | "utm_source"
                    | "utm_medium"
                    | "utm_campaign"
                    | "utm_term"
                    | "utm_content"
            )
        })
        .collect();
    kept_params.sort_unstable();
    let mut out = format!(
        "{}://{}{}",
        scheme.to_ascii_lowercase(),
        host.to_ascii_lowercase(),
        clean_path
    );
    if !kept_params.is_empty() {
        out.push('?');
        out.push_str(&kept_params.join("&"));
    }
    out
}

/// Extract a canonical `youtube:<video_id>` key directly from YouTube URL variants without calling
/// `yt-dlp`, enabling sub-millisecond local cache hits across `youtu.be`, `youtube.com/watch`,
/// `music.youtube.com`, `youtube.com/shorts`, and `youtube.com/embed`.
#[must_use]
pub fn extract_canonical_key_from_url(raw: &str) -> Option<String> {
    let trimmed = raw.trim().split('#').next()?;
    let (_, rest) = trimmed.split_once("://")?;
    let (host_and_path, query) = rest.split_once('?').unwrap_or((rest, ""));
    let (host, path) = match host_and_path.find('/') {
        Some(idx) => (&host_and_path[..idx], &host_and_path[idx..]),
        None => (host_and_path, ""),
    };
    let host_lc = host.to_ascii_lowercase();
    let host_no_port = host_lc.split(':').next().unwrap_or(&host_lc);

    let yt_id: Option<&str> = if host_no_port == "youtu.be" || host_no_port == "www.youtu.be" {
        path.trim_start_matches('/').split('/').next()
    } else if matches!(
        host_no_port,
        "youtube.com"
            | "www.youtube.com"
            | "m.youtube.com"
            | "music.youtube.com"
            | "youtube-nocookie.com"
            | "www.youtube-nocookie.com"
    ) {
        if path == "/watch" || path.starts_with("/watch/") {
            query
                .split('&')
                .find_map(|kv| kv.strip_prefix("v="))
                .filter(|v| !v.is_empty())
        } else if let Some(rest) = path
            .strip_prefix("/shorts/")
            .or_else(|| path.strip_prefix("/embed/"))
            .or_else(|| path.strip_prefix("/live/"))
        {
            rest.split('/').next()
        } else {
            None
        }
    } else {
        None
    };

    let id = yt_id?.trim();
    if is_valid_youtube_id(id) {
        Some(format!("youtube:{id}"))
    } else {
        None
    }
}

fn is_valid_youtube_id(id: &str) -> bool {
    id.len() == 11
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

/// Build a canonical key from yt-dlp's `(extractor_key, id, fallback_url)`.
#[must_use]
pub fn make_canonical_key(extractor: Option<&str>, id: Option<&str>, fallback_url: &str) -> String {
    if let (Some(ext), Some(id)) = (extractor, id) {
        let ext_clean: String = ext
            .trim()
            .to_ascii_lowercase()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric())
            .collect();
        let id_clean = id.trim();
        if !ext_clean.is_empty() && !id_clean.is_empty() {
            // Normalize yt-dlp's `Youtube` / `YoutubeTab` etc. to `youtube`.
            let norm_ext = if ext_clean.starts_with("youtube") {
                "youtube".to_string()
            } else {
                ext_clean
            };
            return format!("{norm_ext}:{id_clean}");
        }
    }
    if let Some(key) = extract_canonical_key_from_url(fallback_url) {
        return key;
    }
    let norm = normalize_url(fallback_url);
    let digest = hex::encode(&Sha256::digest(norm.as_bytes())[..16]);
    format!("url:{digest}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_cache_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mumina-music-cache-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn canonicalizes_youtube_url_variants_offline() {
        let expected = Some("youtube:dQw4w9WgXcQ".to_string());
        assert_eq!(
            extract_canonical_key_from_url("https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42s"),
            expected
        );
        assert_eq!(
            extract_canonical_key_from_url("https://youtu.be/dQw4w9WgXcQ?si=abcdef"),
            expected
        );
        assert_eq!(
            extract_canonical_key_from_url(
                "https://music.youtube.com/watch?v=dQw4w9WgXcQ&list=RD1"
            ),
            expected
        );
        assert_eq!(
            extract_canonical_key_from_url("https://youtube.com/shorts/dQw4w9WgXcQ"),
            expected
        );
        assert_eq!(
            extract_canonical_key_from_url("https://soundcloud.com/artist/track"),
            None
        );
    }

    #[test]
    fn cache_stores_hits_across_urls_self_heals_and_evicts_lru() {
        let dir = temp_cache_dir("crud");
        let cache = MusicCache::open(&dir, Some(20)).expect("open cache");

        let tmp1 = cache.tmp_dir().join("one.wav");
        fs::write(&tmp1, vec![1u8; 12]).expect("write tmp1");
        let saved1 = cache
            .store_downloaded(
                &NewCachedTrack {
                    canonical_key: "youtube:dQw4w9WgXcQ".into(),
                    source_url: "https://www.youtube.com/watch?v=dQw4w9WgXcQ".into(),
                    requested_url: Some("https://youtu.be/dQw4w9WgXcQ?si=123".into()),
                    title: "Never Gonna Give You Up".into(),
                    uploader: Some("Rick Astley".into()),
                    duration_ms: Some(212_000),
                    gain_db: Some(-2.5),
                },
                &tmp1,
                None,
                &[],
            )
            .expect("store 1");
        assert!(saved1.file_path.is_file());

        // Lookup via a completely different YouTube URL variant hits immediately!
        let hit = cache
            .lookup_by_url("https://music.youtube.com/watch?v=dQw4w9WgXcQ&t=10")
            .expect("lookup")
            .expect("should hit cache");
        assert_eq!(hit.id, saved1.id);
        assert_eq!(hit.title, "Never Gonna Give You Up");

        // Search works case-insensitively.
        let found = cache.search(Some("rick"), 10).expect("search");
        assert_eq!(found.len(), 1);

        // State persistence works.
        cache.set_state("volume_pct", "65").expect("set state");
        assert_eq!(
            cache.get_state("volume_pct").expect("get state").as_deref(),
            Some("65")
        );

        // Storing a second 12-byte file under a 20-byte limit evicts the first (unprotected).
        let tmp2 = cache.tmp_dir().join("two.wav");
        fs::write(&tmp2, vec![2u8; 12]).expect("write tmp2");
        let saved2 = cache
            .store_downloaded(
                &NewCachedTrack {
                    canonical_key: "soundcloud:999".into(),
                    source_url: "https://soundcloud.com/a/b".into(),
                    requested_url: None,
                    title: "Second Song".into(),
                    uploader: None,
                    duration_ms: Some(60_000),
                    gain_db: None,
                },
                &tmp2,
                None,
                &[],
            )
            .expect("store 2");
        assert!(saved2.file_path.is_file());
        assert!(
            cache
                .lookup_by_key("youtube:dQw4w9WgXcQ")
                .expect("lk")
                .is_none()
        );

        // Self-healing: delete saved2 from disk externally -> lookup prunes row and returns None.
        fs::remove_file(&saved2.file_path).expect("delete externally");
        assert!(
            cache
                .lookup_by_key("soundcloud:999")
                .expect("lk2")
                .is_none()
        );
        assert_eq!(cache.stats().expect("stats").track_count, 0);

        let _ = fs::remove_dir_all(&dir);
    }
}
