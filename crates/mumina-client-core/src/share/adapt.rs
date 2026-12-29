//! Keeps a running share within what the network and this computer can carry.
//!
//! Trouble lowers the encoder's bitrate first, which nobody has to reconnect for. Only pressure
//! that stays costs resolution, and frame rate goes last. The quality comes back by itself, frame
//! rate first. Everything here is arithmetic on reports and an injected clock.

use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use super::quality::{Quality, required_bps, video_bps_within};
use super::setup::ReducedBy;

/// Added delay that counts as pressure when two reports in a row show it.
const PRESSURE_MS: u32 = 60;
/// Added delay below which the link has headroom.
const HEALTHY_MS: u32 = 25;
/// Queued video older than this is worthless.
const STALE_MS: u32 = 250;
/// Pressure this long costs resolution.
const PERSISTENT: Duration = Duration::from_millis(2_500);
/// Time for a lower bitrate to show in the reports.
const TRIM_SPACING: Duration = Duration::from_millis(700);
const RESET_SPACING: Duration = Duration::from_secs(2);
/// Health before the bitrate climbs again, and between budget raises.
const RAMP_AFTER: Duration = Duration::from_secs(5);
/// Health before a step up.
const STEP_UP_AFTER: Duration = Duration::from_secs(16);
const LONGEST_RAMP_HOLD: Duration = Duration::from_secs(60);
const LONGEST_HOLD: Duration = Duration::from_secs(180);
/// A step up that meets pressure this soon was wrong.
const TRIAL: Duration = Duration::from_secs(6);
/// Pressure at the lowest quality for this long ends the share.
const GIVE_UP: Duration = Duration::from_secs(8);
/// Health on a still picture says little, so it has to last this many times longer.
const IDLE_HOLD_FACTOR: u32 = 3;

/// What the sender has to do now.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Orders {
    /// Discard queued video and go on with a keyframe on a new stream.
    pub reset: bool,
    /// End the share: not even the lowest quality gets through.
    pub give_up: Option<ReducedBy>,
}

/// What one uplink report says.
#[derive(Debug, Clone, Copy)]
pub struct LinkSample {
    /// Added delay of what arrived at the server, or of what waits here, whichever is worse.
    pub delay_ms: u32,
    /// Rate at which the share arrived lately. `None` when that is not known.
    pub delivered_bps: Option<u64>,
}

/// One change of quality, for diagnostics.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Step {
    Trimmed,
    Lowered,
    Raised,
    RolledBack,
}

#[derive(Debug, Clone)]
pub struct Adaptation {
    selected: Quality,
    current: Quality,
    sound: bool,
    /// The tested budget. Never exceeded.
    cap_bps: u64,
    /// The part of it that works at the moment.
    budget_bps: u64,
    video_bps: u64,
    reduced: Option<ReducedBy>,

    pressured_reports: u32,
    pressure_since: Option<Instant>,
    healthy_since: Option<Instant>,
    /// Healthy time with enough traffic to mean something.
    proven: Duration,
    idle: Duration,
    last_sample: Option<Instant>,
    last_trim: Option<Instant>,
    last_reset: Option<Instant>,
    last_raise: Option<Instant>,
    /// Health to wait for before the bitrate climbs. Longer after climbs that ended in a queue.
    ramp_after: Duration,
    hold: Duration,
    /// Where to go back to when the latest step up turns out wrong.
    trial: Option<(Instant, Quality, u64)>,
    overloaded_since: Option<Instant>,
    /// Nothing above this pair until the time given: the encoder was too slow for it.
    device_limit: Option<(Quality, Instant)>,
    pub last_step: Option<Step>,
}

impl Adaptation {
    /// `cap_bps` has to cover `selected`.
    #[must_use]
    pub fn new(selected: Quality, sound: bool, cap_bps: u64) -> Self {
        let table = selected.video_bps().unwrap_or_default();
        Self {
            selected,
            current: selected,
            sound,
            cap_bps,
            budget_bps: cap_bps,
            video_bps: table.min(video_bps_within(cap_bps, sound)),
            reduced: None,
            pressured_reports: 0,
            pressure_since: None,
            healthy_since: None,
            proven: Duration::ZERO,
            idle: Duration::ZERO,
            last_sample: None,
            last_trim: None,
            last_reset: None,
            last_raise: None,
            ramp_after: RAMP_AFTER,
            hold: STEP_UP_AFTER,
            trial: None,
            overloaded_since: None,
            device_limit: None,
            last_step: None,
        }
    }

    /// The pair to encode now.
    #[must_use]
    pub const fn quality(&self) -> Quality {
        self.current
    }

    #[must_use]
    pub const fn video_bps(&self) -> u64 {
        self.video_bps
    }

    #[must_use]
    pub const fn budget_bps(&self) -> u64 {
        self.budget_bps
    }

    #[must_use]
    pub const fn selected(&self) -> Quality {
        self.selected
    }

    /// Why less than the selected quality is sent. A trimmed bitrate alone is not worth a word.
    #[must_use]
    pub fn reduced(&self) -> Option<ReducedBy> {
        self.reduced.filter(|_| self.current != self.selected)
    }

    /// Highest bitrate of the current pair within the working budget.
    fn ceiling(&self) -> u64 {
        let table = self.current.video_bps().unwrap_or_default();
        table.min(video_bps_within(self.budget_bps, self.sound))
    }

    /// Below this another pair looks better: the next smaller picture, or where there is none at
    /// this frame rate, fewer pictures.
    fn floor(&self) -> u64 {
        let table = self.current.video_bps().unwrap_or_default();
        let smaller = self
            .current
            .resolution
            .lower()
            .and_then(|r| Quality::new(r, self.current.fps).video_bps());
        let slower = || {
            let rate = lower_tier(self.current).and_then(Quality::video_bps);
            rate.map(|bps| bps * 6 / 5)
        };
        smaller.or_else(slower).unwrap_or(0).max(table / 2)
    }

    fn fits(&self, quality: Quality) -> bool {
        quality
            .video_bps()
            .is_some_and(|video| required_bps(video, self.sound) <= self.budget_bps)
    }

    fn allowed_here(&self, quality: Quality, now: Instant) -> bool {
        self.device_limit
            .is_none_or(|(limit, until)| now >= until || quality.video_bps() <= limit.video_bps())
    }

    /// A report about the way to the server.
    pub fn on_link(&mut self, sample: LinkSample, now: Instant) -> Orders {
        let since_last = self
            .last_sample
            .map_or(Duration::ZERO, |at| now.saturating_duration_since(at))
            .min(Duration::from_secs(1));
        self.last_sample = Some(now);

        if sample.delay_ms > PRESSURE_MS {
            self.pressured_reports += 1;
            self.healthy_since = None;
            self.proven = Duration::ZERO;
            self.idle = Duration::ZERO;
            // One late report can be a single lost packet. Stale video is trouble right away.
            if self.pressured_reports < 2 && sample.delay_ms <= STALE_MS {
                return Orders::default();
            }
            return self.under_pressure(sample, now);
        }
        self.pressured_reports = 0;
        self.pressure_since = None;
        if sample.delay_ms > HEALTHY_MS {
            // Neither: keep things as they are.
            self.healthy_since = None;
            return Orders::default();
        }
        self.healthy_since.get_or_insert(now);
        let busy = sample
            .delivered_bps
            .is_some_and(|rate| rate * 2 >= self.video_bps);
        if busy {
            self.proven += since_last;
        } else {
            self.idle += since_last;
        }
        self.recover(now);
        Orders::default()
    }

    fn under_pressure(&mut self, sample: LinkSample, now: Instant) -> Orders {
        let since = *self.pressure_since.get_or_insert(now);
        let mut orders = Orders::default();
        if sample.delay_ms > STALE_MS && elapsed(self.last_reset, now) >= RESET_SPACING {
            orders.reset = true;
            self.last_reset = Some(now);
        }
        if let Some((until, back_to, budget)) = self.trial.take()
            && now < until
        {
            self.budget_bps = self.budget_bps.min(budget);
            self.current = back_to;
            self.video_bps = self.ceiling();
            self.hold = (self.hold * 2).min(LONGEST_HOLD);
            self.restart_pressure(now);
            self.reduced = Some(ReducedBy::Network);
            self.last_step = Some(Step::RolledBack);
            return orders;
        }

        let at_floor = self.video_bps <= self.floor();
        let waited = elapsed(self.last_trim, now) >= TRIM_SPACING;
        if now.saturating_duration_since(since) >= PERSISTENT || (at_floor && waited) {
            self.shrink_budget(sample);
            if self.step_down(now) {
                self.reduced = Some(ReducedBy::Network);
                self.restart_pressure(now);
            } else if now.saturating_duration_since(since) >= GIVE_UP {
                orders.give_up = Some(ReducedBy::Network);
            }
        } else if waited {
            self.trim(if sample.delay_ms > STALE_MS { 70 } else { 77 }, now);
        }
        orders
    }

    /// The step itself needs time to show. Until then the old delay must not count again.
    fn restart_pressure(&mut self, now: Instant) {
        self.pressure_since = None;
        self.pressured_reports = 0;
        self.last_trim = Some(now);
    }

    fn trim(&mut self, percent: u64, now: Instant) {
        if elapsed(self.last_raise.take(), now) < RAMP_AFTER * 2 {
            self.ramp_after = (self.ramp_after * 2).min(LONGEST_RAMP_HOLD);
        }
        self.video_bps = (self.video_bps * percent / 100).max(self.floor());
        self.last_trim = Some(now);
        self.last_step = Some(Step::Trimmed);
    }

    fn shrink_budget(&mut self, sample: LinkSample) {
        self.budget_bps = self.budget_bps / 5 * 4;
        // There is a queue, so what arrives is what the link carries.
        if let Some(delivered) = sample.delivered_bps.filter(|&rate| rate > 0) {
            self.budget_bps = self.budget_bps.min(delivered);
        }
    }

    /// Next lower pair that fits: smaller pictures first, then fewer of them.
    fn step_down(&mut self, now: Instant) -> bool {
        let mut fps = Some(self.current);
        let mut found = None;
        while let Some(tier) = fps {
            let mut resolution = if tier.fps == self.current.fps {
                tier.resolution.lower()
            } else {
                Some(tier.resolution)
            };
            while let Some(r) = resolution {
                let candidate = Quality::new(r, tier.fps);
                if self.fits(candidate) && self.allowed_here(candidate, now) {
                    found = Some(candidate);
                    break;
                }
                resolution = r.lower();
            }
            if found.is_some() {
                break;
            }
            fps = lower_tier(tier);
        }
        // Nothing fits the shrunken budget: the bottom of the table is worth a try.
        let found = found.or_else(|| {
            Quality::all()
                .into_iter()
                .last()
                .filter(|bottom| *bottom != self.current)
        });
        let Some(next) = found else {
            return false;
        };
        self.current = next;
        self.budget_bps = self.budget_bps.max(self.needed(next));
        self.video_bps = self.ceiling();
        self.trial = None;
        self.last_step = Some(Step::Lowered);
        true
    }

    fn needed(&self, quality: Quality) -> u64 {
        required_bps(quality.video_bps().unwrap_or_default(), self.sound).min(self.cap_bps)
    }

    fn recover(&mut self, now: Instant) {
        if let Some((until, ..)) = self.trial
            && now >= until
        {
            self.trial = None;
            self.hold = STEP_UP_AFTER;
        }
        let healthy = self
            .healthy_since
            .map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
        if healthy >= self.ramp_after && elapsed(self.last_raise, now) >= Duration::from_secs(1) {
            // Smoothly: full again after about five seconds.
            let ceiling = self.ceiling();
            if self.video_bps < ceiling {
                self.video_bps = (self.video_bps + ceiling / 16).min(ceiling);
                self.last_raise = Some(now);
            } else if elapsed(self.last_raise, now) >= RAMP_AFTER * 2 {
                self.ramp_after = RAMP_AFTER;
            }
        }
        if self.current == self.selected {
            if self.proven >= RAMP_AFTER && self.budget_bps < self.cap_bps {
                self.grow_budget();
            }
            return;
        }
        let ready = self.proven >= self.hold || self.idle >= self.hold * IDLE_HOLD_FACTOR;
        if !ready || self.video_bps < self.ceiling() {
            return;
        }
        let Some(next) = self.next_up().filter(|q| self.allowed_here(*q, now)) else {
            return;
        };
        // Holding out this long raises the budget as often as it would have grown on the way.
        let steps = self.hold.as_secs() / RAMP_AFTER.as_secs();
        for _ in 0..steps {
            self.grow_budget();
        }
        self.proven = Duration::ZERO;
        self.idle = Duration::ZERO;
        if self.fits(next) {
            self.trial = Some((now + TRIAL, self.current, self.budget_bps));
            self.current = next;
            self.video_bps = self.ceiling();
            self.last_step = Some(Step::Raised);
            if next == self.selected {
                self.reduced = None;
            }
        }
    }

    fn grow_budget(&mut self) {
        self.budget_bps = (self.budget_bps + self.budget_bps / 10).min(self.cap_bps);
        self.proven = Duration::ZERO;
    }

    /// One step back towards the selected pair, frame rate first.
    fn next_up(&self) -> Option<Quality> {
        let faster = [30, 60, 120]
            .into_iter()
            .find(|&fps| fps > self.current.fps && fps <= self.selected.fps)
            .map(|fps| Quality::new(self.current.resolution, fps))
            .filter(|q| q.video_bps().is_some());
        faster.or_else(|| {
            super::quality::Resolution::ALL
                .into_iter()
                .find(|&r| r > self.current.resolution && r <= self.selected.resolution)
                .map(|r| Quality::new(r, self.current.fps))
                .filter(|q| q.video_bps().is_some())
        })
    }

    /// Whether the encoder missed its deadlines in the last quarter of a second.
    pub fn on_encoder(&mut self, overloaded: bool, now: Instant) -> Orders {
        if !overloaded {
            self.overloaded_since = None;
            return Orders::default();
        }
        let since = *self.overloaded_since.get_or_insert(now);
        self.healthy_since = None;
        self.proven = Duration::ZERO;
        self.idle = Duration::ZERO;
        let lasted = now.saturating_duration_since(since);
        if lasted >= PERSISTENT {
            // The network budget stays: it is not the network's fault.
            let too_much = self.current;
            if self.step_down(now) {
                self.device_limit = Some((self.current, now + self.hold * 4));
                self.reduced = Some(ReducedBy::Encoder);
                self.overloaded_since = Some(now);
            } else if lasted >= GIVE_UP {
                self.current = too_much;
                return Orders {
                    give_up: Some(ReducedBy::Encoder),
                    ..Orders::default()
                };
            }
        } else if lasted >= Duration::from_millis(500)
            && elapsed(self.last_trim, now) >= TRIM_SPACING
        {
            self.trim(77, now);
        }
        Orders::default()
    }

    /// The tested budget changed, e.g. because the way to the server did.
    pub fn set_cap(&mut self, cap_bps: u64, now: Instant) {
        self.cap_bps = cap_bps;
        self.budget_bps = self.budget_bps.min(cap_bps);
        if !self.fits(self.current) && self.step_down(now) {
            self.reduced = Some(ReducedBy::Network);
        }
        self.budget_bps = self.budget_bps.min(cap_bps);
        self.video_bps = self.video_bps.min(self.ceiling());
    }
}

fn elapsed(since: Option<Instant>, now: Instant) -> Duration {
    since.map_or(Duration::MAX, |at| now.saturating_duration_since(at))
}

/// The same picture one frame rate lower.
fn lower_tier(quality: Quality) -> Option<Quality> {
    let fps = super::quality::FRAME_RATES
        .into_iter()
        .find(|&fps| fps < quality.fps)?;
    Some(Quality { fps, ..quality })
}

#[cfg(test)]
#[path = "adapt_tests.rs"]
mod tests;
