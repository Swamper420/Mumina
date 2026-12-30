//! Shared Files library storage: listing every shared file, publishing uploads to the library,
//! renaming and removing library files, and the change feed pushed to open Files streams.
//!
//! A file is listed while it is in the library (`attachments.library = 1`) or a live chat
//! message carries it, and its channel still exists. Chat attachments are never deleted here
//! (see `posted_files` for that): bots reuse uploaded `media_id`s across messages.

use std::collections::{HashMap, HashSet};
use std::fs;
use std::sync::Arc;

use mumina_protocol::{FILES_LIST_PAGE, FilesFrame, FilesPlace, PublicKeyBytes, SharedFileDto};
use rusqlite::{Connection, OptionalExtension, Transaction, params};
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
            acc.display_name, COALESCE(acc.role = 2, 0), a.content_sha256, a.folder_id,
            (SELECT m.channel_id FROM message_attachments ma
              JOIN messages m ON m.id = ma.message_id
              WHERE ma.attachment_id = a.media_id AND m.deleted_at_ms IS NULL
              ORDER BY m.id DESC LIMIT 1)
     FROM attachments a
     JOIN channels c ON c.id = a.channel_id
     LEFT JOIN accounts acc ON acc.account_id = a.uploader_pubkey";

/// Add the library columns and indexes to databases created before the Files library.
pub(super) fn migrate(conn: &Connection) -> Result<(), ServerError> {
    if !has_column(conn, "attachments", "library")? {
        conn.execute_batch(
            "ALTER TABLE attachments ADD COLUMN library INTEGER NOT NULL DEFAULT 0;",
        )?;
    }
    if !has_column(conn, "attachments", "folder_id")? {
        conn.execute_batch("ALTER TABLE attachments ADD COLUMN folder_id INTEGER;")?;
    }
    super::folders::create_table(conn)?;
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
    let folder_id: Option<i64> = row.get(12)?;
    let message_channel: Option<i64> = row.get(13)?;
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
        folder_id,
        uploader_pubkey,
        uploader_nickname: nickname.unwrap_or_else(|| "unknown".to_string()),
        uploader_is_bot: is_bot,
        created_at_unix_ms,
        in_library,
        message_id,
        message_channel_id: message_channel.and_then(|id| u16::try_from(id).ok()),
    }))
}

/// Which of several files with the same content are listed: one in each place of the library, or
/// the newest post when none is in the library. Rows come library first, then newest first.
#[derive(Default)]
struct Listed(HashMap<Vec<u8>, HashSet<FilesPlace>>);

impl Listed {
    fn takes(&mut self, sha256: Vec<u8>, file: &SharedFileDto) -> bool {
        if sha256.is_empty() {
            return true;
        }
        let place = FilesPlace {
            channel_id: file.channel_id,
            folder_id: file.folder_id,
        };
        let places = self.0.entry(sha256).or_default();
        if file.in_library || places.is_empty() {
            places.insert(place)
        } else {
            false
        }
    }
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

/// Push the current listing state for `media_id` (and any duplicates sharing its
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

pub(super) fn notify_file_for_sha(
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

    match load_listed_by_sha256(inner, conn, hash) {
        Ok(files) => {
            let mut seen = Listed::default();
            let (winners, losers): (Vec<_>, Vec<_>) = files
                .into_iter()
                .partition(|file| seen.takes(hash.to_vec(), file));
            let is_listed = |id: &str| winners.iter().any(|f| f.meta.media_id == id);
            let gone = losers.into_iter().map(|f| f.meta.media_id);
            let changed = (!is_listed(media_id)).then(|| media_id.to_string());
            for id in gone.filter(|id| id != media_id).chain(changed) {
                let _ = inner.library_tx.send(FilesFrame::Removed { media_id: id });
            }
            for file in winners {
                let _ = inner.library_tx.send(FilesFrame::Upsert(file));
            }
        }
        Err(err) => {
            tracing::warn!(error = %err, "could not load a changed shared file; asking clients to resync");
            let _ = inner.library_tx.send(FilesFrame::Resync);
        }
    }
}

/// Every row sharing `sha256` that could be listed, library files first, then newest first.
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
pub(super) fn load_owner(
    conn: &Connection,
    media_id: &str,
) -> Result<(PublicKeyBytes, bool), ServerError> {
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

pub(super) fn check_manage(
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

/// Take one library file out of the library: delete it, or leave it to the chat messages that
/// carry it. Also returns the blob whose file has to be deleted after the commit.
pub(super) fn remove_row(
    tx: &Transaction<'_>,
    media_id: &str,
) -> Result<(LibraryRemoval, Option<String>), ServerError> {
    // Deleted messages drop their attachment_id, so any reference is a live message.
    let posted_in: Option<i64> = tx
        .query_row(
            "SELECT m.channel_id FROM message_attachments ma
             JOIN messages m ON m.id = ma.message_id
             WHERE ma.attachment_id = ?1 AND m.deleted_at_ms IS NULL
             ORDER BY m.id DESC LIMIT 1",
            params![media_id],
            |r| r.get(0),
        )
        .optional()?;
    if let Some(channel) = posted_in {
        // Back to where it was posted, in case it was moved to another channel.
        tx.execute(
            "UPDATE attachments SET library = 0, folder_id = NULL, channel_id = ?2
             WHERE media_id = ?1",
            params![media_id, channel],
        )?;
        return Ok((LibraryRemoval::KeptInChat, None));
    }
    let blob_id: String = tx.query_row(
        "SELECT COALESCE(blob_id, media_id) FROM attachments WHERE media_id = ?1",
        params![media_id],
        |r| r.get(0),
    )?;
    tx.execute(
        "DELETE FROM attachments WHERE media_id = ?1",
        params![media_id],
    )?;
    let unused = super::blobs::cleanup_blob_if_unreferenced(tx, &blob_id)?;
    Ok((LibraryRemoval::Deleted, unused.then_some(blob_id)))
}

pub(super) fn delete_blob_files(inner: &ServerStoreInner, blob_ids: &[String]) {
    for blob_id in blob_ids {
        inner.caches.forget_blob(blob_id);
        if let Err(err) = fs::remove_file(inner.media_dir.join(format!("{blob_id}.enc"))) {
            tracing::warn!(error = %err, "could not delete a removed file's blob");
        }
    }
}

/// `media_id`, and the library files with the same content in the same place that `requester`
/// may change too. Only one of them is listed, so they move and go together.
pub(super) fn same_file_ids(
    conn: &Connection,
    media_id: &str,
    requester: &PublicKeyBytes,
    is_admin: bool,
) -> Result<Vec<String>, ServerError> {
    let mut stmt = conn.prepare(
        "SELECT b.media_id FROM attachments a JOIN attachments b
           ON b.content_sha256 = a.content_sha256 AND b.channel_id = a.channel_id
          AND b.folder_id IS a.folder_id AND b.library = 1
         WHERE a.media_id = ?1 AND a.library = 1 AND length(a.content_sha256) > 0
           AND b.media_id != ?1 AND (?3 OR b.uploader_pubkey = ?2)",
    )?;
    let twins = stmt.query_map(params![media_id, requester.as_slice(), is_admin], |r| {
        r.get(0)
    })?;
    let mut ids = vec![media_id.to_owned()];
    for twin in twins {
        ids.push(twin?);
    }
    Ok(ids)
}

impl ServerStore {
    /// Receive library change events (`Upsert` / `Removed` / `Resync`).
    #[must_use]
    pub fn subscribe_library(&self) -> broadcast::Receiver<FilesFrame> {
        self.inner.library_tx.subscribe()
    }

    /// Every listed file (see `Listed` for files with the same content), newest first, split into
    /// `FILES_LIST_PAGE`-sized pages.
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
            let mut seen = Listed::default();
            let mut unique: Vec<SharedFileDto> = Vec::new();
            while let Some(row) = rows.next()? {
                let sha256: Vec<u8> = row.get(11).unwrap_or_default();
                match read_listed_row(&inner, row) {
                    Ok(Some(file)) => {
                        if seen.takes(sha256, &file) {
                            unique.push(file);
                        }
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
            let sha256: Vec<u8> = tx.query_row(
                "SELECT content_sha256 FROM attachments WHERE media_id = ?1",
                params![&media_id],
                |r| r.get(0),
            )?;
            let mut outcome = LibraryRemoval::Deleted;
            let mut blobs = Vec::new();
            for id in same_file_ids(&tx, &media_id, &requester, is_admin)? {
                let (kind, blob) = remove_row(&tx, &id)?;
                if id == media_id {
                    outcome = kind;
                }
                blobs.extend(blob);
            }
            tx.commit()?;
            delete_blob_files(&inner, &blobs);
            notify_file_for_sha(&inner, &conn, &media_id, Some(&sha256));
            Ok(outcome)
        })
        .await
        .map_err(|e| ServerError::Store(format!("remove_from_library task failed: {e}")))?
    }
}

#[cfg(test)]
#[path = "library_tests.rs"]
mod tests;
