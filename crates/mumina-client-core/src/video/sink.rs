//! Per-presenter receive sinks: H.264 chain validation, congestion resync, native decoding on a
//! dedicated OS thread, and a pull API the desktop UI polls for frames.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::thread;
use std::time::{Duration, Instant};

use mumina_protocol::{SessionId, VideoCodec, VideoFlags, VideoFrame};
use mumina_video::{DecodedPicture, DecodedPixelFormat, H264Decoder};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use tracing::{debug, warn};

use super::delay::DelayEstimator;
use super::share_audio_rx::ShareAudioRx;
use crate::session::{ClientSession, ReceivedVideoFrame};

/// Encoded frames buffered for a slow/absent UI consumer before skipping to a keyframe.
const MAX_QUEUED_FRAMES: usize = 120;
const MAX_QUEUED_BYTES: usize = 24 * 1024 * 1024;
/// Frames buffered in front of the native decoder thread.
const DECODER_QUEUE_FRAMES: usize = 8;
/// Minimum spacing between our keyframe requests for one presenter.
const KEYFRAME_REQUEST_COOLDOWN: Duration = Duration::from_millis(500);
/// Downlink queueing delay that triggers a stream resync (drop backlog, restart at keyframe).
const RESYNC_DELAY_MS: u32 = 900;
const RESYNC_COOLDOWN: Duration = Duration::from_secs(4);
/// Without a UI pull for this long the viewer is considered idle (no keyframe nagging).
const IDLE_AFTER: Duration = Duration::from_secs(3);
/// Consecutive hardware decode failures before falling back to software decoding.
const HW_DECODE_FAILURES_BEFORE_SW: u32 = 3;

/// How the UI wants frames delivered for one presenter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum VideoPullMode {
    /// Raw wire frames (H.264 for WebCodecs, JPEG for `<canvas>`).
    Encoded,
    /// Natively decoded pictures (H.264 only; JPEG frames are still returned encoded).
    Decoded {
        format: DecodedPixelFormat,
        max_width: u16,
        max_height: u16,
    },
}

/// Result of one UI pull.
#[derive(Debug, Clone)]
pub enum VideoPull {
    Encoded(Vec<VideoFrame>),
    Decoded(Arc<DecodedFrame>),
    /// Nothing new before the timeout.
    Empty,
    /// No such stream (not watching / share ended).
    Gone,
}

pub const PULL_KIND_EMPTY: u8 = 0;
pub const PULL_KIND_ENCODED: u8 = 1;
pub const PULL_KIND_DECODED: u8 = 2;
pub const PULL_KIND_GONE: u8 = 3;

impl VideoPull {
    /// Binary body for the desktop UI (big-endian):
    /// - empty/gone: `[kind]`
    /// - encoded: `[1, 0, count:u16]` followed by `count` wire-format `VideoFrame`s
    /// - decoded: `[2, fmt, width:u16, height:u16, 0:u16, counter:u64, seq:u32, ts:u32]` + pixels
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Self::Empty => vec![PULL_KIND_EMPTY],
            Self::Gone => vec![PULL_KIND_GONE],
            Self::Encoded(frames) => {
                let encoded: Vec<_> = frames.iter().filter_map(|f| f.encode().ok()).collect();
                let total: usize = encoded.iter().map(bytes::Bytes::len).sum();
                let mut out = Vec::with_capacity(4 + total);
                out.push(PULL_KIND_ENCODED);
                out.push(0);
                out.extend_from_slice(
                    &(encoded.len().min(usize::from(u16::MAX)) as u16).to_be_bytes(),
                );
                for e in encoded.iter().take(usize::from(u16::MAX)) {
                    out.extend_from_slice(e);
                }
                out
            }
            Self::Decoded(frame) => {
                let pic = &frame.picture;
                let mut out = Vec::with_capacity(24 + pic.data.len());
                out.push(PULL_KIND_DECODED);
                out.push(match pic.format {
                    DecodedPixelFormat::I420 => 0,
                    DecodedPixelFormat::Rgba => 1,
                });
                out.extend_from_slice(&pic.width.to_be_bytes());
                out.extend_from_slice(&pic.height.to_be_bytes());
                out.extend_from_slice(&0u16.to_be_bytes());
                out.extend_from_slice(&frame.counter.to_be_bytes());
                out.extend_from_slice(&frame.seq.to_be_bytes());
                out.extend_from_slice(&frame.timestamp_ms.to_be_bytes());
                out.extend_from_slice(&pic.data);
                out
            }
        }
    }
}

/// A natively decoded picture plus the stream position it came from.
#[derive(Debug)]
pub struct DecodedFrame {
    pub counter: u64,
    pub seq: u32,
    pub timestamp_ms: u32,
    pub picture: DecodedPicture,
}

/// Live per-stream receive statistics for the telemetry overlay.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VideoStreamTelemetry {
    pub presenter_session_id: SessionId,
    pub local_preview: bool,
    pub codec: Option<VideoCodec>,
    pub width: u16,
    pub height: u16,
    pub fps: f32,
    pub kbps: f32,
    /// `vaapi`, `d3d11va`, `cuda`, `software`, or `browser` (WebCodecs in the UI).
    pub decoder: String,
    pub delay_ms: u32,
    pub dropped_frames: u64,
    pub keyframe_requests: u64,
    pub resyncs: u64,
    /// Screen-share sound packets received / decoded so far (0 = presenter sends no sound).
    pub audio_packets: u64,
    pub audio_decoded: u64,
    /// The sound is reaching an output device.
    pub audio_playing: bool,
}

#[derive(Clone, Copy, PartialEq, Eq)]
struct DecoderConfig {
    format: DecodedPixelFormat,
    max_width: u16,
    max_height: u16,
}

struct DecoderHandle {
    tx: SyncSender<VideoFrame>,
    config: Arc<Mutex<DecoderConfig>>,
    stop: Arc<AtomicBool>,
}

impl Drop for DecoderHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

struct SinkState {
    stream_id: u64,
    chain_ok: bool,
    last_seq: Option<u32>,
    codec: Option<VideoCodec>,
    width: u16,
    height: u16,
    mode: Option<VideoPullMode>,
    queue: VecDeque<VideoFrame>,
    queue_bytes: usize,
    latest: Option<Arc<DecodedFrame>>,
    picture_counter: u64,
    decoder: Option<DecoderHandle>,
    decoder_name: String,
    last_pull: Option<Instant>,
    last_keyframe_request: Option<Instant>,
    last_resync: Option<Instant>,
    delay: DelayEstimator,
    delay_ms: u32,
    closed: bool,
    // counters
    frames_in: u64,
    bytes_in: u64,
    frames_out: u64,
    dropped: u64,
    keyframe_requests: u64,
    resyncs: u64,
    // snapshot of counters at the last telemetry sample
    sample_frames: u64,
    sample_bytes: u64,
}

impl SinkState {
    fn new() -> Self {
        Self {
            stream_id: 0,
            chain_ok: false,
            last_seq: None,
            codec: None,
            width: 0,
            height: 0,
            mode: None,
            queue: VecDeque::new(),
            queue_bytes: 0,
            latest: None,
            picture_counter: 0,
            decoder: None,
            decoder_name: String::new(),
            last_pull: None,
            last_keyframe_request: None,
            last_resync: None,
            delay: DelayEstimator::new(),
            delay_ms: 0,
            closed: false,
            frames_in: 0,
            bytes_in: 0,
            frames_out: 0,
            dropped: 0,
            keyframe_requests: 0,
            resyncs: 0,
            sample_frames: 0,
            sample_bytes: 0,
        }
    }

    fn viewer_active(&self) -> bool {
        self.last_pull.is_some_and(|t| t.elapsed() < IDLE_AFTER)
    }

    fn clear_queue(&mut self) {
        self.queue.clear();
        self.queue_bytes = 0;
    }
}

/// Receive-side state for one presenter (or our own local preview).
pub struct VideoSink {
    presenter: SessionId,
    local: bool,
    epoch: Instant,
    state: Mutex<SinkState>,
    notify: Notify,
    hub: Weak<VideoSinkHub>,
}

impl VideoSink {
    fn new(presenter: SessionId, local: bool, hub: Weak<VideoSinkHub>) -> Self {
        Self {
            presenter,
            local,
            epoch: Instant::now(),
            state: Mutex::new(SinkState::new()),
            notify: Notify::new(),
            hub,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, SinkState> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Ask the presenter for a keyframe, rate-limited and only while someone is watching.
    fn want_keyframe(&self, st: &mut SinkState) {
        if self.local {
            if let Some(hub) = self.hub.upgrade() {
                hub.local_keyframe_wanted.store(true, Ordering::Release);
            }
            return;
        }
        if !st.viewer_active() {
            return;
        }
        if st
            .last_keyframe_request
            .is_some_and(|t| t.elapsed() < KEYFRAME_REQUEST_COOLDOWN)
        {
            return;
        }
        st.last_keyframe_request = Some(Instant::now());
        st.keyframe_requests += 1;
        if let Some(hub) = self.hub.upgrade() {
            hub.with_session(|s| s.request_screen_share_keyframe(self.presenter));
        }
    }

    fn on_frame(self: &Arc<Self>, stream_id: u64, arrived: Instant, frame: VideoFrame) {
        let mut st = self.lock();
        if st.closed {
            return;
        }
        st.frames_in += 1;
        st.bytes_in += frame.payload.len() as u64;
        if stream_id < st.stream_id {
            return; // late frame from a stream that was replaced by a resync
        }
        if stream_id > st.stream_id {
            st.stream_id = stream_id;
            st.chain_ok = false;
        }

        if !self.local {
            let now_ms = arrived.saturating_duration_since(self.epoch).as_millis() as u64;
            st.delay_ms = st.delay.observe(now_ms, frame.timestamp_ms);
            let cooled = st
                .last_resync
                .is_none_or(|t| t.elapsed() >= RESYNC_COOLDOWN);
            if st.delay_ms > RESYNC_DELAY_MS && cooled && st.viewer_active() {
                st.last_resync = Some(Instant::now());
                st.resyncs += 1;
                st.chain_ok = false;
                st.clear_queue();
                warn!(
                    presenter = self.presenter,
                    delay_ms = st.delay_ms,
                    "screen share fell behind; requesting stream resync"
                );
                if let Some(hub) = self.hub.upgrade() {
                    hub.with_session(|s| s.resync_screen_share(self.presenter));
                }
                return;
            }
        }

        let is_key = frame.flags.contains(VideoFlags::KEYFRAME);
        let contiguous = st
            .last_seq
            .is_some_and(|last| frame.seq == last.wrapping_add(1));
        st.last_seq = Some(frame.seq);
        if is_key {
            st.chain_ok = true;
        } else if !(st.chain_ok && contiguous) {
            st.chain_ok = false;
            st.dropped += 1;
            self.want_keyframe(&mut st);
            return;
        }
        st.codec = Some(frame.codec);
        st.width = frame.width;
        st.height = frame.height;

        let decoded_mode = matches!(st.mode, Some(VideoPullMode::Decoded { .. }));
        if decoded_mode && frame.codec == VideoCodec::H264 {
            let sent = st
                .decoder
                .as_ref()
                .map(|d| d.tx.try_send(frame))
                .unwrap_or(Ok(()));
            match sent {
                Ok(()) => {}
                Err(TrySendError::Full(_)) => {
                    st.chain_ok = false;
                    st.dropped += 1;
                    self.want_keyframe(&mut st);
                }
                Err(TrySendError::Disconnected(_)) => {
                    st.decoder = None;
                    st.chain_ok = false;
                }
            }
            return;
        }

        st.queue_bytes += frame.payload.len();
        st.queue.push_back(frame);
        if st.queue.len() > MAX_QUEUED_FRAMES || st.queue_bytes > MAX_QUEUED_BYTES {
            // UI stopped pulling (hidden / stalled): drop the backlog, resume at a keyframe.
            st.dropped += st.queue.len() as u64;
            st.clear_queue();
            st.chain_ok = false;
            self.want_keyframe(&mut st);
        }
        drop(st);
        self.notify.notify_waiters();
    }

    fn on_decoded(&self, seq: u32, timestamp_ms: u32, picture: DecodedPicture, decoder: &str) {
        let mut st = self.lock();
        st.picture_counter += 1;
        st.frames_out += 1;
        st.decoder_name = decoder.to_string();
        st.latest = Some(Arc::new(DecodedFrame {
            counter: st.picture_counter,
            seq,
            timestamp_ms,
            picture,
        }));
        drop(st);
        self.notify.notify_waiters();
    }

    fn on_decode_error(&self) {
        let mut st = self.lock();
        st.chain_ok = false;
        st.dropped += 1;
        self.want_keyframe(&mut st);
    }

    fn close(&self) {
        let mut st = self.lock();
        st.closed = true;
        st.decoder = None;
        st.clear_queue();
        drop(st);
        self.notify.notify_waiters();
    }

    /// Apply the requested delivery mode (starting/stopping the native decoder as needed).
    fn apply_mode(self: &Arc<Self>, st: &mut SinkState, mode: VideoPullMode, prefer_hw: bool) {
        let switched = st.mode != Some(mode);
        match mode {
            VideoPullMode::Encoded => {
                if st.decoder.take().is_some() || switched && st.mode.is_some() {
                    // The UI's own decoder needs a fresh entry point.
                    st.chain_ok = false;
                    st.clear_queue();
                    st.last_pull = Some(Instant::now());
                    self.want_keyframe(st);
                }
            }
            VideoPullMode::Decoded {
                format,
                max_width,
                max_height,
            } => {
                let cfg = DecoderConfig {
                    format,
                    max_width: max_width.clamp(16, 7680),
                    max_height: max_height.clamp(16, 4320),
                };
                if let Some(dec) = &st.decoder {
                    if let Ok(mut c) = dec.config.lock() {
                        *c = cfg;
                    }
                } else {
                    if st.mode.is_some() {
                        // Switching from UI-side decoding: queued frames continue a chain the
                        // UI already consumed, so the fresh native decoder must start at an IDR.
                        st.chain_ok = false;
                        st.clear_queue();
                    }
                    let handle = spawn_decoder(Arc::downgrade(self), cfg, prefer_hw);
                    // Feed any H.264 frames queued before the first decoded pull (they start at
                    // a keyframe by construction of the chain check).
                    let mut fed_all = true;
                    while let Some(f) = st.queue.front() {
                        if f.codec != VideoCodec::H264 {
                            break;
                        }
                        let f = st.queue.pop_front().expect("front checked");
                        st.queue_bytes = st.queue_bytes.saturating_sub(f.payload.len());
                        if handle.tx.try_send(f).is_err() {
                            fed_all = false;
                            break;
                        }
                    }
                    if !fed_all {
                        st.chain_ok = false;
                        st.clear_queue();
                    }
                    st.decoder = Some(handle);
                    if st.queue.is_empty() && !st.chain_ok {
                        st.last_pull = Some(Instant::now());
                        self.want_keyframe(st);
                    }
                }
            }
        }
        st.mode = Some(mode);
    }

    async fn pull(
        self: &Arc<Self>,
        mode: VideoPullMode,
        after_counter: u64,
        timeout: Duration,
        prefer_hw: bool,
    ) -> VideoPull {
        let deadline = Instant::now() + timeout;
        loop {
            let notified = self.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            {
                let mut st = self.lock();
                if st.closed {
                    return VideoPull::Gone;
                }
                let was_idle = !st.viewer_active();
                st.last_pull = Some(Instant::now());
                self.apply_mode(&mut st, mode, prefer_hw);
                if was_idle && !st.chain_ok {
                    self.want_keyframe(&mut st);
                }
                if !st.queue.is_empty() {
                    st.frames_out += st.queue.len() as u64;
                    st.queue_bytes = 0;
                    let frames: Vec<_> = st.queue.drain(..).collect();
                    return VideoPull::Encoded(frames);
                }
                if matches!(mode, VideoPullMode::Decoded { .. })
                    && let Some(latest) = &st.latest
                    && latest.counter > after_counter
                {
                    return VideoPull::Decoded(Arc::clone(latest));
                }
            }
            let now = Instant::now();
            if now >= deadline {
                return VideoPull::Empty;
            }
            if tokio::time::timeout(deadline - now, notified)
                .await
                .is_err()
            {
                return VideoPull::Empty;
            }
        }
    }

    fn telemetry(&self, dt_secs: f32) -> VideoStreamTelemetry {
        let mut st = self.lock();
        let frames = st.frames_out.saturating_sub(st.sample_frames);
        let bytes = st.bytes_in.saturating_sub(st.sample_bytes);
        st.sample_frames = st.frames_out;
        st.sample_bytes = st.bytes_in;
        let dt = dt_secs.max(0.001);
        let decoder = match st.mode {
            Some(VideoPullMode::Decoded { .. }) if st.codec == Some(VideoCodec::H264) => {
                if st.decoder_name.is_empty() {
                    "starting".to_string()
                } else {
                    st.decoder_name.clone()
                }
            }
            Some(_) if st.codec == Some(VideoCodec::H264) => "browser".to_string(),
            Some(_) => "jpeg".to_string(),
            None => "idle".to_string(),
        };
        VideoStreamTelemetry {
            presenter_session_id: self.presenter,
            local_preview: self.local,
            codec: st.codec,
            width: st.width,
            height: st.height,
            fps: frames as f32 / dt,
            kbps: bytes as f32 * 8.0 / 1000.0 / dt,
            decoder,
            delay_ms: st.delay_ms,
            dropped_frames: st.dropped,
            keyframe_requests: st.keyframe_requests,
            resyncs: st.resyncs,
            ..VideoStreamTelemetry::default()
        }
    }
}

fn spawn_decoder(sink: Weak<VideoSink>, cfg: DecoderConfig, prefer_hw: bool) -> DecoderHandle {
    let (tx, rx) = sync_channel::<VideoFrame>(DECODER_QUEUE_FRAMES);
    let config = Arc::new(Mutex::new(cfg));
    let stop = Arc::new(AtomicBool::new(false));
    let t_config = Arc::clone(&config);
    let t_stop = Arc::clone(&stop);
    let spawned = thread::Builder::new()
        .name("mumina-video-dec".to_string())
        .spawn(move || decoder_thread(&sink, &rx, &t_config, &t_stop, prefer_hw));
    if let Err(err) = spawned {
        warn!(error = %err, "failed to spawn video decoder thread");
    }
    DecoderHandle { tx, config, stop }
}

fn decoder_thread(
    sink: &Weak<VideoSink>,
    rx: &Receiver<VideoFrame>,
    config: &Mutex<DecoderConfig>,
    stop: &AtomicBool,
    prefer_hw: bool,
) {
    let mut use_hw = prefer_hw;
    let mut decoder: Option<H264Decoder> = None;
    let mut consecutive_failures = 0u32;
    while !stop.load(Ordering::Acquire) {
        let frame = match rx.recv_timeout(Duration::from_millis(500)) {
            Ok(f) => f,
            Err(RecvTimeoutError::Timeout) => continue,
            Err(RecvTimeoutError::Disconnected) => break,
        };
        let Some(sink) = sink.upgrade() else {
            break;
        };
        if decoder.is_none() {
            match H264Decoder::open(use_hw) {
                Ok(d) => {
                    debug!(hw = ?d.hardware_name(), "opened H.264 decoder");
                    decoder = Some(d);
                }
                Err(err) => {
                    warn!(error = %err, "H.264 decoder unavailable");
                    let mut st = sink.lock();
                    st.decoder_name = format!("unavailable: {err}");
                    drop(st);
                    sink.on_decode_error();
                    thread::sleep(Duration::from_millis(500));
                    continue;
                }
            }
        }
        let Some(dec) = decoder.as_mut() else {
            continue;
        };
        let cfg = config.lock().map(|c| *c).unwrap_or(DecoderConfig {
            format: DecodedPixelFormat::I420,
            max_width: 1920,
            max_height: 1080,
        });
        match dec.decode(&frame.payload, cfg.format, cfg.max_width, cfg.max_height) {
            Ok(pictures) => {
                consecutive_failures = 0;
                let name = dec
                    .hardware_name()
                    .unwrap_or_else(|| "software".to_string());
                for pic in pictures {
                    sink.on_decoded(frame.seq, frame.timestamp_ms, pic, &name);
                }
            }
            Err(err) => {
                consecutive_failures += 1;
                debug!(error = %err, "H.264 decode error");
                dec.flush();
                sink.on_decode_error();
                if use_hw && consecutive_failures >= HW_DECODE_FAILURES_BEFORE_SW {
                    warn!("hardware H.264 decoding keeps failing; switching to software");
                    use_hw = false;
                    decoder = None;
                    consecutive_failures = 0;
                }
            }
        }
    }
}

/// Owns every receive sink and routes incoming frames to them.
pub struct VideoSinkHub {
    sinks: Mutex<HashMap<SessionId, Arc<VideoSink>>>,
    session: RwLock<Option<Arc<ClientSession>>>,
    prefer_hw_decode: AtomicBool,
    /// Set when the local preview decoder needs a keyframe from our own encoder.
    pub(crate) local_keyframe_wanted: AtomicBool,
    last_telemetry: Mutex<Instant>,
    /// Watched presenters' screen-share sound.
    pub audio: ShareAudioRx,
}

impl VideoSinkHub {
    #[must_use]
    pub fn new() -> Arc<Self> {
        Arc::new(Self {
            sinks: Mutex::new(HashMap::new()),
            session: RwLock::new(None),
            prefer_hw_decode: AtomicBool::new(true),
            local_keyframe_wanted: AtomicBool::new(false),
            last_telemetry: Mutex::new(Instant::now()),
            audio: ShareAudioRx::default(),
        })
    }

    fn sinks(&self) -> std::sync::MutexGuard<'_, HashMap<SessionId, Arc<VideoSink>>> {
        self.sinks
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    fn with_session(&self, f: impl FnOnce(&ClientSession)) {
        if let Ok(guard) = self.session.read()
            && let Some(sess) = guard.as_ref()
        {
            f(sess);
        }
    }

    pub fn set_session(&self, session: Option<Arc<ClientSession>>) {
        if let Ok(mut guard) = self.session.write() {
            *guard = session;
        }
    }

    pub fn set_prefer_hardware_decode(&self, enabled: bool) {
        self.prefer_hw_decode.store(enabled, Ordering::Relaxed);
    }

    /// Create (or reset) the sink for a presenter we just subscribed to.
    pub fn open_sink(self: &Arc<Self>, presenter: SessionId, local: bool) {
        let sink = Arc::new(VideoSink::new(presenter, local, Arc::downgrade(self)));
        if let Some(old) = self.sinks().insert(presenter, sink) {
            old.close();
        }
    }

    pub fn close_sink(&self, presenter: SessionId) {
        if let Some(old) = self.sinks().remove(&presenter) {
            old.close();
        }
        self.audio.stop(presenter);
    }

    pub fn close_all(&self) {
        for (_, sink) in self.sinks().drain() {
            sink.close();
        }
        self.audio.stop_all();
    }

    #[must_use]
    pub fn has_sink(&self, presenter: SessionId) -> bool {
        self.sinks().contains_key(&presenter)
    }

    fn get(&self, presenter: SessionId) -> Option<Arc<VideoSink>> {
        self.sinks().get(&presenter).cloned()
    }

    /// Route a frame received from the server. Frames for unwatched presenters are ignored.
    pub fn push_remote(&self, received: ReceivedVideoFrame) {
        if let Some(sink) = self.get(received.frame.sender_id)
            && !sink.local
        {
            if received.frame.codec.is_audio() {
                // Sound never enters the video chain (no keyframes, no UI queue).
                self.audio
                    .push(received.frame.sender_id, received.frame.payload);
            } else {
                sink.on_frame(received.stream_id, received.arrived, received.frame);
            }
        }
    }

    /// Route a locally encoded frame to our own preview sink (if open).
    pub fn push_local(&self, presenter: SessionId, frame: VideoFrame) {
        if let Some(sink) = self.get(presenter)
            && sink.local
        {
            sink.on_frame(0, Instant::now(), frame);
        }
    }

    /// Wait up to `timeout` for new video for `presenter` in the requested `mode`.
    pub async fn pull(
        &self,
        presenter: SessionId,
        mode: VideoPullMode,
        after_counter: u64,
        timeout: Duration,
    ) -> VideoPull {
        let Some(sink) = self.get(presenter) else {
            return VideoPull::Gone;
        };
        let prefer_hw = self.prefer_hw_decode.load(Ordering::Relaxed);
        sink.pull(mode, after_counter, timeout, prefer_hw).await
    }

    /// UI-reported decoder failure (e.g. WebCodecs error): request a fresh keyframe.
    pub fn request_keyframe(&self, presenter: SessionId) {
        if let Some(sink) = self.get(presenter) {
            let mut st = sink.lock();
            st.chain_ok = false;
            st.last_keyframe_request = None;
            st.last_pull = Some(Instant::now());
            sink.want_keyframe(&mut st);
        }
    }

    /// Per-stream statistics since the previous call.
    #[must_use]
    pub fn telemetry(&self) -> Vec<VideoStreamTelemetry> {
        let dt = {
            let mut last = self
                .last_telemetry
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            let dt = last.elapsed().as_secs_f32();
            *last = Instant::now();
            dt
        };
        let sinks: Vec<_> = self.sinks().values().cloned().collect();
        let mut out: Vec<_> = sinks
            .iter()
            .map(|s| {
                let mut t = s.telemetry(dt);
                if let Some(stats) = self.audio.stats(s.presenter) {
                    t.audio_packets = stats.packets.load(Ordering::Relaxed);
                    t.audio_decoded = stats.decoded.load(Ordering::Relaxed);
                    t.audio_playing = stats.playing.load(Ordering::Relaxed);
                }
                t
            })
            .collect();
        out.sort_by_key(|t| t.presenter_session_id);
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use mumina_protocol::PROTOCOL_VERSION;

    fn frame(seq: u32, key: bool) -> VideoFrame {
        VideoFrame {
            version: PROTOCOL_VERSION,
            codec: VideoCodec::JpegTiles,
            flags: if key {
                VideoFlags::KEYFRAME
            } else {
                VideoFlags::NONE
            },
            channel_id: 1,
            sender_id: 7,
            seq,
            width: 64,
            height: 64,
            timestamp_ms: seq * 16,
            payload: Bytes::from_static(b"x"),
        }
    }

    fn rx(stream_id: u64, f: VideoFrame) -> ReceivedVideoFrame {
        ReceivedVideoFrame {
            stream_id,
            arrived: Instant::now(),
            frame: f,
        }
    }

    #[tokio::test]
    async fn chain_validation_drops_until_keyframe_and_ignores_stale_streams() {
        let hub = VideoSinkHub::new();
        hub.open_sink(7, false);
        // Delta before any keyframe is dropped.
        hub.push_remote(rx(1, frame(0, false)));
        hub.push_remote(rx(1, frame(1, true)));
        hub.push_remote(rx(1, frame(2, false)));
        // Gap (seq 4 after 2) breaks the chain.
        hub.push_remote(rx(1, frame(4, false)));
        let VideoPull::Encoded(frames) = hub
            .pull(7, VideoPullMode::Encoded, 0, Duration::from_millis(50))
            .await
        else {
            panic!("expected frames");
        };
        assert_eq!(frames.iter().map(|f| f.seq).collect::<Vec<_>>(), vec![1, 2]);

        // A resync stream (id 2) starts at a keyframe; late frames from stream 1 are ignored.
        hub.push_remote(rx(2, frame(10, true)));
        hub.push_remote(rx(1, frame(5, false)));
        hub.push_remote(rx(2, frame(11, false)));
        let VideoPull::Encoded(frames) = hub
            .pull(7, VideoPullMode::Encoded, 0, Duration::from_millis(50))
            .await
        else {
            panic!("expected frames");
        };
        assert_eq!(
            frames.iter().map(|f| f.seq).collect::<Vec<_>>(),
            vec![10, 11]
        );

        // Nothing pending -> Empty; unknown presenter -> Gone.
        assert!(matches!(
            hub.pull(7, VideoPullMode::Encoded, 0, Duration::from_millis(20))
                .await,
            VideoPull::Empty
        ));
        assert!(matches!(
            hub.pull(9, VideoPullMode::Encoded, 0, Duration::from_millis(20))
                .await,
            VideoPull::Gone
        ));
        let telemetry = hub.telemetry();
        assert_eq!(telemetry.len(), 1);
        assert_eq!(telemetry[0].dropped_frames, 2);
    }

    #[tokio::test]
    async fn pull_wakes_when_a_frame_arrives() {
        let hub = VideoSinkHub::new();
        hub.open_sink(7, false);
        let hub2 = Arc::clone(&hub);
        let waiter = tokio::spawn(async move {
            hub2.pull(7, VideoPullMode::Encoded, 0, Duration::from_secs(5))
                .await
        });
        tokio::time::sleep(Duration::from_millis(50)).await;
        hub.push_remote(rx(1, frame(0, true)));
        let got = tokio::time::timeout(Duration::from_secs(1), waiter)
            .await
            .expect("woke")
            .expect("join");
        assert!(matches!(got, VideoPull::Encoded(ref f) if f.len() == 1));
        let bytes = got.to_bytes();
        assert_eq!(bytes[0], PULL_KIND_ENCODED);
        assert_eq!(u16::from_be_bytes([bytes[2], bytes[3]]), 1);
    }
}
