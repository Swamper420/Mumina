//! Server-side video-to-emoji conversion (64×64 animated MJPEG frames up to 5 s from videos up to
//! 2 min, skipping frames when longer than 5 s) with automatic deletion of the original upload.

use std::time::Duration;

use mumina_protocol::{PublicKeyBytes, ServerEmoji};
use rusqlite::OptionalExtension;

use super::{ServerStore, is_valid_media_id};
use crate::ServerError;

const CONVERT_TIMEOUT: Duration = Duration::from_secs(30);
const MAX_VIDEO_EMOJI_SOURCE_BYTES: u64 = 128 * 1024 * 1024;

impl ServerStore {
    /// Convert an uploaded video attachment into a 64×64 server emoji and delete the original video.
    pub(crate) async fn create_video_emoji(
        &self,
        user: PublicKeyBytes,
        admin: bool,
        name: String,
        media_id: String,
    ) -> Result<ServerEmoji, ServerError> {
        let name = name.trim().to_ascii_lowercase();
        if !(1..=24).contains(&name.len())
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(ServerError::Store(
                "Emoji names need 1–24 letters (a–z), digits or underscores".into(),
            ));
        }
        if !is_valid_media_id(&media_id) {
            return Err(ServerError::Store("Invalid media ID".into()));
        }

        // Verify permissions and that the uploaded media belongs to the caller (or admin)
        // before running FFmpeg or deleting the original video.
        let check_name = name.clone();
        let check_media = media_id.clone();
        let (byte_len, is_temporary) = self
            .social_db(move |db, _| {
                let existing: Option<PublicKeyBytes> = db
                    .query_row(
                        "SELECT owner FROM server_emojis WHERE name=?1",
                        [&check_name],
                        |r| r.get(0),
                    )
                    .optional()?;
                if existing.is_some_and(|owner| owner != user) && !admin {
                    return Err(ServerError::Store(
                        "Only the creator or an admin can change this emoji".into(),
                    ));
                }
                let row = db
                    .query_row(
                        "SELECT uploader_pubkey, byte_len, library FROM attachments WHERE media_id=?1",
                        [&check_media],
                        |r| Ok((r.get::<_, Vec<u8>>(0)?, r.get::<_, i64>(1)?, r.get::<_, i64>(2)?)),
                    )
                    .optional()?;
                let Some((uploader_blob, byte_len, library)) = row else {
                    return Err(ServerError::Store("Uploaded video not found".into()));
                };
                let uploader: PublicKeyBytes = uploader_blob
                    .try_into()
                    .map_err(|_| ServerError::Store("corrupt uploader_pubkey".into()))?;
                if uploader != user && !admin {
                    return Err(ServerError::Store(
                        "Only the uploader or an admin can convert this video".into(),
                    ));
                }
                let in_chat: bool = db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM message_attachments ma
                                   JOIN messages m ON m.id = ma.message_id
                                   WHERE ma.attachment_id=?1 AND m.deleted_at_ms IS NULL)",
                    [&check_media],
                    |r| r.get(0),
                )?;
                let byte_len = u64::try_from(byte_len.max(0)).unwrap_or(0);
                Ok((byte_len, library == 0 && !in_chat))
            })
            .await?;

        let result = async {
            if byte_len == 0 || byte_len > MAX_VIDEO_EMOJI_SOURCE_BYTES {
                return Err(ServerError::Store(
                    "Video file is empty or exceeds the maximum size for video emojis".into(),
                ));
            }
            let _job = self.inner.thumbnail_job.lock().await;
            let (frame_delay_ms, frames) =
                tokio::time::timeout(CONVERT_TIMEOUT, transcode_video_emoji(self, &media_id))
                    .await
                    .map_err(|_| ServerError::Store("Video emoji conversion timed out".into()))??;
            drop(_job);
            self.set_emoji(user, admin, name, frame_delay_ms, frames)
                .await
        }
        .await;

        // Always delete the original temporary video upload, whether conversion succeeded or failed.
        if is_temporary && let Err(err) = self.delete_unreferenced_attachment(media_id).await {
            tracing::warn!(error = %err, "could not delete temporary video emoji upload");
        }

        result
    }

    async fn delete_unreferenced_attachment(&self, media_id: String) -> Result<(), ServerError> {
        let inner = self.inner.clone();
        tokio::task::spawn_blocking(move || -> Result<(), ServerError> {
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;
            let in_use: bool = tx.query_row(
                "SELECT EXISTS(SELECT 1 FROM message_attachments ma
                               JOIN messages m ON m.id = ma.message_id
                               WHERE ma.attachment_id=?1 AND m.deleted_at_ms IS NULL)
                 OR EXISTS(SELECT 1 FROM attachments WHERE media_id=?1 AND library!=0)",
                [&media_id],
                |r| r.get(0),
            )?;
            if in_use {
                return Ok(());
            }
            let blob_id: Option<String> = tx
                .query_row(
                    "SELECT COALESCE(blob_id, media_id) FROM attachments WHERE media_id=?1",
                    [&media_id],
                    |r| r.get(0),
                )
                .optional()?;
            let Some(blob_id) = blob_id else {
                return Ok(());
            };
            tx.execute("DELETE FROM attachments WHERE media_id=?1", [&media_id])?;
            let remove_blob = super::blobs::cleanup_blob_if_unreferenced(&tx, &blob_id)?;
            tx.commit()?;
            if remove_blob {
                inner.caches.forget_blob(&blob_id);
                let blob = inner.media_dir.join(format!("{blob_id}.enc"));
                let _ = std::fs::remove_file(blob);
            }
            Ok(())
        })
        .await
        .map_err(|e| ServerError::Store(format!("attachment cleanup task failed: {e}")))?
    }
}

/// Split a concatenated MJPEG `image2pipe` stream into individual JPEG frames (`FFD8` .. `FFD9`).
#[cfg(any(target_os = "linux", test))]
fn split_mjpeg_frames(data: &[u8]) -> Vec<Vec<u8>> {
    let mut frames = Vec::new();
    let mut i = 0;
    while i + 3 < data.len() {
        if data[i] == 0xFF && data[i + 1] == 0xD8 {
            let start = i;
            i += 2;
            let mut found_end = None;
            while i + 1 < data.len() {
                if data[i] == 0xFF && data[i + 1] == 0xD9 {
                    found_end = Some(i + 2);
                    i += 2;
                    break;
                }
                i += 1;
            }
            if let Some(end) = found_end {
                frames.push(data[start..end].to_vec());
            } else {
                break;
            }
        } else {
            i += 1;
        }
    }
    frames
}

#[cfg(target_os = "linux")]
async fn transcode_video_emoji(
    store: &ServerStore,
    media_id: &str,
) -> Result<(u16, Vec<Vec<u8>>), ServerError> {
    use std::fs::File;
    use std::io::{Seek, Write};
    use std::process::Stdio;

    use mumina_protocol::{
        EMOJI_SIDE, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES,
        MAX_EMOJI_VIDEO_SOURCE_MS,
    };
    use rustix::fs::{MemfdFlags, memfd_create};
    use tokio::io::AsyncReadExt;
    use tokio::process::Command;

    let (_, _, mut chunks) = store.open_media_download(media_id.to_string()).await?;
    let input = tokio::task::spawn_blocking(move || -> Result<File, ServerError> {
        let fd = memfd_create(c"mumina-video-emoji", MemfdFlags::CLOEXEC)
            .map_err(std::io::Error::from)?;
        let mut file = File::from(fd);
        while let Some(chunk) = chunks.blocking_recv() {
            file.write_all(&chunk?)?;
        }
        file.rewind()?;
        Ok(file)
    })
    .await
    .map_err(|e| ServerError::Store(format!("video emoji input task failed: {e}")))??;

    // 1. Probe duration with ffprobe so we can reject videos > 2 minutes and compute frame-skipping FPS.
    let probe_file = input.try_clone()?;
    let duration_s = probe_duration_secs(probe_file).await?;
    let max_source_s = (MAX_EMOJI_VIDEO_SOURCE_MS as f64) / 1000.0;
    if let Some(dur) = duration_s
        && dur > max_source_s + 0.5
    {
        return Err(ServerError::Store(
            "Videos must be 2 minutes or shorter.".into(),
        ));
    }

    let max_out_s = (MAX_EMOJI_DURATION_MS as f64) / 1000.0;
    let sample_fps = match duration_s {
        Some(dur) if dur > max_out_s => (MAX_EMOJI_FRAMES as f64 / dur).max(0.1),
        _ => (MAX_EMOJI_FRAMES as f64) / max_out_s, // 10.0 fps
    };

    // 2. Transcode to 64×64 MJPEG frames via ffmpeg (retrying at slightly higher q if > MAX_EMOJI_BYTES).
    for q in ["6", "10", "15"] {
        let mut run_file = input.try_clone()?;
        run_file.rewind()?;
        let vf = format!(
            "fps={sample_fps:.6},scale={EMOJI_SIDE}:{EMOJI_SIDE}:force_original_aspect_ratio=decrease,pad={EMOJI_SIDE}:{EMOJI_SIDE}:(ow-iw)/2:(oh-ih)/2:color=black"
        );
        let max_frames_str = MAX_EMOJI_FRAMES.to_string();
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
                "mov,matroska,avi,flv,mpegts,mpeg,ogg,yuv4mpegpipe,gif,webp_pipe",
                "-i",
                "/proc/self/fd/0",
                "-t",
                "121",
                "-map",
                "0:V:0",
                "-an",
                "-sn",
                "-dn",
                "-filter_threads",
                "1",
                "-vf",
                &vf,
                "-frames:v",
                &max_frames_str,
                "-threads",
                "1",
                "-c:v",
                "mjpeg",
                "-q:v",
                q,
                "-f",
                "image2pipe",
                "pipe:1",
            ])
            .stdin(Stdio::from(run_file))
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| ServerError::Store(format!("ffmpeg unavailable on server: {e}")))?;

        let stdout = ffmpeg.stdout.take().expect("piped ffmpeg stdout");
        let mut raw = Vec::new();
        stdout
            .take(MAX_EMOJI_BYTES as u64 + 1)
            .read_to_end(&mut raw)
            .await?;
        let status = ffmpeg.wait().await?;
        if !status.success() {
            return Err(ServerError::Store(
                "Could not decode video for emoji conversion".into(),
            ));
        }
        if raw.len() > MAX_EMOJI_BYTES {
            continue;
        }
        let frames = split_mjpeg_frames(&raw);
        if frames.is_empty() {
            return Err(ServerError::Store(
                "Video contained no decodable frames".into(),
            ));
        }
        let frame_delay_ms = if frames.len() <= 1 {
            0
        } else {
            (MAX_EMOJI_DURATION_MS / MAX_EMOJI_FRAMES as u32) as u16
        };
        return Ok((frame_delay_ms, frames));
    }

    Err(ServerError::Store(
        "Converted video emoji exceeded the maximum size limit".into(),
    ))
}

#[cfg(target_os = "linux")]
async fn probe_duration_secs(mut file: std::fs::File) -> Result<Option<f64>, ServerError> {
    use std::io::Seek;
    use std::process::Stdio;
    use tokio::process::Command;

    file.rewind()?;
    let output = Command::new("ffprobe")
        .args([
            "-v",
            "error",
            "-max_alloc",
            "67108864",
            "-protocol_whitelist",
            "file",
            "-format_whitelist",
            "mov,matroska,avi,flv,mpegts,mpeg,ogg,yuv4mpegpipe,gif,webp_pipe",
            "-show_entries",
            "format=duration:stream=duration",
            "-of",
            "default=noprint_wrappers=1:nokey=1",
            "-i",
            "/proc/self/fd/0",
        ])
        .stdin(Stdio::from(file))
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .output()
        .await;
    let Ok(output) = output else {
        return Ok(None);
    };
    if !output.status.success() {
        return Ok(None);
    }
    let text = String::from_utf8_lossy(&output.stdout);
    let mut best: Option<f64> = None;
    for line in text.lines() {
        if let Ok(val) = line.trim().parse::<f64>()
            && val.is_finite()
            && val > 0.0
        {
            best = Some(best.map_or(val, |b| b.max(val)));
        }
    }
    Ok(best)
}

#[cfg(not(target_os = "linux"))]
async fn transcode_video_emoji(
    _store: &ServerStore,
    _media_id: &str,
) -> Result<(u16, Vec<Vec<u8>>), ServerError> {
    Err(ServerError::Store(
        "Server-side video emoji conversion is only supported on Linux servers".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::split_mjpeg_frames;

    #[test]
    fn splits_concatenated_mjpeg_frames() {
        let f1 = vec![0xFF, 0xD8, 0x01, 0x02, 0xFF, 0xD9];
        let f2 = vec![0xFF, 0xD8, 0x03, 0x04, 0x05, 0xFF, 0xD9];
        let mut combined = Vec::new();
        combined.extend_from_slice(&f1);
        combined.extend_from_slice(&f2);
        assert_eq!(split_mjpeg_frames(&combined), vec![f1, f2]);
    }
}
