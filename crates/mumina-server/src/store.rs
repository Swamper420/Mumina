//! SQLite persistence and XChaCha20-Poly1305 AEAD storage for chat history and media blobs.
//!
//! Invariant: all `rusqlite` and filesystem operations run inside `tokio::task::spawn_blocking`
//! so Tokio async worker threads are never blocked.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{SystemTime, UNIX_EPOCH};

use mumina_crypto::{AEAD_TAG_LEN, MEDIA_CHUNK_PLAINTEXT_LEN, StorageKey};
use mumina_protocol::{
    AttachmentMetaDto, ChannelId, ChannelInfo, ChatMessageDto, FilesFrame,
    MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, MAX_CHAT_BODY_BYTES,
    MAX_MESSAGE_ATTACHMENTS, PublicKeyBytes,
};
use rand::RngCore;
use rand::rngs::OsRng;
use rusqlite::{Connection, OptionalExtension, params};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::sync::{broadcast, mpsc};

use crate::config::ServerError;

mod blobs;
mod draw_word_lists;
mod history;
mod interactions;
use mumina_protocol::{ChatPost, Mention};
mod library;
mod social;
pub(crate) mod thumbnails;
mod video_emoji;
pub use blobs::OpenedMediaBlob;
pub use library::LibraryRemoval;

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
        draw_word_lists::migrate(&conn)?;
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

    /// Synchronously load all persisted channels (used during server startup).
    pub fn load_channels_sync(&self) -> Result<Vec<ChannelInfo>, ServerError> {
        let conn = self
            .inner
            .conn
            .lock()
            .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
        let mut stmt = conn.prepare(
            "SELECT id, name, description, is_default, position FROM channels
             ORDER BY position ASC, is_default DESC, id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let id_i64: i64 = row.get(0)?;
            let name: String = row.get(1)?;
            let description: String = row.get(2)?;
            let is_default_i64: i64 = row.get(3)?;
            let position_i64: i64 = row.get(4)?;
            Ok(ChannelInfo {
                id: id_i64 as ChannelId,
                name,
                description,
                is_default: is_default_i64 != 0,
                position: u16::try_from(position_i64.max(0)).unwrap_or(u16::MAX),
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub async fn create_channel(
        &self,
        name: String,
        description: String,
    ) -> Result<ChannelInfo, ServerError> {
        let clean_name = sanitize_channel_name(&name)?;
        let clean_desc = sanitize_channel_description(&description);
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let count: i64 =
                conn.query_row("SELECT COUNT(*) FROM channels", [], |row| row.get(0))?;
            if count >= 64 {
                return Err(ServerError::Store(
                    "maximum channel limit (64) reached".into(),
                ));
            }
            let next_pos: i64 = conn.query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM channels",
                [],
                |row| row.get(0),
            )?;
            conn.execute(
                "INSERT INTO channels (name, description, is_default, position) VALUES (?1, ?2, 0, ?3)",
                params![clean_name, clean_desc, next_pos],
            )?;
            let id_i64 = conn.last_insert_rowid();
            let id = ChannelId::try_from(id_i64)
                .map_err(|_| ServerError::Store("channel ID overflow".into()))?;
            Ok(ChannelInfo {
                id,
                name: clean_name,
                description: clean_desc,
                is_default: false,
                position: u16::try_from(next_pos.max(0)).unwrap_or(u16::MAX),
            })
        })
        .await
        .map_err(|e| ServerError::Store(format!("store task failed: {e}")))?
    }

    pub async fn update_channel(
        &self,
        channel_id: ChannelId,
        name: String,
        description: String,
    ) -> Result<ChannelInfo, ServerError> {
        let clean_name = sanitize_channel_name(&name)?;
        let clean_desc = sanitize_channel_description(&description);
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let row: Option<(i64, i64)> = conn
                .query_row(
                    "SELECT is_default, position FROM channels WHERE id = ?1",
                    params![i64::from(channel_id)],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let Some((is_default, position)) = row else {
                return Err(ServerError::Store(format!(
                    "channel {channel_id} not found"
                )));
            };
            conn.execute(
                "UPDATE channels SET name = ?1, description = ?2 WHERE id = ?3",
                params![clean_name, clean_desc, i64::from(channel_id)],
            )?;
            Ok(ChannelInfo {
                id: channel_id,
                name: clean_name,
                description: clean_desc,
                is_default: is_default != 0,
                position: u16::try_from(position.max(0)).unwrap_or(u16::MAX),
            })
        })
        .await
        .map_err(|e| ServerError::Store(format!("store task failed: {e}")))?
    }

    pub async fn delete_channel(&self, channel_id: ChannelId) -> Result<ChannelId, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let is_default: Option<i64> = conn
                .query_row(
                    "SELECT is_default FROM channels WHERE id = ?1",
                    params![i64::from(channel_id)],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(is_default) = is_default else {
                return Err(ServerError::Store(format!(
                    "channel {channel_id} not found"
                )));
            };
            if is_default != 0 {
                return Err(ServerError::Store(
                    "cannot delete the default channel".into(),
                ));
            }
            conn.execute(
                "DELETE FROM channels WHERE id = ?1",
                params![i64::from(channel_id)],
            )?;
            // Its files are no longer listed.
            library::notify_resync(&inner);
            Ok(channel_id)
        })
        .await
        .map_err(|e| ServerError::Store(format!("store task failed: {e}")))?
    }

    pub async fn reorder_channels(
        &self,
        channel_ids: Vec<ChannelId>,
    ) -> Result<Vec<ChannelInfo>, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;
            let mut existing: Vec<ChannelId> = {
                let mut stmt = tx.prepare(
                    "SELECT id FROM channels ORDER BY position ASC, is_default DESC, id ASC",
                )?;
                stmt.query_map([], |r| r.get::<_, i64>(0))?
                    .filter_map(|r| r.ok().and_then(|id| ChannelId::try_from(id).ok()))
                    .collect()
            };
            // Build final ordered list: valid requested IDs first (deduplicated), then any remaining.
            let mut ordered = Vec::with_capacity(existing.len());
            for id in channel_ids {
                if let Some(pos) = existing.iter().position(|&x| x == id) {
                    ordered.push(existing.remove(pos));
                }
            }
            ordered.extend(existing);
            for (idx, id) in ordered.iter().enumerate() {
                tx.execute(
                    "UPDATE channels SET position = ?1 WHERE id = ?2",
                    params![idx as i64, i64::from(*id)],
                )?;
            }
            tx.commit()?;
            let mut stmt = conn.prepare(
                "SELECT id, name, description, is_default, position FROM channels
                 ORDER BY position ASC, is_default DESC, id ASC",
            )?;
            let channels = stmt
                .query_map([], |row| {
                    Ok(ChannelInfo {
                        id: row.get::<_, i64>(0)? as ChannelId,
                        name: row.get(1)?,
                        description: row.get(2)?,
                        is_default: row.get::<_, i64>(3)? != 0,
                        position: u16::try_from(row.get::<_, i64>(4)?.max(0)).unwrap_or(u16::MAX),
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(channels)
        })
        .await
        .map_err(|e| ServerError::Store(format!("reorder_channels task failed: {e}")))?
    }

    pub async fn upsert_known_peer(
        &self,
        pubkey: PublicKeyBytes,
        nickname: String,
        is_bot: bool,
    ) -> Result<(), ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let now = unix_now_ms();
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            conn.execute(
                "INSERT INTO known_peers (pubkey, last_nickname, first_seen_ms, last_seen_ms, is_bot)
                 VALUES (?1, ?2, ?3, ?3, ?4)
                 ON CONFLICT(pubkey) DO UPDATE SET
                     last_nickname = excluded.last_nickname,
                     last_seen_ms = excluded.last_seen_ms,
                     is_bot = excluded.is_bot",
                params![pubkey.as_slice(), nickname, now, i64::from(is_bot)],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| ServerError::Store(format!("store task failed: {e}")))?
    }

    pub async fn insert_message(
        &self,
        channel_id: ChannelId,
        sender_pubkey: PublicKeyBytes,
        sender_nickname: String,
        body: String,
        attachment_id: Option<String>,
    ) -> Result<ChatMessageDto, ServerError> {
        self.insert_reply(
            channel_id,
            sender_pubkey,
            sender_nickname,
            body,
            attachment_id,
            None,
        )
        .await
    }
    pub async fn insert_reply(
        &self,
        channel_id: ChannelId,
        sender_pubkey: PublicKeyBytes,
        sender_nickname: String,
        body: String,
        attachment_id: Option<String>,
        reply_to: Option<i64>,
    ) -> Result<ChatMessageDto, ServerError> {
        let post = ChatPost {
            client_id: mumina_crypto::new_message_id(),
            channel_id,
            body,
            attachment_ids: attachment_id.into_iter().collect(),
            reply_to,
            mentions: vec![],
        };
        self.commit_post(sender_pubkey, sender_nickname, post, vec![])
            .await?
            .1
            .ok_or_else(|| ServerError::Store("Unexpected duplicate".into()))
    }
    pub(crate) async fn commit_post(
        &self,
        sender_pubkey: PublicKeyBytes,
        sender_nickname: String,
        post: ChatPost,
        roster: Vec<Mention>,
    ) -> Result<(i64, Option<ChatMessageDto>), ServerError> {
        let ChatPost {
            client_id,
            channel_id,
            body,
            attachment_ids,
            reply_to,
            mentions: picked,
        } = post;
        if body.len() > MAX_CHAT_BODY_BYTES {
            return Err(ServerError::Store(format!(
                "message exceeds maximum length ({MAX_CHAT_BODY_BYTES} bytes)"
            )));
        }
        if attachment_ids.len() > MAX_MESSAGE_ATTACHMENTS {
            return Err(ServerError::Store(format!(
                "too many attachments (maximum {MAX_MESSAGE_ATTACHMENTS})"
            )));
        }
        let mut unique_ids = Vec::with_capacity(attachment_ids.len());
        for aid in attachment_ids {
            if !is_valid_media_id(&aid) {
                return Err(ServerError::Store("invalid attachment id".into()));
            }
            if !unique_ids.contains(&aid) {
                unique_ids.push(aid);
            }
        }
        if body.trim().is_empty() && unique_ids.is_empty() {
            return Err(ServerError::Store(
                "cannot send an empty message without an attachment".into(),
            ));
        }

        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let now = unix_now_ms();
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;

            let receipt: Option<(i64, ChannelId)> = tx
                .query_row(
                    "SELECT m.id,m.channel_id FROM chat_receipts r JOIN messages m
                 ON m.id=r.message_id WHERE sender=?1 AND token=?2",
                    params![sender_pubkey, client_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((id, channel)) = receipt {
                if channel != channel_id {
                    return Err(ServerError::Store(
                        "Delivery token used in another channel".into(),
                    ));
                }
                return Ok((id, None));
            }
            let mut attachments = Vec::with_capacity(unique_ids.len());
            for aid in &unique_ids {
                attachments.push(load_attachment_meta_in_tx(
                    &tx,
                    &inner.storage_key,
                    aid,
                    Some(channel_id),
                )?);
            }
            let first_aid = unique_ids.first().map(String::as_str);

            tx.execute(
                "INSERT INTO messages (
                     channel_id, sender_pubkey, sender_nickname,
                     created_at_ms, edited_at_ms, deleted_at_ms,
                     body_nonce, body_ciphertext, attachment_id
                 ) VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5, ?6, ?7)",
                params![
                    i64::from(channel_id),
                    sender_pubkey.as_slice(),
                    &sender_nickname,
                    now,
                    &[][..],
                    &[][..],
                    first_aid,
                ],
            )?;
            let message_id = tx.last_insert_rowid();
            for (pos, aid) in unique_ids.iter().enumerate() {
                tx.execute(
                    "INSERT INTO message_attachments (message_id, position, attachment_id)
                     VALUES (?1, ?2, ?3)",
                    params![message_id, pos as i64, aid],
                )?;
            }
            tx.execute(
                "INSERT INTO chat_receipts VALUES (?1,?2,?3)",
                params![sender_pubkey, client_id, message_id],
            )?;
            let mentions = interactions::resolve(&tx, message_id, &body, roster, picked, vec![])?;
            if let Some(parent) = reply_to {
                let inserted = tx.execute(
                    "INSERT INTO replies SELECT ?1,id FROM messages
                     WHERE id=?2 AND channel_id=?3 AND deleted_at_ms IS NULL AND id < ?1",
                    params![message_id, parent, channel_id],
                )?;
                if inserted == 0 {
                    return Err(ServerError::Store(
                        "Original message unavailable in this channel".into(),
                    ));
                }
            }
            let reply = social::preview(&tx, &inner.storage_key, channel_id, message_id)?;

            let (nonce, ciphertext) = inner.storage_key.encrypt_message(
                channel_id,
                message_id,
                &sender_pubkey,
                body.as_bytes(),
            )?;

            tx.execute(
                "UPDATE messages SET body_nonce = ?1, body_ciphertext = ?2 WHERE id = ?3",
                params![nonce.as_slice(), ciphertext.as_slice(), message_id],
            )?;
            interactions::advance_read_in_tx(&tx, sender_pubkey, channel_id, message_id)?;

            tx.commit()?;
            for aid in &unique_ids {
                library::notify_file(&inner, &conn, aid);
            }

            Ok((
                message_id,
                Some(ChatMessageDto {
                    mentions,
                    reactions: vec![],
                    reply,
                    pinned: false,
                    id: message_id,
                    channel_id,
                    sender_pubkey,
                    sender_nickname,
                    created_at_unix_ms: now,
                    edited_at_unix_ms: None,
                    deleted_at_unix_ms: None,
                    body,
                    attachments,
                }),
            ))
        })
        .await
        .map_err(|e| ServerError::Store(format!("insert_message task failed: {e}")))?
    }

    pub async fn edit_message(
        &self,
        message_id: i64,
        requester_pubkey: PublicKeyBytes,
        new_body: String,
    ) -> Result<ChatMessageDto, ServerError> {
        self.edit_with_roster(message_id, requester_pubkey, new_body, vec![], vec![])
            .await
    }
    pub(crate) async fn edit_with_roster(
        &self,
        message_id: i64,
        requester_pubkey: PublicKeyBytes,
        new_body: String,
        roster: Vec<Mention>,
        picked: Vec<Mention>,
    ) -> Result<ChatMessageDto, ServerError> {
        if new_body.trim().is_empty() {
            return Err(ServerError::Store(
                "edited message body cannot be empty".into(),
            ));
        }
        if new_body.len() > MAX_CHAT_BODY_BYTES {
            return Err(ServerError::Store(format!(
                "message exceeds maximum length ({MAX_CHAT_BODY_BYTES} bytes)"
            )));
        }

        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let now = unix_now_ms();
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;

            let row = tx
                .query_row(
                    "SELECT channel_id, sender_pubkey, sender_nickname, created_at_ms,
                            deleted_at_ms, attachment_id, body_nonce, body_ciphertext
                     FROM messages WHERE id = ?1",
                    params![message_id],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Vec<u8>>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, i64>(3)?,
                            r.get::<_, Option<i64>>(4)?,
                            r.get::<_, Option<String>>(5)?,
                            r.get::<_, Vec<u8>>(6)?,
                            r.get::<_, Vec<u8>>(7)?,
                        ))
                    },
                )
                .optional()?;

            let Some((
                channel_raw,
                sender_blob,
                sender_nickname,
                created_at_ms,
                deleted_at,
                att_id,
                old_nonce_vec,
                old_ciphertext,
            )) = row
            else {
                return Err(ServerError::Store("message not found".into()));
            };

            let channel_id = u16::try_from(channel_raw)
                .map_err(|_| ServerError::Store("corrupt channel_id".into()))?;
            let sender_pubkey: PublicKeyBytes = sender_blob
                .try_into()
                .map_err(|_| ServerError::Store("corrupt sender_pubkey".into()))?;

            if sender_pubkey != requester_pubkey {
                return Err(ServerError::Store(
                    "only the message author can edit this message".into(),
                ));
            }
            if deleted_at.is_some() {
                return Err(ServerError::Store("cannot edit a deleted message".into()));
            }

            if let Ok(old_nonce) = <[u8; 24]>::try_from(old_nonce_vec.as_slice())
                && let Ok(old_plain) = inner.storage_key.decrypt_message(
                    channel_id,
                    message_id,
                    &sender_pubkey,
                    &old_nonce,
                    &old_ciphertext,
                )
            {
                let old_body = String::from_utf8_lossy(&old_plain);
                if old_body != new_body {
                    interactions::record_edit(
                        &tx,
                        &inner.storage_key,
                        channel_id,
                        message_id,
                        &sender_pubkey,
                        &old_body,
                        now,
                    )?;
                }
            }

            let (nonce, ciphertext) = inner.storage_key.encrypt_message(
                channel_id,
                message_id,
                &sender_pubkey,
                new_body.as_bytes(),
            )?;

            tx.execute(
                "UPDATE messages
                 SET body_nonce = ?1, body_ciphertext = ?2, edited_at_ms = ?3
                 WHERE id = ?4",
                params![nonce.as_slice(), ciphertext.as_slice(), now, message_id],
            )?;

            let _ = att_id;
            let attachments =
                interactions::message_attachments(&tx, &inner.storage_key, message_id)?;

            let reply = social::preview(&tx, &inner.storage_key, channel_id, message_id)?;
            let pinned = social::pinned(&tx, message_id)?;
            let previous = interactions::mentions(&tx, message_id)?;
            tx.execute("DELETE FROM mentions WHERE message_id=?1", [message_id])?;
            let mentions =
                interactions::resolve(&tx, message_id, &new_body, roster, picked, previous)?;
            let reactions = interactions::reactions(&tx, message_id)?;
            tx.commit()?;

            Ok(ChatMessageDto {
                mentions,
                reactions,
                reply,
                pinned,
                id: message_id,
                channel_id,
                sender_pubkey,
                sender_nickname,
                created_at_unix_ms: created_at_ms,
                edited_at_unix_ms: Some(now),
                deleted_at_unix_ms: None,
                body: new_body,
                attachments,
            })
        })
        .await
        .map_err(|e| ServerError::Store(format!("edit_message task failed: {e}")))?
    }

    pub async fn delete_message(
        &self,
        message_id: i64,
        requester_pubkey: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<(ChannelId, i64, i64), ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let now = unix_now_ms();
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;

            let row = tx
                .query_row(
                    "SELECT channel_id, sender_pubkey, deleted_at_ms, attachment_id
                     FROM messages WHERE id = ?1",
                    params![message_id],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Vec<u8>>(1)?,
                            r.get::<_, Option<i64>>(2)?,
                            r.get::<_, Option<String>>(3)?,
                        ))
                    },
                )
                .optional()?;

            let Some((channel_raw, sender_blob, deleted_at, attachment_id)) = row else {
                return Err(ServerError::Store("message not found".into()));
            };

            let channel_id = u16::try_from(channel_raw)
                .map_err(|_| ServerError::Store("corrupt channel_id".into()))?;
            let sender_pubkey: PublicKeyBytes = sender_blob
                .try_into()
                .map_err(|_| ServerError::Store("corrupt sender_pubkey".into()))?;

            if sender_pubkey != requester_pubkey && !is_admin {
                return Err(ServerError::Store(
                    "permission denied to delete message".into(),
                ));
            }
            if deleted_at.is_some() {
                return Err(ServerError::Store("message already deleted".into()));
            }

            let (nonce, ciphertext) =
                inner
                    .storage_key
                    .encrypt_message(channel_id, message_id, &sender_pubkey, b"")?;

            tx.execute(
                "UPDATE messages
                 SET body_nonce = ?1, body_ciphertext = ?2, deleted_at_ms = ?3, attachment_id = NULL
                 WHERE id = ?4",
                params![nonce.as_slice(), ciphertext.as_slice(), now, message_id],
            )?;

            let att_ids: Vec<String> = {
                let mut stmt = tx.prepare(
                    "SELECT attachment_id FROM message_attachments WHERE message_id = ?1",
                )?;
                stmt.query_map([message_id], |r| r.get(0))?
                    .collect::<Result<Vec<_>, _>>()?
            };
            tx.execute(
                "DELETE FROM message_attachments WHERE message_id=?1",
                [message_id],
            )?;
            tx.execute("DELETE FROM pins WHERE message_id=?1", [message_id])?;
            tx.execute("DELETE FROM mentions WHERE message_id=?1", [message_id])?;
            tx.execute("DELETE FROM reactions WHERE message_id=?1", [message_id])?;
            tx.execute(
                "DELETE FROM message_edits WHERE message_id=?1",
                [message_id],
            )?;
            tx.commit()?;
            for aid in &att_ids {
                library::notify_file(&inner, &conn, aid);
            }
            if att_ids.is_empty()
                && let Some(aid) = &attachment_id
            {
                library::notify_file(&inner, &conn, aid);
            }
            Ok((channel_id, message_id, now))
        })
        .await
        .map_err(|e| ServerError::Store(format!("delete_message task failed: {e}")))?
    }

    pub async fn fetch_history(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        limit: u16,
    ) -> Result<(Vec<ChatMessageDto>, bool), ServerError> {
        self.history_slice(channel_id, before_id, false, limit, false)
            .await
    }
    async fn history_slice(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        forward: bool,
        limit: u16,
        pins_only: bool,
    ) -> Result<(Vec<ChatMessageDto>, bool), ServerError> {
        let clamped_limit = usize::from(if limit == 0 { 50 } else { limit.min(100) });
        let fetch_limit = i64::try_from(clamped_limit + 1).unwrap_or(101);
        let inner = Arc::clone(&self.inner);

        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;

            let mut out = Vec::new();
            let ordering = if pins_only {
                "p.message_id IS NOT NULL AND m.deleted_at_ms IS NULL AND m.id < ?2 ORDER BY m.id DESC"
            } else if forward {
                "m.id > ?2 ORDER BY m.id ASC"
            } else {
                "m.id < ?2 ORDER BY m.id DESC"
            };
            let mut stmt = conn.prepare(&format!(
                "SELECT m.id,m.sender_pubkey,m.sender_nickname,m.created_at_ms,m.edited_at_ms,
                        m.deleted_at_ms,m.body_nonce,m.body_ciphertext,m.attachment_id,
                        a.byte_len,a.meta_nonce,a.meta_ciphertext,
                        p.message_id IS NOT NULL,r.parent IS NOT NULL
                 FROM messages m LEFT JOIN attachments a ON m.attachment_id=a.media_id
                 LEFT JOIN pins p ON p.message_id=m.id LEFT JOIN replies r ON r.message_id=m.id
                 WHERE m.channel_id=?1 AND {ordering} LIMIT ?3"
            ))?;

            let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<RawMessageRow> {
                Ok(RawMessageRow {
                    id: r.get(0)?,
                    sender_pubkey: r.get(1)?,
                    sender_nickname: r.get(2)?,
                    created_at_ms: r.get(3)?,
                    edited_at_ms: r.get(4)?,
                    deleted_at_ms: r.get(5)?,
                    body_nonce: r.get(6)?,
                    body_ciphertext: r.get(7)?,
                    attachment_id: r.get(8)?,
                    attachment_byte_len: r.get(9)?,
                    attachment_meta_nonce: r.get(10)?,
                    attachment_meta_ct: r.get(11)?,
                    pinned: r.get(12)?,
                    has_reply: r.get(13)?,
                })
            };

            let rows: Vec<RawMessageRow>=stmt.query_map(params![i64::from(channel_id),before_id.unwrap_or(i64::MAX),fetch_limit],map_row)?.collect::<Result<Vec<_>,_>>()?;

            let has_more = rows.len() > clamped_limit;
            for row in rows.into_iter().take(clamped_limit) {
                let sender_pubkey: PublicKeyBytes = row
                    .sender_pubkey
                    .try_into()
                    .map_err(|_| ServerError::Store("corrupt sender_pubkey".into()))?;
                let nonce: [u8; 24] = row
                    .body_nonce
                    .try_into()
                    .map_err(|_| ServerError::Store("corrupt body_nonce".into()))?;

                let plaintext = inner.storage_key.decrypt_message(
                    channel_id,
                    row.id,
                    &sender_pubkey,
                    &nonce,
                    &row.body_ciphertext,
                )?;
                let body = if row.deleted_at_ms.is_some() {
                    String::new()
                } else {
                    String::from_utf8(plaintext)
                        .map_err(|_| ServerError::Store("corrupt UTF-8 message body".into()))?
                };

                let _ = (
                    row.attachment_id,
                    row.attachment_byte_len,
                    row.attachment_meta_nonce,
                    row.attachment_meta_ct,
                );
                let attachments = if row.deleted_at_ms.is_some() {
                    Vec::new()
                } else {
                    interactions::message_attachments(&conn, &inner.storage_key, row.id)?
                };

                out.push(ChatMessageDto {
                    mentions:interactions::mentions(&conn,row.id)?,
                    reactions:interactions::reactions(&conn,row.id)?,
                    reply: if row.has_reply && row.deleted_at_ms.is_none() {
                        social::preview(&conn, &inner.storage_key, channel_id, row.id)?
                    } else { None },
                    pinned: row.pinned,
                    id: row.id,
                    channel_id,
                    sender_pubkey,
                    sender_nickname: row.sender_nickname,
                    created_at_unix_ms: row.created_at_ms,
                    edited_at_unix_ms: row.edited_at_ms,
                    deleted_at_unix_ms: row.deleted_at_ms,
                    body,
                    attachments,
                });
            }

            if !forward{out.reverse();}
            Ok((out, has_more))
        })
        .await
        .map_err(|e| ServerError::Store(format!("fetch_history task failed: {e}")))?
    }

    /// Check upload size and aggregate media storage quota before receiving stream payload.
    pub async fn check_media_quota(&self, byte_len: u64) -> Result<(), ServerError> {
        if byte_len == 0 {
            return Err(ServerError::Store("cannot upload empty file".into()));
        }
        if byte_len > self.inner.max_upload_bytes {
            return Err(ServerError::Store(format!(
                "file size ({byte_len} bytes) exceeds max_upload_bytes ({})",
                self.inner.max_upload_bytes
            )));
        }

        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let used_u64 = blobs::total_unique_storage_bytes(&conn)?;
            if used_u64.saturating_add(byte_len) > inner.max_media_storage_bytes {
                return Err(ServerError::Store(format!(
                    "server media storage quota exceeded ({used_u64} + {byte_len} > {})",
                    inner.max_media_storage_bytes
                )));
            }
            Ok(())
        })
        .await
        .map_err(|e| ServerError::Store(format!("quota check task failed: {e}")))?
    }

    /// Stream plaintext chunks from `chunk_rx`, encrypt with a per-file DEK, verify SHA-256, and persist.
    #[allow(clippy::too_many_arguments)]
    pub async fn store_media_stream(
        &self,
        channel_id: ChannelId,
        uploader_pubkey: PublicKeyBytes,
        filename: String,
        mime_type: String,
        expected_byte_len: u64,
        expected_sha256: [u8; 32],
        mut chunk_rx: mpsc::Receiver<Vec<u8>>,
    ) -> Result<AttachmentMetaDto, ServerError> {
        if expected_byte_len == 0 || expected_byte_len > self.inner.max_upload_bytes {
            return Err(ServerError::Store(format!(
                "invalid upload byte_len {expected_byte_len}"
            )));
        }

        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let safe_filename = sanitize_filename(&filename);
            let safe_mime = sanitize_mime_type(&mime_type);

            // Fast-path dedup check: if an identical blob already exists on disk, still stream
            // and hash the payload to authenticate the upload without writing a duplicate file.
            let existing_blob = {
                let conn = inner
                    .conn
                    .lock()
                    .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
                blobs::find_existing_blob(
                    &conn,
                    &inner.media_dir,
                    &expected_sha256,
                    expected_byte_len,
                )?
            };

            if let Some(blob) = existing_blob {
                let mut hasher = Sha256::new();
                let mut bytes_written: u64 = 0;
                while let Some(chunk) = chunk_rx.blocking_recv() {
                    if chunk.is_empty() {
                        continue;
                    }
                    if chunk.len() > MEDIA_CHUNK_PLAINTEXT_LEN {
                        return Err(ServerError::Store("chunk exceeds 64 KiB limit".into()));
                    }
                    let next_total = bytes_written.saturating_add(chunk.len() as u64);
                    if next_total > expected_byte_len {
                        return Err(ServerError::Store(
                            "uploaded stream exceeded declared byte_len".into(),
                        ));
                    }
                    let is_final = next_total == expected_byte_len;
                    if !is_final && chunk.len() != MEDIA_CHUNK_PLAINTEXT_LEN {
                        return Err(ServerError::Store(
                            "non-final media chunk must be full 64 KiB".into(),
                        ));
                    }
                    hasher.update(&chunk);
                    bytes_written = next_total;
                }
                if bytes_written != expected_byte_len {
                    return Err(ServerError::Store(format!(
                        "upload truncated: expected {expected_byte_len} bytes, got {bytes_written}"
                    )));
                }
                let actual_sha256: [u8; 32] = hasher.finalize().into();
                if actual_sha256 != expected_sha256 {
                    return Err(ServerError::Store(
                        "upload SHA-256 checksum mismatch".into(),
                    ));
                }

                let mut conn = inner
                    .conn
                    .lock()
                    .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
                let tx = conn.transaction()?;
                let meta = blobs::insert_dedup_attachment_in_tx(
                    &tx,
                    &inner.storage_key,
                    channel_id,
                    uploader_pubkey,
                    &safe_filename,
                    &safe_mime,
                    &expected_sha256,
                    Default::default(),
                    &blob,
                )?;
                tx.commit()?;
                return Ok(meta);
            }

            let media_id = generate_media_id();
            let dek = StorageKey::generate();
            let mut file_nonce_prefix = [0u8; 15];
            OsRng.fill_bytes(&mut file_nonce_prefix);

            let tmp_path = inner.media_dir.join(format!("{media_id}.enc.tmp"));
            let final_path = inner.media_dir.join(format!("{media_id}.enc"));

            let write_res = (|| -> Result<(), ServerError> {
                let file = File::create(&tmp_path)?;
                let mut writer = BufWriter::new(file);
                let mut hasher = Sha256::new();
                let mut bytes_written: u64 = 0;
                let mut chunk_index: u64 = 0;

                while let Some(chunk) = chunk_rx.blocking_recv() {
                    if chunk.is_empty() {
                        continue;
                    }
                    if chunk.len() > MEDIA_CHUNK_PLAINTEXT_LEN {
                        return Err(ServerError::Store("chunk exceeds 64 KiB limit".into()));
                    }
                    let next_total = bytes_written.saturating_add(chunk.len() as u64);
                    if next_total > expected_byte_len {
                        return Err(ServerError::Store(
                            "uploaded stream exceeded declared byte_len".into(),
                        ));
                    }
                    let is_final = next_total == expected_byte_len;
                    if !is_final && chunk.len() != MEDIA_CHUNK_PLAINTEXT_LEN {
                        return Err(ServerError::Store(
                            "non-final media chunk must be full 64 KiB".into(),
                        ));
                    }

                    hasher.update(&chunk);
                    let encrypted = dek.encrypt_media_chunk(
                        &media_id,
                        &file_nonce_prefix,
                        chunk_index,
                        is_final,
                        &chunk,
                    )?;
                    writer.write_all(&encrypted)?;
                    bytes_written = next_total;
                    chunk_index += 1;
                }

                if bytes_written != expected_byte_len {
                    return Err(ServerError::Store(format!(
                        "upload truncated: expected {expected_byte_len} bytes, got {bytes_written}"
                    )));
                }

                let actual_sha256: [u8; 32] = hasher.finalize().into();
                if actual_sha256 != expected_sha256 {
                    return Err(ServerError::Store(
                        "upload SHA-256 checksum mismatch".into(),
                    ));
                }

                writer.flush()?;
                writer.get_ref().sync_all()?;
                Ok(())
            })();

            if let Err(err) = write_res {
                let _ = fs::remove_file(&tmp_path);
                return Err(err);
            }

            if let Err(err) = fs::rename(&tmp_path, &final_path) {
                let _ = fs::remove_file(&tmp_path);
                return Err(ServerError::Io(err));
            }

            match blobs::commit_new_blob_and_attachment(
                &inner,
                channel_id,
                uploader_pubkey,
                safe_filename,
                safe_mime,
                expected_byte_len,
                expected_sha256,
                media_id,
                file_nonce_prefix,
                Default::default(),
                &dek,
            ) {
                Ok((meta, duplicate_won_race)) => {
                    if duplicate_won_race {
                        let _ = fs::remove_file(&final_path);
                    }
                    Ok(meta)
                }
                Err(err) => {
                    let _ = fs::remove_file(&final_path);
                    Err(err)
                }
            }
        })
        .await
        .map_err(|e| ServerError::Store(format!("store_media_stream task failed: {e}")))?
    }

    /// Decrypted metadata of one stored attachment (watch parties validate media with it).
    pub async fn attachment_meta(
        &self,
        media_id: String,
    ) -> Result<AttachmentMetaDto, ServerError> {
        if !is_valid_media_id(&media_id) {
            return Err(ServerError::Store("invalid media_id".into()));
        }
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            load_attachment_meta_in_tx(&conn, &inner.storage_key, &media_id, None)
        })
        .await
        .map_err(|e| ServerError::Store(format!("attachment_meta task failed: {e}")))?
    }

    /// Look up attachment metadata and spawn a blocking chunked AEAD decryptor stream.
    pub async fn open_media_download(
        &self,
        media_id: String,
    ) -> Result<
        (
            AttachmentMetaDto,
            [u8; 32],
            mpsc::Receiver<Result<Vec<u8>, ServerError>>,
        ),
        ServerError,
    > {
        if !is_valid_media_id(&media_id) {
            return Err(ServerError::Store("invalid media_id".into()));
        }

        let inner = Arc::clone(&self.inner);
        let lookup_id = media_id.clone();
        let (meta, content_sha256, blob_id, dek, file_nonce_prefix) =
            tokio::task::spawn_blocking(move || {
                let conn = inner
                    .conn
                    .lock()
                    .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;

                let row = conn
                    .query_row(
                        "SELECT a.byte_len, a.content_sha256,
                                COALESCE(b.blob_id, a.media_id),
                                COALESCE(b.file_nonce_prefix, a.file_nonce_prefix),
                                COALESCE(b.dek_nonce, a.dek_nonce),
                                COALESCE(b.dek_ciphertext, a.dek_ciphertext),
                                a.meta_nonce, a.meta_ciphertext
                         FROM attachments a
                         LEFT JOIN media_blobs b ON b.blob_id = a.blob_id
                         WHERE a.media_id = ?1",
                        params![&lookup_id],
                        |r| {
                            Ok((
                                r.get::<_, i64>(0)?,
                                r.get::<_, Vec<u8>>(1)?,
                                r.get::<_, String>(2)?,
                                r.get::<_, Vec<u8>>(3)?,
                                r.get::<_, Vec<u8>>(4)?,
                                r.get::<_, Vec<u8>>(5)?,
                                r.get::<_, Vec<u8>>(6)?,
                                r.get::<_, Vec<u8>>(7)?,
                            ))
                        },
                    )
                    .optional()?;

                let Some((byte_len_i64, sha_blob, blob_id, prefix_blob, dn, dct, mn, mct)) = row
                else {
                    return Err(ServerError::Store("attachment not found".into()));
                };

                let meta = decode_attachment_meta(
                    &inner.storage_key,
                    &lookup_id,
                    byte_len_i64,
                    &mn,
                    &mct,
                )?;
                let content_sha256: [u8; 32] = sha_blob
                    .try_into()
                    .map_err(|_| ServerError::Store("corrupt content_sha256".into()))?;
                let file_nonce_prefix: [u8; 15] = prefix_blob
                    .try_into()
                    .map_err(|_| ServerError::Store("corrupt file_nonce_prefix".into()))?;
                let dek_nonce: [u8; 24] = dn
                    .try_into()
                    .map_err(|_| ServerError::Store("corrupt dek_nonce".into()))?;
                let dek = inner.storage_key.unwrap_dek(&blob_id, &dek_nonce, &dct)?;

                Ok((meta, content_sha256, blob_id, dek, file_nonce_prefix))
            })
            .await
            .map_err(|e| ServerError::Store(format!("media lookup failed: {e}")))??;

        let blob_path = self.inner.media_dir.join(format!("{blob_id}.enc"));
        let total_plain_len = meta.byte_len;
        let (chunk_tx, chunk_rx) = mpsc::channel::<Result<Vec<u8>, ServerError>>(4);

        tokio::task::spawn_blocking(move || {
            let result = (|| -> Result<(), ServerError> {
                let file = File::open(&blob_path)?;
                let mut reader = BufReader::new(file);
                let mut offset: u64 = 0;
                let mut chunk_index: u64 = 0;

                while offset < total_plain_len {
                    let remaining = total_plain_len - offset;
                    let plain_len =
                        usize::try_from(remaining.min(MEDIA_CHUNK_PLAINTEXT_LEN as u64))
                            .unwrap_or(MEDIA_CHUNK_PLAINTEXT_LEN);
                    let is_final = remaining <= MEDIA_CHUNK_PLAINTEXT_LEN as u64;
                    let mut ct = vec![0u8; plain_len + AEAD_TAG_LEN];
                    reader.read_exact(&mut ct)?;

                    let plaintext = dek.decrypt_media_chunk(
                        &blob_id,
                        &file_nonce_prefix,
                        chunk_index,
                        is_final,
                        &ct,
                    )?;
                    if plaintext.len() != plain_len {
                        return Err(ServerError::Store("decrypted chunk length mismatch".into()));
                    }

                    if chunk_tx.blocking_send(Ok(plaintext)).is_err() {
                        return Ok(());
                    }

                    offset += plain_len as u64;
                    chunk_index += 1;
                }

                let mut trailing = [0u8; 1];
                if reader.read(&mut trailing)? != 0 {
                    return Err(ServerError::Store(
                        "unexpected trailing bytes in encrypted media blob".into(),
                    ));
                }
                Ok(())
            })();

            if let Err(err) = result {
                let _ = chunk_tx.blocking_send(Err(err));
            }
        });

        Ok((meta, content_sha256, chunk_rx))
    }
}

struct RawMessageRow {
    pinned: bool,
    has_reply: bool,
    id: i64,
    sender_pubkey: Vec<u8>,
    sender_nickname: String,
    created_at_ms: i64,
    edited_at_ms: Option<i64>,
    deleted_at_ms: Option<i64>,
    body_nonce: Vec<u8>,
    body_ciphertext: Vec<u8>,
    attachment_id: Option<String>,
    attachment_byte_len: Option<i64>,
    attachment_meta_nonce: Option<Vec<u8>>,
    attachment_meta_ct: Option<Vec<u8>>,
}

fn migrate_channel_positions(conn: &Connection) -> Result<(), ServerError> {
    let mut stmt = conn.prepare("PRAGMA table_info(channels)")?;
    let has_pos = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .any(|r| r.is_ok_and(|name| name == "position"));
    if !has_pos {
        conn.execute_batch("ALTER TABLE channels ADD COLUMN position INTEGER NOT NULL DEFAULT 0;")?;
        let ids: Vec<i64> = {
            let mut s = conn.prepare("SELECT id FROM channels ORDER BY is_default DESC, id ASC")?;
            s.query_map([], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?
        };
        for (idx, id) in ids.into_iter().enumerate() {
            conn.execute(
                "UPDATE channels SET position = ?1 WHERE id = ?2",
                params![idx as i64, id],
            )?;
        }
    }
    Ok(())
}

fn load_attachment_meta_in_tx(
    conn: &Connection,
    storage_key: &StorageKey,
    media_id: &str,
    expected_channel: Option<ChannelId>,
) -> Result<AttachmentMetaDto, ServerError> {
    let row = conn
        .query_row(
            "SELECT channel_id, byte_len, meta_nonce, meta_ciphertext
             FROM attachments WHERE media_id = ?1",
            params![media_id],
            |r| {
                Ok((
                    r.get::<_, i64>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, Vec<u8>>(3)?,
                ))
            },
        )
        .optional()?;

    let Some((att_channel, byte_len_i64, mn, mct)) = row else {
        return Err(ServerError::Store(format!(
            "referenced attachment '{media_id}' not found"
        )));
    };

    if let Some(expected) = expected_channel
        && att_channel != i64::from(expected)
    {
        return Err(ServerError::Store(
            "attachment does not belong to target channel".into(),
        ));
    }

    decode_attachment_meta(storage_key, media_id, byte_len_i64, &mn, &mct)
}

fn decode_attachment_meta(
    storage_key: &StorageKey,
    media_id: &str,
    byte_len_i64: i64,
    meta_nonce: &[u8],
    meta_ct: &[u8],
) -> Result<AttachmentMetaDto, ServerError> {
    let byte_len =
        u64::try_from(byte_len_i64).map_err(|_| ServerError::Store("corrupt byte_len".into()))?;
    let nonce: [u8; 24] = meta_nonce
        .try_into()
        .map_err(|_| ServerError::Store("corrupt meta_nonce".into()))?;
    let raw = storage_key.decrypt_attachment_meta(media_id, &nonce, meta_ct)?;
    let stored: StoredAttachmentMeta = serde_json::from_slice(&raw)
        .map_err(|e| ServerError::Store(format!("corrupt attachment metadata: {e}")))?;
    Ok(AttachmentMetaDto {
        details: stored.details,
        media_id: media_id.to_string(),
        filename: stored.filename,
        mime_type: stored.mime_type,
        byte_len,
    })
}

fn generate_media_id() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

#[must_use]
pub fn is_valid_media_id(id: &str) -> bool {
    id.len() == 32 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

#[must_use]
pub fn sanitize_filename(raw: &str) -> String {
    let tail = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = tail
        .chars()
        .filter(|c| !c.is_control() && *c != '\0')
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.');
    let truncated: String = trimmed.chars().take(180).collect();
    let final_name = truncated.trim();
    if final_name.is_empty() {
        "attachment.bin".to_string()
    } else {
        final_name.to_string()
    }
}

#[must_use]
pub fn sanitize_mime_type(raw: &str) -> String {
    let lowered = raw.trim().to_ascii_lowercase();
    let base = lowered.split(';').next().unwrap_or("").trim();
    let valid = base.contains('/')
        && base.len() <= 128
        && base.bytes().all(|b| {
            b.is_ascii_lowercase() || b.is_ascii_digit() || matches!(b, b'/' | b'-' | b'.' | b'+')
        });
    if valid {
        base.to_string()
    } else {
        "application/octet-stream".to_string()
    }
}

fn sanitize_channel_name(raw: &str) -> Result<String, ServerError> {
    let trimmed: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_CHANNEL_NAME_CHARS)
        .collect();
    if trimmed.is_empty() {
        return Err(ServerError::Store("channel name cannot be empty".into()));
    }
    Ok(trimmed)
}

fn sanitize_channel_description(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .take(MAX_CHANNEL_DESCRIPTION_CHARS)
        .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn blob_cleanup_respects_shared_and_legacy_references() {
        let mut conn = Connection::open_in_memory().expect("open");
        let tx = conn.transaction().expect("transaction");
        tx.execute_batch(
            "CREATE TABLE attachments (media_id TEXT PRIMARY KEY, blob_id TEXT);
             CREATE INDEX idx_attachments_blob_id ON attachments (blob_id);
             CREATE TABLE media_blobs (blob_id TEXT PRIMARY KEY);
             INSERT INTO attachments VALUES ('legacy', NULL), ('alias', 'shared'), ('other', 'shared');
             INSERT INTO media_blobs VALUES ('legacy'), ('shared'), ('alias');",
        ).expect("fixture");
        assert!(!blobs::cleanup_blob_if_unreferenced(&tx, "legacy").expect("legacy"));
        assert!(blobs::cleanup_blob_if_unreferenced(&tx, "alias").expect("alias"));
        tx.execute("DELETE FROM attachments WHERE media_id = 'alias'", [])
            .expect("unlink");
        assert!(!blobs::cleanup_blob_if_unreferenced(&tx, "shared").expect("shared"));
        tx.execute("DELETE FROM attachments WHERE media_id = 'other'", [])
            .expect("unlink last");
        assert!(blobs::cleanup_blob_if_unreferenced(&tx, "shared").expect("unused"));
    }

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("mumina-store-{tag}-{}", std::process::id()))
    }

    #[tokio::test]
    async fn message_crud_pagination_and_encryption_at_rest() {
        let dir = temp_dir("msg-crud");
        let _ = fs::remove_dir_all(&dir);

        let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open store");
        let alice = [0x11u8; 32];
        let bob = [0x22u8; 32];

        let m1 = store
            .insert_message(1, alice, "Alice".into(), "secret-alpha".into(), None)
            .await
            .expect("insert m1");
        let m2 = store
            .insert_message(1, bob, "Bob".into(), "secret-beta".into(), None)
            .await
            .expect("insert m2");
        let m3 = store
            .insert_message(1, alice, "Alice".into(), "secret-gamma".into(), None)
            .await
            .expect("insert m3");

        // Verify SQLite does not store plaintext message bodies.
        {
            let conn = Connection::open(dir.join("mumina.db")).expect("raw sqlite");
            let ct: Vec<u8> = conn
                .query_row(
                    "SELECT body_ciphertext FROM messages WHERE id = ?1",
                    params![m1.id],
                    |r| r.get(0),
                )
                .expect("raw row");
            assert!(
                !ct.windows(b"secret-alpha".len())
                    .any(|w| w == b"secret-alpha")
            );
        }

        // Bob cannot edit Alice's message.
        assert!(
            store
                .edit_message(m1.id, bob, "hijacked".into())
                .await
                .is_err()
        );

        let edited = store
            .edit_message(m1.id, alice, "secret-alpha-edited".into())
            .await
            .expect("edit m1");
        assert!(edited.edited_at_unix_ms.is_some());
        assert_eq!(edited.body, "secret-alpha-edited");

        let (page1, has_more1) = store.fetch_history(1, None, 2).await.expect("page1");
        assert!(has_more1);
        assert_eq!(page1.len(), 2);
        assert_eq!(page1[0].id, m2.id);
        assert_eq!(page1[1].id, m3.id);

        let (page2, has_more2) = store
            .fetch_history(1, Some(page1[0].id), 2)
            .await
            .expect("page2");
        assert!(!has_more2);
        assert_eq!(page2.len(), 1);
        assert_eq!(page2[0].body, "secret-alpha-edited");

        let (ch, del_id, del_ts) = store
            .delete_message(m2.id, bob, false)
            .await
            .expect("delete");
        assert_eq!(ch, 1);
        assert_eq!(del_id, m2.id);
        assert!(del_ts > 0);

        let (all, _) = store.fetch_history(1, None, 10).await.expect("all");
        assert_eq!(all[1].body, "");
        assert!(all[1].deleted_at_unix_ms.is_some());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn resume_and_dedup_publish_only_on_commit() {
        use mumina_protocol::{
            ChunkUploadAck, ChunkedUploadInit, ChunkedUploadInitResponse as Init, FilesFrame,
            MediaDetails, UploadOptions,
        };
        let dir = temp_dir("library-resume");
        let _ = fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1 << 20, 1 << 20).unwrap();
        let user = [37; 32];
        let bytes = vec![42u8; 65536];
        let req = ChunkedUploadInit {
            options: UploadOptions {
                library: true,
                details: MediaDetails {
                    modified_ms: Some(42),
                    dimensions: Some((512, 256)),
                    duration_ms: Some(1300),
                },
            },
            channel_id: 1,
            filename: "example.mp4".into(),
            mime_type: "video/mp4".into(),
            byte_len: 131072,
            content_sha256: Sha256::digest(bytes.repeat(2)).into(),
            chunk_size: 65536,
            resume_upload_id: None,
        };
        let mut changes = store.subscribe_library();
        let Init::Ready { upload_id, .. } =
            store.init_chunked_upload(user, req.clone()).await.unwrap()
        else {
            panic!("new")
        };
        let hash = Sha256::digest(&bytes).into();
        store
            .append_upload_chunk(upload_id.clone(), 0, hash, bytes.clone())
            .await
            .unwrap();
        store.release_chunked_upload(upload_id.clone(), false).await;
        assert!(changes.try_recv().is_err());
        let Init::Ready {
            upload_id: resumed,
            next_offset,
            ..
        } = store.init_chunked_upload(user, req.clone()).await.unwrap()
        else {
            panic!("resume")
        };
        assert_eq!(resumed, upload_id);
        assert_eq!(next_offset, 65536);
        let ChunkUploadAck::Complete(meta) = store
            .append_upload_chunk(resumed, next_offset, hash, bytes)
            .await
            .unwrap()
        else {
            panic!("complete")
        };
        let Init::Deduplicated(copy) = store.init_chunked_upload(user, req.clone()).await.unwrap()
        else {
            panic!("dedup")
        };
        assert_ne!(meta.media_id, copy.media_id);
        let FilesFrame::Upsert(first) = changes.try_recv().unwrap() else {
            panic!("missing first upsert")
        };
        assert!(first.in_library);
        assert_eq!(first.meta, meta);
        assert_eq!(first.meta.details, req.options.details);

        // The deduplicated re-upload replaces the earlier duplicate in the file browser so
        // identical content is never shown twice.
        let mut second_upsert = None;
        let mut removed_first = false;
        while let Ok(frame) = changes.try_recv() {
            match frame {
                FilesFrame::Removed { media_id } if media_id == meta.media_id => {
                    removed_first = true;
                }
                FilesFrame::Upsert(file) => second_upsert = Some(file),
                _ => {}
            }
        }
        let second = second_upsert.expect("missing second upsert");
        assert!(second.in_library);
        assert_eq!(second.meta.details, req.options.details);
        assert!(removed_first || second.meta.media_id == meta.media_id);
        let listed: Vec<_> = store
            .list_shared_files()
            .await
            .unwrap()
            .into_iter()
            .flatten()
            .collect();
        assert_eq!(listed.len(), 1);
        let _ = fs::remove_dir_all(&dir);
    }
    #[tokio::test]
    async fn media_streaming_encryption_tamper_detection_and_quota() {
        let dir = temp_dir("media");
        let _ = fs::remove_dir_all(&dir);

        let max_upload = 256 * 1024;
        let max_total = 250 * 1024;
        let store = ServerStore::open(&dir, max_upload, max_total).expect("open store");
        let alice = [0x33u8; 32];

        // Build >2 chunks (150 KiB) of recognizable repeating ASCII payload.
        let payload: Vec<u8> = b"MUMINA_SECRET_MEDIA_PATTERN_"
            .iter()
            .copied()
            .cycle()
            .take(150 * 1024)
            .collect();
        let expected_sha: [u8; 32] = Sha256::digest(&payload).into();

        store
            .check_media_quota(payload.len() as u64)
            .await
            .expect("quota ok");

        let (tx, rx) = mpsc::channel(4);
        let payload_clone = payload.clone();
        tokio::spawn(async move {
            for chunk in payload_clone.chunks(MEDIA_CHUNK_PLAINTEXT_LEN) {
                let _ = tx.send(chunk.to_vec()).await;
            }
        });

        let meta = store
            .store_media_stream(
                1,
                alice,
                "../../etc/passwd\\..\\evil.png".into(),
                "IMAGE/PNG; charset=utf-8".into(),
                payload.len() as u64,
                expected_sha,
                rx,
            )
            .await
            .expect("store media");

        assert!(is_valid_media_id(&meta.media_id));
        assert_eq!(meta.filename, "evil.png");
        assert_eq!(meta.mime_type, "image/png");
        assert_eq!(meta.byte_len, payload.len() as u64);

        // Verify disk blob does not leak plaintext.
        let enc_path = dir.join("media").join(format!("{}.enc", meta.media_id));
        let disk_bytes = fs::read(&enc_path).expect("read enc blob");
        assert!(
            !disk_bytes
                .windows(b"MUMINA_SECRET_MEDIA_PATTERN_".len())
                .any(|w| w == b"MUMINA_SECRET_MEDIA_PATTERN_")
        );

        // Download and verify byte-exact round trip.
        let (dl_meta, dl_sha, mut dl_rx) = store
            .open_media_download(meta.media_id.clone())
            .await
            .expect("open download");
        assert_eq!(dl_meta, meta);
        assert_eq!(dl_sha, expected_sha);

        let mut recovered = Vec::new();
        while let Some(res) = dl_rx.recv().await {
            recovered.extend_from_slice(&res.expect("chunk ok"));
        }
        assert_eq!(recovered, payload);

        // Second upload of same size exceeds 300 KiB total quota.
        assert!(store.check_media_quota(payload.len() as u64).await.is_err());

        // Tampering with encrypted blob on disk must fail AEAD authentication.
        let mut tampered = disk_bytes;
        tampered[10] ^= 0xff;
        fs::write(&enc_path, tampered).expect("write tampered");

        let (_, _, mut bad_rx) = store
            .open_media_download(meta.media_id)
            .await
            .expect("open tampered");
        let first_chunk = bad_rx.recv().await.expect("first chunk result");
        assert!(first_chunk.is_err());

        let _ = fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn channel_crud_and_persistence() {
        let dir = temp_dir("channels");
        let _ = fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open store");

        let initial = store.load_channels_sync().expect("load initial");
        assert_eq!(initial.len(), 2);
        assert_eq!(initial[0].name, "Lobby");
        assert!(initial[0].is_default);

        // Reject empty name
        assert!(
            store
                .create_channel("   ".into(), "desc".into())
                .await
                .is_err()
        );

        let created = store
            .create_channel("Gaming".into(), "Squad room".into())
            .await
            .expect("create channel");
        assert_eq!(created.name, "Gaming");
        assert_eq!(created.description, "Squad room");
        assert!(!created.is_default);

        let updated = store
            .update_channel(created.id, "Co-op".into(), "Updated".into())
            .await
            .expect("update channel");
        assert_eq!(updated.name, "Co-op");
        assert_eq!(updated.description, "Updated");

        // Default channel cannot be deleted
        assert!(store.delete_channel(initial[0].id).await.is_err());

        // Reopen store to verify persistence
        drop(store);
        let reopened =
            ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("reopen store");
        let after_reopen = reopened.load_channels_sync().expect("load after reopen");
        assert!(
            after_reopen
                .iter()
                .any(|c| c.id == created.id && c.name == "Co-op")
        );

        let deleted_id = reopened
            .delete_channel(created.id)
            .await
            .expect("delete channel");
        assert_eq!(deleted_id, created.id);
        let final_list = reopened.load_channels_sync().expect("load final");
        assert!(!final_list.iter().any(|c| c.id == created.id));

        let _ = fs::remove_dir_all(&dir);
    }
}
