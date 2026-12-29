//! Local screen-share pipeline: capture thread -> latest-frame slot -> encode thread (paced,
//! adaptive bitrate) -> async QUIC writer (restartable on uplink congestion).

use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use mumina_audio::ShareAudioCapture;
use mumina_protocol::{ChannelId, SessionId, VideoFrame};
use mumina_video::{
    CapturedFrame, EncoderInfo, ScreenCapturer, ScreenEncoder, ScreenEncoderConfig,
};
use tokio::sync::{Notify, mpsc};
use tracing::{debug, warn};

use super::share_audio_tx::{AUDIO_QUEUE_PACKETS, AudioTxParams, spawn_share_audio};
use super::sink::VideoSinkHub;
use crate::ClientError;
use crate::session::{ClientSession, VideoTrackSender};

/// Frames queued between the encoder thread and the QUIC writer before dropping.
const WRITER_QUEUE_FRAMES: usize = 6;
/// Consecutive encode failures before the share ends.
const ENCODE_FAILURES_BEFORE_END: u32 = 5;
/// Minimum spacing between forced IDRs (coalesces bursts of watcher requests).
const MIN_FORCED_IDR_SPACING: Duration = Duration::from_millis(250);

/// At most three pixel buffers circulate: capture, pending and last encoded.
/// The encoder keeps its last frame until replacement so static shares can send IDRs.
#[derive(Default)]
struct SlotState {
    pending: Option<CapturedFrame>,
    spare: Vec<u8>,
    closed: bool,
}

#[derive(Default)]
struct FrameSlot {
    state: Mutex<SlotState>,
    ready: Condvar,
}

impl FrameSlot {
    /// Return the superseded capture or the buffer released by the encoder.
    fn put(&self, frame: CapturedFrame) -> Vec<u8> {
        let Ok(mut state) = self.state.lock() else {
            return Vec::new();
        };
        let replaced = state.pending.replace(frame);
        self.ready.notify_one();
        replaced.map_or_else(|| std::mem::take(&mut state.spare), |old| old.data)
    }

    fn close(&self) {
        if let Ok(mut state) = self.state.lock() {
            state.closed = true;
            self.ready.notify_all();
        }
    }

    /// Leave the frame in the slot during pacing so capture can recycle it immediately.
    fn wait(&self, timeout: Duration) -> Result<bool, ()> {
        let guard = self.state.lock().map_err(|_| ())?;
        let (state, _) = self
            .ready
            .wait_timeout_while(guard, timeout, |state| {
                state.pending.is_none() && !state.closed
            })
            .map_err(|_| ())?;
        if state.closed && state.pending.is_none() {
            return Err(());
        }
        Ok(state.pending.is_some())
    }

    fn take_latest(&self, last: &mut Option<CapturedFrame>) {
        let Ok(mut state) = self.state.lock() else {
            return;
        };
        let Some(next) = state.pending.take() else {
            return;
        };
        if let Some(previous) = last.replace(next) {
            state.spare = previous.data;
        }
    }
}

/// Delay-based adaptive bitrate controller driven by server uplink reports.
#[derive(Debug, Clone)]
pub struct AbrController {
    pub enabled: bool,
    pub max_kbps: u32,
    pub min_kbps: u32,
    pub target_kbps: u32,
    last_decrease: Option<Instant>,
    last_increase: Option<Instant>,
    last_restart: Option<Instant>,
}

/// What the pipeline should do after an uplink report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AbrDecision {
    pub target_kbps: u32,
    /// Encode at reduced frame rate until the queue drains.
    pub congested: bool,
    /// Drop the buffered uplink stream and restart at a keyframe.
    pub restart_uplink: bool,
}

impl AbrController {
    #[must_use]
    pub fn new(max_kbps: u32, enabled: bool) -> Self {
        let max_kbps = max_kbps.max(500);
        Self {
            enabled,
            max_kbps,
            min_kbps: (max_kbps / 8).clamp(400, 2_000),
            target_kbps: max_kbps,
            last_decrease: None,
            last_increase: None,
            last_restart: None,
        }
    }

    fn decrease(&mut self, factor: f32, now: Instant, spacing: Duration) {
        if self.last_decrease.is_some_and(|t| now - t < spacing) {
            return;
        }
        self.target_kbps = ((self.target_kbps as f32 * factor) as u32).max(self.min_kbps);
        self.last_decrease = Some(now);
    }

    pub fn on_report(&mut self, queue_delay_ms: u32, now: Instant) -> AbrDecision {
        let mut restart = false;
        if self.enabled {
            if queue_delay_ms > 1_200 {
                if self
                    .last_restart
                    .is_none_or(|t| now - t > Duration::from_secs(3))
                {
                    restart = true;
                    self.last_restart = Some(now);
                }
                self.decrease(0.5, now, Duration::from_millis(500));
            } else if queue_delay_ms > 300 {
                self.decrease(0.7, now, Duration::from_millis(700));
            } else if queue_delay_ms > 120 {
                self.decrease(0.88, now, Duration::from_millis(1_000));
            } else if queue_delay_ms < 60
                && self
                    .last_decrease
                    .is_none_or(|t| now - t > Duration::from_secs(4))
                && self
                    .last_increase
                    .is_none_or(|t| now - t > Duration::from_secs(1))
                && self.target_kbps < self.max_kbps
            {
                self.target_kbps =
                    ((self.target_kbps as f32 * 1.08) as u32 + 50).min(self.max_kbps);
                self.last_increase = Some(now);
            }
        } else if queue_delay_ms > 2_000
            && self
                .last_restart
                .is_none_or(|t| now - t > Duration::from_secs(3))
        {
            // Even without ABR, never let latency grow unbounded.
            restart = true;
            self.last_restart = Some(now);
        }
        AbrDecision {
            target_kbps: self.target_kbps,
            congested: self.enabled && queue_delay_ms > 300,
            restart_uplink: restart,
        }
    }

    /// Local writer queue overflowed: the uplink can't keep up.
    pub fn on_local_drop(&mut self, now: Instant) -> u32 {
        if self.enabled {
            self.decrease(0.75, now, Duration::from_millis(700));
        }
        self.target_kbps
    }
}

/// Shared control/telemetry block between the controller, encode thread, and writer task.
pub struct ShareControl {
    pub stop: AtomicBool,
    pub force_keyframe: AtomicBool,
    pub preview: AtomicBool,
    pub congested: AtomicBool,
    pub target_kbps: AtomicU32,
    pub last_encode_ms_x100: AtomicU32,
    pub frames_sent: AtomicU64,
    pub frames_dropped: AtomicU64,
    pub audio_packets_sent: AtomicU64,
    pub audio_packets_dropped: AtomicU64,
    pub restart_uplink: Notify,
    pub abr: Mutex<AbrController>,
    pub encoder_info: Mutex<EncoderInfo>,
    /// Why the pipeline ended on its own.
    pub failure: Mutex<Option<String>>,
}

impl ShareControl {
    pub fn on_uplink_report(&self, queue_delay_ms: u32) {
        let Ok(mut abr) = self.abr.lock() else {
            return;
        };
        let decision = abr.on_report(queue_delay_ms, Instant::now());
        drop(abr);
        self.target_kbps
            .store(decision.target_kbps, Ordering::Relaxed);
        self.congested.store(decision.congested, Ordering::Relaxed);
        if decision.restart_uplink {
            warn!(
                queue_delay_ms,
                "screen share uplink congested; restarting video stream"
            );
            self.restart_uplink.notify_one();
        }
    }

    fn on_local_drop(&self) {
        self.frames_dropped.fetch_add(1, Ordering::Relaxed);
        self.force_keyframe.store(true, Ordering::Release);
        if let Ok(mut abr) = self.abr.lock() {
            let target = abr.on_local_drop(Instant::now());
            self.target_kbps.store(target, Ordering::Relaxed);
        }
    }

    #[must_use]
    pub fn encoder_info(&self) -> Option<EncoderInfo> {
        self.encoder_info.lock().ok().map(|g| g.clone())
    }
}

/// Everything needed to run one local share.
pub struct SharePipelineParams {
    pub capturer: Box<dyn ScreenCapturer>,
    pub encoder: ScreenEncoder,
    pub encoder_config: ScreenEncoderConfig,
    pub channel_id: ChannelId,
    pub local_session_id: SessionId,
    pub session: Arc<ClientSession>,
    pub generation: u32,
    pub video_sender: VideoTrackSender,
    pub hub: Arc<VideoSinkHub>,
    /// Screen-share sound. Travels on a stream of its own, so pictures never hold it up.
    pub audio: Option<Box<dyn ShareAudioCapture>>,
}

/// The format of the frames from now on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentFormat {
    pub format_rev: u16,
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    pub codec_profile: Option<String>,
}

impl SentFormat {
    fn of(encoder: &ScreenEncoder) -> Self {
        let (width, height, fps) = encoder.format();
        Self {
            format_rev: encoder.format_rev(),
            width,
            height,
            fps,
            codec_profile: encoder.codec_profile().map(str::to_string),
        }
    }
}

/// Running pipeline handles. Dropping does not stop it; call `shutdown`.
pub struct SharePipeline {
    pub control: Arc<ShareControl>,
    /// Format changes to announce.
    pub format_rx: Option<mpsc::UnboundedReceiver<SentFormat>>,
    /// Resolves when the writer ends on its own (capture ended / connection lost).
    pub ended_rx: Option<tokio::sync::oneshot::Receiver<()>>,
    writer_task: tokio::task::JoinHandle<()>,
    audio_task: Option<tokio::task::JoinHandle<()>>,
}

impl SharePipeline {
    pub fn shutdown(&mut self) {
        self.control.stop.store(true, Ordering::Release);
        self.control.restart_uplink.notify_one();
        self.writer_task.abort();
        if let Some(task) = &self.audio_task {
            task.abort();
        }
    }
}

pub fn spawn_share_pipeline(params: SharePipelineParams) -> Result<SharePipeline, ClientError> {
    let SharePipelineParams {
        mut capturer,
        encoder,
        encoder_config,
        channel_id,
        local_session_id,
        generation,
        session,
        video_sender,
        hub,
        audio,
    } = params;

    let info = encoder.info();
    let initial_kbps = encoder_config.bitrate_kbps;
    let control = Arc::new(ShareControl {
        stop: AtomicBool::new(false),
        force_keyframe: AtomicBool::new(true),
        preview: AtomicBool::new(false),
        congested: AtomicBool::new(false),
        target_kbps: AtomicU32::new(initial_kbps),
        last_encode_ms_x100: AtomicU32::new(0),
        frames_sent: AtomicU64::new(0),
        frames_dropped: AtomicU64::new(0),
        audio_packets_sent: AtomicU64::new(0),
        audio_packets_dropped: AtomicU64::new(0),
        restart_uplink: Notify::new(),
        abr: Mutex::new(AbrController::new(initial_kbps, true)),
        encoder_info: Mutex::new(info),
        failure: Mutex::new(None),
    });

    let slot = Arc::new(FrameSlot::default());
    let (frame_tx, frame_rx) = mpsc::channel::<VideoFrame>(WRITER_QUEUE_FRAMES);
    // One timestamp clock for pictures and sound.
    let started = Instant::now();
    let audio_task = match audio {
        Some(capture) => {
            let (audio_tx, audio_rx) = mpsc::channel::<VideoFrame>(AUDIO_QUEUE_PACKETS);
            spawn_share_audio(AudioTxParams {
                capture,
                tx: audio_tx,
                control: Arc::clone(&control),
                started,
                channel_id,
                local_session_id,
                generation,
            })
            .map_err(|e| {
                ClientError::InvalidInput(format!("failed to spawn share audio thread: {e}"))
            })?;
            Some(tokio::spawn(audio_writer_loop(
                audio_rx,
                Arc::clone(&control),
                Arc::clone(&session),
            )))
        }
        None => None,
    };
    let (format_tx, format_rx) = mpsc::unbounded_channel::<SentFormat>();
    let (ended_tx, ended_rx) = tokio::sync::oneshot::channel::<()>();

    // --- Capture thread ---
    let cap_slot = Arc::clone(&slot);
    let cap_control = Arc::clone(&control);
    thread::Builder::new()
        .name("mumina-screen-cap".to_string())
        .spawn(move || {
            let mut storage = Vec::new();
            while !cap_control.stop.load(Ordering::Acquire) {
                match capturer.next_frame_reusing(Duration::from_millis(250), &mut storage) {
                    Ok(Some(frame)) => storage = cap_slot.put(frame),
                    Ok(None) => {}
                    Err(err) => {
                        if !cap_control.stop.load(Ordering::Acquire) {
                            warn!(error = %err, "screen capture ended");
                        }
                        break;
                    }
                }
            }
            cap_slot.close();
            // Dropping the capturer here tears down portal sessions / GPU duplication handles.
        })
        .map_err(|e| ClientError::InvalidInput(format!("failed to spawn capture thread: {e}")))?;

    // --- Encode thread ---
    let enc_slot = Arc::clone(&slot);
    let enc_control = Arc::clone(&control);
    let enc_hub = Arc::clone(&hub);
    thread::Builder::new()
        .name("mumina-screen-enc".to_string())
        .spawn(move || {
            encode_loop(
                encoder,
                started,
                &encoder_config,
                &enc_slot,
                &enc_control,
                &enc_hub,
                &frame_tx,
                &format_tx,
                channel_id,
                local_session_id,
                generation,
            );
        })
        .map_err(|e| ClientError::InvalidInput(format!("failed to spawn encode thread: {e}")))?;

    // --- Async QUIC writer ---
    let w_control = Arc::clone(&control);
    let writer_task = tokio::spawn(async move {
        writer_loop(video_sender, frame_rx, &w_control, &session).await;
        let _ = ended_tx.send(());
    });

    Ok(SharePipeline {
        control,
        format_rx: Some(format_rx),
        ended_rx: Some(ended_rx),
        writer_task,
        audio_task,
    })
}

#[allow(clippy::too_many_arguments)]
fn encode_loop(
    mut encoder: ScreenEncoder,
    started: Instant,
    encoder_config: &ScreenEncoderConfig,
    slot: &FrameSlot,
    control: &ShareControl,
    hub: &VideoSinkHub,
    frame_tx: &mpsc::Sender<VideoFrame>,
    format_tx: &mpsc::UnboundedSender<SentFormat>,
    channel_id: ChannelId,
    local_session_id: SessionId,
    generation: u32,
) {
    let fps = u32::from(encoder_config.fps.clamp(1, 240));
    let interval = Duration::from_nanos(1_000_000_000 / u64::from(fps));
    let mut next_due = Instant::now();
    let mut last_frame: Option<CapturedFrame> = None;
    let mut last_idr: Option<Instant> = None;
    let mut consecutive_failures = 0u32;
    let mut congestion_skip = false;
    let mut announced: Option<SentFormat> = None;

    while !control.stop.load(Ordering::Acquire) {
        let fresh = match slot.wait(Duration::from_millis(100)) {
            Ok(f) => f,
            Err(()) => break, // capture ended
        };
        if hub.local_keyframe_wanted.swap(false, Ordering::AcqRel) {
            control.force_keyframe.store(true, Ordering::Release);
        }
        let mut force = control.force_keyframe.load(Ordering::Acquire);
        if force && last_idr.is_some_and(|t| t.elapsed() < MIN_FORCED_IDR_SPACING) {
            force = false; // coalesce; the flag stays set for a later frame
        }

        if fresh {
            let now = Instant::now();
            if now < next_due && !force {
                thread::sleep(next_due - now);
            }
            slot.take_latest(&mut last_frame);
        } else if !force {
            continue;
        }
        let Some(frame) = last_frame.as_ref() else {
            continue;
        };
        let now = Instant::now();
        next_due = (next_due + interval).max(now);

        if control.congested.load(Ordering::Relaxed) && !force {
            congestion_skip = !congestion_skip;
            if congestion_skip {
                continue; // halve the frame rate while the uplink drains
            }
        }
        if force {
            control.force_keyframe.store(false, Ordering::Release);
            last_idr = Some(now);
        }

        encoder.set_bitrate_kbps(control.target_kbps.load(Ordering::Relaxed));
        let ts = frame
            .captured_at
            .saturating_duration_since(started)
            .as_micros() as u64;
        let frames = match encoder.encode(frame, channel_id, ts, force) {
            Ok(frames) => {
                consecutive_failures = 0;
                frames
            }
            Err(err) => {
                consecutive_failures += 1;
                warn!(error = %err, consecutive_failures, "screen frame encode failed");
                if consecutive_failures >= ENCODE_FAILURES_BEFORE_END {
                    if let Ok(mut failure) = control.failure.lock() {
                        *failure = Some(format!("the video encoder failed ({err})"));
                    }
                    return;
                }
                control.force_keyframe.store(true, Ordering::Release);
                continue;
            }
        };
        control.last_encode_ms_x100.store(
            (encoder.last_encode_ms() * 100.0).round() as u32,
            Ordering::Relaxed,
        );

        if frames.iter().any(VideoFrame::is_keyframe) {
            let format = SentFormat::of(&encoder);
            if announced.as_ref() != Some(&format) {
                let _ = format_tx.send(format.clone());
                announced = Some(format);
            }
        }
        for mut out in frames {
            out.sender_id = local_session_id;
            out.generation = generation;
            if control.preview.load(Ordering::Relaxed) {
                hub.push_local(local_session_id, out.clone());
            }
            match frame_tx.try_send(out) {
                Ok(()) => {}
                Err(mpsc::error::TrySendError::Full(_)) => control.on_local_drop(),
                Err(mpsc::error::TrySendError::Closed(_)) => return,
            }
        }
    }
    debug!("screen encode thread exiting");
}

async fn writer_loop(
    mut sender: VideoTrackSender,
    mut frame_rx: mpsc::Receiver<VideoFrame>,
    control: &ShareControl,
    session: &ClientSession,
) {
    loop {
        let frame = tokio::select! {
            biased;
            () = control.restart_uplink.notified() => None,
            maybe = frame_rx.recv() => match maybe {
                Some(frame) => Some(frame),
                None => break,
            },
        };
        let restart = match frame {
            None => true,
            Some(frame) => tokio::select! {
                res = sender.send_frame(&frame) => {
                    if let Err(err) = &res {
                        debug!(error = %err, "video track write failed");
                    } else {
                        control.frames_sent.fetch_add(1, Ordering::Relaxed);
                    }
                    res.is_err()
                }
                () = control.restart_uplink.notified() => true,
            },
        };
        if control.stop.load(Ordering::Acquire) {
            break;
        }
        if restart {
            let replacement = match session.open_video_track_sender().await {
                Ok(s) => s,
                Err(err) => {
                    warn!(error = %err, "could not reopen screen share uplink stream");
                    return;
                }
            };
            let old = std::mem::replace(&mut sender, replacement);
            old.reset_for_restart();
            // Everything queued predates the restart: discard and start at a fresh IDR.
            while frame_rx.try_recv().is_ok() {}
            control.force_keyframe.store(true, Ordering::Release);
        }
    }
    if !control.stop.load(Ordering::Acquire) {
        debug!("screen share pipeline ended without stop request");
    }
    sender.finish();
}

/// Send the sound on its own stream. Trouble here never touches the picture.
async fn audio_writer_loop(
    mut rx: mpsc::Receiver<VideoFrame>,
    control: Arc<ShareControl>,
    session: Arc<ClientSession>,
) {
    let mut sender: Option<VideoTrackSender> = None;
    while let Some(packet) = rx.recv().await {
        if sender.is_none() {
            match session.open_share_audio_sender().await {
                Ok(opened) => sender = Some(opened),
                Err(err) => {
                    warn!(error = %err, "could not open the share sound stream");
                    return;
                }
            }
        }
        let Some(open) = sender.as_mut() else {
            continue;
        };
        if let Err(err) = open.send_frame(&packet).await {
            debug!(error = %err, "share sound write failed");
            sender = None;
        } else {
            control.audio_packets_sent.fetch_add(1, Ordering::Relaxed);
        }
    }
    if let Some(sender) = sender {
        sender.finish();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn abr_backs_off_on_delay_and_recovers_slowly() {
        let t0 = Instant::now();
        let mut abr = AbrController::new(8_000, true);
        let d = abr.on_report(400, t0);
        assert!(d.congested);
        assert_eq!(d.target_kbps, 5_600);
        // Rate-limited: an immediate second report doesn't cut again.
        assert_eq!(
            abr.on_report(400, t0 + Duration::from_millis(100))
                .target_kbps,
            5_600
        );
        // Severe delay restarts the uplink and halves the rate.
        let d = abr.on_report(1_500, t0 + Duration::from_secs(1));
        assert!(d.restart_uplink);
        assert_eq!(d.target_kbps, 2_800);
        // No increase within 4 s of the last decrease.
        assert_eq!(
            abr.on_report(10, t0 + Duration::from_secs(3)).target_kbps,
            2_800
        );
        let d = abr.on_report(10, t0 + Duration::from_secs(6));
        assert!(d.target_kbps > 2_800 && !d.congested);
        // Never below the floor, never above the ceiling.
        for i in 0..50 {
            abr.on_report(5_000, t0 + Duration::from_secs(10 + i));
        }
        assert_eq!(abr.target_kbps, abr.min_kbps);
        for i in 0..400 {
            abr.on_report(0, t0 + Duration::from_secs(100 + i * 2));
        }
        assert_eq!(abr.target_kbps, 8_000);
    }

    #[test]
    fn frame_slot_keeps_only_newest_and_reports_close() {
        let slot = FrameSlot::default();
        let mk = |w: u32| {
            CapturedFrame::cpu(
                w,
                2,
                (w * 3) as usize,
                mumina_video::PixelFormat::Rgb24,
                vec![0; (w * 6) as usize],
            )
        };
        let mut last = None;
        let first = mk(2);
        let first_ptr = first.data.as_ptr();
        assert!(slot.put(first).is_empty());
        assert_eq!(slot.wait(Duration::ZERO), Ok(true));
        let second = mk(4);
        let second_ptr = second.data.as_ptr();
        let superseded = slot.put(second);
        assert_eq!(superseded.as_ptr(), first_ptr);
        slot.take_latest(&mut last);
        assert_eq!(slot.wait(Duration::ZERO), Ok(false));
        assert_eq!(last.as_ref().expect("static frame").width, 4);
        assert!(slot.put(mk(6)).is_empty());
        slot.take_latest(&mut last);
        let released = slot.put(mk(8));
        assert_eq!(released.as_ptr(), second_ptr);
        slot.close();
        assert_eq!(slot.wait(Duration::ZERO), Ok(true));
        slot.take_latest(&mut last);
        assert_eq!(last.expect("last pending frame").width, 8);
        assert!(slot.wait(Duration::ZERO).is_err());
    }
}
