//! State that the threads and tasks of one share have in common: the budget, the current quality,
//! the queue to the network, and counters for the UI.

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mumina_video::EncoderInfo;
use tokio::sync::Notify;
use tracing::{info, warn};

use super::own_delay::OwnDelay;
use super::queue::SendQueue;
use crate::share::adapt::{Adaptation, LinkSample, Orders};
use crate::share::pacer::Pacer;
use crate::share::quality::{Quality, SOUND_RESERVE_BPS, video_bps_within};
use crate::share::{ReducedBy, Resolution};

/// Nothing heard from the server for this long, although video is on its way.
const SILENCE: Duration = Duration::from_millis(1_000);
/// Delivery is averaged over this.
const DELIVERY_WINDOW: Duration = Duration::from_millis(1_000);

/// What a share may use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShareBudget {
    pub quality: Quality,
    /// All bytes of the share: video, sound and headers.
    pub cap_bps: u64,
}

impl ShareBudget {
    /// Bitrate of the video at the start.
    #[must_use]
    pub fn video_kbps(&self, sound: bool) -> u32 {
        let bps = video_bps_within(self.cap_bps, sound);
        let wanted = self.quality.video_bps().unwrap_or(bps);
        u32::try_from(bps.min(wanted) / 1_000).unwrap_or(u32::MAX)
    }
}

/// Benchmarks compare bitrates with `MUMINA_SHARE_VIDEO_KBPS`. It is not a setting: nothing shows
/// or stores it, and the budget still limits it.
fn bitrate_override() -> Option<u64> {
    let kbps: u64 = std::env::var("MUMINA_SHARE_VIDEO_KBPS")
        .ok()?
        .parse()
        .ok()?;
    warn!(kbps, "screen share bitrate is overridden for a benchmark");
    Some(kbps * 1_000)
}

/// The cumulative byte count of the server, as a rate.
#[derive(Default)]
struct Delivery {
    seen: VecDeque<(Instant, u64)>,
}

impl Delivery {
    fn on_total(&mut self, total: u64, now: Instant) -> Option<u64> {
        if self.seen.back().is_some_and(|&(_, last)| total < last) {
            self.seen.clear();
        }
        self.seen.push_back((now, total));
        while self.seen.len() > 2
            && self
                .seen
                .get(1)
                .is_some_and(|&(at, _)| now - at >= DELIVERY_WINDOW)
        {
            self.seen.pop_front();
        }
        let &(from, before) = self.seen.front()?;
        let over = now - from;
        (over >= Duration::from_millis(200))
            .then(|| ((total - before) as f64 * 8.0 / over.as_secs_f64()) as u64)
    }
}

pub struct ShareControl {
    pub generation: u32,
    pub stop: AtomicBool,
    pub force_keyframe: AtomicBool,
    pub preview: AtomicBool,
    /// Nothing may leave until the network is known again.
    pub paused: AtomicBool,
    /// The encoder takes pictures straight from the graphics card.
    pub gpu_frames: AtomicBool,
    pub last_encode_ms_x100: AtomicU32,
    pub frames_sent: AtomicU64,
    /// Pictures not encoded because the ones before were still waiting.
    pub frames_skipped: AtomicU64,
    /// Encoded pictures that were too late to send.
    pub frames_dropped: AtomicU64,
    pub audio_packets_sent: AtomicU64,
    pub audio_packets_dropped: AtomicU64,
    pub(super) restart_uplink: Notify,
    pub(super) queue: SendQueue,
    pacer: Mutex<Pacer>,
    adapt: Mutex<Adaptation>,
    delivery: Mutex<Delivery>,
    own_delay: Mutex<OwnDelay>,
    /// Time that the connection held up writes.
    blocked_us: AtomicU64,
    /// Last report, and what had been sent by then.
    heard: Mutex<(Instant, u64)>,
    video_bytes: AtomicU64,
    fixed_video_bps: Option<u64>,
    sound: bool,
    encoder_info: Mutex<EncoderInfo>,
    failure: Mutex<Option<String>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ShareControl {
    pub(super) fn new(
        generation: u32,
        budget: ShareBudget,
        sound: bool,
        encoder_info: EncoderInfo,
    ) -> Self {
        let now = Instant::now();
        let reserve = if sound { SOUND_RESERVE_BPS } else { 0 };
        Self {
            generation,
            stop: AtomicBool::new(false),
            force_keyframe: AtomicBool::new(true),
            preview: AtomicBool::new(false),
            paused: AtomicBool::new(false),
            gpu_frames: AtomicBool::new(true),
            last_encode_ms_x100: AtomicU32::new(0),
            frames_sent: AtomicU64::new(0),
            frames_skipped: AtomicU64::new(0),
            frames_dropped: AtomicU64::new(0),
            audio_packets_sent: AtomicU64::new(0),
            audio_packets_dropped: AtomicU64::new(0),
            restart_uplink: Notify::new(),
            queue: SendQueue::default(),
            pacer: Mutex::new(Pacer::new(budget.cap_bps, reserve, now)),
            adapt: Mutex::new(Adaptation::new(budget.quality, sound, budget.cap_bps)),
            delivery: Mutex::default(),
            own_delay: Mutex::default(),
            blocked_us: AtomicU64::new(0),
            heard: Mutex::new((now, 0)),
            video_bytes: AtomicU64::new(0),
            fixed_video_bps: bitrate_override()
                .map(|bps| bps.min(video_bps_within(budget.cap_bps, sound))),
            sound,
            encoder_info: Mutex::new(encoder_info),
            failure: Mutex::new(None),
        }
    }

    pub(super) fn pacer(&self) -> MutexGuard<'_, Pacer> {
        lock(&self.pacer)
    }

    /// What to encode from now on.
    #[must_use]
    pub fn target(&self) -> (Quality, u32) {
        let adapt = lock(&self.adapt);
        let bps = self.fixed_video_bps.unwrap_or_else(|| adapt.video_bps());
        (
            adapt.quality(),
            u32::try_from(bps / 1_000).unwrap_or(u32::MAX),
        )
    }

    #[must_use]
    pub fn selected(&self) -> Quality {
        lock(&self.adapt).selected()
    }

    #[must_use]
    pub fn reduced(&self) -> Option<ReducedBy> {
        lock(&self.adapt).reduced()
    }

    #[must_use]
    pub fn encoder_info(&self) -> EncoderInfo {
        lock(&self.encoder_info).clone()
    }

    pub(super) fn set_encoder_info(&self, info: EncoderInfo) {
        *lock(&self.encoder_info) = info;
    }

    /// End the share and say why. The first reason counts.
    pub fn fail(&self, reason: impl Into<String>) {
        lock(&self.failure).get_or_insert_with(|| reason.into());
        self.end();
    }

    #[must_use]
    pub fn take_failure(&self) -> Option<String> {
        lock(&self.failure).take()
    }

    pub fn end(&self) {
        self.stop.store(true, Ordering::Release);
        self.queue.close();
        self.restart_uplink.notify_one();
    }

    pub(super) fn wrote_video(&self, bytes: u64) {
        self.video_bytes.fetch_add(bytes, Ordering::Relaxed);
        self.queue.wrote(bytes);
    }

    pub(super) fn blocked(&self) -> Duration {
        Duration::from_micros(self.blocked_us.load(Ordering::Relaxed))
    }

    pub(super) fn was_blocked(&self, time: Duration) {
        let us = u64::try_from(time.as_micros()).unwrap_or(u64::MAX);
        self.blocked_us.fetch_add(us, Ordering::Relaxed);
    }

    /// All of the picture is with the transport.
    pub(super) fn picture_left(&self, captured_at: Instant, blocked_before: Duration) {
        let now = Instant::now();
        let blocked = self.blocked().saturating_sub(blocked_before);
        let waited = now.saturating_duration_since(captured_at);
        lock(&self.own_delay).on_picture(waited.saturating_sub(blocked), now);
    }

    /// The server's view of our upload.
    pub fn on_uplink_report(&self, generation: u32, queue_delay_ms: u32, delivered_bytes: u64) {
        if generation != self.generation {
            return;
        }
        let now = Instant::now();
        *lock(&self.heard) = (now, self.video_bytes.load(Ordering::Relaxed));
        let delivered_bps = lock(&self.delivery).on_total(delivered_bytes, now);
        self.on_link(
            LinkSample {
                delay_ms: queue_delay_ms.saturating_sub(lock(&self.own_delay).added_ms()),
                delivered_bps,
            },
            now,
        );
    }

    /// Called every quarter of a second: nothing arrives at all, so nobody reports it.
    pub(super) fn check_silence(&self, now: Instant) {
        let (heard_at, sent_then) = *lock(&self.heard);
        let silent = now.saturating_duration_since(heard_at);
        let under_way = self.video_bytes.load(Ordering::Relaxed) > sent_then;
        let backlog = self.queue.backlog(now).age;
        if silent < SILENCE {
            return;
        }
        if !under_way && backlog < SILENCE {
            // A still picture. There is nothing to report.
            *lock(&self.heard) = (now, sent_then);
            return;
        }
        self.on_link(
            LinkSample {
                delay_ms: u32::try_from(silent.max(backlog).as_millis()).unwrap_or(u32::MAX),
                delivered_bps: None,
            },
            now,
        );
    }

    fn on_link(&self, sample: LinkSample, now: Instant) {
        let orders = self.adapt(|adapt| adapt.on_link(sample, now));
        self.follow(orders);
    }

    pub(super) fn on_encoder(&self, overloaded: bool, now: Instant) {
        let orders = self.adapt(|adapt| adapt.on_encoder(overloaded, now));
        self.follow(orders);
    }

    /// Another budget, e.g. on another network.
    pub fn set_cap(&self, cap_bps: u64) {
        let now = Instant::now();
        let reserve = if self.sound { SOUND_RESERVE_BPS } else { 0 };
        self.pacer().set_cap(cap_bps, reserve, now);
        self.adapt(|adapt| adapt.set_cap(cap_bps, now));
    }

    fn adapt<T>(&self, change: impl FnOnce(&mut Adaptation) -> T) -> T {
        let mut adapt = lock(&self.adapt);
        let before = adapt.quality();
        let out = change(&mut adapt);
        let after = adapt.quality();
        if before != after {
            info!(
                from = %before.label(),
                to = %after.label(),
                budget_kbps = adapt.budget_bps() / 1_000,
                step = ?adapt.last_step,
                "screen share quality changed"
            );
        }
        out
    }

    fn follow(&self, orders: Orders) {
        if orders.reset {
            warn!("screen share upload is stuck, restarting its stream");
            self.restart_uplink.notify_one();
        }
        if let Some(why) = orders.give_up {
            self.fail(match why {
                ReducedBy::Network => {
                    "the connection is too slow now. Test it again to see what works"
                }
                ReducedBy::Encoder => "this computer cannot encode the picture fast enough",
            });
        }
    }

    /// An encoded picture could not be sent in time. The next one has to be a keyframe.
    pub(super) fn on_late_picture(&self, lost: u64) {
        self.frames_dropped.fetch_add(lost, Ordering::Relaxed);
        self.force_keyframe.store(true, Ordering::Release);
    }
}

/// The box for `resolution` around a picture of `width` x `height`: portrait pictures get a
/// portrait one.
#[must_use]
pub fn output_box(resolution: Resolution, width: u32, height: u32) -> (u16, u16) {
    let (w, h) = resolution.size();
    if height > width { (h, w) } else { (w, h) }
}

#[cfg(test)]
mod tests {
    use mumina_protocol::VideoCodec;

    use super::*;

    fn control() -> ShareControl {
        ShareControl::new(
            7,
            ShareBudget {
                quality: Quality::new(Resolution::P1080, 60),
                cap_bps: 9_000_000,
            },
            true,
            EncoderInfo {
                codec: VideoCodec::H264,
                encoder_name: "test".into(),
                hardware: false,
            },
        )
    }

    #[test]
    fn reports_of_another_share_are_ignored() {
        let control = control();
        for i in 0..20 {
            control.on_uplink_report(6, 900, i * 1_000);
        }
        assert_eq!(
            control.target(),
            (Quality::new(Resolution::P1080, 60), 8_000)
        );
        for i in 0..2 {
            control.on_uplink_report(7, 100, i * 1_000);
        }
        assert!(control.target().1 < 8_000);
    }

    #[test]
    fn delivery_is_a_rate_over_the_last_second() {
        let mut delivery = Delivery::default();
        let start = Instant::now();
        let mut last = None;
        for i in 0..=20u64 {
            let at = start + Duration::from_millis(250 * i);
            // 8 Mbit/s, then half of it.
            let total = if i <= 10 {
                i * 250_000
            } else {
                2_500_000 + (i - 10) * 125_000
            };
            last = delivery.on_total(total, at);
            if i == 10 {
                assert_eq!(last, Some(8_000_000));
            }
        }
        assert_eq!(last, Some(4_000_000));
        assert_eq!(delivery.on_total(10, start + Duration::from_secs(6)), None);
    }

    #[test]
    fn silence_counts_only_while_video_is_on_its_way() {
        let control = control();
        let start = Instant::now();
        for i in 1..40 {
            control.check_silence(start + Duration::from_millis(250 * i));
        }
        assert_eq!(control.target().1, 8_000, "a still picture");
        control.wrote_video(50_000);
        for i in 40..60 {
            control.check_silence(start + Duration::from_millis(250 * i));
        }
        assert!(control.target().1 < 8_000);
    }

    #[test]
    fn the_first_reason_for_the_end_is_kept() {
        let control = control();
        control.fail("one");
        control.fail("two");
        assert_eq!(control.take_failure().as_deref(), Some("one"));
        assert!(control.stop.load(Ordering::Acquire));
    }
}
