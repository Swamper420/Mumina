//! Lap coaching for your own car: checkpoint splits against your best lap, and a ghost
//! that replays that lap. Online states arrive every second tick, so times measured here
//! can differ from the server's by one tick; that is too little to see on a split.
use super::smooth::{Pose, blend};
use mumina_protocol::{
    SessionId,
    racing::{HZ, Phase, Standings, Track},
};
use std::sync::Arc;

/// How long a split stays on screen.
pub const SPLIT_TICKS: u32 = 3 * HZ;
/// Gaps wider than this are recoveries, which the ghost jumps instead of gliding.
const JUMP: f32 = 12.;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Sample {
    /// Ticks since the lap started.
    tick: u32,
    pose: Pose,
}

#[derive(Default)]
struct Lap {
    /// Ticks into the lap at each checkpoint.
    splits: Vec<u32>,
    path: Vec<Sample>,
}

/// A checkpoint or lap time compared with your best lap.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Split {
    /// Ticks slower (positive) or faster (negative) than your best lap at this point.
    pub delta: i64,
    /// Checkpoint number counted from one, or zero at the finish line.
    pub gate: u8,
    /// Race tick it was taken at.
    pub tick: u32,
}

#[derive(Default)]
pub(super) struct Coach {
    track: Option<Arc<Track>>,
    racing: bool,
    /// Race tick the current lap started at; `None` outside a race or before the first
    /// line crossing seen.
    start: Option<u32>,
    last_tick: u32,
    laps: u8,
    gates: u8,
    current: Lap,
    best: Option<(u32, Lap)>,
    split: Option<Split>,
}

impl Coach {
    /// Follow car `id` through one more state. Call it with every state, in order.
    pub(super) fn observe(&mut self, id: SessionId, track: &Arc<Track>, state: &Standings) {
        if !self.track.as_ref().is_some_and(|t| Arc::ptr_eq(t, track)) {
            *self = Self {
                track: Some(track.clone()),
                ..Self::default()
            };
        }
        let Some(car) = state.cars.iter().find(|c| c.id == id) else {
            return;
        };
        let restarted = state.ticks < self.last_tick;
        self.last_tick = state.ticks;
        if state.phase != Phase::Racing {
            self.racing = false;
            self.start = None;
            self.split = None;
            return;
        }
        if !self.racing || restarted {
            self.racing = true;
            self.current = Lap::default();
            self.split = None;
            self.laps = car.laps;
            self.gates = car.gates;
            // The first lap starts with the race. Joined later, wait for the line so
            // the checkpoint splits line up.
            self.start = (car.laps == 0 && car.gates == 0).then_some(0);
        }
        let pose = Pose {
            id,
            x: car.x,
            y: car.y,
            z: car.z,
            heading: car.heading,
        };
        if car.laps > self.laps {
            if let Some(start) = self.start {
                let time = state.ticks - start;
                self.record(time, pose);
                if let Some((best, _)) = &self.best {
                    self.split = Some(Split {
                        delta: i64::from(time) - i64::from(*best),
                        gate: 0,
                        tick: state.ticks,
                    });
                }
                if self.best.as_ref().is_none_or(|(best, _)| time < *best) {
                    self.best = Some((time, std::mem::take(&mut self.current)));
                }
            }
            self.current = Lap::default();
            self.start = Some(state.ticks);
            self.laps = car.laps;
            self.gates = 0;
        }
        let Some(start) = self.start else {
            return;
        };
        let at = state.ticks - start;
        while self.gates < car.gates {
            let gate = usize::from(self.gates);
            self.current.splits.push(at);
            if let Some(best) = self.best.as_ref().and_then(|(_, b)| b.splits.get(gate)) {
                self.split = Some(Split {
                    delta: i64::from(at) - i64::from(*best),
                    gate: self.gates + 1,
                    tick: state.ticks,
                });
            }
            self.gates += 1;
        }
        if car.finished.is_some() {
            self.start = None;
        } else {
            self.record(at, pose);
        }
    }

    fn record(&mut self, tick: u32, pose: Pose) {
        if self.current.path.last().is_none_or(|s| s.tick < tick) {
            self.current.path.push(Sample { tick, pose });
        }
    }

    /// The most recent split, while it is still worth showing at race tick `now`.
    pub(super) fn split(&self, now: u32) -> Option<Split> {
        self.split
            .filter(|s| now >= s.tick && now - s.tick < SPLIT_TICKS)
    }

    /// The race tick of the latest state seen.
    pub(super) fn now(&self) -> u32 {
        self.last_tick
    }

    /// Ticks of your best lap on this circuit so far.
    #[cfg(test)]
    fn best(&self) -> Option<u32> {
        self.best.as_ref().map(|(t, _)| *t)
    }

    /// Where your best lap was at race tick `tick` of the current lap.
    pub(super) fn ghost(&self, tick: f64) -> Option<Pose> {
        let start = f64::from(self.start?);
        let path = &self.best.as_ref()?.1.path;
        let t = tick - start;
        let end = path.last()?;
        if t < 0. || t > f64::from(end.tick) {
            return None;
        }
        let i = path.partition_point(|s| f64::from(s.tick) <= t);
        let a = path.get(i.checked_sub(1)?)?;
        let Some(b) = path.get(i) else {
            return Some(a.pose);
        };
        if (b.pose.x - a.pose.x).hypot(b.pose.y - a.pose.y) > JUMP {
            return Some(a.pose);
        }
        let f = (t - f64::from(a.tick)) / f64::from(b.tick - a.tick);
        Some(blend(&a.pose, &b.pose, f as f32))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::racing::{Car, Model, Paint};

    fn car(x: f32, laps: u8, gates: u8) -> Car {
        Car {
            id: 3,
            name: "A".into(),
            paint: Paint::basic(Model::Korolla, 0),
            x,
            y: 0.,
            heading: 0.,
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
            laps,
            gates,
            finished: None,
            best_lap: None,
            ready: false,
            pit: None,
            draft: 0.,
            dirty_air: 0.,
            damage: Default::default(),
            line_grip: 0,
        }
    }

    fn state(ticks: u32, car: Car) -> Standings {
        Standings {
            phase: Phase::Racing,
            ticks,
            cars: vec![car],
            downed: vec![],
        }
    }

    /// Drive one 100-tick lap at `pace` metres per tick with a checkpoint at tick 40.
    fn lap(coach: &mut Coach, track: &Arc<Track>, from: u32, laps: u8, pace: f32, len: u32) {
        for t in 1..=len {
            let gates = u8::from(t >= len * 2 / 5);
            let done = t == len;
            let c = car(
                t as f32 * pace,
                if done { laps + 1 } else { laps },
                if done { 0 } else { gates },
            );
            coach.observe(3, track, &state(from + t, c));
        }
    }

    #[test]
    fn splits_compare_each_checkpoint_and_lap_with_the_best_lap() {
        let track = Arc::new(mumina_racing::harbor_loop());
        let mut coach = Coach::default();
        coach.observe(3, &track, &state(0, car(0., 0, 0)));
        lap(&mut coach, &track, 0, 0, 1., 100);
        assert_eq!(coach.best(), Some(100));
        assert_eq!(coach.split(100), None, "no split before a best lap exists");
        // A slower lap: checkpoint at 48 instead of 40, line at 120 instead of 100.
        lap(&mut coach, &track, 100, 1, 1., 120);
        let s = coach.split(220).unwrap();
        assert_eq!((s.delta, s.gate), (20, 0));
        assert_eq!(coach.best(), Some(100), "a slower lap keeps the old ghost");
        // A faster lap: ahead at the checkpoint, then the new best at the line.
        for t in 1..=90 {
            let (laps, gates) = if t == 90 {
                (3, 0)
            } else {
                (2, u8::from(t >= 36))
            };
            coach.observe(3, &track, &state(220 + t, car(t as f32, laps, gates)));
            if t == 36 {
                let s = coach.split(256).unwrap();
                assert_eq!((s.delta, s.gate), (-4, 1));
            }
        }
        assert_eq!(coach.best(), Some(90));
        assert_eq!(coach.split(310).unwrap().delta, -10);
        assert_eq!(coach.split(310 + SPLIT_TICKS), None, "splits fade");
    }

    #[test]
    fn ghost_replays_the_best_lap_from_the_line_and_resets_with_the_circuit() {
        let track = Arc::new(mumina_racing::harbor_loop());
        let mut coach = Coach::default();
        coach.observe(3, &track, &state(0, car(0., 0, 0)));
        lap(&mut coach, &track, 0, 0, 2., 100);
        // The new lap started at tick 100: halfway through tick 10 the ghost was at 21 m.
        let g = coach.ghost(110.5).unwrap();
        assert!((g.x - 21.).abs() < 1e-3, "{}", g.x);
        assert!(coach.ghost(99.).is_none(), "nothing before the lap started");
        assert!(
            coach.ghost(201.).is_none(),
            "nothing after the best lap ended"
        );
        // Back to the lobby and a new race on the same circuit keeps the ghost.
        let mut lobby = state(0, car(0., 0, 0));
        lobby.phase = Phase::Lobby;
        coach.observe(3, &track, &lobby);
        coach.observe(3, &track, &state(1, car(0., 0, 0)));
        assert!(coach.ghost(11.).is_some());
        // Another circuit forgets it.
        let other = Arc::new(mumina_racing::pine_bay());
        coach.observe(3, &other, &state(2, car(0., 0, 0)));
        assert!(coach.ghost(12.).is_none());
        assert_eq!(coach.best(), None);
    }
}
