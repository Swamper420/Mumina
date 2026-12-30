//! Resumable chunked uploads staged as encrypted `.part` files in `media/.uploads/`.

use std::collections::HashMap;
use std::fs::{self, File, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mumina_crypto::{MEDIA_CHUNK_PLAINTEXT_LEN, StorageKey, random_bytes};
use mumina_protocol::{
    ChannelId, ChunkUploadAck, ChunkedUploadInit, ChunkedUploadInitResponse, PublicKeyBytes,
    normalize_transfer_chunk_bytes,
};
use sha2::{Digest, Sha256};

use super::{
    commit_new_blob_and_attachment, find_existing_blob, insert_dedup_attachment_in_tx,
    total_unique_storage_bytes,
};
use crate::config::ServerError;
use crate::store::{
    ServerStore, generate_media_id, library, sanitize_filename, sanitize_mime_type,
};

/// Maximum time an idle incomplete upload stays resumable before its `.part` file is evicted.
const STAGED_UPLOAD_TTL: Duration = Duration::from_secs(30 * 60);

/// Maximum concurrent in-flight/resumable uploads retained in staging.
const MAX_STAGED_UPLOADS: usize = 32;

/// One in-progress or paused resumable chunked upload.
struct StagedUpload {
    _reservation: Reservation,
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

#[derive(Default)]
struct Reserved {
    count: AtomicUsize,
    bytes: AtomicU64,
}

// This guard follows the upload even while it is out of the map for
// encryption, disk I/O or commit. Discard, TTL eviction and errors free it.
pub(in crate::store) struct Reservation(Arc<Reserved>, u64);

impl Drop for Reservation {
    fn drop(&mut self) {
        self.0.bytes.fetch_sub(self.1, Ordering::Relaxed);
        self.0.count.fetch_sub(1, Ordering::Relaxed);
    }
}

/// Manages active and resumable chunked upload sessions in `media/.uploads/`.
pub(in crate::store) struct UploadManager {
    staging_dir: PathBuf,
    reserved: Arc<Reserved>,
    uploads: Mutex<HashMap<String, StagedUpload>>,
}

impl UploadManager {
    pub(in crate::store) fn new(media_dir: &Path) -> Result<Self, ServerError> {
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
            reserved: Arc::default(),
            uploads: Mutex::new(HashMap::new()),
        })
    }

    pub(in crate::store) fn check_quota(
        &self,
        used: u64,
        requested: u64,
        limit: u64,
    ) -> Result<(), String> {
        let reserved = self.reserved.bytes.load(Ordering::Relaxed);
        if requested > limit.saturating_sub(used).saturating_sub(reserved) {
            return Err(format!(
                "server media storage quota exceeded ({used} stored + {reserved} reserved + {requested} requested > {limit})"
            ));
        }
        Ok(())
    }

    /// The caller holds the SQLite lock across the quota check and reservation.
    pub(in crate::store) fn reserve(
        &self,
        used: u64,
        requested: u64,
        limit: u64,
    ) -> Result<Reservation, String> {
        self.check_quota(used, requested, limit)?;
        if self.reserved.count.load(Ordering::Relaxed) >= MAX_STAGED_UPLOADS {
            return Err("too many concurrent uploads on server; try again shortly".into());
        }
        self.reserved.count.fetch_add(1, Ordering::Relaxed);
        self.reserved.bytes.fetch_add(requested, Ordering::Relaxed);
        Ok(Reservation(self.reserved.clone(), requested))
    }

    pub(in crate::store) fn part_path(&self, id: &str, bytes: u64) -> PathBuf {
        // The read-only CLI can inspect reservations without opening the store.
        self.staging_dir.join(format!("{id}.{bytes}.enc.part"))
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

impl ServerStore {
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
        if req.byte_len > self.inner.max_upload_bytes() {
            return Ok(ChunkedUploadInitResponse::Err {
                reason: format!(
                    "file size ({} bytes) exceeds max_upload_bytes ({})",
                    req.byte_len,
                    self.inner.max_upload_bytes()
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
                        library::notify_file(&inner, &conn, &meta.media_id);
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
                            && s.options.folder_id == req.options.folder_id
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
            let reservation = {
                let conn = inner
                    .conn
                    .lock()
                    .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
                let used = total_unique_storage_bytes(&conn)?;
                match inner
                    .uploads
                    .reserve(used, req.byte_len, inner.max_media_storage_bytes())
                {
                    Ok(guard) => guard,
                    Err(reason) => return Ok(ChunkedUploadInitResponse::Err { reason }),
                }
            };

            let upload_id = generate_media_id();
            let dek = StorageKey::generate();
            let file_nonce_prefix: [u8; 15] = random_bytes();
            let part_path = inner.uploads.part_path(&upload_id, req.byte_len);
            File::create(&part_path)?;

            uploads.insert(
                upload_id.clone(),
                StagedUpload {
                    _reservation: reservation,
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn an_expired_upload_gives_its_reservation_back() {
        let dir = std::env::temp_dir().join(format!("mumina-staging-ttl-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 100, 100).unwrap();
        let request = ChunkedUploadInit {
            options: Default::default(),
            channel_id: 1,
            filename: "sample.bin".into(),
            mime_type: "application/octet-stream".into(),
            byte_len: 60,
            content_sha256: [0; 32],
            chunk_size: 65536,
            resume_upload_id: None,
        };
        let first = store.init_chunked_upload([1; 32], request.clone()).await;
        let ChunkedUploadInitResponse::Ready { upload_id, .. } = first.unwrap() else {
            panic!("the first upload fits");
        };
        store.release_chunked_upload(upload_id.clone(), false).await;
        let refused = store.init_chunked_upload([2; 32], request.clone()).await;
        assert!(matches!(
            refused.unwrap(),
            ChunkedUploadInitResponse::Err { .. }
        ));

        let part = {
            let mut uploads = store.inner.uploads.uploads.lock().unwrap();
            let staged = uploads.get_mut(&upload_id).unwrap();
            staged.last_activity = Instant::now()
                .checked_sub(STAGED_UPLOAD_TTL + Duration::from_secs(1))
                .unwrap();
            staged.part_path.clone()
        };
        let second = store.init_chunked_upload([2; 32], request).await;
        assert!(matches!(
            second.unwrap(),
            ChunkedUploadInitResponse::Ready { .. }
        ));
        assert!(!part.exists());
        assert_eq!(
            store.inner.uploads.reserved.count.load(Ordering::Relaxed),
            1
        );
        assert_eq!(
            store.inner.uploads.reserved.bytes.load(Ordering::Relaxed),
            60
        );
        let _ = fs::remove_dir_all(&dir);
    }
}
