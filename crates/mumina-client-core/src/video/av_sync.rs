//! Keeps the sound of a share in step with its pictures. Both carry the presenter's clock. What
//! is compared is how long after its timestamp each of them is shown or heard here.

use std::sync::OnceLock;
use std::sync::atomic::{AtomicI32, AtomicI64, Ordering};
use std::time::Instant;

/// Pictures say nothing about the present when the last one is this old (a still screen).
const STALE_US: i64 = 1_500_000;
/// Smaller differences are neither noticeable nor worth a gap.
const TOLERATED_MS: f32 = 45.0;
/// Packets (40 ms each) that a difference is averaged over.
const SMOOTHING: f32 = 10.0;
const NONE: i64 = i64::MIN;

fn now_us() -> i64 {
    static START: OnceLock<Instant> = OnceLock::new();
    let start = *START.get_or_init(Instant::now);
    i64::try_from(start.elapsed().as_micros()).unwrap_or(i64::MAX)
}

/// Shared by the pictures and the sound of one presenter.
#[derive(Debug)]
pub struct AvClock {
    /// Shown at minus timestamp, smoothed.
    picture_lag_us: AtomicI64,
    picture_at_us: AtomicI64,
    /// Sound minus pictures. Positive: the sound comes late.
    skew_ms: AtomicI32,
}

impl Default for AvClock {
    fn default() -> Self {
        Self {
            picture_lag_us: AtomicI64::new(NONE),
            picture_at_us: AtomicI64::new(0),
            skew_ms: AtomicI32::new(i32::MIN),
        }
    }
}

impl AvClock {
    /// A picture with this timestamp is on the screen now.
    pub fn on_picture(&self, timestamp_us: u64) {
        self.on_picture_at(timestamp_us, now_us());
    }

    fn on_picture_at(&self, timestamp_us: u64, now: i64) {
        let lag = now - i64::try_from(timestamp_us).unwrap_or(i64::MAX);
        let before = self.picture_lag_us.load(Ordering::Relaxed);
        let known = before != NONE && now - self.picture_at_us.load(Ordering::Relaxed) < STALE_US;
        // The jitter of single pictures is not worth following.
        let lag = if known {
            before + (lag - before) / 8
        } else {
            lag
        };
        self.picture_lag_us.store(lag, Ordering::Relaxed);
        self.picture_at_us.store(now, Ordering::Relaxed);
    }

    /// How much later than the pictures sound with this timestamp is heard, when `queued_ms` play
    /// before it.
    fn skew_of(&self, timestamp_us: u64, queued_ms: f32, now: i64) -> Option<f32> {
        let picture = self.picture_lag_us.load(Ordering::Relaxed);
        let fresh = now - self.picture_at_us.load(Ordering::Relaxed) < STALE_US;
        if picture == NONE || !fresh {
            return None;
        }
        let sound = now - i64::try_from(timestamp_us).unwrap_or(i64::MAX);
        Some((sound - picture) as f32 / 1_000.0 + queued_ms)
    }

    #[must_use]
    pub fn skew_ms(&self) -> Option<i32> {
        let skew = self.skew_ms.load(Ordering::Relaxed);
        (skew != i32::MIN).then_some(skew)
    }
}

/// What to do with a packet of sound.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Step {
    Play,
    /// Play this much silence first.
    WaitMs(f32),
    Skip,
}

/// Decides for one player.
#[derive(Default)]
pub(super) struct AvSync {
    skew_ms: Option<f32>,
}

impl AvSync {
    pub fn step(
        &mut self,
        clock: &AvClock,
        timestamp_us: u64,
        queued_ms: f32,
        packet_ms: f32,
        longest_queue_ms: f32,
    ) -> Step {
        self.step_at(
            clock.skew_of(timestamp_us, queued_ms, now_us()),
            clock,
            queued_ms,
            packet_ms,
            longest_queue_ms,
        )
    }

    fn step_at(
        &mut self,
        skew: Option<f32>,
        clock: &AvClock,
        queued_ms: f32,
        packet_ms: f32,
        longest_queue_ms: f32,
    ) -> Step {
        let Some(now) = skew else {
            self.skew_ms = None;
            clock.skew_ms.store(i32::MIN, Ordering::Relaxed);
            return Step::Play;
        };
        let skew = self
            .skew_ms
            .map_or(now, |before| before + (now - before) / SMOOTHING);
        let (step, after) = if skew < -TOLERATED_MS && queued_ms - skew < longest_queue_ms {
            (Step::WaitMs(-skew), 0.0)
        } else if skew > TOLERATED_MS && queued_ms > packet_ms {
            (Step::Skip, skew - packet_ms)
        } else {
            (Step::Play, skew)
        };
        self.skew_ms = Some(after);
        clock.skew_ms.store(after as i32, Ordering::Relaxed);
        step
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PACKET_MS: f32 = 40.0;

    /// Plays sound for ten seconds. Returns the skew at the end, and how often it was corrected.
    fn play(picture_lag_ms: i64, sound_lag_ms: i64) -> (f32, u32) {
        let clock = AvClock::default();
        let mut sync = AvSync::default();
        let mut queued = 60.0f32;
        let mut corrections = 0;
        let mut last = 0.0;
        for i in 0..250i64 {
            let now = 5_000_000 + i * 40_000;
            clock.on_picture_at((now - picture_lag_ms * 1_000) as u64, now);
            let sent = (now - sound_lag_ms * 1_000) as u64;
            let skew = clock.skew_of(sent, queued, now);
            last = skew.expect("skew");
            match sync.step_at(skew, &clock, queued, PACKET_MS, 300.0) {
                Step::Play => {}
                Step::WaitMs(ms) => {
                    queued += ms;
                    corrections += 1;
                }
                Step::Skip => {
                    queued -= PACKET_MS;
                    corrections += 1;
                }
            }
            queued = queued.max(0.0);
        }
        (last, corrections)
    }

    #[test]
    fn sound_waits_for_pictures_that_come_late() {
        let (skew, corrections) = play(260, 40);
        assert!(skew.abs() <= TOLERATED_MS + 5.0, "{skew}");
        assert!((1..=3).contains(&corrections), "{corrections}");
    }

    #[test]
    fn a_small_difference_is_left_alone() {
        assert_eq!(play(120, 40).1, 0);
    }

    #[test]
    fn late_sound_catches_up_as_far_as_its_queue_allows() {
        let clock = AvClock::default();
        let mut sync = AvSync::default();
        let step = sync.step_at(Some(100.0), &clock, 200.0, PACKET_MS, 300.0);
        assert_eq!(step, Step::Skip);
        assert_eq!(clock.skew_ms(), Some(60));
        // Nothing to skip: what comes in is late already.
        let mut sync = AvSync::default();
        let step = sync.step_at(Some(100.0), &clock, 0.0, PACKET_MS, 300.0);
        assert_eq!(step, Step::Play);
    }

    #[test]
    fn a_still_screen_does_not_move_the_sound() {
        let clock = AvClock::default();
        clock.on_picture_at(0, 1_000);
        assert!(clock.skew_of(0, 0.0, 2_000).is_some());
        assert!(clock.skew_of(0, 0.0, 2_000 + STALE_US).is_none());
        assert_eq!(clock.skew_ms(), None);
    }
}
