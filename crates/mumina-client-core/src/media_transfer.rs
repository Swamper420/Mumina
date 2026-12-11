//! Chunked, resumable, SHA-256-deduplicated media uploads, chunked/resumable downloads,
//! pause/resume/cancel controls, live token-bucket speed limiters, and a seekable streaming
//! reader (`RemoteMediaReader`) for playing multi-gigabyte media directly over
//! `StreamKind::MediaDownloadChunked`.

use std::collections::VecDeque;
use std::io::{self, Read, Seek, SeekFrom};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use mumina_crypto::MEDIA_CHUNK_PLAINTEXT_LEN;
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{
    AttachmentMetaDto, ChannelId, ChunkUploadAck, ChunkUploadHeader, ChunkedDownloadRequest,
    ChunkedDownloadResponse, ChunkedUploadInit, ChunkedUploadInitResponse,
    DEFAULT_TRANSFER_CHUNK_BYTES, DownloadChunkHeader, MediaDownloadRequest, MediaDownloadResponse,
    MediaUploadRequest, MediaUploadResponse, StreamKind,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncSeekExt, AsyncWriteExt};
use tokio::sync::Notify;

use crate::ClientError;

/// Block size cached by [`RemoteMediaReader`] (512 KiB = 8 x 64 KiB AEAD blocks).
const STREAM_BLOCK_BYTES: usize = DEFAULT_TRANSFER_CHUNK_BYTES as usize;
/// Maximum blocks cached in memory per streaming player (32 x 512 KiB = 16 MiB).
const STREAM_CACHE_BLOCKS: usize = 32;
/// Maximum automatic resume attempts after a transient mid-stream failure.
const MAX_RESUME_ATTEMPTS: usize = 2;

/// Stage of a chunked file transfer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TransferPhase {
    /// Computing SHA-256 checksum of the local file before upload.
    Hashing,
    /// Streaming verified chunks to the server.
    Uploading,
    /// Identical content already existed on the server (0 bytes uploaded).
    Deduplicated,
    /// Receiving verified chunks from the server.
    Downloading,
}

/// Progress snapshot delivered to [`TransferObserver`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TransferProgress {
    pub phase: TransferPhase,
    pub bytes_done: u64,
    pub total_bytes: u64,
    pub paused: bool,
    pub bytes_per_sec: u64,
}

/// Live pause / resume / cancel handle shared between the UI and an in-flight upload or download.
#[derive(Default)]
pub struct TransferControl {
    paused: AtomicBool,
    cancelled: AtomicBool,
    async_wake: Notify,
    sync_mu: Mutex<()>,
    sync_cv: Condvar,
}

impl TransferControl {
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    pub fn pause(&self) {
        self.paused.store(true, Ordering::Release);
        self.wake_all();
    }

    pub fn resume(&self) {
        self.paused.store(false, Ordering::Release);
        self.wake_all();
    }

    /// Flip paused state and return the new `paused` value.
    pub fn toggle_pause(&self) -> bool {
        let next = !self.paused.load(Ordering::Acquire);
        self.paused.store(next, Ordering::Release);
        self.wake_all();
        next
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::Release);
        self.paused.store(false, Ordering::Release);
        self.wake_all();
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Acquire)
    }

    fn wake_all(&self) {
        self.async_wake.notify_waiters();
        let _guard = self.sync_mu.lock();
        self.sync_cv.notify_all();
    }

    /// Suspend asynchronously while paused. Returns `false` if cancelled.
    pub(crate) async fn wait_if_paused(&self) -> bool {
        loop {
            if self.is_cancelled() {
                return false;
            }
            if !self.is_paused() {
                return true;
            }
            let notified = self.async_wake.notified();
            if self.is_cancelled() {
                return false;
            }
            if !self.is_paused() {
                return true;
            }
            notified.await;
        }
    }

    /// Suspend a blocking thread while paused. Returns `false` if cancelled.
    pub(crate) fn wait_if_paused_blocking(&self) -> bool {
        let mut guard = self
            .sync_mu
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        loop {
            if self.is_cancelled() {
                return false;
            }
            if !self.is_paused() {
                return true;
            }
            guard = self
                .sync_cv
                .wait(guard)
                .unwrap_or_else(std::sync::PoisonError::into_inner);
        }
    }

    /// Sleep for `duration`, waking early if cancelled or paused.
    pub(crate) async fn sleep_interruptible(&self, duration: Duration) {
        if duration.is_zero() || self.is_cancelled() || self.is_paused() {
            return;
        }
        let notified = self.async_wake.notified();
        if self.is_cancelled() || self.is_paused() {
            return;
        }
        let _ = tokio::time::timeout(duration, notified).await;
    }
}

/// Optional pause/cancel handle, live speed limit (bytes/sec), and progress callback.
#[derive(Clone, Default)]
pub struct TransferObserver {
    pub control: Option<Arc<TransferControl>>,
    /// Live speed cap in bytes/sec (`0` = unlimited). Read dynamically on every chunk/slice.
    pub speed_limit_bps: Option<Arc<AtomicU64>>,
    pub on_progress: Option<Arc<dyn Fn(TransferProgress) + Send + Sync>>,
}

impl TransferObserver {
    /// Attach a default live speed-limit atomic if the caller did not supply one.
    #[must_use]
    pub fn with_default_limit(&self, limit_bps: Arc<AtomicU64>) -> Self {
        let mut copy = self.clone();
        if copy.speed_limit_bps.is_none() {
            copy.speed_limit_bps = Some(limit_bps);
        }
        copy
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.control.as_ref().is_some_and(|c| c.is_cancelled())
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.control.as_ref().is_some_and(|c| c.is_paused())
    }

    #[must_use]
    pub fn limit_bps(&self) -> u64 {
        self.speed_limit_bps
            .as_ref()
            .map_or(0, |a| a.load(Ordering::Relaxed))
    }

    pub fn report(
        &self,
        phase: TransferPhase,
        bytes_done: u64,
        total_bytes: u64,
        bytes_per_sec: u64,
    ) {
        if let Some(cb) = &self.on_progress {
            cb(TransferProgress {
                phase,
                bytes_done: bytes_done.min(total_bytes),
                total_bytes,
                paused: self.is_paused(),
                bytes_per_sec,
            });
        }
    }

    /// Wait while paused, emitting a paused progress snapshot so the UI reflects it immediately.
    /// Returns `Err` if cancelled.
    pub(crate) async fn wait_if_paused(
        &self,
        phase: TransferPhase,
        bytes_done: u64,
        total_bytes: u64,
        cancel_msg: &str,
    ) -> Result<bool, ClientError> {
        let Some(ctrl) = &self.control else {
            return Ok(false);
        };
        if ctrl.is_cancelled() {
            return Err(ClientError::MediaError(cancel_msg.into()));
        }
        if !ctrl.is_paused() {
            return Ok(false);
        }
        self.report(phase, bytes_done, total_bytes, 0);
        if !ctrl.wait_if_paused().await {
            return Err(ClientError::MediaError(cancel_msg.into()));
        }
        self.report(phase, bytes_done, total_bytes, 0);
        Ok(true)
    }
}

/// Outcome of a media upload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UploadOutcome {
    pub meta: AttachmentMetaDto,
    /// True when the server already held an identical SHA-256 blob and skipped transferring data.
    pub deduplicated: bool,
}

/// Sliding-window throughput meter for smooth bytes/sec reporting.
pub(crate) struct SpeedMeter {
    samples: VecDeque<(Instant, u64)>,
    window: Duration,
}

impl SpeedMeter {
    pub(crate) fn new() -> Self {
        Self {
            samples: VecDeque::with_capacity(32),
            window: Duration::from_millis(750),
        }
    }

    fn reset(&mut self) {
        self.samples.clear();
    }

    pub(crate) fn record(&mut self, bytes: u64) -> u64 {
        let now = Instant::now();
        self.samples.push_back((now, bytes));
        let cutoff = now.checked_sub(self.window).unwrap_or(now);
        while self.samples.len() > 2 && self.samples.front().is_some_and(|(t, _)| *t < cutoff) {
            self.samples.pop_front();
        }
        let Some((first_t, _)) = self.samples.front() else {
            return 0;
        };
        let elapsed = now.duration_since(*first_t).as_secs_f64();
        let total: u64 = self.samples.iter().map(|(_, b)| *b).sum();
        if elapsed < 0.05 {
            return 0;
        }
        #[allow(
            clippy::cast_precision_loss,
            clippy::cast_possible_truncation,
            clippy::cast_sign_loss
        )]
        let bps = (total as f64 / elapsed).round().max(0.0) as u64;
        bps
    }
}

/// Smooth token-bucket pacer reading a live `Arc<AtomicU64>` speed cap.
struct RateLimiter {
    next_allowed: Option<Instant>,
}

impl RateLimiter {
    fn new() -> Self {
        Self { next_allowed: None }
    }

    fn reset(&mut self) {
        self.next_allowed = None;
    }

    /// Choose a sub-slice size (~125 ms of transfer at `limit_bps`) so pacing stays smooth.
    fn slice_len(limit_bps: u64, remaining: usize) -> usize {
        if limit_bps == 0 {
            return remaining;
        }
        let target = usize::try_from(limit_bps / 8)
            .unwrap_or(64 * 1024)
            .clamp(8 * 1024, 64 * 1024);
        remaining.min(target)
    }

    async fn consume(&mut self, bytes: usize, observer: &TransferObserver) {
        let limit = observer.limit_bps();
        if limit == 0 || bytes == 0 {
            self.next_allowed = None;
            return;
        }
        #[allow(clippy::cast_precision_loss)]
        let dur = Duration::from_secs_f64(bytes as f64 / limit as f64);
        let now = Instant::now();
        let base = self.next_allowed.map_or(now, |t| t.max(now));
        let target = base + dur;
        self.next_allowed = Some(target);
        if let Some(wait) = target.checked_duration_since(now)
            && !wait.is_zero()
        {
            if let Some(ctrl) = &observer.control {
                ctrl.sleep_interruptible(wait).await;
            } else {
                tokio::time::sleep(wait).await;
            }
        }
    }
}

/// Write `data` to `send` while honoring pause, cancel, and live upload speed limits.
async fn write_throttled(
    send: &mut quinn::SendStream,
    data: &[u8],
    observer: &TransferObserver,
    limiter: &mut RateLimiter,
    base_offset: u64,
    total_bytes: u64,
    meter: &mut SpeedMeter,
) -> Result<(), ClientError> {
    let mut pos = 0;
    while pos < data.len() {
        if observer
            .wait_if_paused(
                TransferPhase::Uploading,
                base_offset + pos as u64,
                total_bytes,
                "Upload cancelled",
            )
            .await?
        {
            limiter.reset();
            meter.reset();
        }
        let limit = observer.limit_bps();
        let take = RateLimiter::slice_len(limit, data.len() - pos);
        send.write_all(&data[pos..pos + take])
            .await
            .map_err(mumina_net::NetError::from)?;
        pos += take;
        if limit > 0 {
            let bps = meter.record(take as u64);
            observer.report(
                TransferPhase::Uploading,
                base_offset + pos as u64,
                total_bytes,
                bps,
            );
            limiter.consume(take, observer).await;
        }
    }
    Ok(())
}

/// Read exactly `buf.len()` bytes from `recv` while honoring pause, cancel, and live download
/// speed limits.
#[allow(clippy::too_many_arguments)]
async fn read_exact_throttled(
    recv: &mut quinn::RecvStream,
    buf: &mut [u8],
    observer: &TransferObserver,
    limiter: &mut RateLimiter,
    base_offset: u64,
    total_bytes: u64,
    meter: &mut SpeedMeter,
) -> Result<(), ClientError> {
    let mut filled = 0;
    while filled < buf.len() {
        if observer
            .wait_if_paused(
                TransferPhase::Downloading,
                base_offset + filled as u64,
                total_bytes,
                "Download cancelled",
            )
            .await?
        {
            limiter.reset();
            meter.reset();
        }
        let limit = observer.limit_bps();
        let take = RateLimiter::slice_len(limit, buf.len() - filled);
        match recv
            .read(&mut buf[filled..filled + take])
            .await
            .map_err(|e| ClientError::MediaError(format!("chunk read error: {e}")))?
        {
            Some(n) => {
                filled += n;
                let bps = meter.record(n as u64);
                if limit > 0 {
                    observer.report(
                        TransferPhase::Downloading,
                        base_offset + filled as u64,
                        total_bytes,
                        bps,
                    );
                    limiter.consume(n, observer).await;
                }
            }
            None => {
                return Err(ClientError::MediaError(
                    "chunked download stream truncated".into(),
                ));
            }
        }
    }
    Ok(())
}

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
/// automatic resume). Falls back to legacy `StreamKind::MediaUpload` on older servers.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn upload_file_chunked(
    conn: &quinn::Connection,
    max_upload_bytes: u64,
    channel_id: ChannelId,
    path: &Path,
    filename: String,
    mime_type: String,
    observer: &TransferObserver,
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
            Ok(None) | Err(_) if attempt == 0 && resume_upload_id.is_none() => {
                // Older server that dropped the unknown stream kind: fall back cleanly.
                let meta = upload_file_legacy(
                    conn,
                    channel_id,
                    path,
                    filename,
                    mime_type,
                    byte_len,
                    content_sha256,
                    observer,
                )
                .await?;
                return Ok(UploadOutcome {
                    meta,
                    deduplicated: false,
                });
            }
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
                    let _ = send.reset(0u32.into());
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
                    let _ = send.reset(0u32.into());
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

/// Upload in-memory bytes using `StreamKind::MediaUploadChunked` (gets instant SHA-256 dedup,
/// falling back to legacy `StreamKind::MediaUpload` on older servers).
pub(crate) async fn upload_bytes_chunked(
    conn: &quinn::Connection,
    max_upload_bytes: u64,
    channel_id: ChannelId,
    filename: String,
    mime_type: String,
    data: Vec<u8>,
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
    let content_sha256: [u8; 32] = Sha256::digest(&data).into();

    let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
    write_stream_kind(&mut send, StreamKind::MediaUploadChunked).await?;
    write_cbor_frame(
        &mut send,
        &ChunkedUploadInit {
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
        Ok(None) | Err(_) => {
            let meta =
                upload_bytes_legacy(conn, channel_id, filename, mime_type, data, content_sha256)
                    .await?;
            return Ok(UploadOutcome {
                meta,
                deduplicated: false,
            });
        }
    };

    let chunk_size = match init_resp {
        ChunkedUploadInitResponse::Deduplicated(meta) => {
            return Ok(UploadOutcome {
                meta,
                deduplicated: true,
            });
        }
        ChunkedUploadInitResponse::Err { reason } => {
            return Err(ClientError::MediaError(reason));
        }
        ChunkedUploadInitResponse::Ready { chunk_size, .. } => chunk_size as usize,
    };

    let send_task = tokio::spawn(async move {
        let mut offset = 0u64;
        for slice in data.chunks(chunk_size) {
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

#[allow(clippy::too_many_arguments)]
async fn upload_file_legacy(
    conn: &quinn::Connection,
    channel_id: ChannelId,
    path: &Path,
    filename: String,
    mime_type: String,
    byte_len: u64,
    content_sha256: [u8; 32],
    observer: &TransferObserver,
) -> Result<AttachmentMetaDto, ClientError> {
    let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
    write_stream_kind(&mut send, StreamKind::MediaUpload).await?;
    write_cbor_frame(
        &mut send,
        &MediaUploadRequest {
            channel_id,
            filename,
            mime_type,
            byte_len,
            content_sha256,
        },
    )
    .await?;

    let mut file = tokio::fs::File::open(path).await?;
    let mut buf = vec![0u8; MEDIA_CHUNK_PLAINTEXT_LEN];
    let mut sent = 0u64;
    let mut write_err: Option<ClientError> = None;
    let mut limiter = RateLimiter::new();
    let mut meter = SpeedMeter::new();
    observer.report(TransferPhase::Uploading, 0, byte_len, 0);

    loop {
        if observer
            .wait_if_paused(TransferPhase::Uploading, sent, byte_len, "Upload cancelled")
            .await
            .is_err()
        {
            let _ = send.reset(0u32.into());
            return Err(ClientError::MediaError("Upload cancelled".into()));
        }
        let n = file.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        if let Err(err) = write_throttled(
            &mut send,
            &buf[..n],
            observer,
            &mut limiter,
            sent,
            byte_len,
            &mut meter,
        )
        .await
        {
            write_err = Some(err);
            break;
        }
        sent += n as u64;
        if observer.limit_bps() == 0 {
            let bps = meter.record(n as u64);
            observer.report(TransferPhase::Uploading, sent, byte_len, bps);
        }
    }
    if write_err.is_none() {
        let _ = send.finish();
    }

    match read_cbor_frame::<MediaUploadResponse>(&mut recv).await {
        Ok(Some(MediaUploadResponse::Ok(meta))) => Ok(meta),
        Ok(Some(MediaUploadResponse::Err { reason })) => Err(ClientError::MediaError(reason)),
        Ok(None) => Err(write_err.unwrap_or(ClientError::ChannelClosed)),
        Err(err) => Err(write_err.unwrap_or(ClientError::Net(err))),
    }
}

async fn upload_bytes_legacy(
    conn: &quinn::Connection,
    channel_id: ChannelId,
    filename: String,
    mime_type: String,
    data: Vec<u8>,
    content_sha256: [u8; 32],
) -> Result<AttachmentMetaDto, ClientError> {
    let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
    write_stream_kind(&mut send, StreamKind::MediaUpload).await?;
    write_cbor_frame(
        &mut send,
        &MediaUploadRequest {
            channel_id,
            filename,
            mime_type,
            byte_len: data.len() as u64,
            content_sha256,
        },
    )
    .await?;

    let mut write_err: Option<ClientError> = None;
    for chunk in data.chunks(MEDIA_CHUNK_PLAINTEXT_LEN) {
        if let Err(err) = send.write_all(chunk).await {
            write_err = Some(ClientError::Net(err.into()));
            break;
        }
    }
    if write_err.is_none() {
        let _ = send.finish();
    }

    match read_cbor_frame::<MediaUploadResponse>(&mut recv).await {
        Ok(Some(MediaUploadResponse::Ok(meta))) => Ok(meta),
        Ok(Some(MediaUploadResponse::Err { reason })) => Err(ClientError::MediaError(reason)),
        Ok(None) => Err(write_err.unwrap_or(ClientError::ChannelClosed)),
        Err(err) => Err(write_err.unwrap_or(ClientError::Net(err))),
    }
}

/// Download an attachment to `dest_path` using `StreamKind::MediaDownloadChunked` (verified
/// per-chunk + full-file SHA-256, pause/resume, live speed limiter, progress reporting,
/// cancellation, and automatic resume). Falls back to legacy `StreamKind::MediaDownload`.
pub(crate) async fn download_to_path_chunked(
    conn: &quinn::Connection,
    media_id: &str,
    dest_path: &Path,
    observer: &TransferObserver,
) -> Result<AttachmentMetaDto, ClientError> {
    if let Some(parent) = dest_path.parent() {
        tokio::fs::create_dir_all(parent).await?;
    }

    let tmp_name = format!(
        ".{}.part.{}",
        dest_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("mumina"),
        std::process::id()
    );
    let tmp_path = dest_path.with_file_name(tmp_name);

    let mut file = tokio::fs::File::create(&tmp_path).await?;
    let mut hasher = Sha256::new();
    let mut written: u64 = 0;
    let mut limiter = RateLimiter::new();
    let mut meter = SpeedMeter::new();

    let download_res: Result<AttachmentMetaDto, ClientError> = async {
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
                Ok(None) | Err(_) if attempt == 0 && written == 0 => {
                    drop(file);
                    let _ = tokio::fs::remove_file(&tmp_path).await;
                    return download_to_path_legacy(conn, media_id, dest_path, observer).await;
                }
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
                if actual_sha != sha {
                    return Err(ClientError::MediaError(
                        "downloaded media SHA-256 verification failed".into(),
                    ));
                }
                file.flush().await?;
                file.sync_all().await?;
                drop(file);
                tokio::fs::rename(&tmp_path, dest_path).await?;
                return Ok(meta);
            }

            if attempt == MAX_RESUME_ATTEMPTS {
                return Err(ClientError::MediaError(
                    "media download stream interrupted".into(),
                ));
            }
        }

        Err(ClientError::MediaError("media download failed".into()))
    }
    .await;

    if let Err(err) = download_res {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(err);
    }
    download_res
}

async fn download_to_path_legacy(
    conn: &quinn::Connection,
    media_id: &str,
    dest_path: &Path,
    observer: &TransferObserver,
) -> Result<AttachmentMetaDto, ClientError> {
    let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
    write_stream_kind(&mut send, StreamKind::MediaDownload).await?;
    write_cbor_frame(
        &mut send,
        &MediaDownloadRequest {
            media_id: media_id.to_string(),
        },
    )
    .await?;
    let _ = send.finish();

    let (meta, expected_sha) = match read_cbor_frame::<MediaDownloadResponse>(&mut recv).await? {
        Some(MediaDownloadResponse::Ok {
            meta,
            content_sha256,
        }) => (meta, content_sha256),
        Some(MediaDownloadResponse::Err { reason }) => {
            return Err(ClientError::MediaError(reason));
        }
        None => return Err(ClientError::ChannelClosed),
    };

    let tmp_name = format!(
        ".{}.part.{}",
        dest_path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("mumina"),
        std::process::id()
    );
    let tmp_path = dest_path.with_file_name(tmp_name);
    observer.report(TransferPhase::Downloading, 0, meta.byte_len, 0);

    let stream_res =
        async {
            let mut file = tokio::fs::File::create(&tmp_path).await?;
            let mut hasher = Sha256::new();
            let mut written: u64 = 0;
            let mut chunk = vec![0u8; MEDIA_CHUNK_PLAINTEXT_LEN];
            let mut limiter = RateLimiter::new();
            let mut meter = SpeedMeter::new();

            while written < meta.byte_len {
                if observer
                    .wait_if_paused(
                        TransferPhase::Downloading,
                        written,
                        meta.byte_len,
                        "Download cancelled",
                    )
                    .await?
                {
                    limiter.reset();
                    meter.reset();
                }
                let remaining = (meta.byte_len - written) as usize;
                let limit = observer.limit_bps();
                let to_read = RateLimiter::slice_len(limit, remaining.min(chunk.len()));
                match recv.read(&mut chunk[..to_read]).await.map_err(|e| {
                    ClientError::MediaError(format!("media download read error: {e}"))
                })? {
                    Some(n) => {
                        hasher.update(&chunk[..n]);
                        file.write_all(&chunk[..n]).await?;
                        written += n as u64;
                        let bps = meter.record(n as u64);
                        observer.report(TransferPhase::Downloading, written, meta.byte_len, bps);
                        limiter.consume(n, observer).await;
                    }
                    None => {
                        return Err(ClientError::MediaError(
                            "media download stream truncated".into(),
                        ));
                    }
                }
            }

            let actual_sha: [u8; 32] = hasher.finalize().into();
            if actual_sha != expected_sha {
                return Err(ClientError::MediaError(
                    "downloaded media SHA-256 verification failed".into(),
                ));
            }

            file.flush().await?;
            file.sync_all().await?;
            Ok(())
        }
        .await;

    if let Err(err) = stream_res {
        let _ = tokio::fs::remove_file(&tmp_path).await;
        return Err(err);
    }

    tokio::fs::rename(&tmp_path, dest_path).await?;
    Ok(meta)
}

async fn read_exact_from_recv(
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

/// Outcome of probing a remote file for chunked streaming playback.
pub(crate) enum RemoteReaderInit {
    /// Server supports `StreamKind::MediaDownloadChunked`; stream directly with bounded RAM.
    Ready {
        reader: RemoteMediaReader,
        size: u64,
        cancel: Arc<AtomicBool>,
    },
    /// Older server does not support chunked range downloads; caller should fall back.
    Unsupported,
}

/// Seekable `Read + Seek` stream backed by `StreamKind::MediaDownloadChunked` with an LRU block
/// cache (~16 MiB max RAM) so 5 GiB+ videos start playing and seeking instantaneously.
pub(crate) struct RemoteMediaReader {
    rt: tokio::runtime::Handle,
    conn: quinn::Connection,
    media_id: String,
    total_len: u64,
    pos: u64,
    cancel: Arc<AtomicBool>,
    stream: Option<(quinn::SendStream, quinn::RecvStream)>,
    /// LRU cache of `(block_index, plaintext_bytes)` ordered oldest -> newest.
    cache: VecDeque<(u64, Vec<u8>)>,
}

impl RemoteMediaReader {
    /// Open a streaming reader and fetch the first block to verify server support and file size.
    pub(crate) async fn open(
        conn: quinn::Connection,
        media_id: String,
    ) -> Result<RemoteReaderInit, ClientError> {
        let rt = tokio::runtime::Handle::current();
        let (mut send, mut recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
        write_stream_kind(&mut send, StreamKind::MediaDownloadChunked).await?;
        write_cbor_frame(
            &mut send,
            &ChunkedDownloadRequest {
                media_id: media_id.clone(),
                offset: 0,
                max_len: Some(STREAM_BLOCK_BYTES as u64),
                chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
            },
        )
        .await?;

        let resp = match read_cbor_frame::<ChunkedDownloadResponse>(&mut recv).await {
            Ok(Some(r)) => r,
            Ok(None) | Err(_) => return Ok(RemoteReaderInit::Unsupported),
        };

        let (total_len, length) = match resp {
            ChunkedDownloadResponse::Ok { meta, length, .. } => (meta.byte_len, length),
            ChunkedDownloadResponse::Err { reason } => {
                return Err(ClientError::MediaError(reason));
            }
        };

        let first_block = read_range_chunks(&mut recv, 0, length).await?;
        let mut cache = VecDeque::with_capacity(STREAM_CACHE_BLOCKS);
        if !first_block.is_empty() {
            cache.push_back((0, first_block));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        let reader = Self {
            rt,
            conn,
            media_id,
            total_len,
            pos: 0,
            cancel: Arc::clone(&cancel),
            stream: Some((send, recv)),
            cache,
        };
        Ok(RemoteReaderInit::Ready {
            reader,
            size: total_len,
            cancel,
        })
    }

    fn cache_get(&mut self, block_idx: u64) -> Option<&[u8]> {
        let pos = self.cache.iter().position(|(idx, _)| *idx == block_idx)?;
        if pos + 1 < self.cache.len()
            && let Some(entry) = self.cache.remove(pos)
        {
            self.cache.push_back(entry);
        }
        self.cache.back().map(|(_, data)| data.as_slice())
    }

    fn cache_put(&mut self, block_idx: u64, data: Vec<u8>) {
        if let Some(pos) = self.cache.iter().position(|(idx, _)| *idx == block_idx) {
            self.cache.remove(pos);
        }
        if self.cache.len() >= STREAM_CACHE_BLOCKS {
            self.cache.pop_front();
        }
        self.cache.push_back((block_idx, data));
    }

    fn ensure_block(&mut self, block_idx: u64) -> io::Result<()> {
        if self.cache_get(block_idx).is_some() {
            return Ok(());
        }
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "media player closed",
            ));
        }

        let block_offset = block_idx * STREAM_BLOCK_BYTES as u64;
        if block_offset >= self.total_len {
            return Ok(());
        }

        // Fetch up to 2 blocks (1 MiB) at once when reading forward to keep QUIC round-trips low.
        let fetch_len = (self.total_len - block_offset).min((STREAM_BLOCK_BYTES * 2) as u64);

        let bytes = self.fetch_range_blocking(block_offset, fetch_len)?;
        for (i, slice) in bytes.chunks(STREAM_BLOCK_BYTES).enumerate() {
            self.cache_put(block_idx + i as u64, slice.to_vec());
        }
        Ok(())
    }

    fn fetch_range_blocking(&mut self, offset: u64, len: u64) -> io::Result<Vec<u8>> {
        let rt = self.rt.clone();
        let conn = self.conn.clone();
        let media_id = self.media_id.clone();
        let cancel = Arc::clone(&self.cancel);
        let mut stream = self.stream.take();

        let (result, next_stream) = rt.block_on(async move {
            for attempt in 0..2 {
                if cancel.load(Ordering::Relaxed) {
                    return (
                        Err(io::Error::new(
                            io::ErrorKind::Interrupted,
                            "media player closed",
                        )),
                        None,
                    );
                }

                let (mut send, mut recv) = match stream.take() {
                    Some(pair) => pair,
                    None => match open_chunked_download_stream(&conn).await {
                        Ok(pair) => pair,
                        Err(err) => {
                            if attempt == 1 {
                                return (Err(io::Error::other(err.to_string())), None);
                            }
                            continue;
                        }
                    },
                };

                let req = ChunkedDownloadRequest {
                    media_id: media_id.clone(),
                    offset,
                    max_len: Some(len),
                    chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
                };
                if write_cbor_frame(&mut send, &req).await.is_err() {
                    if attempt == 1 {
                        return (
                            Err(io::Error::new(
                                io::ErrorKind::BrokenPipe,
                                "failed to send chunk request",
                            )),
                            None,
                        );
                    }
                    continue;
                }

                match read_cbor_frame::<ChunkedDownloadResponse>(&mut recv).await {
                    Ok(Some(ChunkedDownloadResponse::Ok {
                        offset: resp_off,
                        length,
                        ..
                    })) if resp_off == offset => {
                        match read_range_chunks(&mut recv, offset, length).await {
                            Ok(bytes) => return (Ok(bytes), Some((send, recv))),
                            Err(err) => {
                                if attempt == 1 {
                                    return (Err(io::Error::other(err.to_string())), None);
                                }
                            }
                        }
                    }
                    Ok(Some(ChunkedDownloadResponse::Err { reason })) => {
                        return (Err(io::Error::other(reason)), Some((send, recv)));
                    }
                    _ => {
                        if attempt == 1 {
                            return (
                                Err(io::Error::new(
                                    io::ErrorKind::UnexpectedEof,
                                    "chunked stream closed",
                                )),
                                None,
                            );
                        }
                    }
                }
            }
            (Err(io::Error::other("chunked read failed")), None)
        });

        self.stream = next_stream;
        result
    }
}

impl Read for RemoteMediaReader {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.cancel.load(Ordering::Relaxed) {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "media player closed",
            ));
        }
        if buf.is_empty() || self.pos >= self.total_len {
            return Ok(0);
        }
        let block_idx = self.pos / STREAM_BLOCK_BYTES as u64;
        let in_block = usize::try_from(self.pos % STREAM_BLOCK_BYTES as u64).unwrap_or(0);
        self.ensure_block(block_idx)?;
        let Some(block) = self.cache_get(block_idx) else {
            return Ok(0);
        };
        if in_block >= block.len() {
            return Ok(0);
        }
        let n = (block.len() - in_block).min(buf.len());
        buf[..n].copy_from_slice(&block[in_block..in_block + n]);
        self.pos += n as u64;
        Ok(n)
    }
}

impl Seek for RemoteMediaReader {
    fn seek(&mut self, pos: SeekFrom) -> io::Result<u64> {
        let next = match pos {
            SeekFrom::Start(offset) => i128::from(offset),
            SeekFrom::Current(delta) => i128::from(self.pos) + i128::from(delta),
            SeekFrom::End(delta) => i128::from(self.total_len) + i128::from(delta),
        };
        if next < 0 || next > i128::from(self.total_len) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "seek out of bounds",
            ));
        }
        self.pos = u64::try_from(next).unwrap_or(0);
        Ok(self.pos)
    }
}

async fn open_chunked_download_stream(
    conn: &quinn::Connection,
) -> Result<(quinn::SendStream, quinn::RecvStream), ClientError> {
    let (mut send, recv) = conn.open_bi().await.map_err(mumina_net::NetError::from)?;
    write_stream_kind(&mut send, StreamKind::MediaDownloadChunked).await?;
    Ok((send, recv))
}

async fn read_range_chunks(
    recv: &mut quinn::RecvStream,
    start_offset: u64,
    length: u64,
) -> Result<Vec<u8>, ClientError> {
    let mut out = Vec::with_capacity(usize::try_from(length).unwrap_or(0));
    let mut expected_offset = start_offset;
    let end_offset = start_offset + length;
    while expected_offset < end_offset {
        let header = read_cbor_frame::<DownloadChunkHeader>(recv)
            .await?
            .ok_or(ClientError::ChannelClosed)?;
        if header.offset != expected_offset
            || header.len == 0
            || expected_offset.saturating_add(u64::from(header.len)) > end_offset
        {
            return Err(ClientError::MediaError(
                "invalid chunk header in range download".into(),
            ));
        }
        let mut buf = vec![0u8; header.len as usize];
        read_exact_from_recv(recv, &mut buf).await?;
        let actual_sha: [u8; 32] = Sha256::digest(&buf).into();
        if actual_sha != header.chunk_sha256 {
            return Err(ClientError::MediaError(
                "range chunk SHA-256 verification failed".into(),
            ));
        }
        out.extend_from_slice(&buf);
        expected_offset += u64::from(header.len);
    }
    Ok(out)
}
