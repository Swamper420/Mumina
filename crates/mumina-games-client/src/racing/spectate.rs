//! Whom to watch once you have finished while others still race.
use mumina_protocol::SessionId;
use mumina_racing::wire::{Car, Phase};

/// Follows one car until it finishes or leaves, then the leader of those still racing.
/// Cars are always given in race order, best first.
#[derive(Clone, Copy, Debug, Default)]
pub struct Spectator {
    target: Option<SessionId>,
}

fn racing<'a>(ranked: &'a [&Car], me: SessionId) -> impl Iterator<Item = &'a Car> + Clone {
    ranked
        .iter()
        .copied()
        .filter(move |c| c.id != me && c.finished.is_none())
}

impl Spectator {
    /// Call with every new race state. Returns the car to follow, or `None` while you are
    /// driving yourself, or once nobody is left on the road.
    pub fn update(&mut self, me: SessionId, phase: Phase, ranked: &[&Car]) -> Option<SessionId> {
        let done = phase == Phase::Racing
            && ranked
                .iter()
                .find(|c| c.id == me)
                .is_none_or(|c| c.finished.is_some());
        let mut field = racing(ranked, me);
        self.target = if !done {
            None
        } else if self.target.is_some() && field.clone().any(|c| Some(c.id) == self.target) {
            self.target
        } else {
            field.next().map(|c| c.id)
        };
        self.target
    }

    pub fn target(&self) -> Option<SessionId> {
        self.target
    }

    /// Move `by` places down the order (negative is up), going around at the ends.
    pub fn step(&mut self, me: SessionId, ranked: &[&Car], by: i32) {
        let field: Vec<_> = racing(ranked, me).map(|c| c.id).collect();
        let Some(at) = field.iter().position(|&id| Some(id) == self.target) else {
            return;
        };
        let next = (at as i32 + by).rem_euclid(field.len() as i32);
        self.target = Some(field[next as usize]);
    }

    /// Follow this driver. Does nothing unless you are watching and they still race.
    pub fn follow(&mut self, me: SessionId, ranked: &[&Car], id: SessionId) -> bool {
        let ok = self.target.is_some() && racing(ranked, me).any(|c| c.id == id);
        if ok {
            self.target = Some(id);
        }
        ok
    }
}

#[cfg(test)]
mod tests {
    use super::super::fixture::car;
    use super::*;

    const ME: SessionId = 9;

    fn field(cars: &[Car]) -> Vec<&Car> {
        cars.iter().collect()
    }

    fn finished(id: SessionId, at: u32) -> Car {
        Car {
            finished: Some(at),
            ..car(id, 3, 0)
        }
    }

    #[test]
    fn driving_and_results_are_not_spectated() {
        let mut s = Spectator::default();
        let cars = [car(1, 2, 0), car(ME, 1, 0)];
        assert_eq!(s.update(ME, Phase::Racing, &field(&cars)), None);
        s.step(ME, &field(&cars), 1);
        assert!(!s.follow(ME, &field(&cars), 1));
        assert_eq!(s.target(), None, "you can't look away from your own race");
        let cars = [finished(ME, 100), car(1, 2, 0)];
        assert_eq!(s.update(ME, Phase::Racing, &field(&cars)), Some(1));
        assert_eq!(s.update(ME, Phase::Results, &field(&cars)), None);
        assert_eq!(s.update(ME, Phase::Lobby, &field(&cars)), None);
    }

    #[test]
    fn starts_with_the_leader_and_stays_with_a_car_that_is_overtaken() {
        let mut s = Spectator::default();
        let cars = [finished(ME, 100), car(1, 2, 0), car(2, 1, 0)];
        assert_eq!(s.update(ME, Phase::Racing, &field(&cars)), Some(1));
        let cars = [finished(ME, 100), car(2, 2, 1), car(1, 2, 0)];
        assert_eq!(s.update(ME, Phase::Racing, &field(&cars)), Some(1));
    }

    #[test]
    fn moves_on_when_the_car_finishes_or_leaves() {
        let mut s = Spectator::default();
        let cars = [finished(ME, 9), car(1, 2, 0), car(2, 1, 0), car(3, 0, 0)];
        s.update(ME, Phase::Racing, &field(&cars));
        s.step(ME, &field(&cars), 2);
        assert_eq!(s.target(), Some(3));
        let left = [finished(ME, 9), car(1, 2, 0), car(2, 1, 0)];
        assert_eq!(s.update(ME, Phase::Racing, &field(&left)), Some(1));
        let done = [finished(ME, 9), finished(1, 20), car(2, 1, 0)];
        assert_eq!(s.update(ME, Phase::Racing, &field(&done)), Some(2));
        let over = [finished(ME, 9), finished(1, 20), finished(2, 30)];
        assert_eq!(s.update(ME, Phase::Racing, &field(&over)), None);
    }

    #[test]
    fn switching_goes_around_and_skips_finishers() {
        let mut s = Spectator::default();
        let cars = [
            finished(4, 8),
            finished(ME, 9),
            car(1, 2, 0),
            car(2, 1, 0),
            car(3, 0, 0),
        ];
        let ranked = field(&cars);
        s.update(ME, Phase::Racing, &ranked);
        let mut seen = vec![];
        for by in [1, 1, 1, -1, -1] {
            s.step(ME, &ranked, by);
            seen.push(s.target().unwrap());
        }
        assert_eq!(seen, [2, 3, 1, 3, 2]);
        assert!(s.follow(ME, &ranked, 3));
        assert!(!s.follow(ME, &ranked, 4), "a finisher has nothing to show");
        assert!(!s.follow(ME, &ranked, ME));
        assert_eq!(s.target(), Some(3));
    }
}
