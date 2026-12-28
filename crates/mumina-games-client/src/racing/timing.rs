//! Timing board: when each car passed each checkpoint, and from that the lap times and gaps.
//! The server only sends standings, so every client keeps its own board. Online states
//! arrive every second tick; a gap can be off by one tick, too little to see.
use mumina_protocol::SessionId;
use mumina_racing::wire::{Car, HZ, Phase, Standings, Track};
use std::sync::Arc;

/// Distance to the car one place ahead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Gap {
    /// Nobody is ahead.
    Leader,
    /// Ticks behind at the last checkpoint both have passed. Once the car ahead has been
    /// through the next one, that wait in whole seconds counts too.
    Ticks(u32),
    Laps(u32),
    /// No checkpoint passed yet.
    Unknown,
}

struct Passes {
    id: SessionId,
    /// Race tick of each checkpoint and line crossing since the start, in order.
    ticks: Vec<u32>,
}

#[derive(Default)]
pub struct Timing {
    track: Option<Arc<Track>>,
    now: u32,
    /// Checkpoints plus the finish line.
    sectors: usize,
    cars: Vec<Passes>,
}

impl Timing {
    /// Call with every state, in order.
    pub fn observe(&mut self, track: &Arc<Track>, state: &Standings) {
        let same = self.track.as_ref().is_some_and(|t| Arc::ptr_eq(t, track));
        if !same || state.ticks < self.now || state.phase == Phase::Lobby {
            *self = Self {
                track: Some(track.clone()),
                sectors: track.gates.len() + 1,
                ..Self::default()
            };
        }
        self.now = state.ticks;
        if state.phase == Phase::Lobby {
            return;
        }
        self.cars
            .retain(|p| state.cars.iter().any(|c| c.id == p.id));
        for c in &state.cars {
            let count = self.count(c);
            let at = c.finished.unwrap_or(state.ticks);
            let i = self
                .cars
                .iter()
                .position(|p| p.id == c.id)
                .unwrap_or_else(|| {
                    self.cars.push(Passes {
                        id: c.id,
                        ticks: vec![],
                    });
                    self.cars.len() - 1
                });
            self.cars[i].ticks.resize(count, at);
        }
    }

    fn count(&self, c: &Car) -> usize {
        usize::from(c.laps) * self.sectors + usize::from(c.gates)
    }

    fn passes(&self, id: SessionId) -> &[u32] {
        self.cars
            .iter()
            .find(|p| p.id == id)
            .map_or(&[], |p| &p.ticks)
    }

    /// Tick at which `lap` (from zero) started.
    fn start(&self, id: SessionId, lap: usize) -> Option<u32> {
        match lap * self.sectors {
            0 => Some(0),
            n => self.passes(id).get(n - 1).copied(),
        }
    }

    /// Ticks into the lap this car is on.
    pub fn current_lap(&self, c: &Car) -> u32 {
        let start = self.start(c.id, usize::from(c.laps)).unwrap_or(self.now);
        c.finished.unwrap_or(self.now).saturating_sub(start)
    }

    /// Ticks of this car's latest complete lap.
    pub fn last_lap(&self, c: &Car) -> Option<u32> {
        let done = usize::from(c.laps);
        let from = self.start(c.id, done.checked_sub(1)?)?;
        Some(self.start(c.id, done)?.saturating_sub(from))
    }

    /// Each car's gap to the one before it. Cars are given in race order.
    pub fn gaps(&self, ranked: &[&Car]) -> Vec<Gap> {
        ranked
            .iter()
            .enumerate()
            .map(|(i, c)| match i.checked_sub(1) {
                None => Gap::Leader,
                Some(a) => self.gap(ranked[a].id, c.id),
            })
            .collect()
    }

    fn gap(&self, ahead: SessionId, behind: SessionId) -> Gap {
        let (a, b) = (self.passes(ahead), self.passes(behind));
        let laps = a.len().saturating_sub(b.len()) / self.sectors.max(1);
        if laps > 0 {
            return Gap::Laps(laps as u32);
        }
        let waiting = a
            .get(b.len())
            .map(|t| self.now.saturating_sub(*t) / HZ * HZ);
        let passed = b
            .iter()
            .zip(a)
            .next_back()
            .map(|(b, a)| b.saturating_sub(*a));
        match passed.max(waiting) {
            Some(ticks) => Gap::Ticks(ticks),
            None => Gap::Unknown,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixture::car;
    use super::*;

    fn board() -> (Timing, Arc<Track>, u8) {
        let track = Arc::new(mumina_racing::harbor_loop());
        let gates = track.gates.len() as u8;
        (Timing::default(), track, gates)
    }

    fn at(ticks: u32, cars: Vec<Car>) -> Standings {
        Standings {
            phase: Phase::Racing,
            ticks,
            cars,
            downed: vec![],
        }
    }

    #[test]
    fn laps_run_from_line_to_line_for_every_car() {
        let (mut t, track, gates) = board();
        t.observe(&track, &at(1, vec![car(1, 0, 0)]));
        assert_eq!(t.last_lap(&car(1, 0, 0)), None);
        for g in 1..=gates {
            t.observe(&track, &at(u32::from(g) * 10, vec![car(1, 0, g)]));
        }
        t.observe(&track, &at(700, vec![car(1, 1, 0)]));
        t.observe(&track, &at(760, vec![car(1, 1, 1)]));
        let c = car(1, 1, 1);
        assert_eq!((t.last_lap(&c), t.current_lap(&c)), (Some(700), 60));
        let done = Car {
            finished: Some(1300),
            ..car(1, 2, 0)
        };
        t.observe(&track, &at(1302, vec![done.clone()]));
        t.observe(&track, &at(1500, vec![done.clone()]));
        assert_eq!(t.last_lap(&done), Some(600));
        assert_eq!(t.current_lap(&done), 0);
    }

    #[test]
    fn gaps_come_from_the_last_shared_checkpoint() {
        let (mut t, track, gates) = board();
        let gap = |t: &Timing, a: &Car, b: &Car| t.gaps(&[a, b])[1];
        let (a, b) = (car(1, 0, 0), car(2, 0, 0));
        t.observe(&track, &at(5, vec![a.clone(), b.clone()]));
        assert_eq!(t.gaps(&[&a, &b]), [Gap::Leader, Gap::Unknown]);
        t.observe(&track, &at(100, vec![car(1, 0, 1), car(2, 0, 0)]));
        t.observe(&track, &at(130, vec![car(1, 0, 1), car(2, 0, 1)]));
        let (a, b) = (car(1, 0, 1), car(2, 0, 1));
        assert_eq!(gap(&t, &a, &b), Gap::Ticks(30));
        // The leader is through the next checkpoint. The gap grows only once the wait
        // for the other car is longer than it was here.
        let (a, b) = (car(1, 0, 2), car(2, 0, 1));
        t.observe(&track, &at(200, vec![a.clone(), b.clone()]));
        assert_eq!(gap(&t, &a, &b), Gap::Ticks(30));
        t.observe(&track, &at(200 + 2 * HZ + 7, vec![a.clone(), b.clone()]));
        assert_eq!(gap(&t, &a, &b), Gap::Ticks(2 * HZ));
        // A whole lap behind counts in laps.
        let a = car(1, 1, 1);
        t.observe(&track, &at(900, vec![a.clone(), b.clone()]));
        assert!(gates > 1, "the leader passed the rest of the lap");
        assert_eq!(gap(&t, &a, &b), Gap::Laps(1));
    }

    #[test]
    fn a_restart_or_a_leaver_clears_the_board() {
        let (mut t, track, _) = board();
        t.observe(&track, &at(100, vec![car(1, 0, 1), car(2, 0, 1)]));
        t.observe(&track, &at(120, vec![car(2, 0, 1)]));
        assert_eq!(t.cars.len(), 1);
        t.observe(&track, &at(1, vec![car(1, 0, 0), car(2, 0, 0)]));
        assert!(t.cars.iter().all(|p| p.ticks.is_empty()));
    }
}
