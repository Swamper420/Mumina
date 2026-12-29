//! Chunked, resumable, SHA-256-deduplicated media uploads, chunked/resumable downloads,
//! pause/resume/cancel controls, live token-bucket speed limiters, and a seekable streaming
//! reader (`RemoteMediaReader`) for playing multi-gigabyte media directly over
//! `StreamKind::MediaDownloadChunked`.

mod download;
mod remote_reader;
mod upload;

pub(crate) use download::{download_bytes_chunked, download_to_path_chunked};
pub use remote_reader::{RemoteMediaReader, RemoteReaderInit};
pub(crate) use upload::{upload_bytes_chunked, upload_file_chunked};

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use mumina_net::quinn;
use mumina_protocol::{AttachmentMetaDto, DEFAULT_TRANSFER_CHUNK_BYTES};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;

use crate::ClientError;

/// Block size cached by [`RemoteMediaReader`] (512 KiB = 8 x 64 KiB AEAD blocks).
pub(super) const STREAM_BLOCK_BYTES: usize = DEFAULT_TRANSFER_CHUNK_BYTES as usize;
/// Maximum blocks cached in memory per streaming player (32 x 512 KiB = 16 MiB).
pub(super) const STREAM_CACHE_BLOCKS: usize = 32;
/// Maximum automatic resume attempts after a transient mid-stream failure.
pub(super) const MAX_RESUME_ATTEMPTS: usize = 2;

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

/// What an upload is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UploadDest {
    /// A chat attachment: listed once a message carries it.
    Chat,
    /// The Shared Files library, in this folder of the channel (`None`: its top level).
    Library(Option<mumina_protocol::FolderId>),
}

impl UploadDest {
    fn options(self, details: mumina_protocol::MediaDetails) -> mumina_protocol::UploadOptions {
        mumina_protocol::UploadOptions {
            library: self != Self::Chat,
            folder_id: match self {
                Self::Chat => None,
                Self::Library(folder_id) => folder_id,
            },
            details,
        }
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
pub(super) struct RateLimiter {
    next_allowed: Option<Instant>,
}

impl RateLimiter {
    pub(super) fn new() -> Self {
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

    pub(super) async fn consume(&mut self, bytes: usize, observer: &TransferObserver) {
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
pub(super) async fn write_throttled(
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
pub(super) async fn read_exact_throttled(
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
