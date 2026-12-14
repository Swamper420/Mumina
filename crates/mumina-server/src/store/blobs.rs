//! Content-addressed (SHA-256 deduplicated) encrypted media blobs, resumable chunked upload
//! staging, and O(1)-seek ranged AEAD decryption.
//!
//! Each unique file content (`content_sha256`) is stored once on disk as `media/<blob_id>.enc`,
//! encrypted in fixed 64 KiB plaintext chunks (65,552-byte ciphertext stride) under a per-blob DEK
//! wrapped by the server's master `StorageKey`. Multiple rows in `attachments` (different channels,
//! filenames, or re-uploads) share the same `blob_id`; the `.enc` file and `media_blobs` row are
//! deleted only when the last referencing `attachments` row is removed.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::{BufReader, Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mumina_crypto::{AEAD_TAG_LEN, MEDIA_CHUNK_PLAINTEXT_LEN, StorageKey};
use mumina_protocol::{
    AttachmentMetaDto, ChannelId, ChunkUploadAck, ChunkedUploadInit, ChunkedUploadInitResponse,
    DownloadChunkHeader, PublicKeyBytes, normalize_transfer_chunk_bytes,
};
use rand::RngCore;
use rand::rngs::OsRng;
use rusqlite::{Connection, OptionalExtension, Transaction, params};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use super::{
    ServerStore, ServerStoreInner, StoredAttachmentMeta, decode_attachment_meta, generate_media_id,
    is_valid_media_id, sanitize_filename, sanitize_mime_type, unix_now_ms,
};
use crate::config::ServerError;

/// Fixed ciphertext stride per full 64 KiB plaintext chunk on disk.
const AEAD_BLOCK_CIPHERTEXT_LEN: u64 = (MEDIA_CHUNK_PLAINTEXT_LEN + AEAD_TAG_LEN) as u64;

/// Maximum time an idle incomplete upload stays resumable before its `.part` file is evicted.
const STAGED_UPLOAD_TTL: Duration = Duration::from_secs(30 * 60);

/// Maximum concurrent in-flight/resumable uploads retained in staging.
const MAX_STAGED_UPLOADS: usize = 32;

/// Stored physical blob metadata from `media_blobs`.
#[derive(Debug, Clone)]
pub(super) struct BlobRecord {
    pub(super) blob_id: String,
    pub(super) byte_len: u64,
    pub(super) file_nonce_prefix: [u8; 15],
    pub(super) dek_nonce: [u8; 24],
    pub(super) dek_ciphertext: Vec<u8>,
}

/// Channel receiving verified plaintext chunks from a ranged AEAD decryptor.
pub type RangeChunkRx = mpsc::Receiver<Result<(DownloadChunkHeader, Vec<u8>), ServerError>>;

/// Decrypted blob access handle cached across sequential range requests on a chunked download stream.
pub struct OpenedMediaBlob {
    pub meta: AttachmentMetaDto,
    pub content_sha256: [u8; 32],
    blob_id: String,
    dek: Arc<StorageKey>,
    file_nonce_prefix: [u8; 15],
    blob_path: PathBuf,
}

impl OpenedMediaBlob {
    /// Decrypt plaintext bytes in `[offset, offset + length)` using O(1) seek into the encrypted
    /// blob and stream verified transfer chunks over an `mpsc` channel.
    pub fn stream_range(
        &self,
        offset: u64,
        max_len: Option<u64>,
        requested_chunk_size: u32,
    ) -> Result<(u64, u32, RangeChunkRx), ServerError> {
        let total_plain_len = self.meta.byte_len;
        if offset > total_plain_len {
            return Err(ServerError::Store(format!(
                "download offset {offset} exceeds file length {total_plain_len}"
            )));
        }
        let available = total_plain_len - offset;
        let length = max_len.map_or(available, |m| m.min(available));
        let chunk_size = normalize_transfer_chunk_bytes(requested_chunk_size);
        let (tx, rx) = mpsc::channel(4);

        if length == 0 {
            return Ok((0, chunk_size, rx));
        }

        let blob_path = self.blob_path.clone();
        let blob_id = self.blob_id.clone();
        let dek = Arc::clone(&self.dek);
        let file_nonce_prefix = self.file_nonce_prefix;

        tokio::task::spawn_blocking(move || {
            let res = read_decrypted_range(
                &blob_path,
                &blob_id,
                &dek,
                &file_nonce_prefix,
                total_plain_len,
                offset,
                length,
                chunk_size as usize,
                &tx,
            );
            if let Err(err) = res {
                let _ = tx.blocking_send(Err(err));
            }
        });

        Ok((length, chunk_size, rx))
    }
}

#[allow(clippy::too_many_arguments)]
fn read_decrypted_range(
    blob_path: &Path,
    blob_id: &str,
    dek: &StorageKey,
    file_nonce_prefix: &[u8; 15],
    total_plain_len: u64,
    start_offset: u64,
    length: u64,
    transfer_chunk_size: usize,
    tx: &mpsc::Sender<Result<(DownloadChunkHeader, Vec<u8>), ServerError>>,
) -> Result<(), ServerError> {
    let block_plain = MEDIA_CHUNK_PLAINTEXT_LEN as u64;
    let total_blocks = total_plain_len.div_ceil(block_plain);
    let mut file = File::open(blob_path)?;

    let start_block = start_offset / block_plain;
    file.seek(SeekFrom::Start(start_block * AEAD_BLOCK_CIPHERTEXT_LEN))?;
    let mut reader = BufReader::new(file);

    let end_offset = start_offset + length;
    let mut block_idx = start_block;
    let mut cursor = start_offset;
    let mut out = Vec::with_capacity(transfer_chunk_size.min(length as usize));
    let mut out_offset = start_offset;

    while cursor < end_offset && block_idx < total_blocks {
        let block_start = block_idx * block_plain;
        let block_end = (block_start + block_plain).min(total_plain_len);
        let plain_len = usize::try_from(block_end - block_start).unwrap_or(0);
        let is_final = block_idx + 1 == total_blocks;

        let mut ct = vec![0u8; plain_len + AEAD_TAG_LEN];
        reader.read_exact(&mut ct)?;
        let plaintext =
            dek.decrypt_media_chunk(blob_id, file_nonce_prefix, block_idx, is_final, &ct)?;
        if plaintext.len() != plain_len {
            return Err(ServerError::Store("decrypted chunk length mismatch".into()));
        }

        let slice_start = usize::try_from(cursor - block_start).unwrap_or(0);
        let slice_end = usize::try_from(end_offset.min(block_end) - block_start).unwrap_or(0);
        let mut pos = slice_start;
        while pos < slice_end {
            let space = transfer_chunk_size - out.len();
            let take = (slice_end - pos).min(space);
            out.extend_from_slice(&plaintext[pos..pos + take]);
            pos += take;
            cursor += take as u64;

            if out.len() == transfer_chunk_size || cursor == end_offset {
                let chunk_sha256: [u8; 32] = Sha256::digest(&out).into();
                let header = DownloadChunkHeader {
                    offset: out_offset,
                    len: u32::try_from(out.len()).unwrap_or(u32::MAX),
                    chunk_sha256,
                };
                let payload = std::mem::replace(
                    &mut out,
                    Vec::with_capacity(
                        transfer_chunk_size.min(usize::try_from(end_offset - cursor).unwrap_or(0)),
                    ),
                );
                out_offset = cursor;
                if tx.blocking_send(Ok((header, payload))).is_err() {
                    return Ok(());
                }
            }
        }
        block_idx += 1;
    }

    Ok(())
}

/// One in-progress or paused resumable chunked upload.
struct StagedUpload {
    options: mumina_protocol::UploadOptions,
    blob_id: String,
    uploader_pubkey: PublicKeyBytes,
    channel_id: ChannelId,
    filename: String,
    mime_type: String,
    expected_byte_len: u64,
    expected_sha256: [u8; 32],
    chunk_size: u32,
    dek: StorageKey,
    file_nonce_prefix: [u8; 15],
    bytes_written: u64,
    aead_chunk_index: u64,
    hasher: Sha256,
    part_path: PathBuf,
    last_activity: Instant,
    in_use: bool,
}

/// Manages active and resumable chunked upload sessions in `media/.uploads/`.
pub(super) struct UploadManager {
    staging_dir: PathBuf,
    uploads: Mutex<HashMap<String, StagedUpload>>,
}

impl UploadManager {
    pub(super) fn new(media_dir: &Path) -> Result<Self, ServerError> {
        let staging_dir = media_dir.join(".uploads");
        fs::create_dir_all(&staging_dir)?;
        // Clean up orphaned `.part` files left by a previous server crash/restart.
        if let Ok(entries) = fs::read_dir(&staging_dir) {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.is_file() {
                    let _ = fs::remove_file(path);
                }
            }
        }
        Ok(Self {
            staging_dir,
            uploads: Mutex::new(HashMap::new()),
        })
    }

    fn evict_stale_locked(map: &mut HashMap<String, StagedUpload>) {
        let now = Instant::now();
        let stale: Vec<String> = map
            .iter()
            .filter(|(_, u)| !u.in_use && now.duration_since(u.last_activity) > STAGED_UPLOAD_TTL)
            .map(|(k, _)| k.clone())
            .collect();
        for key in stale {
            if let Some(removed) = map.remove(&key) {
                let _ = fs::remove_file(&removed.part_path);
            }
        }
    }
}

/// Idempotently add `media_blobs` and `attachments.blob_id`, backfilling and deduplicating any
/// pre-existing rows.
pub(super) fn migrate_blobs(conn: &mut Connection, media_dir: &Path) -> Result<(), ServerError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS media_blobs (
             content_sha256 BLOB PRIMARY KEY,
             blob_id TEXT NOT NULL UNIQUE,
             byte_len INTEGER NOT NULL,
             file_nonce_prefix BLOB NOT NULL,
             dek_nonce BLOB NOT NULL,
             dek_ciphertext BLOB NOT NULL,
             created_at_ms INTEGER NOT NULL
         );",
    )?;

    if !has_column(conn, "attachments", "blob_id")? {
        conn.execute_batch("ALTER TABLE attachments ADD COLUMN blob_id TEXT;")?;
    }

    struct LegacyAttachmentRow {
        media_id: String,
        byte_len: i64,
        sha: Vec<u8>,
        prefix: Vec<u8>,
        dek_nonce: Vec<u8>,
        dek_ct: Vec<u8>,
        created_at_ms: i64,
    }

    let mut redundant_files: Vec<PathBuf> = Vec::new();
    {
        let tx = conn.transaction()?;
        let pending: Vec<LegacyAttachmentRow> = {
            let mut stmt = tx.prepare(
                "SELECT media_id, byte_len, content_sha256, file_nonce_prefix,
                        dek_nonce, dek_ciphertext, created_at_ms
                 FROM attachments
                 WHERE blob_id IS NULL
                 ORDER BY created_at_ms ASC, media_id ASC",
            )?;
            stmt.query_map([], |r| {
                Ok(LegacyAttachmentRow {
                    media_id: r.get(0)?,
                    byte_len: r.get(1)?,
                    sha: r.get(2)?,
                    prefix: r.get(3)?,
                    dek_nonce: r.get(4)?,
                    dek_ct: r.get(5)?,
                    created_at_ms: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?
        };

        for row in pending {
            let LegacyAttachmentRow {
                media_id,
                byte_len,
                sha,
                prefix,
                dek_nonce,
                dek_ct,
                created_at_ms,
            } = row;
            let existing: Option<(String, i64)> = tx
                .query_row(
                    "SELECT blob_id, byte_len FROM media_blobs WHERE content_sha256 = ?1",
                    params![&sha],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;

            let chosen_blob_id = match existing {
                Some((existing_id, existing_len))
                    if existing_len == byte_len
                        && media_dir.join(format!("{existing_id}.enc")).exists() =>
                {
                    if existing_id != media_id {
                        redundant_files.push(media_dir.join(format!("{media_id}.enc")));
                    }
                    existing_id
                }
                _ => {
                    tx.execute(
                        "INSERT OR REPLACE INTO media_blobs (
                             content_sha256, blob_id, byte_len,
                             file_nonce_prefix, dek_nonce, dek_ciphertext, created_at_ms
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![
                            &sha,
                            &media_id,
                            byte_len,
                            &prefix,
                            &dek_nonce,
                            &dek_ct,
                            created_at_ms,
                        ],
                    )?;
                    media_id.clone()
                }
            };

            tx.execute(
                "UPDATE attachments SET blob_id = ?1 WHERE media_id = ?2",
                params![&chosen_blob_id, &media_id],
            )?;
        }
        tx.commit()?;
    }

    for path in redundant_files {
        let _ = fs::remove_file(path);
    }

    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_attachments_blob_id ON attachments (blob_id);
         CREATE INDEX IF NOT EXISTS idx_attachments_sha256 ON attachments (content_sha256);",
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
             meta_nonce, meta_ciphertext, created_at_ms, blob_id,library
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            &media_id,
            i64::from(channel_id),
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
    if used.saturating_add(expected_byte_len) > inner.max_media_storage_bytes {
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
             meta_nonce, meta_ciphertext, created_at_ms, blob_id,library
         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
        params![
            &blob_id,
            i64::from(channel_id),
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

/// Load decrypted attachment metadata and the physical blob's DEK / nonce prefix / path.
pub(super) fn load_blob_access(
    inner: &ServerStoreInner,
    conn: &Connection,
    media_id: &str,
) -> Result<OpenedMediaBlob, ServerError> {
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
            params![media_id],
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

    let Some((byte_len_i64, sha_blob, blob_id, prefix_blob, dn, dct, mn, mct)) = row else {
        return Err(ServerError::Store("attachment not found".into()));
    };

    let meta = decode_attachment_meta(&inner.storage_key, media_id, byte_len_i64, &mn, &mct)?;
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
    let blob_path = inner.media_dir.join(format!("{blob_id}.enc"));

    Ok(OpenedMediaBlob {
        meta,
        content_sha256,
        blob_id,
        dek: Arc::new(dek),
        file_nonce_prefix,
        blob_path,
    })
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
            if find_existing_blob(&conn, &inner.media_dir, &content_sha256, byte_len)?.is_some() {
                return Ok(());
            }
            let used_u64 = total_unique_storage_bytes(&conn)?;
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

    /// Initialize or resume a chunked upload. Deduplicates immediately if the server already holds
    /// an encrypted blob matching `(content_sha256, byte_len)`.
    pub async fn init_chunked_upload(
        &self,
        uploader_pubkey: PublicKeyBytes,
        req: ChunkedUploadInit,
    ) -> Result<ChunkedUploadInitResponse, ServerError> {
        if req.byte_len == 0 {
            return Ok(ChunkedUploadInitResponse::Err {
                reason: "cannot upload empty file".into(),
            });
        }
        if req.byte_len > self.inner.max_upload_bytes {
            return Ok(ChunkedUploadInitResponse::Err {
                reason: format!(
                    "file size ({} bytes) exceeds max_upload_bytes ({})",
                    req.byte_len, self.inner.max_upload_bytes
                ),
            });
        }

        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let safe_filename = sanitize_filename(&req.filename);
            let safe_mime = sanitize_mime_type(&req.mime_type);
            let chunk_size = normalize_transfer_chunk_bytes(req.chunk_size);

            // 1. Instant SHA-256 deduplication: 0 extra bytes on disk and 0 wire payload!
            {
                let mut conn = inner
                    .conn
                    .lock()
                    .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
                if let Some(blob) =
                    find_existing_blob(&conn, &inner.media_dir, &req.content_sha256, req.byte_len)?
                {
                    let tx = conn.transaction()?;
                    let meta = insert_dedup_attachment_in_tx(
                        &tx,
                        &inner.storage_key,
                        req.channel_id,
                        uploader_pubkey,
                        &safe_filename,
                        &safe_mime,
                        &req.content_sha256,
                        req.options,
                        &blob,
                    )?;
                    tx.commit()?;
                    if req.options.library {
                        super::library::notify_file(&inner, &conn, &meta.media_id);
                    }
                    return Ok(ChunkedUploadInitResponse::Deduplicated(meta));
                }
            }

            // 2. Try resuming an existing staged upload if requested.
            let mut uploads = inner
                .uploads
                .uploads
                .lock()
                .map_err(|_| ServerError::Store("upload manager mutex poisoned".into()))?;
            UploadManager::evict_stale_locked(&mut uploads);

            let candidate = req.resume_upload_id.or_else(|| {
                uploads
                    .iter()
                    .find(|(_, s)| {
                        !s.in_use
                            && s.uploader_pubkey == uploader_pubkey
                            && s.channel_id == req.channel_id
                            && s.filename == safe_filename
                            && s.mime_type == safe_mime
                            && s.expected_sha256 == req.content_sha256
                            && s.expected_byte_len == req.byte_len
                            && s.options.library == req.options.library
                    })
                    .map(|(id, _)| id.clone())
            });
            if let Some(ref resume_id) = candidate
                && let Some(staged) = uploads.get_mut(resume_id)
                && !staged.in_use
                && staged.uploader_pubkey == uploader_pubkey
                && staged.channel_id == req.channel_id
                && staged.options.library == req.options.library
                && staged.filename == safe_filename
                && staged.mime_type == safe_mime
                && staged.expected_byte_len == req.byte_len
                && staged.expected_sha256 == req.content_sha256
                && staged.part_path.exists()
            {
                staged.options = req.options;
                staged.in_use = true;
                staged.last_activity = Instant::now();
                return Ok(ChunkedUploadInitResponse::Ready {
                    upload_id: resume_id.clone(),
                    chunk_size: staged.chunk_size,
                    next_offset: staged.bytes_written,
                });
            }

            // 3. Check quota and open a fresh staged upload.
            {
                let conn = inner
                    .conn
                    .lock()
                    .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
                let used = total_unique_storage_bytes(&conn)?;
                if used.saturating_add(req.byte_len) > inner.max_media_storage_bytes {
                    return Ok(ChunkedUploadInitResponse::Err {
                        reason: format!(
                            "server media storage quota exceeded ({used} + {} > {})",
                            req.byte_len, inner.max_media_storage_bytes
                        ),
                    });
                }
            }

            if uploads.len() >= MAX_STAGED_UPLOADS {
                return Ok(ChunkedUploadInitResponse::Err {
                    reason: "too many concurrent uploads on server; try again shortly".into(),
                });
            }

            let upload_id = generate_media_id();
            let dek = StorageKey::generate();
            let mut file_nonce_prefix = [0u8; 15];
            OsRng.fill_bytes(&mut file_nonce_prefix);
            let part_path = inner
                .uploads
                .staging_dir
                .join(format!("{upload_id}.enc.part"));
            File::create(&part_path)?;

            uploads.insert(
                upload_id.clone(),
                StagedUpload {
                    options: req.options,
                    blob_id: upload_id.clone(),
                    uploader_pubkey,
                    channel_id: req.channel_id,
                    filename: safe_filename,
                    mime_type: safe_mime,
                    expected_byte_len: req.byte_len,
                    expected_sha256: req.content_sha256,
                    chunk_size,
                    dek,
                    file_nonce_prefix,
                    bytes_written: 0,
                    aead_chunk_index: 0,
                    hasher: Sha256::new(),
                    part_path,
                    last_activity: Instant::now(),
                    in_use: true,
                },
            );

            Ok(ChunkedUploadInitResponse::Ready {
                upload_id,
                chunk_size,
                next_offset: 0,
            })
        })
        .await
        .map_err(|e| ServerError::Store(format!("init_chunked_upload task failed: {e}")))?
    }

    /// Verify and encrypt one received transfer chunk into the staged `.part` file, finalizing the
    /// blob and attachment row once the final byte arrives.
    pub async fn append_upload_chunk(
        &self,
        upload_id: String,
        offset: u64,
        chunk_sha256: [u8; 32],
        payload: Vec<u8>,
    ) -> Result<ChunkUploadAck, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let actual_chunk_sha: [u8; 32] = Sha256::digest(&payload).into();
            if actual_chunk_sha != chunk_sha256 {
                return Ok(ChunkUploadAck::Err {
                    reason: "chunk SHA-256 mismatch".into(),
                });
            }

            // Pull staged state out briefly so we don't hold the manager mutex during disk/crypto I/O.
            let mut staged = {
                let mut map = inner
                    .uploads
                    .uploads
                    .lock()
                    .map_err(|_| ServerError::Store("upload manager mutex poisoned".into()))?;
                let Some(entry) = map.remove(&upload_id) else {
                    return Ok(ChunkUploadAck::Err {
                        reason: "unknown or expired upload session".into(),
                    });
                };
                entry
            };

            let put_back = |entry: StagedUpload, discard: bool| {
                if discard {
                    let _ = fs::remove_file(&entry.part_path);
                    return;
                }
                if let Ok(mut map) = inner.uploads.uploads.lock() {
                    map.insert(upload_id.clone(), entry);
                }
            };

            if payload.is_empty() {
                put_back(staged, false);
                return Ok(ChunkUploadAck::Err {
                    reason: "empty upload chunk".into(),
                });
            }
            if offset != staged.bytes_written {
                let expected = staged.bytes_written;
                put_back(staged, false);
                return Ok(ChunkUploadAck::Err {
                    reason: format!("unexpected chunk offset {offset} (expected {expected})"),
                });
            }
            let next_total = staged.bytes_written.saturating_add(payload.len() as u64);
            if next_total > staged.expected_byte_len {
                put_back(staged, true);
                return Ok(ChunkUploadAck::Err {
                    reason: "uploaded chunks exceed declared byte_len".into(),
                });
            }
            if next_total < staged.expected_byte_len
                && !payload.len().is_multiple_of(MEDIA_CHUNK_PLAINTEXT_LEN)
            {
                put_back(staged, true);
                return Ok(ChunkUploadAck::Err {
                    reason: "non-final transfer chunk must be a multiple of 64 KiB".into(),
                });
            }

            // Encrypt each 64 KiB AEAD block and append to the `.part` file.
            let write_res = (|| -> Result<(), ServerError> {
                let mut file = OpenOptions::new().append(true).open(&staged.part_path)?;
                let mut local_written = staged.bytes_written;
                for block in payload.chunks(MEDIA_CHUNK_PLAINTEXT_LEN) {
                    let after_block = local_written + block.len() as u64;
                    let is_final = after_block == staged.expected_byte_len;
                    let encrypted = staged.dek.encrypt_media_chunk(
                        &staged.blob_id,
                        &staged.file_nonce_prefix,
                        staged.aead_chunk_index,
                        is_final,
                        block,
                    )?;
                    file.write_all(&encrypted)?;
                    staged.hasher.update(block);
                    local_written = after_block;
                    staged.aead_chunk_index += 1;
                }
                file.flush()?;
                if local_written == staged.expected_byte_len {
                    file.sync_all()?;
                }
                staged.bytes_written = local_written;
                staged.last_activity = Instant::now();
                Ok(())
            })();

            if let Err(err) = write_res {
                put_back(staged, true);
                return Err(err);
            }

            if staged.bytes_written < staged.expected_byte_len {
                let next_offset = staged.bytes_written;
                put_back(staged, false);
                return Ok(ChunkUploadAck::Accepted { next_offset });
            }

            // Final chunk reached: verify full-file SHA-256 and commit.
            let actual_sha: [u8; 32] = staged.hasher.finalize().into();
            if actual_sha != staged.expected_sha256 {
                let _ = fs::remove_file(&staged.part_path);
                return Ok(ChunkUploadAck::Err {
                    reason: "upload SHA-256 checksum mismatch".into(),
                });
            }

            let final_path = inner.media_dir.join(format!("{}.enc", staged.blob_id));
            if let Err(err) = fs::rename(&staged.part_path, &final_path) {
                let _ = fs::remove_file(&staged.part_path);
                return Err(ServerError::Io(err));
            }

            match commit_new_blob_and_attachment(
                &inner,
                staged.channel_id,
                staged.uploader_pubkey,
                staged.filename,
                staged.mime_type,
                staged.expected_byte_len,
                staged.expected_sha256,
                staged.blob_id,
                staged.file_nonce_prefix,
                staged.options,
                &staged.dek,
            ) {
                Ok((meta, duplicate_won_race)) => {
                    if duplicate_won_race {
                        let _ = fs::remove_file(&final_path);
                    }
                    Ok(ChunkUploadAck::Complete(meta))
                }
                Err(err) => {
                    let _ = fs::remove_file(&final_path);
                    Err(err)
                }
            }
        })
        .await
        .map_err(|e| ServerError::Store(format!("append_upload_chunk task failed: {e}")))?
    }

    /// Release an in-flight chunked upload handle when a stream disconnects (`discard = false` keeps
    /// it resumable; `discard = true` removes the `.part` file immediately).
    pub async fn release_chunked_upload(&self, upload_id: String, discard: bool) {
        let inner = Arc::clone(&self.inner);
        let _ = tokio::task::spawn_blocking(move || {
            if let Ok(mut map) = inner.uploads.uploads.lock() {
                if discard {
                    if let Some(entry) = map.remove(&upload_id) {
                        let _ = fs::remove_file(&entry.part_path);
                    }
                } else if let Some(entry) = map.get_mut(&upload_id) {
                    entry.in_use = false;
                    entry.last_activity = Instant::now();
                }
            }
        })
        .await;
    }

    /// Open a stored attachment's encrypted blob for O(1)-seek chunked/ranged downloads.
    pub async fn open_media_blob(&self, media_id: String) -> Result<OpenedMediaBlob, ServerError> {
        if !is_valid_media_id(&media_id) {
            return Err(ServerError::Store("invalid media_id".into()));
        }
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            load_blob_access(&inner, &conn, &media_id)
        })
        .await
        .map_err(|e| ServerError::Store(format!("open_media_blob task failed: {e}")))?
    }
}
