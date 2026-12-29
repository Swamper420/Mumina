//! Byte budget of a screen share: never more than the cap in any rolling second, with a small
//! burst allowance, so the keyframe after a still picture leaves at once.
//!
//! All bytes of a share are booked here (headers, keyframes, sound, and what a restart sent again).
//! The pacer only does the arithmetic. Senders ask how long to wait, sleep, and book.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How much of the budget may leave at once.
pub const BURST: Duration = Duration::from_millis(175);

const WINDOW: Duration = Duration::from_secs(1);
/// Bookings closer together than this share an entry of the window.
const GRAIN: Duration = Duration::from_millis(4);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Traffic {
    Video,
    /// May also use the part that video has to leave free.
    Sound,
}

#[derive(Debug, Clone, Copy)]
struct Booked {
    /// Last booking in it, so that it never leaves the window too early.
    at: Instant,
    since: Instant,
    bytes: u64,
}

#[derive(Debug)]
pub struct Pacer {
    /// Bytes per second.
    cap: u64,
    /// Part of `cap` that video leaves to the sound.
    sound_reserve: u64,
    /// Bytes that may leave right now. Below zero after sound was booked on top of a burst.
    credit: f64,
    credit_at: Instant,
    window: VecDeque<Booked>,
    in_window: u64,
}

impl Pacer {
    #[must_use]
    pub fn new(cap_bps: u64, sound_reserve_bps: u64, now: Instant) -> Self {
        let mut pacer = Self {
            cap: 0,
            sound_reserve: 0,
            credit: 0.0,
            credit_at: now,
            window: VecDeque::new(),
            in_window: 0,
        };
        pacer.set_cap(cap_bps, sound_reserve_bps, now);
        pacer.credit = pacer.burst();
        pacer
    }

    /// Change the budget. What was sent already stays booked.
    pub fn set_cap(&mut self, cap_bps: u64, sound_reserve_bps: u64, now: Instant) {
        self.refill(now);
        self.cap = (cap_bps / 8).max(1);
        self.sound_reserve = (sound_reserve_bps / 8).min(self.cap / 2);
        self.credit = self.credit.min(self.burst());
    }

    fn burst(&self) -> f64 {
        self.cap as f64 * BURST.as_secs_f64()
    }

    fn refill(&mut self, now: Instant) {
        let passed = now.saturating_duration_since(self.credit_at);
        self.credit_at = self.credit_at.max(now);
        self.credit = (self.credit + self.cap as f64 * passed.as_secs_f64()).min(self.burst());
        while let Some(oldest) = self.window.front() {
            if now.saturating_duration_since(oldest.at) < WINDOW {
                break;
            }
            self.in_window -= oldest.bytes;
            self.window.pop_front();
        }
    }

    /// How long until the last of `bytes` may leave, when they go out as fast as allowed.
    pub fn wait_for(&mut self, traffic: Traffic, bytes: u64, now: Instant) -> Duration {
        self.refill(now);
        let kept_free = match traffic {
            Traffic::Video => self.sound_reserve,
            Traffic::Sound => 0,
        };
        // A frame larger than a second of budget would never fit. It goes out over several.
        let limit = self.cap - kept_free;
        let whole_windows = bytes.saturating_sub(1) / limit;
        let rest = bytes - whole_windows * limit;

        let missing = bytes as f64 - self.credit;
        let by_credit = if missing > 0.0 {
            Duration::from_secs_f64(missing / self.cap as f64)
        } else {
            Duration::ZERO
        };
        let mut over = (self.in_window + rest).saturating_sub(limit);
        let mut by_window = Duration::ZERO;
        for booked in &self.window {
            if over == 0 {
                break;
            }
            over = over.saturating_sub(booked.bytes);
            by_window = (booked.at + WINDOW).saturating_duration_since(now);
        }
        by_window += WINDOW * u32::try_from(whole_windows).unwrap_or(u32::MAX).min(3_600);
        by_credit.max(by_window)
    }

    /// Book bytes that are handed to the transport now.
    pub fn book(&mut self, bytes: u64, now: Instant) {
        self.refill(now);
        self.credit -= bytes as f64;
        self.in_window += bytes;
        match self.window.back_mut() {
            Some(last) if now.saturating_duration_since(last.since) < GRAIN => {
                last.at = now;
                last.bytes += bytes;
            }
            _ => self.window.push_back(Booked {
                at: now,
                since: now,
                bytes,
            }),
        }
    }

    /// Size of one paced write: a few milliseconds of budget.
    #[must_use]
    pub fn chunk(&self) -> usize {
        usize::try_from(self.cap / 200)
            .unwrap_or(usize::MAX)
            .clamp(1_200, 64 * 1024)
    }

    /// Bytes booked in the last second.
    pub fn sent_last_second(&mut self, now: Instant) -> u64 {
        self.refill(now);
        self.in_window
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CAP: u64 = 9_000_000;
    const SOUND: u64 = 160_000;

    /// Sends frames through a pacer and remembers every write.
    struct Link {
        pacer: Pacer,
        start: Instant,
        now: Instant,
        writes: Vec<(Duration, u64)>,
    }

    impl Link {
        fn new() -> Self {
            let start = Instant::now();
            Self {
                pacer: Pacer::new(CAP, SOUND, start),
                start,
                now: start,
                writes: Vec::new(),
            }
        }

        fn send(&mut self, traffic: Traffic, mut bytes: u64) -> Duration {
            let begun = self.now;
            while bytes > 0 {
                let part = bytes.min(self.pacer.chunk() as u64);
                self.now += self.pacer.wait_for(traffic, part, self.now);
                self.pacer.book(part, self.now);
                self.writes.push((self.now - self.start, part));
                bytes -= part;
            }
            self.now - begun
        }

        fn at(&mut self, ms: u64) {
            self.now = self.now.max(self.start + Duration::from_millis(ms));
        }

        /// The most bytes in any rolling second.
        fn worst_second(&self) -> u64 {
            let mut worst = 0;
            let (mut from, mut sum) = (0, 0);
            for &(at, bytes) in &self.writes {
                sum += bytes;
                while at - self.writes[from].0 >= Duration::from_secs(1) {
                    sum -= self.writes[from].1;
                    from += 1;
                }
                worst = worst.max(sum);
            }
            worst
        }
    }

    #[test]
    fn no_rolling_second_exceeds_the_cap() {
        let mut link = Link::new();
        // Frames that want a third more than there is, keyframes, and an idle stretch.
        for frame in 0..600u64 {
            link.at(frame * 16 + if frame > 300 { 4_000 } else { 0 });
            let bytes = if frame % 120 == 0 { 220_000 } else { 25_000 };
            link.send(Traffic::Video, bytes);
            if frame % 3 == 0 {
                link.send(Traffic::Sound, 700);
            }
        }
        let worst = link.worst_second();
        assert!(worst <= CAP / 8, "{worst} of {}", CAP / 8);
        assert!(worst > CAP / 8 * 9 / 10, "{worst} leaves too much unused");
    }

    #[test]
    fn a_keyframe_after_a_still_picture_leaves_at_once() {
        let mut link = Link::new();
        link.at(60_000);
        let burst = (CAP / 8) as f64 * BURST.as_secs_f64();
        assert_eq!(link.send(Traffic::Video, burst as u64), Duration::ZERO);
        // A minute of silence saved up no more than that.
        let more = link.send(Traffic::Video, CAP / 80);
        assert!(more >= Duration::from_millis(95), "{more:?}");
    }

    #[test]
    fn the_estimate_for_a_whole_frame_matches_sending_it() {
        for bytes in [40_000, 400_000, 1_500_000, 3_000_000] {
            let mut link = Link::new();
            link.send(Traffic::Video, 700_000);
            link.at(900);
            let promised = link.pacer.wait_for(Traffic::Video, bytes, link.now);
            let taken = link.send(Traffic::Video, bytes);
            let off = promised.abs_diff(taken);
            assert!(
                off < Duration::from_millis(180),
                "{bytes}: {promised:?} {taken:?}"
            );
        }
    }

    #[test]
    fn video_leaves_room_for_the_sound() {
        let mut link = Link::new();
        for _ in 0..80 {
            link.send(Traffic::Video, 20_000);
        }
        assert!(link.pacer.wait_for(Traffic::Video, 20_000, link.now) > Duration::ZERO);
        let window_only = link.pacer.sent_last_second(link.now) + 700;
        assert!(window_only <= CAP / 8);
        // Only the short credit can hold a sound packet back.
        let wait = link.pacer.wait_for(Traffic::Sound, 700, link.now);
        assert!(wait <= Duration::from_millis(1), "{wait:?}");
    }

    #[test]
    fn a_lower_cap_counts_what_was_sent_before() {
        let mut link = Link::new();
        for _ in 0..50 {
            link.send(Traffic::Video, 20_000);
        }
        link.pacer.set_cap(CAP / 4, SOUND, link.now);
        let wait = link.pacer.wait_for(Traffic::Video, 5_000, link.now);
        assert!(wait > Duration::from_millis(300), "{wait:?}");
    }
}
