//! How the upload test finds the rate a connection carries: which rate to offer next, and what the
//! server's reports say about it. No I/O and no clock of its own, so it runs against simulated
//! links in the tests.
//!
//! Rates double until one does not get through, then a rate just below what arrived is held for
//! two and a half seconds. Only a held rate counts, never a guess above it.

use std::time::Duration;

use super::setup::TestFailure;

/// First rate offered.
const FIRST_BPS: u64 = 1_000_000;
/// Enough for every quality with the sixty percent rule, so nothing faster is tried.
pub const HIGHEST_BPS: u64 = 64_000_000;
/// Slower links cannot carry even the lowest quality.
const LOWEST_BPS: u64 = 500_000;
/// Time at one rate on the way up.
const STEP: Duration = Duration::from_millis(400);
const HOLD: Duration = Duration::from_millis(2_600);
/// A hold cut short by the time limit still counts from here on.
const SHORTEST_HOLD: Duration = Duration::from_millis(2_000);
/// Reports in a row that say a rate on the way up does not get through, before that is believed.
/// The transport itself needs a round trip or more to follow a doubled rate.
const DIRTY_REPORTS: u32 = 3;
/// The same for a held rate. A lost packet or a large picture leaves a queue that empties again,
/// more slowly the closer the rate is to the limit.
const LATE_REPORTS: u32 = 3;
/// Added delay of a queue, on top of what jitter causes on this link anyway.
const QUEUE_US: u32 = 50_000;
const MOST_JITTER_US: u32 = 25_000;
/// Offered and arrived, in percent.
const DELIVERED_PCT: u64 = 95;
/// Below the arrival rate of an overloaded link, in percent.
const BACK_OFF_PCT: u64 = 94;
/// Longest wait for a queue to empty.
const LONGEST_DRAIN: Duration = Duration::from_millis(1_200);
/// Everything has to be over by then. The server's own limit is a little later.
pub const DEADLINE: Duration = Duration::from_millis(9_500);
/// A first report earlier than this says little.
const SHORTEST_INTERVAL_US: u64 = 120_000;
/// A window for the result.
const WINDOW_US: u64 = 1_000_000;

/// One report of the server.
#[derive(Debug, Clone, Copy)]
pub struct Arrived {
    pub step: u16,
    pub total_bytes: u64,
    pub step_bytes: u64,
    pub step_elapsed_us: u64,
    pub median_delay_us: u32,
}

/// What to offer now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Offer {
    Send {
        step: u16,
        bps: u64,
    },
    /// Send nothing until the queue is empty.
    Pause,
    Done(Result<u64, TestFailure>),
}

#[derive(Debug)]
enum Phase {
    Climb,
    /// `arrived` is what got through, or `None` while the overload is still being evaluated.
    Drain {
        since: Duration,
        arrived: Option<u64>,
    },
    Hold {
        seen: Vec<Arrived>,
        late: u32,
    },
    Done(Result<u64, TestFailure>),
}

#[derive(Debug)]
pub struct Measurement {
    highest: u64,
    phase: Phase,
    step: u16,
    bps: u64,
    step_since: Duration,
    dirty: u32,
    /// Delay at rates that got through easily.
    usual_us: u32,
    last: Option<Arrived>,
    /// Arrival rate between the reports of this step.
    rates: Vec<u64>,
    /// Times the sender could not write for long during a hold.
    stalls: u32,
    /// Bytes a hold may still use.
    bytes_left: u64,
}

impl Measurement {
    /// `enough_bps` is the rate above which knowing more is of no use, e.g. because the server
    /// caps shares.
    #[must_use]
    pub fn new(enough_bps: Option<u64>, max_bytes: u64) -> Self {
        Self {
            highest: enough_bps
                .unwrap_or(HIGHEST_BPS)
                .clamp(FIRST_BPS, HIGHEST_BPS),
            phase: Phase::Climb,
            step: 1,
            bps: FIRST_BPS,
            step_since: Duration::ZERO,
            dirty: 0,
            usual_us: MOST_JITTER_US,
            last: None,
            rates: Vec::new(),
            stalls: 0,
            bytes_left: max_bytes,
        }
    }

    #[must_use]
    pub fn offer(&self) -> Offer {
        match &self.phase {
            Phase::Climb | Phase::Hold { .. } => Offer::Send {
                step: self.step,
                bps: self.bps,
            },
            Phase::Drain { .. } => Offer::Pause,
            Phase::Done(result) => Offer::Done(*result),
        }
    }

    /// 0 to 100, for a progress bar that never runs backwards by much.
    #[must_use]
    pub fn progress_pct(&self, now: Duration) -> u8 {
        let planned = match &self.phase {
            Phase::Done(_) => return 100,
            Phase::Hold { .. } => self.step_since + HOLD,
            _ => Duration::from_millis(6_500).max(now + HOLD),
        };
        (now.as_secs_f32() / planned.as_secs_f32().max(0.1) * 100.0).min(99.0) as u8
    }

    /// The sender was blocked for long although it should have sent.
    pub fn on_stall(&mut self) {
        self.stalls += 1;
    }

    fn go(&mut self, bps: u64, phase: Phase, now: Duration) {
        self.phase = phase;
        self.step += 1;
        self.bps = bps;
        self.step_since = now;
        self.dirty = 0;
        self.last = None;
        self.rates.clear();
        self.stalls = 0;
    }

    fn finish(&mut self, result: Result<u64, TestFailure>) {
        self.phase = Phase::Done(result);
    }

    /// Time passed. `sent_bytes` is everything handed to the transport so far.
    pub fn on_time(&mut self, now: Duration, sent_bytes: u64, total_arrived: u64) {
        match &self.phase {
            Phase::Done(_) => {}
            Phase::Drain { since, arrived } => {
                let (since, arrived) = (*since, *arrived);
                let waited = now.saturating_sub(since);
                let empty = total_arrived >= sent_bytes && waited >= Duration::from_millis(150);
                if !empty && waited < LONGEST_DRAIN {
                    return;
                }
                // At the moment a link overloads, a single report is far off in either direction.
                let arrived = arrived.unwrap_or_else(|| carried(&mut self.rates));
                let next_bps = arrived.min(self.bps) * BACK_OFF_PCT / 100;
                let bytes = next_bps / 8 * HOLD.as_millis() as u64 / 1_000;
                if now + SHORTEST_HOLD > DEADLINE
                    || sent_bytes + bytes > self.bytes_left
                    || next_bps < LOWEST_BPS
                {
                    self.finish(Err(TestFailure::Unstable));
                } else {
                    let hold = Phase::Hold {
                        seen: Vec::new(),
                        late: 0,
                    };
                    self.go(next_bps, hold, now);
                }
            }
            Phase::Climb => {
                // Nothing at all got through in time.
                if now.saturating_sub(self.step_since) > Duration::from_secs(3) {
                    self.finish(Err(TestFailure::TimedOut));
                }
            }
            Phase::Hold { seen, .. } => {
                if now >= DEADLINE {
                    let result = conclude(seen, self.bps, self.stalls, QUEUE_US + self.usual_us);
                    self.finish(result.ok_or(TestFailure::TimedOut));
                }
            }
        }
    }

    pub fn on_report(&mut self, report: Arrived, now: Duration) {
        if report.step != self.step {
            return; // Still about the step before.
        }
        // Between two reports, because the first record of a step counts bytes but no time.
        let lately = self
            .last
            .replace(report)
            .map(|last| between(&last, &report));
        let from_start = || rate(report.step_bytes, report.step_elapsed_us);
        if report.step_elapsed_us >= SHORTEST_INTERVAL_US {
            self.rates.push(lately.unwrap_or_else(from_start));
        }
        let bps = self.bps;
        if matches!(self.phase, Phase::Climb) && self.step > 1 {
            self.usual_us = self.usual_us.min(report.median_delay_us);
        }
        let queue_us = QUEUE_US + self.usual_us;
        let queue = report.median_delay_us > queue_us;
        match &mut self.phase {
            Phase::Climb => {
                if report.step_elapsed_us < STEP.as_micros() as u64 / 2 {
                    return;
                }
                let arrived = rate(report.step_bytes, report.step_elapsed_us);
                if queue || arrived * 100 < bps * 90 {
                    self.dirty += 1;
                    if self.dirty >= DIRTY_REPORTS {
                        self.back_off(None, now);
                    }
                    return;
                }
                self.dirty = 0;
                if now.saturating_sub(self.step_since) < STEP {
                    return;
                }
                if bps < self.highest {
                    self.go((bps * 2).min(self.highest), Phase::Climb, now);
                } else {
                    let hold = Phase::Hold {
                        seen: Vec::new(),
                        late: 0,
                    };
                    self.go(bps, hold, now);
                }
            }
            Phase::Hold { seen, late } => {
                seen.push(report);
                *late = if queue { *late + 1 } else { 0 };
                if *late >= LATE_REPORTS || self.stalls > 2 {
                    let arrived = seen.first().map_or(0, |first| between(first, &report));
                    self.back_off(Some(arrived.max(bps / 2)), now);
                } else if report.step_elapsed_us >= HOLD.as_micros() as u64 * 95 / 100 {
                    match conclude(seen, bps, self.stalls, queue_us) {
                        Some(result) => self.finish(Ok(result)),
                        None => {
                            let arrived = seen.first().map_or(0, |first| between(first, &report));
                            self.back_off(Some(arrived), now);
                        }
                    }
                }
            }
            Phase::Drain { .. } | Phase::Done(_) => {}
        }
    }

    fn back_off(&mut self, arrived: Option<u64>, now: Duration) {
        self.phase = Phase::Drain {
            since: now,
            arrived,
        };
    }
}

/// What an overloaded link carries, from the intervals between reports. Early ones are low because
/// the transport is still speeding up or recovering, so this is a little above the middle. The
/// hold that follows decides.
fn carried(rates: &mut [u64]) -> u64 {
    rates.sort_unstable();
    rates.get(rates.len() * 2 / 3).copied().unwrap_or_default()
}

fn rate(bytes: u64, over_us: u64) -> u64 {
    u64::try_from(u128::from(bytes) * 8_000_000 / u128::from(over_us.max(1))).unwrap_or(u64::MAX)
}

fn between(first: &Arrived, last: &Arrived) -> u64 {
    rate(
        last.step_bytes.saturating_sub(first.step_bytes),
        last.step_elapsed_us.saturating_sub(first.step_elapsed_us),
    )
}

/// The rate that a hold proved, or `None` if it was too short or too uneven.
fn conclude(seen: &[Arrived], offered: u64, stalls: u32, queue_us: u32) -> Option<u64> {
    let (first, last) = (seen.first()?, seen.last()?);
    if last.step_elapsed_us < SHORTEST_HOLD.as_micros() as u64 || stalls > 1 {
        return None;
    }
    let late = seen.iter().filter(|r| r.median_delay_us > queue_us).count();
    if late * 4 > seen.len() || between(first, last) * 100 < offered * DELIVERED_PCT {
        return None;
    }
    let mut windows: Vec<u64> = Vec::new();
    for (i, from) in seen.iter().enumerate() {
        let to = seen[i..]
            .iter()
            .find(|to| to.step_elapsed_us - from.step_elapsed_us >= WINDOW_US * 9 / 10);
        if let Some(to) = to {
            windows.push(between(from, to));
        }
    }
    windows.sort_unstable();
    let low = *windows.get(windows.len() / 5)?;
    Some(low.min(offered))
}

/// What one tick of the generated stream sends. Shaped like a share: a steady run of pictures,
/// a much larger one every two seconds, and small sound packets in between.
#[derive(Debug)]
pub struct Shape {
    frame: u32,
}

/// Pictures per second of the generated stream.
pub const SHAPE_FPS: u32 = 60;
const KEYFRAME_EVERY: u32 = 2 * SHAPE_FPS;
/// Size of the large picture in ordinary ones.
const KEYFRAME_WEIGHT: u64 = 4;

impl Shape {
    #[must_use]
    pub const fn new() -> Self {
        // The first large picture comes half a second in, not in every step.
        Self {
            frame: KEYFRAME_EVERY - SHAPE_FPS / 2,
        }
    }

    /// Bytes of the next picture at `bps`, and of a sound packet to send along.
    pub fn next(&mut self, bps: u64) -> (u64, u64) {
        let frame = self.frame;
        self.frame = self.frame.wrapping_add(1);
        // 40 ms of sound at 128 kbit/s, every 2.4 pictures.
        let sound = if frame * 5 / 12 != (frame + 1) * 5 / 12 && bps >= 1_000_000 {
            660
        } else {
            0
        };
        let sound_rate = if bps >= 1_000_000 { 660 * 25 } else { 0 };
        let per_cycle = (bps / 8 - sound_rate) * 2;
        let unit = per_cycle / (u64::from(KEYFRAME_EVERY) - 1 + KEYFRAME_WEIGHT);
        let picture = if frame.is_multiple_of(KEYFRAME_EVERY) {
            unit * KEYFRAME_WEIGHT
        } else {
            unit
        };
        (picture, sound)
    }
}

impl Default for Shape {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
#[path = "measure_tests.rs"]
mod tests;
