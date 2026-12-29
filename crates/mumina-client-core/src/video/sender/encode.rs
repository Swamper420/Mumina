//! The encoder thread of a share: takes the newest picture, encodes it at the quality of the
//! moment and queues it. When the queue is behind, it skips pictures before encoding them, which
//! costs smoothness but never the reference chain.

use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use mumina_protocol::{ChannelId, SessionId, VideoFrame};
use mumina_video::{CapturedFrame, ScreenEncoder, ScreenEncoderConfig, VideoError};
use tokio::sync::mpsc;
use tracing::{debug, warn};

use super::SentFormat;
use super::control::{ShareControl, output_box};
use super::queue::Outgoing;
use super::slot::FrameSlot;
use crate::share::Quality;
use crate::share::pacer::Traffic;
use crate::video::sink::VideoSinkHub;

/// Unusable pictures in a row before the share ends.
const BAD_PICTURES_BEFORE_END: u32 = 30;
/// Minimum spacing between forced IDRs (coalesces bursts of watcher requests).
const MIN_FORCED_IDR_SPACING: Duration = Duration::from_millis(250);
/// How often load and silence are looked at.
const CHECK_EVERY: Duration = Duration::from_millis(250);
/// Pictures may wait this long for the budget before new ones are skipped.
const SHORTEST_QUEUE: Duration = Duration::from_millis(50);

pub(super) struct EncodeJob<'a> {
    pub encoder: ScreenEncoder,
    pub config: ScreenEncoderConfig,
    pub started: Instant,
    pub slot: &'a FrameSlot,
    pub control: &'a ShareControl,
    pub hub: &'a VideoSinkHub,
    pub formats: mpsc::UnboundedSender<SentFormat>,
    pub channel_id: ChannelId,
    pub local_session_id: SessionId,
}

/// Counts pictures that took longer to encode than there is time for one.
#[derive(Default)]
struct Load {
    encoded: u32,
    late: u32,
}

impl Load {
    fn add(&mut self, took: Duration, interval: Duration) {
        self.encoded += 1;
        self.late += u32::from(took > interval);
    }

    fn take_overloaded(&mut self) -> bool {
        let load = std::mem::take(self);
        load.encoded >= 3 && load.late * 2 > load.encoded
    }
}

/// When the next picture may be encoded, so that no more than the wanted number is.
struct Cadence {
    due: Instant,
}

impl Cadence {
    /// Time to wait for the next picture. One that is only a little early goes right away.
    fn wait(&self, now: Instant, interval: Duration) -> Duration {
        let early = self.due.saturating_duration_since(now);
        if early <= interval / 5 {
            Duration::ZERO
        } else {
            early
        }
    }

    fn advance(&mut self, now: Instant, interval: Duration) {
        // On time: keep the beat, so that being early now and late then evens out.
        self.due += interval;
        if self.due < now {
            self.due = now + interval - interval / 5;
        }
    }
}

const fn interval_of(fps: u8) -> Duration {
    let fps = if fps == 0 { 1 } else { fps };
    Duration::from_nanos(1_000_000_000 / fps as u64)
}

impl EncodeJob<'_> {
    pub fn run(mut self) {
        let mut cadence = Cadence {
            due: Instant::now(),
        };
        let mut last_frame: Option<CapturedFrame> = None;
        let mut last_captured: Option<Instant> = None;
        let mut last_idr: Option<Instant> = None;
        let mut last_ts = 0u64;
        let mut failures = 0u32;
        let mut announced: Option<SentFormat> = None;
        let mut applied: Option<(Quality, (u16, u16))> = None;
        let mut load = Load::default();
        let mut checked = Instant::now();
        let control = self.control;

        while !control.stop.load(Ordering::Acquire) {
            let now = Instant::now();
            if now.saturating_duration_since(checked) >= CHECK_EVERY {
                checked = now;
                control.on_encoder(load.take_overloaded(), now);
                control.check_silence(now);
            }
            let Ok(fresh) = self.slot.wait(Duration::from_millis(100)) else {
                break; // Capture ended.
            };
            if self.hub.local_keyframe_wanted.swap(false, Ordering::AcqRel) {
                control.force_keyframe.store(true, Ordering::Release);
            }
            if control.paused.load(Ordering::Acquire) {
                self.slot.take_latest(&mut last_frame);
                thread::sleep(Duration::from_millis(20));
                continue;
            }
            let (quality, kbps) = control.target();
            let interval = interval_of(quality.fps);
            let mut force = control.force_keyframe.load(Ordering::Acquire);
            if force && last_idr.is_some_and(|t| t.elapsed() < MIN_FORCED_IDR_SPACING) {
                force = false; // Coalesce. The flag stays set for a later frame.
            }
            if fresh {
                thread::sleep(cadence.wait(Instant::now(), interval));
                self.slot.take_latest(&mut last_frame);
            } else if !force {
                continue;
            }
            let Some(frame) = last_frame.as_ref() else {
                continue;
            };
            let now = Instant::now();
            if self.behind(kbps, interval, now) {
                // A wanted keyframe comes as soon as there is room again.
                control.frames_skipped.fetch_add(1, Ordering::Relaxed);
                if !fresh {
                    thread::sleep(Duration::from_millis(5));
                }
                cadence.advance(now, interval);
                continue;
            }
            cadence.advance(now, interval);
            if force {
                control.force_keyframe.store(false, Ordering::Release);
                last_idr = Some(now);
            }

            let size = output_box(quality.resolution, frame.width, frame.height);
            if applied != Some((quality, size)) {
                self.encoder.set_format(size.0, size.1, quality.fps);
                applied = Some((quality, size));
            }
            self.encoder.set_bitrate_kbps(kbps);
            // A still picture that is sent again is as new as its keyframe.
            let captured_at = if last_captured == Some(frame.captured_at) {
                now
            } else {
                frame.captured_at
            };
            last_captured = Some(frame.captured_at);
            let ts = captured_at.saturating_duration_since(self.started);
            let ts = (ts.as_micros() as u64).max(last_ts + 1);
            last_ts = ts;

            let frames = match self.encoder.encode(frame, self.channel_id, ts, force) {
                Ok(frames) => {
                    failures = 0;
                    frames
                }
                Err(err) => {
                    // The encoder has tried to recover already. Only pictures may be at fault.
                    failures += match err {
                        VideoError::InvalidFrame(_) => 1,
                        _ => BAD_PICTURES_BEFORE_END,
                    };
                    warn!(error = %err, failures, "screen frame encode failed");
                    if failures >= BAD_PICTURES_BEFORE_END {
                        control.fail(format!("the video encoder failed ({err})"));
                        return;
                    }
                    control.force_keyframe.store(true, Ordering::Release);
                    continue;
                }
            };
            load.add(now.elapsed(), interval);
            control
                .gpu_frames
                .store(self.encoder.gpu_frames_useful(), Ordering::Relaxed);
            control.last_encode_ms_x100.store(
                (self.encoder.last_encode_ms() * 100.0).round() as u32,
                Ordering::Relaxed,
            );
            if frames.iter().any(VideoFrame::is_keyframe) {
                let format = SentFormat::of(&self.encoder, kbps);
                if announced
                    .as_ref()
                    .is_none_or(|old| old.format_rev != format.format_rev)
                    || announced
                        .as_ref()
                        .is_some_and(|old| old.codec_profile != format.codec_profile)
                {
                    control.set_encoder_info(self.encoder.info());
                    let _ = self.formats.send(format.clone());
                    announced = Some(format);
                }
            }
            for mut out in frames {
                out.sender_id = self.local_session_id;
                out.generation = control.generation;
                if control.preview.load(Ordering::Relaxed) {
                    self.hub.push_local(self.local_session_id, out.clone());
                }
                let queued = control.queue.push(Outgoing {
                    frame: out,
                    captured_at,
                    blocked_before: control.blocked(),
                });
                if !queued {
                    return;
                }
            }
        }
        debug!(config = ?self.config, "screen encode thread exiting");
    }

    /// One more picture would have to wait longer than is useful.
    fn behind(&self, kbps: u32, interval: Duration, now: Instant) -> bool {
        let one = u64::from(kbps) * interval.as_micros() as u64 / 8_000;
        let backlog = self.control.queue.backlog(now);
        let wait = self
            .control
            .pacer()
            .wait_for(Traffic::Video, backlog.bytes + one, now);
        wait > SHORTEST_QUEUE.max(interval * 2)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_cadence_thins_out_a_faster_source_evenly() {
        let start = Instant::now();
        for (source_hz, fps, expect) in [
            (144u32, 60u8, 60u32),
            (60, 60, 60),
            (120, 30, 30),
            (144, 120, 120),
        ] {
            let interval = interval_of(fps);
            let mut cadence = Cadence { due: start };
            let mut now = start;
            let mut sent = Vec::new();
            for i in 0..source_hz * 4 {
                // The encoder sleeps, and then takes the newest picture there is.
                let shown = start + Duration::from_secs(1) * i / source_hz;
                if shown < now {
                    continue;
                }
                now = shown + cadence.wait(shown, interval);
                cadence.advance(now, interval);
                sent.push(now);
            }
            let rate = sent.len() as u32 / 4;
            assert!(
                rate.abs_diff(expect) <= expect / 20,
                "{source_hz} -> {fps}: {rate}"
            );
            let longest = sent.windows(2).map(|w| w[1] - w[0]).max().unwrap();
            assert!(
                longest <= interval * 3 / 2,
                "{source_hz} -> {fps}: {longest:?}"
            );
        }
    }

    #[test]
    fn only_a_majority_of_late_pictures_is_overload() {
        let interval = interval_of(60);
        let mut load = Load::default();
        for i in 0..15 {
            load.add(interval * if i % 5 == 0 { 3 } else { 1 } / 2, interval);
        }
        assert!(!load.take_overloaded());
        for _ in 0..8 {
            load.add(interval * 2, interval);
        }
        assert!(load.take_overloaded());
        assert!(!load.take_overloaded(), "counts start again");
    }
}
