//! Chunked, resumable, deduplicating media uploads.

use std::io::{Read, SeekFrom};
use std::path::Path;

use mumina_net::{quinn, read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{
    AttachmentMetaDto, ChannelId, ChunkUploadAck, ChunkUploadHeader, ChunkedUploadInit,
    ChunkedUploadInitResponse, DEFAULT_TRANSFER_CHUNK_BYTES, StreamKind,
};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncSeekExt};

use super::{
    MAX_RESUME_ATTEMPTS, RateLimiter, STREAM_BLOCK_BYTES, SpeedMeter, TransferObserver,
    TransferPhase, UploadOutcome, write_throttled,
};
use crate::ClientError;

/// Compute SHA-256 of a local file off the async runtime while reporting hashing progress and
/// respecting pause/cancel.
pub(crate) async fn hash_file_with_progress(
    path: &Path,
    byte_len: u64,
    observer: &TransferObserver,
) -> Result<[u8; 32], ClientError> {
    let path_buf = path.to_path_buf();
    let obs = observer.clone();
    tokio::task::spawn_blocking(move || -> Result<[u8; 32], ClientError> {
        let mut file = std::fs::File::open(&path_buf)?;
        let mut hasher = Sha256::new();
        let mut buf = vec![0u8; STREAM_BLOCK_BYTES];
        let mut done: u64 = 0;
        let mut meter = SpeedMeter::new();
        obs.report(TransferPhase::Hashing, 0, byte_len, 0);
        loop {
            if let Some(ctrl) = &obs.control {
                if ctrl.is_cancelled() {
                    return Err(ClientError::MediaError("Upload cancelled".into()));
                }
                if ctrl.is_paused() {
                    obs.report(TransferPhase::Hashing, done, byte_len, 0);
                    if !ctrl.wait_if_paused_blocking() {
                        return Err(ClientError::MediaError("Upload cancelled".into()));
                    }
                    meter.reset();
                    obs.report(TransferPhase::Hashing, done, byte_len, 0);
                }
            }
            let n = file.read(&mut buf)?;
            if n == 0 {
                break;
            }
            hasher.update(&buf[..n]);
            done += n as u64;
            let bps = meter.record(n as u64);
            obs.report(TransferPhase::Hashing, done, byte_len, bps);
        }
        Ok(hasher.finalize().into())
    })
    .await
    .map_err(|e| ClientError::MediaError(format!("hashing task failed: {e}")))?
}

/// Upload a local file via `StreamKind::MediaUploadChunked` (with instant SHA-256 deduplication,
/// per-chunk verification, pause/resume, live speed limiter, progress reporting, cancellation, and
/// automatic resume).
#[allow(clippy::too_many_arguments)] // Transfer context and per-attachment metadata.
pub(crate) async fn upload_file_chunked(
    conn: &quinn::Connection,
    max_upload_bytes: u64,
    channel_id: ChannelId,
    path: &Path,
    filename: String,
    mime_type: String,
    observer: &TransferObserver,
    library: bool,
) -> Result<UploadOutcome, ClientError> {
    let meta = tokio::fs::metadata(path).await?;
    let byte_len = meta.len();
    if byte_len == 0 {
        return Err(ClientError::MediaError("cannot upload empty file".into()));
    }
    if byte_len > max_upload_bytes {
        return Err(ClientError::MediaError(format!(
            "file size ({byte_len} bytes) exceeds server limit ({max_upload_bytes} bytes)"
        )));
    }

    let content_sha256 = hash_file_with_progress(path, byte_len, observer).await?;
    let modified_ms = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .and_then(|d| i64::try_from(d.as_millis()).ok());
    let file = path.to_owned();
    let mime = mime_type.clone();
    let mut details = tokio::task::spawn_blocking(move || {
        std::fs::File::open(file)
            .ok()
            .map(|f| probe_details(f, byte_len, &mime))
            .unwrap_or_default()
    })
    .await
    .unwrap_or_default();
    details.modified_ms = modified_ms;
    let options = mumina_protocol::UploadOptions { library, details };
    let mut resume_upload_id: Option<String> = None;

    for attempt in 0..=MAX_RESUME_ATTEMPTS {
        observer
            .wait_if_paused(TransferPhase::Uploading, 0, byte_len, "Upload cancelled")
            .await?;

        let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
        write_stream_kind(&mut send, StreamKind::MediaUploadChunked).await?;
        write_cbor_frame(
            &mut send,
            &ChunkedUploadInit {
                options,
                channel_id,
                filename: filename.clone(),
                mime_type: mime_type.clone(),
                byte_len,
                content_sha256,
                chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
                resume_upload_id: resume_upload_id.clone(),
            },
        )
        .await?;

        let init_resp = match read_cbor_frame::<ChunkedUploadInitResponse>(&mut recv).await {
            Ok(Some(resp)) => resp,
            Ok(None) => return Err(ClientError::ChannelClosed),
            Err(err) => return Err(ClientError::Net(err)),
        };

        let (upload_id, chunk_size, start_offset) = match init_resp {
            ChunkedUploadInitResponse::Deduplicated(meta) => {
                observer.report(TransferPhase::Deduplicated, byte_len, byte_len, 0);
                return Ok(UploadOutcome {
                    meta,
                    deduplicated: true,
                });
            }
            ChunkedUploadInitResponse::Err { reason } => {
                return Err(ClientError::MediaError(reason));
            }
            ChunkedUploadInitResponse::Ready {
                upload_id,
                chunk_size,
                next_offset,
            } => (upload_id, chunk_size as usize, next_offset),
        };

        resume_upload_id = Some(upload_id);
        observer.report(TransferPhase::Uploading, start_offset, byte_len, 0);

        // Full-duplex pipelined send + ACK receive over the single ordered QUIC stream.
        let path_owned = path.to_path_buf();
        let obs_send = observer.clone();
        let send_task = tokio::spawn(async move {
            let mut file = tokio::fs::File::open(&path_owned).await?;
            file.seek(SeekFrom::Start(start_offset)).await?;
            let mut offset = start_offset;
            let mut buf = vec![0u8; chunk_size];
            let mut limiter = RateLimiter::new();
            let mut meter = SpeedMeter::new();

            while offset < byte_len {
                if obs_send
                    .wait_if_paused(
                        TransferPhase::Uploading,
                        offset,
                        byte_len,
                        "Upload cancelled",
                    )
                    .await
                    .is_err()
                {
                    let _ = send.reset(
                        if obs_send.is_cancelled() {
                            mumina_protocol::UPLOAD_CANCELLED
                        } else {
                            0
                        }
                        .into(),
                    );
                    return Err(ClientError::MediaError("Upload cancelled".into()));
                }
                let want = usize::try_from((byte_len - offset).min(chunk_size as u64))
                    .unwrap_or(chunk_size);
                let mut filled = 0;
                while filled < want {
                    let n = file.read(&mut buf[filled..want]).await?;
                    if n == 0 {
                        return Err(ClientError::MediaError(
                            "local file shrank during upload".into(),
                        ));
                    }
                    filled += n;
                }
                let chunk_sha256: [u8; 32] = Sha256::digest(&buf[..filled]).into();
                write_cbor_frame(
                    &mut send,
                    &ChunkUploadHeader {
                        offset,
                        len: u32::try_from(filled).unwrap_or(u32::MAX),
                        chunk_sha256,
                    },
                )
                .await?;
                if let Err(err) = write_throttled(
                    &mut send,
                    &buf[..filled],
                    &obs_send,
                    &mut limiter,
                    offset,
                    byte_len,
                    &mut meter,
                )
                .await
                {
                    let _ = send.reset(
                        if obs_send.is_cancelled() {
                            mumina_protocol::UPLOAD_CANCELLED
                        } else {
                            0
                        }
                        .into(),
                    );
                    return Err(err);
                }
                offset += filled as u64;
            }
            let _ = send.finish();
            Ok::<(), ClientError>(())
        });

        let mut server_err: Option<String> = None;
        let mut completed: Option<AttachmentMetaDto> = None;
        let mut transport_err: Option<ClientError> = None;
        let mut ack_meter = SpeedMeter::new();
        let mut last_ack_offset = start_offset;

        loop {
            match read_cbor_frame::<ChunkUploadAck>(&mut recv).await {
                Ok(Some(ChunkUploadAck::Accepted { next_offset })) => {
                    let delta = next_offset.saturating_sub(last_ack_offset);
                    last_ack_offset = next_offset;
                    let bps = ack_meter.record(delta);
                    observer.report(TransferPhase::Uploading, next_offset, byte_len, bps);
                }
                Ok(Some(ChunkUploadAck::Complete(meta))) => {
                    let delta = byte_len.saturating_sub(last_ack_offset);
                    let bps = ack_meter.record(delta);
                    observer.report(TransferPhase::Uploading, byte_len, byte_len, bps);
                    completed = Some(meta);
                    break;
                }
                Ok(Some(ChunkUploadAck::Err { reason })) => {
                    server_err = Some(reason);
                    break;
                }
                Ok(None) => {
                    transport_err = Some(ClientError::ChannelClosed);
                    break;
                }
                Err(err) => {
                    transport_err = Some(ClientError::Net(err));
                    break;
                }
            }
        }

        let send_res = send_task
            .await
            .map_err(|e| ClientError::MediaError(format!("upload sender task failed: {e}")))?;

        if let Some(meta) = completed {
            return Ok(UploadOutcome {
                meta,
                deduplicated: false,
            });
        }
        if let Some(reason) = server_err {
            return Err(ClientError::MediaError(reason));
        }
        if observer.is_cancelled() {
            return Err(ClientError::MediaError("Upload cancelled".into()));
        }
        if attempt == MAX_RESUME_ATTEMPTS {
            return Err(send_res
                .err()
                .or(transport_err)
                .unwrap_or(ClientError::ChannelClosed));
        }
    }

    Err(ClientError::MediaError(
        "upload failed after resume attempts".into(),
    ))
}

/// Upload in-memory bytes using `StreamKind::MediaUploadChunked` (with instant SHA-256 dedup).
pub(crate) async fn upload_bytes_chunked(
    conn: &quinn::Connection,
    max_upload_bytes: u64,
    channel_id: ChannelId,
    filename: String,
    mime_type: String,
    data: Vec<u8>,
    library: bool,
) -> Result<UploadOutcome, ClientError> {
    let byte_len = data.len() as u64;
    if byte_len == 0 {
        return Err(ClientError::MediaError("cannot upload empty file".into()));
    }
    if byte_len > max_upload_bytes {
        return Err(ClientError::MediaError(format!(
            "file size ({byte_len} bytes) exceeds server limit ({max_upload_bytes} bytes)"
        )));
    }
    let mime = mime_type.clone();
    let data = bytes::Bytes::from(data);
    let shared = data.clone();
    let (details, content_sha256) = tokio::task::spawn_blocking(move || {
        let digest = Sha256::digest(&shared).into();
        (
            probe_details(std::io::Cursor::new(shared), byte_len, &mime),
            digest,
        )
    })
    .await
    .map_err(|e| ClientError::MediaError(e.to_string()))?;
    let options = mumina_protocol::UploadOptions { library, details };

    let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
    write_stream_kind(&mut send, StreamKind::MediaUploadChunked).await?;
    write_cbor_frame(
        &mut send,
        &ChunkedUploadInit {
            options,
            channel_id,
            filename: filename.clone(),
            mime_type: mime_type.clone(),
            byte_len,
            content_sha256,
            chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
            resume_upload_id: None,
        },
    )
    .await?;

    let init_resp = match read_cbor_frame::<ChunkedUploadInitResponse>(&mut recv).await {
        Ok(Some(resp)) => resp,
        Ok(None) => return Err(ClientError::ChannelClosed),
        Err(err) => return Err(ClientError::Net(err)),
    };

    let (chunk_size, start_offset) = match init_resp {
        ChunkedUploadInitResponse::Deduplicated(meta) => {
            return Ok(UploadOutcome {
                meta,
                deduplicated: true,
            });
        }
        ChunkedUploadInitResponse::Err { reason } => {
            return Err(ClientError::MediaError(reason));
        }
        ChunkedUploadInitResponse::Ready {
            chunk_size,
            next_offset,
            ..
        } => {
            if chunk_size == 0 || next_offset >= byte_len {
                return Err(ClientError::MediaError(
                    "Invalid upload resume position".into(),
                ));
            }
            (chunk_size as usize, next_offset)
        }
    };

    let send_task = tokio::spawn(async move {
        let mut offset = start_offset;
        for slice in data[start_offset as usize..].chunks(chunk_size) {
            let chunk_sha256: [u8; 32] = Sha256::digest(slice).into();
            write_cbor_frame(
                &mut send,
                &ChunkUploadHeader {
                    offset,
                    len: u32::try_from(slice.len()).unwrap_or(u32::MAX),
                    chunk_sha256,
                },
            )
            .await?;
            send.write_all(slice)
                .await
                .map_err(mumina_net::NetError::from)?;
            offset += slice.len() as u64;
        }
        let _ = send.finish();
        Ok::<(), ClientError>(())
    });

    let mut result: Option<Result<AttachmentMetaDto, ClientError>> = None;
    loop {
        match read_cbor_frame::<ChunkUploadAck>(&mut recv).await {
            Ok(Some(ChunkUploadAck::Accepted { .. })) => {}
            Ok(Some(ChunkUploadAck::Complete(meta))) => {
                result = Some(Ok(meta));
                break;
            }
            Ok(Some(ChunkUploadAck::Err { reason })) => {
                result = Some(Err(ClientError::MediaError(reason)));
                break;
            }
            Ok(None) => break,
            Err(err) => {
                result = Some(Err(ClientError::Net(err)));
                break;
            }
        }
    }

    let send_res = send_task
        .await
        .map_err(|e| ClientError::MediaError(format!("upload sender task failed: {e}")))?;
    match result {
        Some(Ok(meta)) => Ok(UploadOutcome {
            meta,
            deduplicated: false,
        }),
        Some(Err(err)) => Err(err),
        None => Err(send_res.err().unwrap_or(ClientError::ChannelClosed)),
    }
}

fn probe_details(
    reader: impl std::io::Read + std::io::Seek + Send + 'static,
    len: u64,
    mime: &str,
) -> mumina_protocol::MediaDetails {
    use mumina_video::{DecodedPixelFormat, MediaDecoder, MediaDecoderConfig};
    if !(mime.starts_with("video/") || mime.starts_with("audio/") || mime.starts_with("image/")) {
        return Default::default();
    }
    let cfg = MediaDecoderConfig {
        max_width: 320,
        max_height: 180,
        format: DecodedPixelFormat::I420,
        audio_rate: Some(48000),
    };
    let Ok((_, info)) = MediaDecoder::open_reader(reader, len, &cfg) else {
        return Default::default();
    };
    mumina_protocol::MediaDetails {
        modified_ms: None,
        dimensions: info
            .has_video
            .then_some((info.source_width, info.source_height)),
        duration_ms: info.duration_ms.filter(|d| *d > 0),
    }
}
