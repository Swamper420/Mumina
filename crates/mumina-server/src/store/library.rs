//! Shared Files library storage: listing every shared file, publishing uploads to the library,
//! renaming and removing library files, and the change feed pushed to open Files streams.
//!
//! A file is listed while it is in the library (`attachments.library = 1`) or a live chat
//! message carries it, and its channel still exists. Chat attachments are never deleted here:
//! bots reuse uploaded `media_id`s across messages.

use std::collections::HashMap;
use std::fs;
use std::sync::Arc;

use mumina_protocol::{FILES_LIST_PAGE, FilesFrame, PublicKeyBytes, SharedFileDto};
use rusqlite::{Connection, OptionalExtension, params};
use tokio::sync::broadcast;

use super::{
    ServerStore, ServerStoreInner, StoredAttachmentMeta, decode_attachment_meta, is_valid_media_id,
    sanitize_filename,
};
use crate::config::ServerError;

/// Change events buffered per Files stream before it is told to resync.
pub(super) const LIBRARY_EVENT_CAPACITY: usize = 256;

const LISTED_FILE_SELECT: &str = "SELECT a.media_id, a.channel_id, a.uploader_pubkey, a.byte_len,
            a.meta_nonce, a.meta_ciphertext, a.created_at_ms, a.library,
            (SELECT MAX(ma.message_id) FROM message_attachments ma
              JOIN messages m ON m.id = ma.message_id
              WHERE ma.attachment_id = a.media_id AND m.deleted_at_ms IS NULL),
            kp.last_nickname, COALESCE(kp.is_bot, 0), a.content_sha256
     FROM attachments a
     JOIN channels c ON c.id = a.channel_id
     LEFT JOIN known_peers kp ON kp.pubkey = a.uploader_pubkey";

/// Add the library columns and indexes to databases created before the Files library.
pub(super) fn migrate(conn: &Connection) -> Result<(), ServerError> {
    if !has_column(conn, "attachments", "library")? {
        conn.execute_batch(
            "ALTER TABLE attachments ADD COLUMN library INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    if !has_column(conn, "known_peers", "is_bot")? {
        conn.execute_batch(
            "ALTER TABLE known_peers ADD COLUMN is_bot INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_messages_attachment_id ON messages (attachment_id);
         CREATE INDEX IF NOT EXISTS idx_attachments_created ON attachments (created_at_ms DESC);",
    )?;
    Ok(())
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, ServerError> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}

fn read_listed_row(
    inner: &ServerStoreInner,
    row: &rusqlite::Row<'_>,
) -> Result<Option<SharedFileDto>, ServerError> {
    let media_id: String = row.get(0)?;
    let channel_raw: i64 = row.get(1)?;
    let uploader: Vec<u8> = row.get(2)?;
    let byte_len: i64 = row.get(3)?;
    let meta_nonce: Vec<u8> = row.get(4)?;
    let meta_ct: Vec<u8> = row.get(5)?;
    let created_at_unix_ms: i64 = row.get(6)?;
    let in_library = row.get::<_, i64>(7)? != 0;
    let message_id: Option<i64> = row.get(8)?;
    let nickname: Option<String> = row.get(9)?;
    let is_bot = row.get::<_, i64>(10)? != 0;
    if !in_library && message_id.is_none() {
        return Ok(None);
    }
    let channel_id = u16::try_from(channel_raw)
        .map_err(|_| ServerError::Store("corrupt attachment channel_id".into()))?;
    let uploader_pubkey: PublicKeyBytes = uploader
        .try_into()
        .map_err(|_| ServerError::Store("corrupt uploader_pubkey".into()))?;
    let meta = decode_attachment_meta(
        &inner.storage_key,
        &media_id,
        byte_len,
        &meta_nonce,
        &meta_ct,
    )?;
    Ok(Some(SharedFileDto {
        meta,
        channel_id,
        uploader_pubkey,
        uploader_nickname: nickname.unwrap_or_else(|| "unknown".to_string()),
        uploader_is_bot: is_bot,
        created_at_unix_ms,
        in_library,
        message_id,
    }))
}

/// The listing entry of `media_id`, or `None` when it is not listed.
fn load_listed(
    inner: &ServerStoreInner,
    conn: &Connection,
    media_id: &str,
) -> Result<Option<SharedFileDto>, ServerError> {
    let mut stmt = conn.prepare(&format!("{LISTED_FILE_SELECT} WHERE a.media_id = ?1"))?;
    let mut rows = stmt.query(params![media_id])?;
    match rows.next()? {
        Some(row) => read_listed_row(inner, row),
        None => Ok(None),
    }
}

/// Push the current deduplicated listing state for `media_id` (and any duplicates sharing its
/// `content_sha256`) to every open Files stream.
pub(super) fn notify_file(inner: &ServerStoreInner, conn: &Connection, media_id: &str) {
    if inner.library_tx.receiver_count() == 0 {
        return;
    }
    let sha256: Option<Vec<u8>> = conn
        .query_row(
            "SELECT content_sha256 FROM attachments WHERE media_id = ?1",
            params![media_id],
            |r| r.get(0),
        )
        .optional()
        .ok()
        .flatten();
    notify_file_for_sha(inner, conn, media_id, sha256.as_deref());
}

fn notify_file_for_sha(
    inner: &ServerStoreInner,
    conn: &Connection,
    media_id: &str,
    sha256: Option<&[u8]>,
) {
    if inner.library_tx.receiver_count() == 0 {
        return;
    }
    let Some(hash) = sha256.filter(|h| !h.is_empty()) else {
        let frame = match load_listed(inner, conn, media_id) {
            Ok(Some(file)) => FilesFrame::Upsert(file),
            Ok(None) => FilesFrame::Removed {
                media_id: media_id.to_string(),
            },
            Err(err) => {
                tracing::warn!(error = %err, "could not load a changed shared file; asking clients to resync");
                FilesFrame::Resync
            }
        };
        let _ = inner.library_tx.send(frame);
        return;
    };

    let group = load_listed_by_sha256(inner, conn, hash);
    match group {
        Ok(mut files) => {
            if files.is_empty() {
                let _ = inner.library_tx.send(FilesFrame::Removed {
                    media_id: media_id.to_string(),
                });
                return;
            }
            let winner = files.remove(0);
            if winner.meta.media_id != media_id {
                let _ = inner.library_tx.send(FilesFrame::Removed {
                    media_id: media_id.to_string(),
                });
            }
            for loser in files {
                if loser.meta.media_id != media_id {
                    let _ = inner.library_tx.send(FilesFrame::Removed {
                        media_id: loser.meta.media_id,
                    });
                }
            }
            let _ = inner.library_tx.send(FilesFrame::Upsert(winner));
        }
        Err(err) => {
            tracing::warn!(error = %err, "could not load a changed shared file; asking clients to resync");
            let _ = inner.library_tx.send(FilesFrame::Resync);
        }
    }
}

/// Every listed row sharing `sha256`, winner first (`in_library` preferred, then newest).
fn load_listed_by_sha256(
    inner: &ServerStoreInner,
    conn: &Connection,
    sha256: &[u8],
) -> Result<Vec<SharedFileDto>, ServerError> {
    let mut stmt = conn.prepare(&format!(
        "{LISTED_FILE_SELECT}
         WHERE a.content_sha256 = ?1
           AND (a.library = 1
                OR EXISTS (SELECT 1 FROM message_attachments ma
                           JOIN messages m ON m.id = ma.message_id
                           WHERE ma.attachment_id = a.media_id AND m.deleted_at_ms IS NULL))
         ORDER BY a.library DESC, a.created_at_ms DESC, a.media_id ASC"
    ))?;
    let mut rows = stmt.query(params![sha256])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        if let Some(file) = read_listed_row(inner, row)? {
            out.push(file);
        }
    }
    Ok(out)
}

/// Ask every open Files stream to list again (e.g. a channel and its files went away).
pub(super) fn notify_resync(inner: &ServerStoreInner) {
    let _ = inner.library_tx.send(FilesFrame::Resync);
}

/// Uploader and library flag of `media_id` (its channel must still exist).
fn load_owner(conn: &Connection, media_id: &str) -> Result<(PublicKeyBytes, bool), ServerError> {
    let row = conn
        .query_row(
            "SELECT a.uploader_pubkey, a.library
             FROM attachments a JOIN channels c ON c.id = a.channel_id
             WHERE a.media_id = ?1",
            params![media_id],
            |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, i64>(1)?)),
        )
        .optional()?;
    let Some((uploader, library)) = row else {
        return Err(ServerError::Store("file not found".into()));
    };
    let uploader: PublicKeyBytes = uploader
        .try_into()
        .map_err(|_| ServerError::Store("corrupt uploader_pubkey".into()))?;
    Ok((uploader, library != 0))
}

fn check_manage(
    uploader: &PublicKeyBytes,
    requester: &PublicKeyBytes,
    is_admin: bool,
) -> Result<(), ServerError> {
    if uploader == requester || is_admin {
        Ok(())
    } else {
        Err(ServerError::Store(
            "only the uploader or an admin can change this file".into(),
        ))
    }
}

/// Outcome of `ServerStore::remove_from_library`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibraryRemoval {
    /// The file and its encrypted blob were deleted.
    Deleted,
    /// The file left the library but stays attached to a chat message.
    KeptInChat,
}

impl ServerStore {
    /// Receive library change events (`Upsert` / `Removed` / `Resync`).
    #[must_use]
    pub fn subscribe_library(&self) -> broadcast::Receiver<FilesFrame> {
        self.inner.library_tx.subscribe()
    }

    /// Every listed file (deduplicated by `content_sha256`, preferring library entries then
    /// newest), newest first, split into `FILES_LIST_PAGE`-sized pages.
    pub async fn list_shared_files(&self) -> Result<Vec<Vec<SharedFileDto>>, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let mut stmt = conn.prepare(&format!(
                "{LISTED_FILE_SELECT}
                 WHERE a.library = 1
                    OR EXISTS (SELECT 1 FROM message_attachments ma
                               JOIN messages m ON m.id = ma.message_id
                               WHERE ma.attachment_id = a.media_id AND m.deleted_at_ms IS NULL)
                 ORDER BY a.library DESC, a.created_at_ms DESC, a.media_id ASC"
            ))?;
            let mut rows = stmt.query([])?;
            let mut seen_sha: HashMap<Vec<u8>, ()> = HashMap::new();
            let mut unique: Vec<SharedFileDto> = Vec::new();
            while let Some(row) = rows.next()? {
                let sha256: Vec<u8> = row.get(11).unwrap_or_default();
                if !sha256.is_empty() && seen_sha.contains_key(&sha256) {
                    continue;
                }
                match read_listed_row(&inner, row) {
                    Ok(Some(file)) => {
                        if !sha256.is_empty() {
                            seen_sha.insert(sha256, ());
                        }
                        unique.push(file);
                    }
                    Ok(None) => {}
                    // One corrupt row must not hide the whole library.
                    Err(err) => tracing::warn!(error = %err, "skipping unreadable shared file"),
                }
            }
            unique.sort_by(|a, b| {
                b.created_at_unix_ms
                    .cmp(&a.created_at_unix_ms)
                    .then_with(|| a.meta.media_id.cmp(&b.meta.media_id))
            });
            let mut pages: Vec<Vec<SharedFileDto>> = unique
                .chunks(FILES_LIST_PAGE)
                .map(<[SharedFileDto]>::to_vec)
                .collect();
            if pages.is_empty() {
                pages.push(Vec::new());
            }
            Ok(pages)
        })
        .await
        .map_err(|e| ServerError::Store(format!("list_shared_files task failed: {e}")))?
    }

    /// Publish an uploaded file to the library.
    pub async fn add_to_library(
        &self,
        media_id: String,
        requester: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<SharedFileDto, ServerError> {
        if !is_valid_media_id(&media_id) {
            return Err(ServerError::Store("invalid media_id".into()));
        }
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let (uploader, _) = load_owner(&conn, &media_id)?;
            check_manage(&uploader, &requester, is_admin)?;
            conn.execute(
                "UPDATE attachments SET library = 1 WHERE media_id = ?1",
                params![&media_id],
            )?;
            notify_file(&inner, &conn, &media_id);
            load_listed(&inner, &conn, &media_id)?
                .ok_or_else(|| ServerError::Store("file not found".into()))
        })
        .await
        .map_err(|e| ServerError::Store(format!("add_to_library task failed: {e}")))?
    }

    /// Rename a library file. Chat-only attachments keep their name.
    pub async fn rename_shared_file(
        &self,
        media_id: String,
        requester: PublicKeyBytes,
        is_admin: bool,
        filename: String,
    ) -> Result<SharedFileDto, ServerError> {
        if !is_valid_media_id(&media_id) {
            return Err(ServerError::Store("invalid media_id".into()));
        }
        if filename.trim().trim_start_matches('.').trim().is_empty() {
            return Err(ServerError::Store("file name cannot be empty".into()));
        }
        let safe_name = sanitize_filename(&filename);
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;
            let (uploader, in_library) = load_owner(&tx, &media_id)?;
            check_manage(&uploader, &requester, is_admin)?;
            if !in_library {
                return Err(ServerError::Store(
                    "only library files can be renamed".into(),
                ));
            }
            let (byte_len, nonce, ct): (i64, Vec<u8>, Vec<u8>) = tx.query_row(
                "SELECT byte_len, meta_nonce, meta_ciphertext FROM attachments WHERE media_id = ?1",
                params![&media_id],
                |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
            )?;
            let old = decode_attachment_meta(&inner.storage_key, &media_id, byte_len, &nonce, &ct)?;
            let meta_bytes = serde_json::to_vec(&StoredAttachmentMeta {
                details: old.details,
                filename: safe_name,
                mime_type: old.mime_type,
            })
            .map_err(|e| ServerError::Store(format!("metadata encode failed: {e}")))?;
            let (meta_nonce, meta_ciphertext) = inner
                .storage_key
                .encrypt_attachment_meta(&media_id, &meta_bytes)?;
            tx.execute(
                "UPDATE attachments SET meta_nonce = ?1, meta_ciphertext = ?2 WHERE media_id = ?3",
                params![meta_nonce.as_slice(), meta_ciphertext.as_slice(), &media_id],
            )?;
            tx.commit()?;
            notify_file(&inner, &conn, &media_id);
            load_listed(&inner, &conn, &media_id)?
                .ok_or_else(|| ServerError::Store("file not found".into()))
        })
        .await
        .map_err(|e| ServerError::Store(format!("rename_shared_file task failed: {e}")))?
    }

    /// Take a file out of the library, deleting it (and its encrypted blob) unless a live chat
    /// message still carries it.
    pub async fn remove_from_library(
        &self,
        media_id: String,
        requester: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<LibraryRemoval, ServerError> {
        if !is_valid_media_id(&media_id) {
            return Err(ServerError::Store("invalid media_id".into()));
        }
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;
            let (uploader, in_library) = load_owner(&tx, &media_id)?;
            check_manage(&uploader, &requester, is_admin)?;
            if !in_library {
                return Err(ServerError::Store("the file is not in the library".into()));
            }
            // Deleted messages drop their attachment_id, so any reference is a live message.
            let in_chat: bool = tx.query_row(
                "SELECT EXISTS (SELECT 1 FROM message_attachments ma
                                JOIN messages m ON m.id = ma.message_id
                                WHERE ma.attachment_id = ?1 AND m.deleted_at_ms IS NULL)",
                params![&media_id],
                |r| r.get(0),
            )?;
            let mut blob_to_delete: Option<String> = None;
            let mut deleted_sha256: Option<Vec<u8>> = None;
            let outcome = if in_chat {
                tx.execute(
                    "UPDATE attachments SET library = 0 WHERE media_id = ?1",
                    params![&media_id],
                )?;
                LibraryRemoval::KeptInChat
            } else {
                let (blob_id, sha256): (String, Vec<u8>) = tx.query_row(
                    "SELECT COALESCE(blob_id, media_id), content_sha256 FROM attachments WHERE media_id = ?1",
                    params![&media_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )?;
                deleted_sha256 = Some(sha256);
                tx.execute(
                    "DELETE FROM attachments WHERE media_id = ?1",
                    params![&media_id],
                )?;
                if super::blobs::cleanup_blob_if_unreferenced(&tx, &blob_id)? {
                    blob_to_delete = Some(blob_id);
                }
                LibraryRemoval::Deleted
            };
            tx.commit()?;
            if let Some(blob_id) = blob_to_delete {
                let blob = inner.media_dir.join(format!("{blob_id}.enc"));
                if let Err(err) = fs::remove_file(&blob) {
                    tracing::warn!(error = %err, "could not delete a removed file's blob");
                }
            }
            if let Some(sha) = deleted_sha256.as_deref() {
                notify_file_for_sha(&inner, &conn, &media_id, Some(sha));
            } else {
                notify_file(&inner, &conn, &media_id);
            }
            Ok(outcome)
        })
        .await
        .map_err(|e| ServerError::Store(format!("remove_from_library task failed: {e}")))?
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use mumina_crypto::MEDIA_CHUNK_PLAINTEXT_LEN;
    use sha2::{Digest, Sha256};
    use tokio::sync::mpsc;

    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!("mumina-library-{tag}-{}", std::process::id()))
    }

    async fn upload(
        store: &ServerStore,
        channel: u16,
        owner: PublicKeyBytes,
        name: &str,
    ) -> String {
        let payload = format!("contents of {name}").into_bytes();
        let sha: [u8; 32] = Sha256::digest(&payload).into();
        let (tx, rx) = mpsc::channel(4);
        let data = payload.clone();
        tokio::spawn(async move {
            for chunk in data.chunks(MEDIA_CHUNK_PLAINTEXT_LEN) {
                let _ = tx.send(chunk.to_vec()).await;
            }
        });
        store
            .store_media_stream(
                channel,
                owner,
                name.into(),
                "text/plain".into(),
                payload.len() as u64,
                sha,
                rx,
            )
            .await
            .expect("upload")
            .media_id
    }

    async fn listed(store: &ServerStore) -> Vec<SharedFileDto> {
        store
            .list_shared_files()
            .await
            .expect("list")
            .into_iter()
            .flatten()
            .collect()
    }

    #[tokio::test]
    async fn library_add_rename_remove_and_permissions() {
        let dir = temp_dir("crud");
        let _ = std::fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
        let alice = [0x11u8; 32];
        let bob = [0x22u8; 32];
        store
            .upsert_known_peer(alice, "Alice".into(), false)
            .await
            .expect("peer");
        let mut feed = store.subscribe_library();

        // An upload that is neither published nor posted is not listed.
        let id = upload(&store, 1, alice, "notes.txt").await;
        assert!(listed(&store).await.is_empty());

        // Only the uploader (or an admin) may publish it.
        assert!(store.add_to_library(id.clone(), bob, false).await.is_err());
        let file = store
            .add_to_library(id.clone(), alice, false)
            .await
            .expect("publish");
        assert!(file.in_library);
        assert_eq!(file.message_id, None);
        assert_eq!(file.uploader_nickname, "Alice");
        assert_eq!(file.meta.filename, "notes.txt");
        assert!(matches!(feed.recv().await, Ok(FilesFrame::Upsert(f)) if f.meta.media_id == id));
        assert_eq!(listed(&store).await.len(), 1);

        // Rename: uploader or admin, sanitized, empty names refused.
        assert!(
            store
                .rename_shared_file(id.clone(), bob, false, "x.txt".into())
                .await
                .is_err()
        );
        assert!(
            store
                .rename_shared_file(id.clone(), alice, false, "  ..  ".into())
                .await
                .is_err()
        );
        let renamed = store
            .rename_shared_file(id.clone(), bob, true, "../Plans/final.txt".into())
            .await
            .expect("admin rename");
        assert_eq!(renamed.meta.filename, "final.txt");
        assert_eq!(renamed.meta.mime_type, "text/plain");
        assert!(
            matches!(feed.recv().await, Ok(FilesFrame::Upsert(f)) if f.meta.filename == "final.txt")
        );

        // Removing an unposted library file deletes it and its blob.
        assert!(
            store
                .remove_from_library(id.clone(), bob, false)
                .await
                .is_err()
        );
        let blob = dir.join("media").join(format!("{id}.enc"));
        assert!(blob.exists());
        assert_eq!(
            store
                .remove_from_library(id.clone(), alice, false)
                .await
                .expect("remove"),
            LibraryRemoval::Deleted
        );
        assert!(!blob.exists());
        assert!(
            matches!(feed.recv().await, Ok(FilesFrame::Removed { media_id }) if media_id == id)
        );
        assert!(listed(&store).await.is_empty());
        assert!(store.attachment_meta(id).await.is_err());

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn chat_attachments_are_listed_while_their_message_lives() {
        let dir = temp_dir("chat");
        let _ = std::fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
        let alice = [0x11u8; 32];
        let bot = [0x33u8; 32];
        store
            .upsert_known_peer(bot, "Music".into(), true)
            .await
            .expect("peer");

        let thumb = upload(&store, 2, bot, "cover.jpg").await;
        let first = store
            .insert_message(
                2,
                bot,
                "Music".into(),
                "Playing".into(),
                Some(thumb.clone()),
            )
            .await
            .expect("post");
        let second = store
            .insert_message(2, bot, "Music".into(), "Again".into(), Some(thumb.clone()))
            .await
            .expect("repost");
        let files = listed(&store).await;
        assert_eq!(
            files.len(),
            1,
            "one entry per file, however often it was posted"
        );
        assert_eq!(files[0].message_id, Some(second.id));
        assert!(files[0].uploader_is_bot);
        assert!(!files[0].in_library);

        // A chat-only file cannot be renamed or removed through the library.
        assert!(
            store
                .rename_shared_file(thumb.clone(), bot, false, "x.jpg".into())
                .await
                .is_err()
        );
        assert!(
            store
                .remove_from_library(thumb.clone(), bot, false)
                .await
                .is_err()
        );

        store
            .delete_message(second.id, bot, false)
            .await
            .expect("delete");
        assert_eq!(listed(&store).await[0].message_id, Some(first.id));
        store
            .delete_message(first.id, bot, false)
            .await
            .expect("delete");
        assert!(listed(&store).await.is_empty());
        // The blob stays: bots reuse uploaded media ids.
        assert!(store.attachment_meta(thumb).await.is_ok());

        // A published file that is also posted stays in chat when it leaves the library.
        let doc = upload(&store, 1, alice, "doc.pdf").await;
        store
            .add_to_library(doc.clone(), alice, false)
            .await
            .expect("publish");
        let post = store
            .insert_message(1, alice, "Alice".into(), String::new(), Some(doc.clone()))
            .await
            .expect("post");
        assert_eq!(
            store
                .remove_from_library(doc.clone(), alice, false)
                .await
                .expect("remove"),
            LibraryRemoval::KeptInChat
        );
        let files = listed(&store).await;
        assert_eq!(files.len(), 1);
        assert!(!files[0].in_library);
        assert_eq!(files[0].message_id, Some(post.id));

        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn files_of_deleted_channels_are_hidden_and_the_schema_migrates_once() {
        let dir = temp_dir("channels");
        let _ = std::fs::remove_dir_all(&dir);
        let alice = [0x11u8; 32];
        {
            let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
            let channel = store
                .create_channel("Temp".into(), String::new())
                .await
                .expect("channel");
            let id = upload(&store, channel.id, alice, "a.txt").await;
            store
                .add_to_library(id, alice, false)
                .await
                .expect("publish");
            assert_eq!(listed(&store).await.len(), 1);
            let mut feed = store.subscribe_library();
            store.delete_channel(channel.id).await.expect("delete");
            assert!(matches!(feed.recv().await, Ok(FilesFrame::Resync)));
            assert!(listed(&store).await.is_empty());
        }
        // Reopening runs the migration again without failing.
        let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("reopen");
        assert!(listed(&store).await.is_empty());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn listings_are_paged() {
        let dir = temp_dir("pages");
        let _ = std::fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1024 * 1024, 100 * 1024 * 1024).expect("open");
        let alice = [0x11u8; 32];
        for i in 0..(FILES_LIST_PAGE + 3) {
            let id = upload(&store, 1, alice, &format!("f{i}.txt")).await;
            store
                .add_to_library(id, alice, false)
                .await
                .expect("publish");
        }
        let pages = store.list_shared_files().await.expect("list");
        assert_eq!(pages.len(), 2);
        assert_eq!(pages[0].len(), FILES_LIST_PAGE);
        assert_eq!(pages[1].len(), 3);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[tokio::test]
    async fn duplicate_uploads_with_same_content_are_listed_once() {
        let dir = temp_dir("dedup");
        let _ = std::fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
        let alice = [0x11u8; 32];
        let bob = [0x22u8; 32];

        // Upload the exact same bytes twice (two distinct media_ids, same content_sha256).
        let id1 = upload(&store, 1, alice, "same.txt").await;
        let id2 = upload(&store, 1, bob, "same.txt").await;
        assert_ne!(id1, id2);

        let m1 = store
            .insert_message(1, alice, "Alice".into(), "first".into(), Some(id1.clone()))
            .await
            .expect("post 1");
        assert_eq!(listed(&store).await.len(), 1);

        let mut feed = store.subscribe_library();
        let m2 = store
            .insert_message(1, bob, "Bob".into(), "second".into(), Some(id2.clone()))
            .await
            .expect("post 2");
        let files = listed(&store).await;
        assert_eq!(files.len(), 1, "identical uploads should not duplicate");

        // Drain feed events and verify no duplicate remains.
        let mut seen_upsert = false;
        while let Ok(frame) = feed.try_recv() {
            if matches!(frame, FilesFrame::Upsert(_)) {
                seen_upsert = true;
            }
        }
        assert!(seen_upsert);

        // Publishing id1 to the library makes id1 the canonical representative.
        store
            .add_to_library(id1.clone(), alice, false)
            .await
            .expect("publish id1");
        let files = listed(&store).await;
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].meta.media_id, id1);
        assert!(files[0].in_library);

        // Deleting both chat messages and removing id1 leaves the listing empty.
        store
            .delete_message(m1.id, alice, false)
            .await
            .expect("del m1");
        store
            .delete_message(m2.id, bob, false)
            .await
            .expect("del m2");
        assert_eq!(listed(&store).await.len(), 1);
        store
            .remove_from_library(id1, alice, false)
            .await
            .expect("remove id1");
        assert!(listed(&store).await.is_empty());

        let _ = std::fs::remove_dir_all(&dir);
    }
}
