//! How the way from the presenter to the server is doing.
//!
//! Clocks are not synchronised. A frame's offset is its arrival here minus its timestamp there,
//! and only how far that rises above the smallest one of late says something: the added delay.
//!
//! A lost packet holds up the frame it belongs to and those right behind it, until it is sent
//! again. A queue holds up all of them. The reported delay is therefore the median of a sample,
//! which a few late frames do not move, taken over at least [`MIN_FRAMES`] frames, so that one
//! late frame does not stand alone at low frame rates either.

use std::collections::VecDeque;
use std::time::Duration;

use tokio::time::Instant;

/// The best offset is the smallest of the last one to two of these. Long enough that a standing
/// queue does not become the new normal, short enough to follow a change of route.
const BASELINE: Duration = Duration::from_secs(15);
const MIN_FRAMES: usize = 3;
const MAX_FRAMES: usize = 256;

/// How far above the server's limit a share may stay without being stopped, in percent.
const CAP_TOLERANCE_PCT: u64 = 125;
/// Seconds' worth of data at the limit that may arrive beyond the tolerance, for what piles up
/// while a connection stalls and then comes at once.
const CAP_BURST_SECS: u64 = 10;

/// One report to the presenter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Sample {
    pub queue_delay_ms: u32,
    pub delivered_bytes: u64,
    pub sample_ms: u32,
}

/// Added delay of one of the two streams.
#[derive(Debug, Default)]
struct Delays {
    /// Smallest offset of the current and the previous [`BASELINE`], in microseconds.
    best: Option<(Instant, i64)>,
    best_before: Option<i64>,
    newest_us: Option<u64>,
    recent_us: VecDeque<i64>,
    /// How many of `recent_us` belong to the current sample.
    fresh: usize,
}

impl Delays {
    fn push(&mut self, at: Instant, offset: i64) {
        match &mut self.best {
            Some((since, best)) if at.saturating_duration_since(*since) < BASELINE => {
                *best = offset.min(*best);
            }
            best => {
                self.best_before = best.map(|(_, before)| before);
                *best = Some((at, offset));
            }
        }
        self.record(offset);
    }

    fn record(&mut self, offset: i64) {
        let best = self.best.map_or(offset, |(_, best)| best);
        let best = self.best_before.map_or(best, |before| before.min(best));
        if self.recent_us.len() == MAX_FRAMES {
            self.recent_us.pop_front();
        }
        self.recent_us.push_back(offset.saturating_sub(best).max(0));
        self.fresh = (self.fresh + 1).min(MAX_FRAMES);
    }

    /// End the sample. `None` when it had no frames.
    fn take_ms(&mut self) -> Option<u32> {
        let fresh = std::mem::take(&mut self.fresh);
        if fresh == 0 {
            return None;
        }
        let count = fresh.max(MIN_FRAMES).min(self.recent_us.len());
        self.recent_us.drain(..self.recent_us.len() - count);
        let mut delays: Vec<i64> = self.recent_us.iter().copied().collect();
        // The lower one of the middle two, so that of two frames the late one does not count.
        let (_, median, _) = delays.select_nth_unstable((count - 1) / 2);
        Some(u32::try_from(*median / 1_000).unwrap_or(u32::MAX))
    }
}

/// Stops shares that ignore the server's limit. A leaky bucket: it drains a little faster than
/// the limit allows to send, so whoever keeps to the limit never fills it.
#[derive(Debug)]
struct Cap {
    bytes_per_sec: u64,
    level: u64,
}

impl Cap {
    fn new(kbps: u32) -> Self {
        Self {
            bytes_per_sec: u64::from(kbps) * 1_000 / 8,
            level: 0,
        }
    }

    /// `true` when the share is over the limit for good.
    fn exceeded(&mut self, bytes: u64, elapsed: Duration) -> bool {
        let micros = u64::try_from(elapsed.as_micros()).unwrap_or(u64::MAX);
        let drained = self
            .bytes_per_sec
            .saturating_mul(CAP_TOLERANCE_PCT)
            .saturating_mul(micros)
            / 100_000_000;
        self.level = (self.level + bytes).saturating_sub(drained);
        self.level > self.bytes_per_sec * CAP_BURST_SECS
    }
}

#[derive(Debug)]
pub(super) struct Uplink {
    epoch: Instant,
    delivered: u64,
    sampled: u64,
    sampled_at: Instant,
    pictures: Delays,
    sound: Delays,
    /// Timestamp of the picture that is arriving.
    arriving: Option<u64>,
    cap: Option<Cap>,
}

impl Uplink {
    pub(super) fn new(now: Instant, cap_kbps: Option<u32>) -> Self {
        Self {
            epoch: now,
            delivered: 0,
            sampled: 0,
            sampled_at: now,
            pictures: Delays::default(),
            sound: Delays::default(),
            arriving: None,
            cap: cap_kbps.map(Cap::new),
        }
    }

    fn offset(&self, now: Instant, timestamp_us: u64) -> i64 {
        let arrived = now.saturating_duration_since(self.epoch).as_micros() as i64;
        arrived.saturating_sub(i64::try_from(timestamp_us).unwrap_or(i64::MAX))
    }

    /// The header of an accepted picture came in.
    pub(super) fn picture_began(&mut self, timestamp_us: u64) {
        self.arriving = Some(timestamp_us);
    }

    /// The rest of that picture will never come.
    pub(super) fn picture_broken(&mut self) {
        self.arriving = None;
    }

    pub(super) fn arrived(&mut self, bytes: usize) {
        self.delivered += bytes as u64;
    }

    /// A frame is complete.
    pub(super) fn completed(&mut self, now: Instant, timestamp_us: u64, sound: bool) {
        let offset = self.offset(now, timestamp_us);
        let delays = if sound {
            &mut self.sound
        } else {
            self.arriving = None;
            &mut self.pictures
        };
        // A still picture is sent again as a keyframe with the time it was taken at.
        if delays.newest_us.is_none_or(|newest| timestamp_us > newest) {
            delays.newest_us = Some(timestamp_us);
            delays.push(now, offset);
        }
    }

    /// End a sample. `None` when nothing arrived in it.
    pub(super) fn sample(&mut self, now: Instant) -> (Option<Sample>, bool) {
        let elapsed = now.saturating_duration_since(self.sampled_at);
        let bytes = self.delivered - self.sampled;
        self.sampled_at = now;
        self.sampled = self.delivered;
        let over = self
            .cap
            .as_mut()
            .is_some_and(|cap| cap.exceeded(bytes, elapsed));
        if bytes == 0 {
            return (None, over);
        }
        // A picture that takes longer than a sample is late already, and gets later with each.
        if self.pictures.fresh == 0
            && let Some(timestamp_us) = self.arriving
            && self
                .pictures
                .newest_us
                .is_some_and(|newest| timestamp_us > newest)
        {
            let offset = self.offset(now, timestamp_us);
            self.pictures.record(offset);
        }
        let sound = self.sound.take_ms();
        let queue_delay_ms = self.pictures.take_ms().or(sound).unwrap_or(0);
        let sample = Sample {
            queue_delay_ms,
            delivered_bytes: self.delivered,
            sample_ms: u32::try_from(elapsed.as_millis()).unwrap_or(u32::MAX),
        };
        (Some(sample), over)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: Duration = Duration::from_millis(1);

    /// A share whose picture `i` is taken at `i * spacing` ms and arrives `delay(i)` ms later.
    /// Returns the reported delay of each 250 ms.
    fn delays(spacing: u32, count: u32, delay: impl Fn(u32) -> u32) -> Vec<u32> {
        let start = Instant::now();
        let mut uplink = Uplink::new(start, None);
        let mut arrivals: Vec<(u32, u32)> = Vec::new();
        for i in 0..count {
            // Nothing overtakes on one stream.
            let before = arrivals.last().map_or(0, |(at, _)| *at);
            arrivals.push(((i * spacing + delay(i)).max(before), i * spacing));
        }
        let mut arrivals = arrivals.into_iter().peekable();
        let mut reported = Vec::new();
        for tick in 1..=(count * spacing / 250) {
            let until = tick * 250;
            while let Some((at, taken)) = arrivals.next_if(|(at, _)| *at <= until) {
                let timestamp = 5_000_000 + u64::from(taken) * 1_000;
                uplink.picture_began(timestamp);
                uplink.arrived(100);
                uplink.completed(start + MS * at, timestamp, false);
            }
            if let (Some(sample), _) = uplink.sample(start + MS * until) {
                assert_eq!(sample.sample_ms, 250);
                reported.push(sample.queue_delay_ms);
            }
        }
        reported
    }

    #[test]
    fn a_retransmission_is_no_queue_but_a_queue_is_one() {
        for spacing in [8, 16, 33, 66, 200] {
            // One packet lost a second in, sent again 80 ms later. Followers wait for it.
            let lost = 1_000 / spacing;
            let reports = delays(
                spacing,
                3_000 / spacing,
                |i| {
                    if i == lost { 100 } else { 20 }
                },
            );
            assert!(reports.iter().all(|ms| *ms < 25), "{spacing}: {reports:?}");
            // The uplink falls behind by 100 ms for good.
            let reports = delays(
                spacing,
                3_000 / spacing,
                |i| {
                    if i >= lost { 120 } else { 20 }
                },
            );
            let high = reports.iter().filter(|ms| **ms >= 95).count();
            assert!(high >= 6, "{spacing}: {reports:?}");
        }
    }

    #[test]
    fn delivery_counts_everything_and_idle_time_is_not_reported() {
        let start = Instant::now();
        let mut uplink = Uplink::new(start, None);
        uplink.arrived(1_000);
        uplink.completed(start + MS * 10, 0, false);
        let (sample, _) = uplink.sample(start + MS * 250);
        assert_eq!(sample.unwrap().delivered_bytes, 1_000);
        assert_eq!(uplink.sample(start + MS * 500).0, None);
        // The still picture again, for somebody who came late. It is minutes old.
        let later = start + MS * 120_000;
        assert_eq!(uplink.sample(later).0, None);
        uplink.picture_began(0);
        uplink.arrived(500);
        uplink.completed(later + MS * 50, 0, false);
        let sample = uplink.sample(later + MS * 250).0.unwrap();
        assert_eq!(
            (
                sample.delivered_bytes,
                sample.sample_ms,
                sample.queue_delay_ms
            ),
            (1_500, 250, 0)
        );
        // Only sound, 200 ms late from now on.
        for i in 0..6u32 {
            let timestamp = u64::from(i) * 40_000;
            let late = if i > 0 { 200 } else { 0 };
            uplink.arrived(100);
            uplink.completed(later + MS * (300 + i * 40 + late), timestamp, true);
        }
        let sample = uplink.sample(later + MS * 750).0.unwrap();
        assert_eq!(sample.queue_delay_ms, 200);
    }

    #[test]
    fn a_picture_stuck_half_way_shows_after_two_samples() {
        let start = Instant::now();
        let mut uplink = Uplink::new(start, None);
        for i in 0..15u64 {
            uplink.arrived(100);
            uplink.completed(start + MS * (i as u32 * 16), i * 16_000, false);
        }
        assert_eq!(uplink.sample(start + MS * 250).0.unwrap().queue_delay_ms, 0);
        uplink.picture_began(240_000);
        let mut reports = Vec::new();
        for tick in 2..6 {
            uplink.arrived(10_000);
            let sample = uplink.sample(start + MS * 250 * tick).0.unwrap();
            reports.push(sample.queue_delay_ms);
        }
        assert_eq!(reports, [0, 260, 510, 760]);
    }

    #[test]
    fn only_a_share_that_ignores_the_limit_is_over_it() {
        // Mbit/s sent in each quarter second at a limit of 8 Mbit/s.
        let stopped_after = |rate: &dyn Fn(u32) -> u64| {
            let start = Instant::now();
            let mut uplink = Uplink::new(start, Some(8_000));
            (1..=4 * 600).find(|tick| {
                uplink.arrived((rate(*tick) * 1_000_000 / 8 / 4) as usize);
                uplink.sample(start + MS * 250 * *tick).1
            })
        };
        assert_eq!(stopped_after(&|_| 8), None);
        assert_eq!(stopped_after(&|_| 10), None, "within the tolerance");
        // Ten seconds of nothing, then all of it at once, every minute.
        let stalls = |tick: u32| match tick % 240 {
            0..40 => 0,
            40 => 8 * 41,
            _ => 8,
        };
        assert_eq!(stopped_after(&stalls), None);
        let after = stopped_after(&|_| 16).expect("twice the limit") / 4;
        assert!((10..20).contains(&after), "{after} s");
    }
}
