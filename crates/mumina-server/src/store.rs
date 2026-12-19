//! SQLite persistence and XChaCha20-Poly1305 AEAD storage for chat history and media blobs.
//!
//! Invariant: all `rusqlite` and filesystem operations run inside `tokio::task::spawn_blocking`
//! so Tokio async worker threads are never blocked.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use mumina_crypto::StorageKey;
use mumina_protocol::FilesFrame;
use rusqlite::{Connection, params};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::config::ServerError;

mod blobs;
mod channels;
mod chickens;
mod draw_word_lists;
mod history;
mod interactions;
mod library;
mod media_io;
mod messages;
mod social;
#[cfg(test)]
mod tests;
pub(crate) mod thumbnails;
mod tracks;
mod video_emoji;

pub use blobs::OpenedMediaBlob;
use channels::migrate_channel_positions;
pub use library::LibraryRemoval;
use media_io::{decode_attachment_meta, generate_media_id};
pub use media_io::{is_valid_media_id, sanitize_filename, sanitize_mime_type};

#[derive(Debug, Serialize, Deserialize)]
struct StoredAttachmentMeta {
    #[serde(default)]
    details: mumina_protocol::MediaDetails,
    filename: String,
    mime_type: String,
}

struct ServerStoreInner {
    conn: Mutex<Connection>,
    media_dir: PathBuf,
    storage_key: Arc<StorageKey>,
    max_upload_bytes: u64,
    max_media_storage_bytes: u64,
    /// Shared Files change feed (see `store::library`).
    library_tx: broadcast::Sender<FilesFrame>,
    thumbnails: thumbnails::ThumbnailCache,
    uploads: blobs::UploadManager,
}

/// Persistent SQLite + encrypted filesystem store for `MuminaServer`.
#[derive(Clone)]
pub struct ServerStore {
    inner: Arc<ServerStoreInner>,
    // Publish complete reaction snapshots in the same order as the writes.
    pub(crate) reaction_order: Arc<tokio::sync::Mutex<()>>,
}

impl ServerStore {
    /// Open (or initialize) `mumina.db`, `storage.key`, and `media/` inside `data_dir`.
    pub fn open(
        data_dir: &Path,
        max_upload_bytes: u64,
        max_media_storage_bytes: u64,
    ) -> Result<Self, ServerError> {
        fs::create_dir_all(data_dir)?;
        let media_dir = data_dir.join("media");
        fs::create_dir_all(&media_dir)?;

        let storage_key = Arc::new(StorageKey::load_or_create(&data_dir.join("storage.key"))?);
        let db_path = data_dir.join("mumina.db");
        let mut conn = Connection::open(db_path)?;

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;

             CREATE TABLE IF NOT EXISTS channels (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 description TEXT NOT NULL,
                 is_default INTEGER NOT NULL DEFAULT 0
             );

             CREATE TABLE IF NOT EXISTS known_peers (
                 pubkey BLOB PRIMARY KEY,
                 last_nickname TEXT NOT NULL,
                 first_seen_ms INTEGER NOT NULL,
                 last_seen_ms INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS attachments (
                 media_id TEXT PRIMARY KEY,
                 channel_id INTEGER NOT NULL,
                 uploader_pubkey BLOB NOT NULL,
                 byte_len INTEGER NOT NULL,
                 content_sha256 BLOB NOT NULL,
                 file_nonce_prefix BLOB NOT NULL,
                 dek_nonce BLOB NOT NULL,
                 dek_ciphertext BLOB NOT NULL,
                 meta_nonce BLOB NOT NULL,
                 meta_ciphertext BLOB NOT NULL,
                 created_at_ms INTEGER NOT NULL
             );

             CREATE TABLE IF NOT EXISTS messages (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 channel_id INTEGER NOT NULL,
                 sender_pubkey BLOB NOT NULL,
                 sender_nickname TEXT NOT NULL,
                 created_at_ms INTEGER NOT NULL,
                 edited_at_ms INTEGER,
                 deleted_at_ms INTEGER,
                 body_nonce BLOB NOT NULL,
                 body_ciphertext BLOB NOT NULL,
                 attachment_id TEXT REFERENCES attachments(media_id)
             );

             CREATE INDEX IF NOT EXISTS idx_messages_channel_id_id
                 ON messages (channel_id, id DESC);",
        )?;
        conn.execute_batch("CREATE TABLE IF NOT EXISTS replies(message_id INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE, parent INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE);
        CREATE TABLE IF NOT EXISTS pins(message_id INTEGER PRIMARY KEY REFERENCES messages(id) ON DELETE CASCADE);
        CREATE TABLE IF NOT EXISTS avatars(owner BLOB PRIMARY KEY, nonce BLOB NOT NULL, ciphertext BLOB NOT NULL);")?;
        interactions::migrate(&conn)?;
        library::migrate(&conn)?;
        tracks::migrate(&conn)?;
        chickens::migrate(&conn)?;
        draw_word_lists::migrate(&conn)?;
        thumbnails::migrate(&conn)?;
        blobs::migrate_blobs(&mut conn, &media_dir)?;
        migrate_channel_positions(&conn)?;
        let uploads = blobs::UploadManager::new(&media_dir)?;

        let channel_count: i64 =
            conn.query_row("SELECT COUNT(*) FROM channels", [], |row| row.get(0))?;
        if channel_count == 0 {
            conn.execute(
                "INSERT INTO channels (id, name, description, is_default) VALUES (?1, ?2, ?3, ?4)",
                params![1i64, "Lobby", "Default voice and chat channel", 1i64],
            )?;
            conn.execute(
                "INSERT INTO channels (id, name, description, is_default) VALUES (?1, ?2, ?3, ?4)",
                params![2i64, "Voice 1", "Secondary voice room", 0i64],
            )?;
        }

        Ok(Self {
            reaction_order: Arc::default(),
            inner: Arc::new(ServerStoreInner {
                conn: Mutex::new(conn),
                media_dir,
                storage_key,
                max_upload_bytes,
                max_media_storage_bytes,
                library_tx: broadcast::channel(library::LIBRARY_EVENT_CAPACITY).0,
                thumbnails: thumbnails::ThumbnailCache::default(),
                uploads,
            }),
        })
    }
}

fn unix_now_ms() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(0)
}
