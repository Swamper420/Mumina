//! Chunked, resumable media downloads (to memory or disk).

use std::path::Path;

use mumina_net::{quinn, read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{
    AttachmentMetaDto, ChunkedDownloadRequest, ChunkedDownloadResponse,
    DEFAULT_TRANSFER_CHUNK_BYTES, DownloadChunkHeader, StreamKind,
};
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::{
    MAX_RESUME_ATTEMPTS, RateLimiter, SpeedMeter, TransferObserver, TransferPhase,
    read_exact_throttled,
};
use crate::ClientError;
use crate::chat::DownloadedMedia;

const MAX_DOWNLOAD_CHUNK_BYTES: u32 = 4 * 1024 * 1024;

/// Download an attachment into memory using `StreamKind::MediaDownloadChunked` (verified
/// per-chunk and full-file SHA-256).
pub(crate) async fn download_bytes_chunked(
    conn: &quinn::Connection,
    media_id: &str,
    max_bytes: u64,
) -> Result<DownloadedMedia, ClientError> {
    let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
    let _ = send.set_priority(mumina_net::STREAM_PRIORITY_BULK);
    write_stream_kind(&mut send, StreamKind::MediaDownloadChunked).await?;
    write_cbor_frame(
        &mut send,
        &ChunkedDownloadRequest {
            media_id: media_id.to_string(),
            offset: 0,
            max_len: None,
            chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
        },
    )
    .await?;
    let _ = send.finish();

    let (meta, expected_sha, length) =
        match read_cbor_frame::<ChunkedDownloadResponse>(&mut recv).await? {
            Some(ChunkedDownloadResponse::Ok {
                meta,
                content_sha256,
                offset,
                length,
                ..
            }) => {
                if offset != 0 {
                    return Err(ClientError::MediaError(
                        "server returned non-zero initial download offset".into(),
                    ));
                }
                (meta, content_sha256, length)
            }
            Some(ChunkedDownloadResponse::Err { reason }) => {
                return Err(ClientError::MediaError(reason));
            }
            None => return Err(ClientError::ChannelClosed),
        };

    if meta.byte_len > max_bytes || length != meta.byte_len {
        return Err(ClientError::MediaError(
            "downloaded media exceeds safety cap".into(),
        ));
    }

    let mut bytes = Vec::with_capacity(usize::try_from(meta.byte_len).unwrap_or(0));
    let mut hasher = Sha256::new();
    while (bytes.len() as u64) < meta.byte_len {
        let Some(header) = read_cbor_frame::<DownloadChunkHeader>(&mut recv).await? else {
            return Err(ClientError::MediaError(
                "media download stream truncated".into(),
            ));
        };
        let written = bytes.len() as u64;
        if header.offset != written
            || header.len == 0
            || header.len > MAX_DOWNLOAD_CHUNK_BYTES
            || written.saturating_add(u64::from(header.len)) > meta.byte_len
        {
            return Err(ClientError::MediaError(
                "invalid chunk header in download stream".into(),
            ));
        }
        let start = bytes.len();
        bytes.resize(start + header.len as usize, 0);
        read_exact_from_recv(&mut recv, &mut bytes[start..]).await?;
        let actual_chunk_sha: [u8; 32] = Sha256::digest(&bytes[start..]).into();
        if actual_chunk_sha != header.chunk_sha256 {
            return Err(ClientError::MediaError(
                "downloaded chunk SHA-256 verification failed".into(),
            ));
        }
        hasher.update(&bytes[start..]);
    }

    let actual_sha: [u8; 32] = hasher.finalize().into();
    if actual_sha != expected_sha {
        return Err(ClientError::MediaError(
            "downloaded media SHA-256 verification failed".into(),
        ));
    }

    Ok(DownloadedMedia { meta, bytes })
}

/// A private temporary file whose permissions follow the umask, like any other saved file.
/// `tempfile` defaults to owner-only, and publishing by rename would keep that.
fn staging_file(dir: &Path) -> std::io::Result<tempfile::NamedTempFile> {
    let mut builder = tempfile::Builder::new();
    builder.prefix(".mumina-");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        builder.permissions(std::fs::Permissions::from_mode(0o666));
    }
    builder.tempfile_in(dir)
}

/// Stage a verified file beside its destination. Dropping the future also
/// drops its private partial file, including on cancellation during resume.
pub(crate) async fn download_to_path_chunked(
    conn: &quinn::Connection,
    media_id: &str,
    dir: &Path,
    observer: &TransferObserver,
) -> Result<(AttachmentMetaDto, tempfile::TempPath), ClientError> {
    let dir = dir.to_owned();
    let (file, tmp_path) = tokio::task::spawn_blocking(move || {
        std::fs::create_dir_all(&dir)?;
        staging_file(&dir).map(tempfile::NamedTempFile::into_parts)
    })
    .await
    .map_err(|e| ClientError::MediaError(e.to_string()))??;
    let mut file = tokio::fs::File::from_std(file);
    let mut hasher = Sha256::new();
    let mut written: u64 = 0;
    let mut expected_sha: Option<[u8; 32]> = None;
    let mut expected_total: Option<u64> = None;
    let mut limiter = RateLimiter::new();
    let mut meter = SpeedMeter::new();

    for attempt in 0..=MAX_RESUME_ATTEMPTS {
        if observer
            .wait_if_paused(
                TransferPhase::Downloading,
                written,
                written,
                "Download cancelled",
            )
            .await?
        {
            limiter.reset();
            meter.reset();
        }

        let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
        let _ = send.set_priority(mumina_net::STREAM_PRIORITY_BULK);
        write_stream_kind(&mut send, StreamKind::MediaDownloadChunked).await?;
        write_cbor_frame(
            &mut send,
            &ChunkedDownloadRequest {
                media_id: media_id.to_string(),
                offset: written,
                max_len: None,
                chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
            },
        )
        .await?;
        let _ = send.finish();

        let resp = match read_cbor_frame::<ChunkedDownloadResponse>(&mut recv).await {
            Ok(Some(r)) => r,
            Ok(None) => return Err(ClientError::ChannelClosed),
            Err(err) => return Err(ClientError::Net(err)),
        };

        let (meta, sha, start_offset, length) = match resp {
            ChunkedDownloadResponse::Ok {
                meta,
                content_sha256,
                offset,
                length,
                ..
            } => (meta, content_sha256, offset, length),
            ChunkedDownloadResponse::Err { reason } => {
                return Err(ClientError::MediaError(reason));
            }
        };

        if start_offset != written {
            return Err(ClientError::MediaError(
                "server returned mismatched resume offset".into(),
            ));
        }
        let total_len = meta.byte_len;
        match expected_sha {
            None => expected_sha = Some(sha),
            Some(prev) if prev != sha => {
                return Err(ClientError::MediaError(
                    "server changed media SHA-256 during resume".into(),
                ));
            }
            Some(_) => {}
        }
        match expected_total {
            None => expected_total = Some(total_len),
            Some(prev) if prev != total_len => {
                return Err(ClientError::MediaError(
                    "server changed media size during resume".into(),
                ));
            }
            Some(_) => {}
        }
        observer.report(TransferPhase::Downloading, written, total_len, 0);

        let target_end = written + length;
        let mut stream_ok = true;
        while written < target_end {
            if observer
                .wait_if_paused(
                    TransferPhase::Downloading,
                    written,
                    total_len,
                    "Download cancelled",
                )
                .await?
            {
                limiter.reset();
                meter.reset();
            }
            let header = match read_cbor_frame::<DownloadChunkHeader>(&mut recv).await {
                Ok(Some(h)) => h,
                Ok(None) | Err(_) => {
                    stream_ok = false;
                    break;
                }
            };
            if header.offset != written
                || header.len == 0
                || header.len > MAX_DOWNLOAD_CHUNK_BYTES
                || written.saturating_add(u64::from(header.len)) > target_end
            {
                return Err(ClientError::MediaError(
                    "invalid chunk header in download stream".into(),
                ));
            }
            let mut payload = vec![0u8; header.len as usize];
            match read_exact_throttled(
                &mut recv,
                &mut payload,
                observer,
                &mut limiter,
                written,
                total_len,
                &mut meter,
            )
            .await
            {
                Ok(()) => {}
                Err(err) if observer.is_cancelled() => return Err(err),
                Err(_) => {
                    stream_ok = false;
                    break;
                }
            }
            let actual_chunk_sha: [u8; 32] = Sha256::digest(&payload).into();
            if actual_chunk_sha != header.chunk_sha256 {
                return Err(ClientError::MediaError(
                    "downloaded chunk SHA-256 verification failed".into(),
                ));
            }
            hasher.update(&payload);
            file.write_all(&payload).await?;
            written += payload.len() as u64;
            if observer.limit_bps() == 0 {
                let bps = meter.record(payload.len() as u64);
                observer.report(TransferPhase::Downloading, written, total_len, bps);
            }
        }

        if stream_ok && written == total_len {
            let actual_sha: [u8; 32] = hasher.finalize().into();
            if Some(actual_sha) != expected_sha {
                return Err(ClientError::MediaError(
                    "downloaded media SHA-256 verification failed".into(),
                ));
            }
            file.flush().await?;
            file.sync_all().await?;
            drop(file);
            return Ok((meta, tmp_path));
        }

        if attempt == MAX_RESUME_ATTEMPTS {
            return Err(ClientError::MediaError(
                "media download stream interrupted".into(),
            ));
        }
    }

    Err(ClientError::MediaError("media download failed".into()))
}

pub(super) async fn read_exact_from_recv(
    recv: &mut quinn::RecvStream,
    buf: &mut [u8],
) -> Result<(), ClientError> {
    let mut filled = 0;
    while filled < buf.len() {
        match recv
            .read(&mut buf[filled..])
            .await
            .map_err(|e| ClientError::MediaError(format!("chunk read error: {e}")))?
        {
            Some(n) => filled += n,
            None => {
                return Err(ClientError::MediaError(
                    "chunked download stream truncated".into(),
                ));
            }
        }
    }
    Ok(())
}

#[cfg(all(test, unix))]
mod tests {
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn saved_files_get_ordinary_permissions() {
        let dir = tempfile::tempdir().unwrap();
        let mode = |path: &std::path::Path| std::fs::metadata(path).unwrap().permissions().mode();
        let ordinary = dir.path().join("ordinary");
        std::fs::File::create(&ordinary).unwrap();
        let saved = dir.path().join("saved");
        super::staging_file(dir.path())
            .unwrap()
            .into_temp_path()
            .persist(&saved)
            .unwrap();
        assert_eq!(mode(&saved), mode(&ordinary));
    }
}
