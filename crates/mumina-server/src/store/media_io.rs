//! Streaming encrypted media storage, quota checks, and metadata helpers.

use std::fs::{self, File};
use std::io::{BufReader, BufWriter, Read, Write};
use std::sync::Arc;

use mumina_crypto::random_bytes;
use mumina_crypto::{AEAD_TAG_LEN, MEDIA_CHUNK_PLAINTEXT_LEN, StorageKey};
use mumina_protocol::{AttachmentMetaDto, ChannelId, PublicKeyBytes};
use rusqlite::{Connection, OptionalExtension, params};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use crate::config::ServerError;

use super::{ServerStore, StoredAttachmentMeta, blobs};

impl ServerStore {
    /// Check upload size and aggregate media storage quota before receiving stream payload.
    pub async fn check_media_quota(&self, byte_len: u64) -> Result<(), ServerError> {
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
            let used_u64 = blobs::total_unique_storage_bytes(&conn)?;
            inner
                .uploads
                .check_quota(used_u64, byte_len, inner.max_media_storage_bytes())
                .map_err(ServerError::Store)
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
        if expected_byte_len == 0 || expected_byte_len > self.inner.max_upload_bytes() {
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

            let _reservation = {
                let conn = inner
                    .conn
                    .lock()
                    .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
                inner
                    .uploads
                    .reserve(
                        blobs::total_unique_storage_bytes(&conn)?,
                        expected_byte_len,
                        inner.max_media_storage_bytes(),
                    )
                    .map_err(ServerError::Store)?
            };
            let media_id = generate_media_id();
            let dek = StorageKey::generate();
            let file_nonce_prefix: [u8; 15] = random_bytes();

            let tmp_path = inner.uploads.part_path(&media_id, expected_byte_len);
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

pub(super) fn load_attachment_meta_in_tx(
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

pub(super) fn decode_attachment_meta(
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

pub(super) fn generate_media_id() -> String {
    hex::encode(random_bytes::<16>())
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
        .filter(|c| !c.is_control() && *c != '\0' && !super::accounts::is_deceptive(*c))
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
