//! O(1)-seek ranged AEAD decryption of stored blobs.

use std::fs::File;
use std::io::{BufReader, Read, Seek};
use std::path::PathBuf;
use std::sync::Arc;

use bytes::Bytes;
use mumina_crypto::{AEAD_TAG_LEN, MEDIA_CHUNK_PLAINTEXT_LEN, StorageKey};
use mumina_protocol::{AttachmentMetaDto, DownloadChunkHeader, normalize_transfer_chunk_bytes};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use crate::config::ServerError;
use crate::store::caches::Caches;
use crate::store::{ServerStore, ServerStoreInner, decode_attachment_meta, is_valid_media_id};

/// Fixed ciphertext stride per full 64 KiB plaintext chunk on disk.
const AEAD_BLOCK_CIPHERTEXT_LEN: u64 = (MEDIA_CHUNK_PLAINTEXT_LEN + AEAD_TAG_LEN) as u64;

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
    store: Arc<ServerStoreInner>,
}

/// A stored file and how to decrypt it.
struct Blob {
    id: Arc<str>,
    path: PathBuf,
    dek: Arc<StorageKey>,
    nonce_prefix: [u8; 15],
    plain_len: u64,
}

impl Blob {
    /// Decrypt block `idx`, reading it from `file`. Only a missing cache entry needs the file, so
    /// it is opened then.
    fn read_block(
        &self,
        file: &mut Option<BufReader<File>>,
        idx: u64,
    ) -> Result<Vec<u8>, ServerError> {
        let block_plain = MEDIA_CHUNK_PLAINTEXT_LEN as u64;
        let at = idx * AEAD_BLOCK_CIPHERTEXT_LEN;
        let reader = match file {
            Some(reader) => reader,
            None => file.insert(BufReader::new(File::open(&self.path)?)),
        };
        // Blocks from the cache were skipped. Reading on keeps what is buffered.
        let behind = i64::try_from(at).unwrap_or(i64::MAX)
            - i64::try_from(reader.stream_position()?).unwrap_or(i64::MAX);
        if behind != 0 {
            reader.seek_relative(behind)?;
        }
        let left = self.plain_len - idx * block_plain;
        let plain_len = usize::try_from(left.min(block_plain)).unwrap_or(0);
        let is_final = left <= block_plain;
        let mut ct = vec![0u8; plain_len + AEAD_TAG_LEN];
        reader.read_exact(&mut ct)?;
        let plaintext =
            self.dek
                .decrypt_media_chunk(&self.id, &self.nonce_prefix, idx, is_final, &ct)?;
        if plaintext.len() != plain_len {
            return Err(ServerError::Store("decrypted chunk length mismatch".into()));
        }
        Ok(plaintext)
    }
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

        let blob = Blob {
            id: self.blob_id.as_str().into(),
            path: self.blob_path.clone(),
            dek: Arc::clone(&self.dek),
            nonce_prefix: self.file_nonce_prefix,
            plain_len: total_plain_len,
        };
        let store = Arc::clone(&self.store);

        tokio::task::spawn_blocking(move || {
            let caches = store
                .caches
                .takes_file(total_plain_len)
                .then_some(&store.caches);
            let res = read_decrypted_range(&blob, caches, offset, length, chunk_size as usize, &tx);
            if let Err(err) = res {
                let _ = tx.blocking_send(Err(err));
            }
        });

        Ok((length, chunk_size, rx))
    }
}

fn read_decrypted_range(
    blob: &Blob,
    caches: Option<&Caches>,
    start_offset: u64,
    length: u64,
    transfer_chunk_size: usize,
    tx: &mpsc::Sender<Result<(DownloadChunkHeader, Vec<u8>), ServerError>>,
) -> Result<(), ServerError> {
    let block_plain = MEDIA_CHUNK_PLAINTEXT_LEN as u64;
    let total_blocks = blob.plain_len.div_ceil(block_plain);
    let mut file = None;

    let end_offset = start_offset + length;
    let mut block_idx = start_offset / block_plain;
    let mut cursor = start_offset;
    let mut out = Vec::with_capacity(transfer_chunk_size.min(length as usize));
    let mut out_offset = start_offset;

    while cursor < end_offset && block_idx < total_blocks {
        let block_start = block_idx * block_plain;
        let block_end = (block_start + block_plain).min(blob.plain_len);
        let key = (Arc::clone(&blob.id), block_idx);
        let plaintext = match caches.and_then(|c| c.blocks.get(&key)) {
            Some(plaintext) => plaintext,
            None => {
                let plaintext = Bytes::from(blob.read_block(&mut file, block_idx)?);
                if let Some(caches) = caches {
                    caches
                        .blocks
                        .insert(key, plaintext.clone(), plaintext.len());
                }
                plaintext
            }
        };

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

/// Load decrypted attachment metadata and the physical blob's DEK / nonce prefix / path.
fn load_blob_access(
    inner: &Arc<ServerStoreInner>,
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
        store: Arc::clone(inner),
    })
}

impl ServerStore {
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
