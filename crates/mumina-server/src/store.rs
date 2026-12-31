//! SQLite persistence and XChaCha20-Poly1305 AEAD storage for chat history and media blobs.
//!
//! Invariant: all `rusqlite` and filesystem operations run inside `tokio::task::spawn_blocking`
//! so Tokio async worker threads are never blocked.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use mumina_crypto::StorageKey;
use mumina_protocol::{CacheStats, FilesFrame, MemorySettings};
use rusqlite::{Connection, TransactionBehavior, params};
use serde::{Deserialize, Serialize};
use tokio::sync::broadcast;

use crate::config::ServerError;

pub(crate) mod accounts;
mod blobs;
mod caches;
mod channels;
mod cleanup;
mod folders;
mod history;
mod interactions;
mod library;
mod media_io;
mod messages;
mod posted_files;
mod social;
#[cfg(test)]
mod tests;
pub(crate) mod thumbnails;
pub(crate) mod usage;
mod video_emoji;

pub use blobs::OpenedMediaBlob;
use channels::migrate_channel_positions;
pub use library::LibraryRemoval;
use media_io::{decode_attachment_meta, generate_media_id};
pub use media_io::{is_valid_media_id, sanitize_filename, sanitize_mime_type};

/// How long to wait for the command line, or for the server when this is the command line, to
/// finish a write.
pub(crate) const BUSY_TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, Serialize, Deserialize)]
struct StoredAttachmentMeta {
    #[serde(default)]
    details: mumina_protocol::MediaDetails,
    filename: String,
    mime_type: String,
}

struct ServerStoreInner {
    /// Shared with the arcade's store (see `ServerStore::arcade_store`).
    conn: Arc<Mutex<Connection>>,
    media_dir: PathBuf,
    storage_key: Arc<StorageKey>,
    /// Limits a SuperUser can change while the server runs.
    max_upload_bytes: AtomicU64,
    max_media_storage_bytes: AtomicU64,
    caches: caches::Caches,
    /// Shared Files change feed (see `store::library`).
    library_tx: broadcast::Sender<FilesFrame>,
    /// One thumbnail is made at a time, because each one is a run of FFmpeg.
    thumbnail_job: tokio::sync::Mutex<()>,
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
        Self::open_with_v8_admins(data_dir, max_upload_bytes, max_media_storage_bytes, &[])
    }

    /// Like [`Self::open`]. If this is still a v8 database, the identities with a fingerprint in
    /// `v8_admins` become admins.
    pub(crate) fn open_with_v8_admins(
        data_dir: &Path,
        max_upload_bytes: u64,
        max_media_storage_bytes: u64,
        v8_admins: &[String],
    ) -> Result<Self, ServerError> {
        fs::create_dir_all(data_dir)?;
        let media_dir = data_dir.join("media");
        fs::create_dir_all(&media_dir)?;

        let storage_key = Arc::new(StorageKey::load_or_create(&data_dir.join("storage.key"))?);
        let db_path = data_dir.join("mumina.db");
        let mut conn = Connection::open(db_path)?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        // The command line writes to the same file. A transaction that reads before it writes
        // would fail if that happened in between.
        conn.set_transaction_behavior(TransactionBehavior::Immediate);

        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA synchronous = NORMAL;
             PRAGMA temp_store = MEMORY;
             PRAGMA mmap_size = 67108864;

             CREATE TABLE IF NOT EXISTS channels (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 description TEXT NOT NULL,
                 is_default INTEGER NOT NULL DEFAULT 0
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
        thumbnails::migrate(&conn)?;
        blobs::migrate_blobs(&mut conn, &media_dir)?;
        migrate_channel_positions(&conn)?;
        accounts::create_tables(&conn)?;
        usage::create_tables(&conn)?;
        accounts::migrate_v8(&conn, v8_admins, unix_now_ms())?;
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

        let caches = caches::Caches::new(&MemorySettings::default());
        conn.pragma_update(None, "cache_size", -caches.database_kib())?;

        Ok(Self {
            reaction_order: Arc::default(),
            inner: Arc::new(ServerStoreInner {
                conn: Arc::new(Mutex::new(conn)),
                media_dir,
                storage_key,
                max_upload_bytes: max_upload_bytes.into(),
                max_media_storage_bytes: max_media_storage_bytes.into(),
                caches,
                library_tx: broadcast::channel(library::LIBRARY_EVENT_CAPACITY).0,
                thumbnail_job: tokio::sync::Mutex::default(),
                uploads,
            }),
        })
    }

    /// Run `action` off the async threads.
    async fn blocking<T: Send + 'static>(
        &self,
        action: impl FnOnce(&ServerStoreInner) -> Result<T, ServerError> + Send + 'static,
    ) -> Result<T, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || action(&inner))
            .await
            .map_err(|e| ServerError::Store(format!("storage task failed: {e}")))?
    }

    /// Use these limits from now on. Blocking.
    pub(crate) fn set_limits_sync(
        &self,
        (upload, storage): (u64, u64),
        memory: &MemorySettings,
    ) -> Result<(), ServerError> {
        self.inner.max_upload_bytes.store(upload, Ordering::Relaxed);
        self.inner
            .max_media_storage_bytes
            .store(storage, Ordering::Relaxed);
        let database_kib = self.inner.caches.set_limits(memory);
        let conn = self
            .inner
            .conn
            .lock()
            .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
        conn.pragma_update(None, "cache_size", -database_kib)?;
        Ok(())
    }

    pub(crate) async fn set_limits(
        &self,
        limits: (u64, u64),
        memory: MemorySettings,
    ) -> Result<(), ServerError> {
        let store = self.clone();
        tokio::task::spawn_blocking(move || store.set_limits_sync(limits, &memory))
            .await
            .map_err(|e| ServerError::Store(format!("storage task failed: {e}")))?
    }

    pub(crate) fn cache_stats(&self, database_bytes: u64) -> Vec<CacheStats> {
        self.inner.caches.stats(database_bytes)
    }

    /// What games saved, in the same database. Blocking.
    ///
    /// # Errors
    /// Database failure.
    #[cfg(feature = "arcade")]
    pub(crate) fn arcade_store(&self) -> Result<mumina_arcade_server::ArcadeStore, ServerError> {
        let conn = Arc::clone(&self.inner.conn);
        let key = Arc::clone(&self.inner.storage_key);
        mumina_arcade_server::ArcadeStore::open(conn, key)
            .map_err(|e| ServerError::Store(format!("the arcade: {e}")))
    }
}

impl ServerStoreInner {
    fn max_upload_bytes(&self) -> u64 {
        self.max_upload_bytes.load(Ordering::Relaxed)
    }

    fn max_media_storage_bytes(&self) -> u64 {
        self.max_media_storage_bytes.load(Ordering::Relaxed)
    }
}

pub(crate) fn unix_now_ms() -> i64 {
    i64::try_from(
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis(),
    )
    .unwrap_or(0)
}
