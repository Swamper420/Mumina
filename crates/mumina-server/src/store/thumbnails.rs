//! JPEG thumbnails for stored video attachments: generated once by FFmpeg, then kept
//! AEAD-encrypted in `media_thumbnails` (bound to `media_id`) so restarts never regenerate them.
//! Rows cascade away with their attachment.

use std::time::Duration;

use bytes::Bytes;
use mumina_protocol::{MAX_MEDIA_THUMBNAIL_BYTES, MediaDownloadRequest, MediaThumbnailResponse};
use rusqlite::{Connection, OptionalExtension, params};

use super::ServerStore;
use crate::ServerError;
use crate::transport::{PeerRecv, PeerSend};

const MAX_SOURCE_BYTES: u64 = 32 * 1024 * 1024;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS media_thumbnails(
             media_id TEXT PRIMARY KEY REFERENCES attachments(media_id) ON DELETE CASCADE,
             nonce BLOB NOT NULL,
             ciphertext BLOB NOT NULL);",
    )
}

pub(crate) async fn handle_thumbnail_stream(
    mut send: PeerSend,
    mut recv: PeerRecv,
    store: ServerStore,
) {
    let request = tokio::time::timeout(REQUEST_TIMEOUT, recv.read_cbor_frame()).await;
    let Ok(Ok(Some(MediaDownloadRequest { media_id }))) = request else {
        return;
    };
    let jpeg = match tokio::time::timeout(REQUEST_TIMEOUT, store.video_thumbnail(media_id)).await {
        Ok(Ok(jpeg)) => jpeg,
        Ok(Err(err)) => {
            tracing::debug!(error = %err, "video thumbnail unavailable");
            None
        }
        Err(_) => None,
    };
    let response = if jpeg.is_some() {
        MediaThumbnailResponse::Jpeg
    } else {
        MediaThumbnailResponse::Unavailable
    };
    if send.write_cbor_frame(&response).await.is_ok() {
        if let Some(jpeg) = jpeg {
            let _ = send.write_all(&jpeg).await;
        }
        send.finish().await;
    }
}

impl ServerStore {
    pub(crate) async fn video_thumbnail(
        &self,
        media_id: String,
    ) -> Result<Option<Bytes>, ServerError> {
        let cache = &self.inner.caches.thumbnails;
        // Check the attachment still exists even when its JPEG is cached.
        let meta = self.attachment_meta(media_id.clone()).await?;
        if meta.byte_len == 0
            || meta.byte_len > MAX_SOURCE_BYTES
            || !(meta.mime_type.starts_with("video/") || meta.mime_type.starts_with("image/"))
        {
            return Ok(None);
        }
        if let Some(jpeg) = cache.get(&media_id) {
            return Ok(jpeg);
        }

        let mut stored = self.stored_thumbnail(media_id.clone()).await;
        let mut job = None;
        if !matches!(stored, Ok(Some(_))) {
            job = Some(self.inner.thumbnail_job.lock().await);
            // Somebody else may have waited for the same one.
            if let Some(jpeg) = cache.get(&media_id) {
                return Ok(jpeg);
            }
            stored = self.stored_thumbnail(media_id.clone()).await;
        }
        let jpeg = match stored {
            Ok(Some(jpeg)) => Some(jpeg),
            stored => {
                if let Err(err) = stored {
                    tracing::warn!(error = %err, "stored video thumbnail unreadable; regenerating");
                }
                let jpeg = match generate(self, media_id.clone()).await {
                    Ok(jpeg) => jpeg,
                    Err(err) => {
                        tracing::debug!(error = %err, "could not generate video thumbnail");
                        None
                    }
                };
                if let Some(jpeg) = &jpeg
                    && let Err(err) = self.store_thumbnail(media_id.clone(), jpeg.clone()).await
                {
                    tracing::warn!(error = %err, "could not persist video thumbnail");
                }
                jpeg
            }
        };
        let bytes = jpeg.as_ref().map_or(0, Bytes::len);
        cache.insert(media_id, jpeg.clone(), bytes);
        drop(job);
        Ok(jpeg)
    }

    async fn stored_thumbnail(&self, media_id: String) -> Result<Option<Bytes>, ServerError> {
        self.social_db(move |conn, key| {
            let row: Option<(Vec<u8>, Vec<u8>)> = conn
                .query_row(
                    "SELECT nonce, ciphertext FROM media_thumbnails WHERE media_id = ?1",
                    [&media_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            let Some((nonce, ciphertext)) = row else {
                return Ok(None);
            };
            let nonce: [u8; 24] = nonce
                .try_into()
                .map_err(|_| ServerError::Store("invalid thumbnail nonce".into()))?;
            let jpeg = key.decrypt_media_thumbnail(&media_id, &nonce, &ciphertext)?;
            if jpeg.is_empty() || jpeg.len() > MAX_MEDIA_THUMBNAIL_BYTES {
                return Ok(None);
            }
            Ok(Some(Bytes::from(jpeg)))
        })
        .await
    }

    async fn store_thumbnail(&self, media_id: String, jpeg: Bytes) -> Result<(), ServerError> {
        self.social_db(move |conn, key| {
            let (nonce, ciphertext) = key.encrypt_media_thumbnail(&media_id, &jpeg)?;
            // The attachment may have been deleted while FFmpeg ran: then there is nothing to keep.
            conn.execute(
                "INSERT OR REPLACE INTO media_thumbnails (media_id, nonce, ciphertext)
                 SELECT ?1, ?2, ?3 WHERE EXISTS (SELECT 1 FROM attachments WHERE media_id = ?1)",
                params![media_id, nonce, ciphertext],
            )?;
            Ok(())
        })
        .await
    }
}

#[cfg(target_os = "linux")]
async fn generate(store: &ServerStore, media_id: String) -> Result<Option<Bytes>, ServerError> {
    use std::fs::File;
    use std::io::{Seek, Write};
    use std::process::Stdio;

    use rustix::fs::{MemfdFlags, memfd_create};
    use tokio::io::AsyncReadExt;
    use tokio::process::Command;

    let (_, _, mut chunks) = store.open_media_download(media_id).await?;
    // FFmpeg needs seekable input for MP4s with metadata at the end. Use an anonymous RAM file
    // so decrypted attachments never have a filesystem path or a plaintext disk copy.
    let input = tokio::task::spawn_blocking(move || -> Result<File, ServerError> {
        let fd =
            memfd_create(c"mumina-thumbnail", MemfdFlags::CLOEXEC).map_err(std::io::Error::from)?;
        let mut input = File::from(fd);
        while let Some(chunk) = chunks.blocking_recv() {
            input.write_all(&chunk?)?;
        }
        input.rewind()?;
        Ok(input)
    })
    .await
    .map_err(|err| ServerError::Store(format!("thumbnail input task failed: {err}")))??;

    let mut ffmpeg = Command::new("ffmpeg")
        .args([
            "-hide_banner",
            "-loglevel",
            "error",
            "-nostdin",
            "-max_alloc",
            "67108864",
            "-max_pixels",
            "16777216",
            "-threads",
            "1",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            "mov,matroska,avi,flv,mpegts,mpeg,ogg,yuv4mpegpipe,png_pipe,jpeg_pipe,webp_pipe,gif",
            "-i",
            "/proc/self/fd/0",
            "-map",
            "0:V:0",
            "-an",
            "-sn",
            "-dn",
            "-filter_threads",
            "1",
            "-vf",
            "scale=320:240:force_original_aspect_ratio=decrease",
            "-frames:v",
            "1",
            "-threads",
            "1",
            "-c:v",
            "mjpeg",
            "-q:v",
            "4",
            "-f",
            "image2pipe",
            "pipe:1",
        ])
        .stdin(Stdio::from(input))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()?;

    let stdout = ffmpeg.stdout.take().expect("piped ffmpeg stdout");
    let mut jpeg = Vec::new();
    tokio::time::timeout(Duration::from_secs(6), async {
        stdout
            .take(MAX_MEDIA_THUMBNAIL_BYTES as u64 + 1)
            .read_to_end(&mut jpeg)
            .await?;
        if jpeg.is_empty()
            || jpeg.len() > MAX_MEDIA_THUMBNAIL_BYTES
            || !ffmpeg.wait().await?.success()
        {
            return Ok(None);
        }
        Ok(Some(Bytes::from(jpeg)))
    })
    .await
    .map_err(|_| ServerError::Store("ffmpeg thumbnail timed out".into()))?
}

#[cfg(not(target_os = "linux"))]
async fn generate(_store: &ServerStore, _media_id: String) -> Result<Option<Bytes>, ServerError> {
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_crypto::MEDIA_CHUNK_PLAINTEXT_LEN;
    use rusqlite::Connection;
    use sha2::{Digest, Sha256};

    async fn upload_video(store: &ServerStore) -> String {
        let payload = b"not a real video, the thumbnail is stored directly".to_vec();
        let sha: [u8; 32] = Sha256::digest(&payload).into();
        let (tx, rx) = tokio::sync::mpsc::channel(4);
        let len = payload.len() as u64;
        tokio::spawn(async move {
            for chunk in payload.chunks(MEDIA_CHUNK_PLAINTEXT_LEN) {
                let _ = tx.send(chunk.to_vec()).await;
            }
        });
        store
            .store_media_stream(
                1,
                [7; 32],
                "clip.mp4".into(),
                "video/mp4".into(),
                len,
                sha,
                rx,
            )
            .await
            .expect("store media")
            .media_id
    }

    #[tokio::test]
    async fn thumbnails_survive_restarts_encrypted_and_cascade_with_attachments() {
        let dir = std::env::temp_dir().join(format!("mumina-thumbs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let jpeg = Bytes::from_static(b"\xff\xd8PLAINTEXT_THUMBNAIL_MARKER\xff\xd9");

        let media_id = {
            let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
            let media_id = upload_video(&store).await;
            store
                .store_thumbnail(media_id.clone(), jpeg.clone())
                .await
                .expect("persist");
            // Unknown attachments are not kept.
            store
                .store_thumbnail("missing".into(), jpeg.clone())
                .await
                .expect("ignored");
            media_id
        };

        // A fresh server process serves the stored JPEG without running FFmpeg.
        let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("reopen");
        assert_eq!(
            store.video_thumbnail(media_id.clone()).await.expect("read"),
            Some(jpeg.clone())
        );

        let conn = Connection::open(dir.join("mumina.db")).expect("raw sqlite");
        let rows: Vec<(String, Vec<u8>)> = conn
            .prepare("SELECT media_id, ciphertext FROM media_thumbnails")
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].0, media_id);
        let marker = b"PLAINTEXT_THUMBNAIL_MARKER";
        assert!(!rows[0].1.windows(marker.len()).any(|w| w == marker));

        conn.execute_batch("PRAGMA foreign_keys = ON;").unwrap();
        conn.execute("DELETE FROM attachments WHERE media_id = ?1", [&media_id])
            .unwrap();
        let left: i64 = conn
            .query_row("SELECT COUNT(*) FROM media_thumbnails", [], |r| r.get(0))
            .unwrap();
        assert_eq!(left, 0);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
