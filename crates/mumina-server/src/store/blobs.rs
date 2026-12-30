//! Content-addressed (SHA-256 deduplicated) encrypted media blobs, resumable chunked upload
//! staging, and O(1)-seek ranged AEAD decryption.
//!
//! Each unique file content (`content_sha256`) is stored once on disk as `media/<blob_id>.enc`,
//! encrypted in fixed 64 KiB plaintext chunks (65,552-byte ciphertext stride) under a per-blob DEK
//! wrapped by the server's master `StorageKey`. Multiple rows in `attachments` (different channels,
//! filenames, or re-uploads) share the same `blob_id`; the `.enc` file and `media_blobs` row are
//! deleted only when the last referencing `attachments` row is removed.

mod migrate;
mod reader;
mod staging;

use std::path::Path;
use std::sync::Arc;

use mumina_crypto::StorageKey;
use mumina_protocol::{AttachmentMetaDto, ChannelId, PublicKeyBytes};
use rusqlite::{Connection, OptionalExtension, Transaction, params};

use super::{ServerStore, ServerStoreInner, StoredAttachmentMeta, generate_media_id, unix_now_ms};
use crate::config::ServerError;

pub(super) use migrate::migrate_blobs;
pub use reader::OpenedMediaBlob;
pub(super) use staging::UploadManager;

/// Stored physical blob metadata from `media_blobs`.
#[derive(Debug, Clone)]
pub(super) struct BlobRecord {
    pub(super) blob_id: String,
    pub(super) byte_len: u64,
    pub(super) file_nonce_prefix: [u8; 15],
    pub(super) dek_nonce: [u8; 24],
    pub(super) dek_ciphertext: Vec<u8>,
}

/// Unique physical bytes currently consumed by stored blobs.
pub(super) fn total_unique_storage_bytes(conn: &Connection) -> Result<u64, ServerError> {
    let used: i64 = conn.query_row(
        "SELECT COALESCE(SUM(byte_len), 0) FROM media_blobs",
        [],
        |r| r.get(0),
    )?;
    Ok(u64::try_from(used).unwrap_or(0))
}

/// Look up an existing physical blob by SHA-256 + length (and verify its `.enc` file exists).
pub(super) fn find_existing_blob(
    conn: &Connection,
    media_dir: &Path,
    sha256: &[u8; 32],
    expected_byte_len: u64,
) -> Result<Option<BlobRecord>, ServerError> {
    let row = conn
        .query_row(
            "SELECT blob_id, byte_len, file_nonce_prefix, dek_nonce, dek_ciphertext
             FROM media_blobs
             WHERE content_sha256 = ?1",
            params![sha256.as_slice()],
            |r| {
                Ok((
                    r.get::<_, String>(0)?,
                    r.get::<_, i64>(1)?,
                    r.get::<_, Vec<u8>>(2)?,
                    r.get::<_, Vec<u8>>(3)?,
                    r.get::<_, Vec<u8>>(4)?,
                ))
            },
        )
        .optional()?;

    let Some((blob_id, byte_len_i64, prefix_blob, dn, dct)) = row else {
        return Ok(None);
    };
    let byte_len =
        u64::try_from(byte_len_i64).map_err(|_| ServerError::Store("corrupt blob len".into()))?;
    if byte_len != expected_byte_len {
        return Ok(None);
    }
    if !media_dir.join(format!("{blob_id}.enc")).exists() {
        return Ok(None);
    }
    let file_nonce_prefix: [u8; 15] = prefix_blob
        .try_into()
        .map_err(|_| ServerError::Store("corrupt blob file_nonce_prefix".into()))?;
    let dek_nonce: [u8; 24] = dn
        .try_into()
        .map_err(|_| ServerError::Store("corrupt blob dek_nonce".into()))?;
    Ok(Some(BlobRecord {
        blob_id,
        byte_len,
        file_nonce_prefix,
        dek_nonce,
        dek_ciphertext: dct,
    }))
}

/// Insert a new `attachments` row referencing an existing `media_blobs` entry (0 extra disk space).
#[allow(clippy::too_many_arguments)]
pub(super) fn insert_dedup_attachment_in_tx(
    tx: &Transaction<'_>,
    storage_key: &StorageKey,
    channel_id: ChannelId,
    uploader_pubkey: PublicKeyBytes,
    safe_filename: &str,
    safe_mime: &str,
    sha256: &[u8; 32],
    options: mumina_protocol::UploadOptions,
    blob: &BlobRecord,
) -> Result<AttachmentMetaDto, ServerError> {
    let place = super::folders::upload_place(tx, channel_id, options)?;
    let media_id = generate_media_id();
    let meta_bytes = serde_json::to_vec(&StoredAttachmentMeta {
        details: options.details,
        filename: safe_filename.to_string(),
        mime_type: safe_mime.to_string(),
    })
    .map_err(|e| ServerError::Store(format!("metadata encode failed: {e}")))?;
    let (meta_nonce, meta_ciphertext) =
        storage_key.encrypt_attachment_meta(&media_id, &meta_bytes)?;
    let byte_len_i64 = i64::try_from(blob.byte_len)
        .map_err(|_| ServerError::Store("byte_len overflows i64".into()))?;
    let now = unix_now_ms();

    tx.execute(
        "INSERT INTO attachments (
             media_id, channel_id, uploader_pubkey, byte_len, content_sha256,
             file_nonce_prefix, dek_nonce, dek_ciphertext,
             meta_nonce, meta_ciphertext, created_at_ms, blob_id, library, folder_id
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            &media_id,
            i64::from(place.channel_id),
            uploader_pubkey.as_slice(),
            byte_len_i64,
            sha256.as_slice(),
            blob.file_nonce_prefix.as_slice(),
            blob.dek_nonce.as_slice(),
            blob.dek_ciphertext.as_slice(),
            meta_nonce.as_slice(),
            meta_ciphertext.as_slice(),
            now,
            &blob.blob_id,
            options.library,
            place.folder_id,
        ],
    )?;

    Ok(AttachmentMetaDto {
        details: options.details,
        media_id,
        filename: safe_filename.to_string(),
        mime_type: safe_mime.to_string(),
        byte_len: blob.byte_len,
    })
}

/// Commit a newly encrypted file at `final_path` (named `<blob_id>.enc`), deduplicating cleanly
/// against any concurrent upload with the same `sha256`.
///
/// Returns `(meta, delete_new_file)` where `delete_new_file == true` means a concurrent upload won
/// the race so the caller should remove `final_path`.
#[allow(clippy::too_many_arguments)]
pub(super) fn commit_new_blob_and_attachment(
    inner: &ServerStoreInner,
    channel_id: ChannelId,
    uploader_pubkey: PublicKeyBytes,
    safe_filename: String,
    safe_mime: String,
    expected_byte_len: u64,
    expected_sha256: [u8; 32],
    blob_id: String,
    file_nonce_prefix: [u8; 15],
    options: mumina_protocol::UploadOptions,
    dek: &StorageKey,
) -> Result<(AttachmentMetaDto, bool), ServerError> {
    let (dek_nonce, dek_ciphertext) = inner.storage_key.wrap_dek(&blob_id, dek)?;
    let now = unix_now_ms();
    let mut conn = inner
        .conn
        .lock()
        .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
    let tx = conn.transaction()?;

    // Re-check for a concurrent upload of the exact same content.
    if let Some(existing) =
        find_existing_blob(&tx, &inner.media_dir, &expected_sha256, expected_byte_len)?
    {
        let meta = insert_dedup_attachment_in_tx(
            &tx,
            &inner.storage_key,
            channel_id,
            uploader_pubkey,
            &safe_filename,
            &safe_mime,
            &expected_sha256,
            options,
            &existing,
        )?;
        tx.commit()?;
        if options.library {
            super::library::notify_file(inner, &conn, &meta.media_id);
        }
        return Ok((meta, true));
    }

    let used = total_unique_storage_bytes(&tx)?;
    if used.saturating_add(expected_byte_len) > inner.max_media_storage_bytes() {
        return Err(ServerError::Store(
            "server media storage quota exceeded".into(),
        ));
    }

    let byte_len_i64 = i64::try_from(expected_byte_len)
        .map_err(|_| ServerError::Store("byte_len overflows i64".into()))?;

    tx.execute(
        "INSERT INTO media_blobs (
             content_sha256, blob_id, byte_len,
             file_nonce_prefix, dek_nonce, dek_ciphertext, created_at_ms
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
        params![
            expected_sha256.as_slice(),
            &blob_id,
            byte_len_i64,
            file_nonce_prefix.as_slice(),
            dek_nonce.as_slice(),
            dek_ciphertext.as_slice(),
            now,
        ],
    )?;

    let place = super::folders::upload_place(&tx, channel_id, options)?;
    let meta_bytes = serde_json::to_vec(&StoredAttachmentMeta {
        details: options.details,
        filename: safe_filename.clone(),
        mime_type: safe_mime.clone(),
    })
    .map_err(|e| ServerError::Store(format!("metadata encode failed: {e}")))?;
    let (meta_nonce, meta_ciphertext) = inner
        .storage_key
        .encrypt_attachment_meta(&blob_id, &meta_bytes)?;

    tx.execute(
        "INSERT INTO attachments (
             media_id, channel_id, uploader_pubkey, byte_len, content_sha256,
             file_nonce_prefix, dek_nonce, dek_ciphertext,
             meta_nonce, meta_ciphertext, created_at_ms, blob_id, library, folder_id
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
        params![
            &blob_id,
            i64::from(place.channel_id),
            uploader_pubkey.as_slice(),
            byte_len_i64,
            expected_sha256.as_slice(),
            file_nonce_prefix.as_slice(),
            dek_nonce.as_slice(),
            dek_ciphertext.as_slice(),
            meta_nonce.as_slice(),
            meta_ciphertext.as_slice(),
            now,
            &blob_id,
            options.library,
            place.folder_id,
        ],
    )?;
    tx.commit()?;
    if options.library {
        super::library::notify_file(inner, &conn, &blob_id);
    }

    Ok((
        AttachmentMetaDto {
            details: options.details,
            media_id: blob_id,
            filename: safe_filename,
            mime_type: safe_mime,
            byte_len: expected_byte_len,
        },
        false,
    ))
}

/// Remove the `media_blobs` row when no `attachments` row still references `blob_id`.
/// Returns `true` if the physical `<blob_id>.enc` file should now be removed from disk.
pub(super) fn cleanup_blob_if_unreferenced(
    tx: &Transaction<'_>,
    blob_id: &str,
) -> Result<bool, ServerError> {
    let still_used: bool = tx.query_row(
        "SELECT EXISTS (SELECT 1 FROM attachments WHERE blob_id = ?1
            OR (blob_id IS NULL AND media_id = ?1))",
        params![blob_id],
        |r| r.get(0),
    )?;
    if still_used {
        return Ok(false);
    }
    tx.execute(
        "DELETE FROM media_blobs WHERE blob_id = ?1",
        params![blob_id],
    )?;
    Ok(true)
}

impl ServerStore {
    /// Total unique physical bytes used by stored media blobs.
    pub async fn media_storage_used_bytes(&self) -> Result<u64, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            total_unique_storage_bytes(&conn)
        })
        .await
        .map_err(|e| ServerError::Store(format!("storage usage task failed: {e}")))?
    }

    /// Check upload size and quota, granting immediate approval when `content_sha256` already exists.
    pub async fn check_media_quota_for_sha(
        &self,
        byte_len: u64,
        content_sha256: [u8; 32],
    ) -> Result<(), ServerError> {
        if byte_len == 0 {
            return Err(ServerError::Store("cannot upload empty file".into()));
        }
        if byte_len > self.inner.max_upload_bytes() {
            return Err(ServerError::Store(format!(
                "file size ({byte_len} bytes) exceeds max_upload_bytes ({})",
                self.inner.max_upload_bytes()
            )));
        }

        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            if find_existing_blob(&conn, &inner.media_dir, &content_sha256, byte_len)?.is_some() {
                return Ok(());
            }
            let used_u64 = total_unique_storage_bytes(&conn)?;
            inner
                .uploads
                .check_quota(used_u64, byte_len, inner.max_media_storage_bytes())
                .map_err(ServerError::Store)
        })
        .await
        .map_err(|e| ServerError::Store(format!("quota check task failed: {e}")))?
    }
}
