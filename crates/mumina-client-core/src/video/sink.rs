//! Per-presenter receive sinks: H.264 chain validation, congestion resync, native decoding on a
//! dedicated OS thread, and a pull API the desktop UI polls for frames.

use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, RwLock, Weak};
use std::time::{Duration, Instant};

use mumina_protocol::{SessionId, VideoCodec, VideoFlags, VideoFrame};
use mumina_video::{DecodeTarget, DecodedPicture};
use serde::{Deserialize, Serialize};
use tokio::sync::Notify;
use tracing::warn;

use super::delay::DelayEstimator;
use super::share_audio_rx::ShareAudioRx;
use crate::session::{ClientSession, ReceivedVideoFrame};

/// Encoded frames buffered for a slow/absent UI consumer before skipping to a keyframe.
const MAX_QUEUED_FRAMES: usize = 120;
const MAX_QUEUED_BYTES: usize = 24 * 1024 * 1024;
/// Minimum spacing between our keyframe requests for one presenter.
const KEYFRAME_REQUEST_COOLDOWN: Duration = Duration::from_millis(500);
/// Downlink queueing delay that triggers a stream resync (drop backlog, restart at keyframe).
const RESYNC_DELAY_MS: u32 = 900;
const RESYNC_COOLDOWN: Duration = Duration::from_secs(4);
/// Without a UI pull for this long the viewer is considered idle (no keyframe nagging).
const IDLE_AFTER: Duration = Duration::from_secs(3);

mod decoder;
mod trouble;
use decoder::{DecoderHandle, Fed, spawn_decoder};
use trouble::Trouble;
mod pull;
pub use pull::*;
mod hub;
pub use hub::VideoSinkHub;
#[cfg(test)]
mod tests;

struct SinkState {
    stream_id: u64,
    /// Generation and revision of the format on the wire.
    format: Option<(u32, u16)>,
    trouble: Trouble,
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
    presented: u64,
    last_presented: u64,
    dropped: u64,
    keyframe_requests: u64,
    resyncs: u64,
    // snapshot of counters at the last telemetry sample
    sample_frames: u64,
    sample_presented: u64,
    sample_bytes: u64,
}

impl SinkState {
    fn new() -> Self {
        Self {
            stream_id: 0,
            format: None,
            trouble: Trouble::default(),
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
            presented: 0,
            last_presented: 0,
            dropped: 0,
            keyframe_requests: 0,
            resyncs: 0,
            sample_frames: 0,
            sample_presented: 0,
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
        // With a lasting problem the regular keyframes have to do: more of them would only make
        // the picture worse for everyone else.
        if !st.viewer_active() || st.trouble.problem(Instant::now()).is_some() {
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
        let format = (frame.generation, frame.format_rev);
        if st.format != Some(format) {
            if let Some((generation, _)) = st.format
                && generation != frame.generation
            {
                if (frame.generation.wrapping_sub(generation) as i32) < 0 {
                    return; // left over from the share before
                }
                // Another share with a clock and numbers of its own.
                st.delay = DelayEstimator::new();
                st.last_seq = None;
                st.chain_ok = false;
            }
            st.format = Some(format);
            st.trouble.on_new_format();
        }
        if stream_id > st.stream_id {
            st.stream_id = stream_id;
            st.chain_ok = false;
        }

        if !self.local {
            let now_ms = arrived.saturating_duration_since(self.epoch).as_millis() as u64;
            st.delay_ms = st.delay.observe(now_ms, frame.timestamp_us / 1_000);
            let cooled = st
                .last_resync
                .is_none_or(|t| t.elapsed() >= RESYNC_COOLDOWN);
            if st.delay_ms > RESYNC_DELAY_MS && cooled && st.viewer_active() {
                st.last_resync = Some(Instant::now());
                st.trouble.on_download_behind(Instant::now());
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
        // Presenters number what they send without gaps, so the server has left something out.
        if st.last_seq.is_some() && !contiguous && st.chain_ok && !self.local {
            st.trouble.on_download_behind(Instant::now());
        }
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

        let decoded_mode = matches!(st.mode, Some(VideoPullMode::Decoded(_)));
        if decoded_mode {
            let fed = st.decoder.as_ref().map_or(Fed::Queued, |d| d.feed(frame));
            match fed {
                Fed::Queued => {}
                Fed::Full => {
                    st.chain_ok = false;
                    st.dropped += 1;
                    self.want_keyframe(&mut st);
                }
                Fed::Gone => {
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

    /// Show a picture. Returns the memory of the one before when nobody uses it any more.
    fn on_decoded(
        &self,
        seq: u32,
        timestamp_us: u64,
        picture: DecodedPicture,
        decoder: &str,
    ) -> Option<Vec<u8>> {
        let mut st = self.lock();
        st.picture_counter += 1;
        st.frames_out += 1;
        if st.decoder_name != decoder {
            st.decoder_name = decoder.to_string();
        }
        let counter = st.picture_counter;
        let before = st.latest.replace(Arc::new(DecodedFrame {
            counter,
            seq,
            timestamp_us,
            picture,
        }));
        drop(st);
        self.notify.notify_waiters();
        Arc::try_unwrap(before?).ok().map(|old| old.picture.data)
    }

    fn format(&self) -> (u32, u16) {
        self.lock().format.unwrap_or_default()
    }

    /// The decoder leaves out what it cannot get done in time.
    fn on_decoder_behind(&self) {
        let mut st = self.lock();
        st.trouble.on_decoder_behind(Instant::now());
        self.want_keyframe(&mut st);
    }

    fn on_skipped(&self) {
        self.lock().dropped += 1;
    }

    fn on_unsupported(&self, detail: String) {
        let mut st = self.lock();
        st.decoder_name = "unavailable".to_string();
        st.trouble.on_unsupported(detail, Instant::now());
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
            VideoPullMode::Decoded(target) => {
                let cfg = DecodeTarget {
                    max_width: target.max_width.clamp(16, 7680),
                    max_height: target.max_height.clamp(16, 4320),
                    ..target
                };
                if let Some(dec) = &st.decoder {
                    dec.set_target(cfg);
                } else {
                    if st.mode.is_some() {
                        // Switching from UI-side decoding: queued frames continue a chain the
                        // UI already consumed, so the fresh native decoder must start at an IDR.
                        st.chain_ok = false;
                        st.clear_queue();
                    }
                    let handle = spawn_decoder(Arc::downgrade(self), cfg, prefer_hw);
                    // Feed any frames queued before the first decoded pull (they start at a
                    // keyframe by construction of the chain check).
                    let mut fed_all = true;
                    while let Some(f) = st.queue.pop_front() {
                        st.queue_bytes = st.queue_bytes.saturating_sub(f.payload.len());
                        if !matches!(handle.feed(f), Fed::Queued) {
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
                if matches!(mode, VideoPullMode::Decoded(_))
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
        let presented = st.presented.saturating_sub(st.sample_presented);
        st.sample_frames = st.frames_out;
        st.sample_presented = st.presented;
        st.sample_bytes = st.bytes_in;
        let dt = dt_secs.max(0.001);
        let decoder = match st.mode {
            Some(VideoPullMode::Decoded(_)) => {
                if st.decoder_name.is_empty() {
                    "starting".to_string()
                } else {
                    st.decoder_name.clone()
                }
            }
            Some(VideoPullMode::Encoded) => "browser".to_string(),
            None => "idle".to_string(),
        };
        VideoStreamTelemetry {
            presenter_session_id: self.presenter,
            local_preview: self.local,
            codec: st.codec,
            width: st.width,
            height: st.height,
            fps: frames as f32 / dt,
            presented_fps: presented as f32 / dt,
            kbps: bytes as f32 * 8.0 / 1000.0 / dt,
            decoder,
            delay_ms: st.delay_ms,
            dropped_frames: st.dropped,
            keyframe_requests: st.keyframe_requests,
            resyncs: st.resyncs,
            problem: st.trouble.problem(Instant::now()).cloned(),
            ..VideoStreamTelemetry::default()
        }
    }
}
