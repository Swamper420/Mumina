//! On-demand JPEG thumbnails for stored video attachments.

use std::collections::VecDeque;
use std::time::Duration;

use bytes::Bytes;
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{MediaDownloadRequest, MediaThumbnailResponse};
use tokio::sync::Mutex;

use super::ServerStore;
use crate::ServerError;

const MAX_SOURCE_BYTES: u64 = 32 * 1024 * 1024;
const MAX_CACHED: usize = 128;
const REQUEST_TIMEOUT: Duration = Duration::from_secs(30);

/// Holding the cache lock while filling it coalesces requests and limits FFmpeg to one job.
pub(super) type ThumbnailCache = Mutex<VecDeque<(String, Option<Bytes>)>>;

pub(crate) async fn handle_thumbnail_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    store: ServerStore,
) {
    let request = tokio::time::timeout(REQUEST_TIMEOUT, read_cbor_frame(&mut recv)).await;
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
    if write_cbor_frame(&mut send, &response).await.is_ok() {
        if let Some(jpeg) = jpeg {
            let _ = send.write_all(&jpeg).await;
        }
        let _ = send.finish();
    }
}

impl ServerStore {
    async fn video_thumbnail(&self, media_id: String) -> Result<Option<Bytes>, ServerError> {
        let mut cache = self.inner.thumbnails.lock().await;
        // Check the attachment still exists even when its JPEG is cached.
        let meta = self.attachment_meta(media_id.clone()).await?;
        if meta.byte_len == 0
            || meta.byte_len > MAX_SOURCE_BYTES
            || !(meta.mime_type.starts_with("video/") || meta.mime_type.starts_with("image/"))
        {
            return Ok(None);
        }
        if let Some((_, jpeg)) = cache.iter().find(|(id, _)| id == &media_id) {
            return Ok(jpeg.clone());
        }

        let jpeg = match generate(self, media_id.clone()).await {
            Ok(jpeg) => jpeg,
            Err(err) => {
                tracing::debug!(error = %err, "could not generate video thumbnail");
                None
            }
        };
        cache.push_back((media_id, jpeg.clone()));
        if cache.len() > MAX_CACHED {
            cache.pop_front();
        }
        Ok(jpeg)
    }
}

#[cfg(target_os = "linux")]
async fn generate(store: &ServerStore, media_id: String) -> Result<Option<Bytes>, ServerError> {
    use std::fs::File;
    use std::io::{Seek, Write};
    use std::process::Stdio;

    use mumina_protocol::MAX_MEDIA_THUMBNAIL_BYTES;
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
