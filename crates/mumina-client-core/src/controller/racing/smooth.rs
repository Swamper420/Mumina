//! Display poses between authoritative states.
//!
//! The simulation advances in whole 60 Hz steps and the server publishes every second
//! step. Drawing those states directly makes cars stutter whenever a frame lands between
//! steps or a packet arrives late. Keep a short timeline of states with the local time
//! each one applies to and sample it slightly in the past, so every frame shows a pose
//! between two real states.
use mumina_protocol::{
    SessionId,
    racing::{HZ, Phase, Standings},
};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

const TICK: f64 = 1. / HZ as f64;
/// Online states arrive two ticks apart. Stay far enough behind to bridge one late packet.
const NETWORK_DELAY: f64 = 4.5 * TICK;
/// Jumps longer than this are recoveries or resets, never motion to interpolate.
const TELEPORT: f32 = 12.;
const MAX_EXTRAPOLATION: f64 = 3. * TICK;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pose {
    pub id: SessionId,
    pub x: f32,
    pub y: f32,
    pub z: f32,
    pub heading: f32,
}

struct Entry {
    tick: u32,
    /// Local time this state applies to. Exact offline, estimated online.
    at: Instant,
    poses: Vec<Pose>,
}

#[derive(Default)]
pub(super) struct Timeline {
    entries: VecDeque<Entry>,
    /// Estimated local instant of server tick zero.
    origin: Option<Instant>,
    online: bool,
}

pub(super) fn poses(state: &Standings) -> Vec<Pose> {
    state
        .cars
        .iter()
        .map(|c| Pose {
            id: c.id,
            x: c.x,
            y: c.y,
            z: c.z,
            heading: c.heading,
        })
        .collect()
}

impl Timeline {
    pub(super) fn online() -> Self {
        Self {
            online: true,
            ..Self::default()
        }
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.origin = None;
    }

    /// Offline: record the state reached by a step that completed at `at`.
    pub(super) fn step(&mut self, tick: u32, at: Instant, poses: Vec<Pose>) {
        if self.entries.back().is_some_and(|e| tick < e.tick) {
            self.clear();
        }
        self.entries.push_back(Entry { tick, at, poses });
        while self.entries.len() > 2 {
            self.entries.pop_front();
        }
    }

    /// Online: record a snapshot that arrived at `now`.
    pub(super) fn arrive(&mut self, now: Instant, state: &Standings) {
        if state.phase != Phase::Racing || self.entries.back().is_some_and(|e| state.ticks < e.tick)
        {
            self.clear();
            if state.phase != Phase::Racing {
                return;
            }
        }
        let offset = Duration::from_secs_f64(state.ticks as f64 * TICK);
        let base = now.checked_sub(offset).unwrap_or(now);
        // The earliest arrival is the least delayed one. Drift later slowly so a
        // lasting increase in latency is absorbed instead of starving the buffer.
        self.origin = Some(match self.origin {
            Some(o) if base >= o => o + (base - o).mul_f64(0.02),
            _ => base,
        });
        if self.entries.back().is_some_and(|e| e.tick == state.ticks) {
            self.entries.pop_back();
        }
        self.entries.push_back(Entry {
            tick: state.ticks,
            at: now,
            poses: poses(state),
        });
        while self.entries.len() > 12 {
            self.entries.pop_front();
        }
        if let Some(origin) = self.origin {
            for e in &mut self.entries {
                e.at = origin + Duration::from_secs_f64(e.tick as f64 * TICK);
            }
        }
    }

    /// The two states around the instant drawn at `now`, and how far between them it lies.
    fn span(&self, now: Instant) -> Option<(&Entry, &Entry, f32)> {
        let newest = self.entries.back()?;
        let delay = if self.online { NETWORK_DELAY } else { TICK };
        let target = now.checked_sub(Duration::from_secs_f64(delay))?;
        let (a, b) = match self.entries.iter().position(|e| e.at >= target) {
            Some(0) => return Some((&self.entries[0], &self.entries[0], 0.)),
            Some(i) => (&self.entries[i - 1], &self.entries[i]),
            None if self.entries.len() >= 2 => (&self.entries[self.entries.len() - 2], newest),
            None => return Some((newest, newest, 0.)),
        };
        let span = b.at.saturating_duration_since(a.at).as_secs_f64();
        if span <= 0. {
            return Some((b, b, 0.));
        }
        let late = target.saturating_duration_since(a.at).as_secs_f64();
        Some((a, b, (late.min(span + MAX_EXTRAPOLATION) / span) as f32))
    }

    /// Poses to draw at `now`, or `None` before two states are known.
    pub(super) fn sample(&self, now: Instant) -> Option<Vec<Pose>> {
        let (a, b, f) = self.span(now)?;
        Some(
            b.poses
                .iter()
                .map(|p| match a.poses.iter().find(|q| q.id == p.id) {
                    Some(q) if (p.x - q.x).hypot(p.y - q.y) < TELEPORT => blend(q, p, f),
                    _ => *p,
                })
                .collect(),
        )
    }

    /// The race tick drawn at `now`, between whole ticks.
    pub(super) fn tick(&self, now: Instant) -> Option<f64> {
        let (a, b, f) = self.span(now)?;
        Some(f64::from(a.tick) + f64::from(b.tick - a.tick) * f64::from(f))
    }
}

pub(super) fn blend(a: &Pose, b: &Pose, f: f32) -> Pose {
    use std::f32::consts::{PI, TAU};
    let turn = (b.heading - a.heading + PI).rem_euclid(TAU) - PI;
    Pose {
        id: b.id,
        x: a.x + (b.x - a.x) * f,
        y: a.y + (b.y - a.y) * f,
        z: a.z + (b.z - a.z) * f,
        heading: a.heading + turn * f,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::racing::{Car, Model, Paint};

    fn state(tick: u32, x: f32) -> Standings {
        Standings {
            phase: Phase::Racing,
            ticks: tick,
            downed: vec![],
            cars: vec![Car {
                id: 7,
                name: "A".into(),
                paint: Paint::basic(Model::Korolla, 0),
                x,
                y: 10.,
                heading: 3.1,
                speed: 0.,
                z: 0.,
                airborne: false,
                skidding: false,
                on_bridge: false,
                sinking: 0,
                impact_tick: 0,
                impact_speed: 0.,
                stained: 0,
                fuel: 100.,
                tires: 100.,
                service: 0,
                laps: 0,
                gates: 0,
                finished: None,
                best_lap: None,
                ready: false,
                pit: None,
                draft: 0.,
                dirty_air: 0.,
                damage: Default::default(),
                line_grip: 0,
            }],
        }
    }

    #[test]
    fn online_snapshots_play_back_evenly_despite_jitter() {
        let mut line = Timeline::online();
        let start = Instant::now();
        // 30 Hz snapshots, a metre per tick, every third one 20 ms late.
        let arrival = |n: u64| {
            start + Duration::from_millis(n * 2000 / 60 + if n.is_multiple_of(3) { 20 } else { 0 })
        };
        let mut next = 0;
        let mut last = None;
        // Draw a frame every 7 ms, delivering whatever has arrived by then.
        for frame in 0..280u64 {
            let now = start + Duration::from_millis(frame * 7);
            while arrival(next) <= now {
                line.arrive(arrival(next), &state(2 * next as u32, 2. * next as f32));
                next += 1;
            }
            let Some(poses) = line.sample(now) else {
                continue;
            };
            let x = poses[0].x;
            if frame > 70
                && let Some(prev) = last
            {
                let step: f32 = x - prev;
                // 7 ms at 60 m/s is 0.42 m. Allow for the origin estimate settling.
                assert!((0.3..0.55).contains(&step), "uneven step {step} at {frame}");
            }
            last = Some(x);
        }
    }

    #[test]
    fn offline_steps_interpolate_headings_the_short_way_and_snap_teleports() {
        let mut line = Timeline::default();
        let t0 = Instant::now();
        let mut a = state(1, 0.);
        a.cars[0].heading = 3.1;
        let mut b = state(2, 1.);
        b.cars[0].heading = -3.1;
        line.step(1, t0, poses(&a));
        line.step(2, t0 + Duration::from_secs_f64(TICK), poses(&b));
        let mid = line
            .sample(t0 + Duration::from_secs_f64(1.5 * TICK))
            .unwrap()[0];
        assert!((mid.x - 0.5).abs() < 0.01);
        assert!(
            mid.heading.abs() > 3.1,
            "turned through zero: {}",
            mid.heading
        );
        line.step(
            3,
            t0 + Duration::from_secs_f64(2. * TICK),
            poses(&state(3, 40.)),
        );
        let jump = line
            .sample(t0 + Duration::from_secs_f64(2.5 * TICK))
            .unwrap()[0];
        assert_eq!(jump.x, 40.);
    }

    #[test]
    fn lobby_and_countdown_clear_the_online_timeline() {
        let mut line = Timeline::online();
        let now = Instant::now();
        line.arrive(now, &state(10, 1.));
        let mut lobby = state(0, 0.);
        lobby.phase = Phase::Lobby;
        line.arrive(now, &lobby);
        assert!(line.sample(now + Duration::from_secs(1)).is_none());
    }
}
