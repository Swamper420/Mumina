//! Codec-blind video relay primitives: per-watcher keyframe gating, rate-limited keyframe
//! requests, and presenter uplink delay tracking. The server never decodes video.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::time::Instant;

use bytes::Bytes;
use mumina_protocol::{ControlMessage, ScreenShareInfo, SessionId};
use tokio::sync::mpsc;

/// Frames buffered per watcher before we start dropping (then wait for the next keyframe).
/// Sized for video plus the interleaved screen-share audio packets (25 per second).
pub const WATCHER_QUEUE_FRAMES: usize = 20;

/// Minimum spacing between keyframe requests sent to one presenter.
const KEYFRAME_REQUEST_INTERVAL_MS: u64 = 300;

/// How often the presenter receives an uplink congestion report.
pub const UPLINK_REPORT_INTERVAL_MS: u64 = 500;

/// Sliding window for the minimum one-way-delay baseline.
const DELAY_BASELINE_WINDOW_MS: u64 = 10_000;

pub use mumina_protocol::VIDEO_STREAM_RESTART_CODE;

/// One watcher's forwarding slot for a presenter.
pub struct WatcherSlot {
    pub tx: mpsc::Sender<Bytes>,
    /// Drop everything until the next keyframe (new subscriber, or after a dropped frame).
    pub needs_keyframe: Arc<AtomicBool>,
}

impl WatcherSlot {
    #[must_use]
    pub fn new(capacity: usize) -> (Self, mpsc::Receiver<Bytes>) {
        let (tx, rx) = mpsc::channel(capacity);
        (
            Self {
                tx,
                needs_keyframe: Arc::new(AtomicBool::new(true)),
            },
            rx,
        )
    }
}

/// Cheap cloneable handle used on the hot forwarding path without the state lock.
#[derive(Clone)]
pub struct ForwardTarget {
    pub watcher_id: SessionId,
    pub tx: mpsc::Sender<Bytes>,
    pub needs_keyframe: Arc<AtomicBool>,
}

/// Rate-limits `RequestVideoKeyframe` to a presenter while remaining level-triggered: the
/// forwarder re-asks on later frames for as long as any watcher is still waiting.
pub struct KeyframeGate {
    epoch: Instant,
    last_request_ms: AtomicU64,
    presenter_tx: mpsc::Sender<ControlMessage>,
}

impl KeyframeGate {
    #[must_use]
    pub fn new(presenter_tx: mpsc::Sender<ControlMessage>) -> Self {
        Self {
            epoch: Instant::now(),
            last_request_ms: AtomicU64::new(0),
            presenter_tx,
        }
    }

    fn now_ms(&self) -> u64 {
        // +1 so the very first request is never mistaken for "requested at t=0".
        self.epoch.elapsed().as_millis() as u64 + KEYFRAME_REQUEST_INTERVAL_MS + 1
    }

    /// Ask the presenter for a keyframe unless one was requested very recently.
    /// Returns true when a request was actually sent.
    pub fn request(&self) -> bool {
        let now = self.now_ms();
        let last = self.last_request_ms.load(Ordering::Relaxed);
        if now.saturating_sub(last) < KEYFRAME_REQUEST_INTERVAL_MS {
            return false;
        }
        if self
            .last_request_ms
            .compare_exchange(last, now, Ordering::AcqRel, Ordering::Relaxed)
            .is_err()
        {
            return false;
        }
        self.presenter_tx
            .try_send(ControlMessage::RequestVideoKeyframe)
            .is_ok()
    }

    /// Send an uplink congestion report to the presenter (best effort).
    pub fn send_report(&self, generation: u32, queue_delay_ms: u32) {
        let _ = self
            .presenter_tx
            .try_send(ControlMessage::VideoUplinkReport {
                generation,
                queue_delay_ms,
                delivered_bytes: 0,
                sample_ms: UPLINK_REPORT_INTERVAL_MS as u32,
            });
    }

    /// Bypass the rate limit (new subscriber on a possibly static screen).
    pub fn request_now(&self) {
        self.last_request_ms.store(self.now_ms(), Ordering::Relaxed);
        let _ = self
            .presenter_tx
            .try_send(ControlMessage::RequestVideoKeyframe);
    }
}

/// Tracks the presenter's VideoTrack one-way delay growth without clock synchronisation:
/// `offset = arrival_ms - presenter_timestamp_ms`; queueing delay = offset - windowed min.
pub struct UplinkDelayTracker {
    epoch: Instant,
    /// (bucket_start_ms, min_offset) for the current and previous half-windows.
    current: (u64, i64),
    previous: Option<i64>,
    peak_delay_ms: u32,
    last_report_ms: u64,
}

impl Default for UplinkDelayTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl UplinkDelayTracker {
    #[must_use]
    pub fn new() -> Self {
        Self {
            epoch: Instant::now(),
            current: (0, i64::MAX),
            previous: None,
            peak_delay_ms: 0,
            last_report_ms: 0,
        }
    }

    /// Record one frame arrival. Returns `Some(peak_delay_ms)` when a report is due.
    pub fn on_frame(&mut self, presenter_timestamp_ms: u32) -> Option<u32> {
        let now = self.epoch.elapsed().as_millis() as u64;
        self.on_frame_at(now, presenter_timestamp_ms)
    }

    fn on_frame_at(&mut self, now: u64, presenter_timestamp_ms: u32) -> Option<u32> {
        let offset = now as i64 - i64::from(presenter_timestamp_ms);
        let half = DELAY_BASELINE_WINDOW_MS / 2;
        if now.saturating_sub(self.current.0) >= half {
            self.previous = (self.current.1 != i64::MAX).then_some(self.current.1);
            self.current = (now, i64::MAX);
        }
        self.current.1 = self.current.1.min(offset);
        let baseline = self
            .previous
            .map_or(self.current.1, |p| p.min(self.current.1));
        let delay = (offset - baseline).clamp(0, i64::from(u32::MAX)) as u32;
        self.peak_delay_ms = self.peak_delay_ms.max(delay);

        if now.saturating_sub(self.last_report_ms) >= UPLINK_REPORT_INTERVAL_MS {
            self.last_report_ms = now;
            let peak = self.peak_delay_ms;
            self.peak_delay_ms = 0;
            return Some(peak);
        }
        None
    }
}

/// Server-side record of one presenter's active share.
pub struct ActiveScreenShare {
    pub info: ScreenShareInfo,
    pub watchers: HashMap<SessionId, WatcherSlot>,
    pub gate: Arc<KeyframeGate>,
    pub uplink: Arc<Mutex<UplinkDelayTracker>>,
    pub watcher_resyncs: Arc<AtomicU16>,
    /// The video stream that the frames come from.
    pub feed: Option<u64>,
}

impl ActiveScreenShare {
    #[must_use]
    pub fn new(info: ScreenShareInfo, presenter_tx: mpsc::Sender<ControlMessage>) -> Self {
        Self {
            info,
            watchers: HashMap::new(),
            gate: Arc::new(KeyframeGate::new(presenter_tx)),
            uplink: Arc::new(Mutex::new(UplinkDelayTracker::new())),
            watcher_resyncs: Arc::new(AtomicU16::new(0)),
            feed: None,
        }
    }

    pub fn refresh_watcher_count(&mut self) {
        self.info.watcher_count = self.watchers.len().min(usize::from(u16::MAX)) as u16;
    }
}

/// Everything the hot forwarding path needs for one received presenter frame.
pub struct VideoForward {
    pub encoded: Bytes,
    pub generation: u32,
    pub is_keyframe: bool,
    /// Screen-share sound: independently decodable, never gated on (or breaking) the video
    /// keyframe chain.
    pub is_audio: bool,
    pub targets: Vec<ForwardTarget>,
    pub gate: Arc<KeyframeGate>,
    pub uplink: Arc<Mutex<UplinkDelayTracker>>,
    pub watcher_resyncs: Arc<AtomicU16>,
    pub presenter_timestamp_ms: u32,
}

/// Forward one frame to every watcher with keyframe gating. Never blocks.
/// Returns `true` when at least one watcher is still waiting for a keyframe.
pub fn fan_out(forward: &VideoForward) -> bool {
    let mut anyone_waiting = false;
    for target in &forward.targets {
        if forward.is_audio {
            // A full queue just loses this packet (a short gap in the sound); video is intact.
            let _ = target.tx.try_send(forward.encoded.clone());
            continue;
        }
        if target.needs_keyframe.load(Ordering::Acquire) {
            if !forward.is_keyframe {
                anyone_waiting = true;
                continue;
            }
            target.needs_keyframe.store(false, Ordering::Release);
        }
        match target.tx.try_send(forward.encoded.clone()) {
            Ok(()) => {}
            Err(mpsc::error::TrySendError::Full(_)) => {
                // Lagging watcher: the decode chain is now broken for them, so skip ahead to
                // the next keyframe instead of buffering stale video.
                target.needs_keyframe.store(true, Ordering::Release);
                anyone_waiting = true;
            }
            Err(mpsc::error::TrySendError::Closed(_)) => {}
        }
    }
    anyone_waiting
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn delay_tracker_measures_growth_against_baseline() {
        let mut t = UplinkDelayTracker::new();
        // Steady 20 ms transit: delay ~0.
        let mut report = None;
        for i in 0..20u64 {
            let r = t.on_frame_at(i * 50 + 20, (i * 50) as u32);
            if r.is_some() {
                report = r;
            }
        }
        assert_eq!(report, Some(0));
        // Queue builds: transit grows to 420 ms.
        let mut peak = 0;
        for i in 20..40u64 {
            let extra = (i - 20) * 20;
            if let Some(r) = t.on_frame_at(i * 50 + 20 + extra, (i * 50) as u32) {
                peak = peak.max(r);
            }
        }
        assert!(peak >= 300, "peak {peak}");
    }

    #[tokio::test]
    async fn fan_out_gates_on_keyframes_and_flags_lagging_watchers() {
        let (presenter_tx, mut presenter_rx) = mpsc::channel(8);
        let gate = Arc::new(KeyframeGate::new(presenter_tx));
        let (slot, mut rx) = WatcherSlot::new(1);
        let target = ForwardTarget {
            watcher_id: 2,
            tx: slot.tx.clone(),
            needs_keyframe: Arc::clone(&slot.needs_keyframe),
        };
        let mk = |kf: bool| VideoForward {
            encoded: Bytes::from_static(b"frame"),
            generation: 1,
            is_keyframe: kf,
            is_audio: false,
            targets: vec![target.clone()],
            gate: Arc::clone(&gate),
            uplink: Arc::new(Mutex::new(UplinkDelayTracker::new())),
            watcher_resyncs: Arc::new(AtomicU16::new(0)),
            presenter_timestamp_ms: 0,
        };

        // New watcher waits for a keyframe.
        assert!(fan_out(&mk(false)));
        assert!(rx.try_recv().is_err());
        assert!(gate.request());
        assert!(matches!(
            presenter_rx.try_recv(),
            Ok(ControlMessage::RequestVideoKeyframe)
        ));
        // Rate limited immediately afterwards.
        assert!(!gate.request());

        // Keyframe passes and opens the gate.
        assert!(!fan_out(&mk(true)));
        // Queue (capacity 1) is full now: next delta overflows and re-arms the gate.
        assert!(fan_out(&mk(false)));
        assert!(slot.needs_keyframe.load(Ordering::Acquire));
        assert!(rx.try_recv().is_ok());
        // Deltas are skipped until the next keyframe.
        assert!(fan_out(&mk(false)));
        assert!(rx.try_recv().is_err());

        // Audio is forwarded while the watcher waits for a keyframe, without re-gating video
        // when the queue overflows.
        let audio = VideoForward {
            is_audio: true,
            ..mk(false)
        };
        assert!(!fan_out(&audio));
        assert!(rx.try_recv().is_ok());
        assert!(!fan_out(&audio));
        assert!(!fan_out(&audio)); // queue full: dropped silently
        assert!(rx.try_recv().is_ok());
        assert!(rx.try_recv().is_err());
    }
}
