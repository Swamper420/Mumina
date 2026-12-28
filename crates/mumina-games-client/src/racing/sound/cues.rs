//! The race cues: what happened to one car between two snapshots.
use super::View;
use mumina_audio::SoundCue;
use mumina_protocol::SessionId;
use mumina_racing::wire::*;

const LOW_FUEL: f32 = 6.;
const WORN_TIRES: f32 = 30.;

/// Follows the car the player hears the race from.
#[derive(Default)]
pub(super) struct RaceCues {
    /// Seconds left on the start lights.
    countdown: u32,
    car: Option<Car>,
}

impl RaceCues {
    /// What `view` has news of. A car heard for the first time only sets the scene.
    pub(super) fn update(&mut self, view: &View, listener: SessionId) -> Vec<SoundCue> {
        let mut cues = Vec::new();
        let count = match view.state.phase {
            Phase::Countdown(n) => u32::from(n).div_ceil(HZ),
            _ => 0,
        };
        if count != self.countdown {
            if count > 0 {
                cues.push(SoundCue::RaceCountdown);
            } else if view.state.phase == Phase::Racing {
                cues.push(SoundCue::RaceStart);
            }
        }
        self.countdown = count;
        let now = view.state.cars.iter().find(|c| c.id == listener);
        if let (Some(now), Some(was)) = (now, &self.car)
            && now.id == was.id
            && view.state.phase != Phase::Lobby
        {
            cues.extend(news(was, now));
        }
        self.car = now.cloned();
        cues
    }
}

fn news(was: &Car, now: &Car) -> Option<SoundCue> {
    let fell_to = |was: f32, now: f32, limit: f32| was > limit && now <= limit;
    let fumbles = |c: &Car| c.pit.map_or(0, |p| p.fumble);
    Some(if now.finished.is_some() && was.finished.is_none() {
        SoundCue::RaceFinish
    } else if now.laps > was.laps {
        SoundCue::RaceLap
    } else if now.gates > was.gates {
        SoundCue::RaceCheckpoint
    } else if fumbles(now) > fumbles(was) {
        SoundCue::RacePitWrong
    } else if now.service == 0 && was.service > 0 {
        SoundCue::RacePitDone
    } else if fell_to(was.fuel, now.fuel, LOW_FUEL) || fell_to(was.tires, now.tires, WORN_TIRES) {
        SoundCue::RaceWarning
    } else {
        return None;
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::racing::Driver;
    use SoundCue::*;

    fn scene() -> View {
        let mut d = Driver::practice(Paint::basic(Model::Korolla, 0));
        let mut v = d.poll().unwrap().unwrap();
        v.state.phase = Phase::Racing;
        v
    }

    #[test]
    fn the_lights_count_down_and_go_out_once() {
        let mut v = scene();
        let mut cues = RaceCues::default();
        v.state.phase = Phase::Lobby;
        assert!(cues.update(&v, 1).is_empty());
        let mut heard = Vec::new();
        for n in (1..=3 * HZ).rev() {
            v.state.phase = Phase::Countdown(n as u16);
            heard.extend(cues.update(&v, 1));
        }
        v.state.phase = Phase::Racing;
        heard.extend(cues.update(&v, 1));
        heard.extend(cues.update(&v, 1));
        assert_eq!(
            heard,
            [RaceCountdown, RaceCountdown, RaceCountdown, RaceStart]
        );
        // Called off: back in the lobby nothing starts.
        v.state.phase = Phase::Countdown(9);
        cues.update(&v, 1);
        v.state.phase = Phase::Lobby;
        assert!(cues.update(&v, 1).is_empty());
    }

    #[test]
    fn my_car_makes_the_news_and_others_do_not() {
        let mut v = scene();
        let mut other = v.state.cars[0].clone();
        other.id = 2;
        v.state.cars.push(other);
        let mut cues = RaceCues::default();
        assert!(cues.update(&v, 1).is_empty());
        v.state.cars[1].laps = 1;
        v.state.cars[1].finished = Some(5);
        assert!(cues.update(&v, 1).is_empty());
        let mut after = |edit: &dyn Fn(&mut Car)| {
            edit(&mut v.state.cars[0]);
            let heard = cues.update(&v, 1);
            assert!(cues.update(&v, 1).is_empty(), "only once");
            heard
        };
        assert_eq!(after(&|c| c.gates = 1), [RaceCheckpoint]);
        assert_eq!(
            after(&|c| {
                c.laps = 1;
                c.gates = 0;
            }),
            [RaceLap]
        );
        assert_eq!(after(&|c| c.fuel = 5.9), [RaceWarning]);
        assert_eq!(after(&|c| c.tires = 12.), [RaceWarning]);
        let stop = |done, fumble| {
            Some(PitStop {
                keys: [GAS; PIT_KEYS],
                done,
                fumble,
                repair: 0,
            })
        };
        assert!(
            after(&|c| {
                c.service = 1;
                c.pit = stop(0, 0);
            })
            .is_empty()
        );
        assert!(after(&|c| c.pit = stop(1, 0)).is_empty(), "the mixer's");
        assert_eq!(after(&|c| c.pit = stop(1, 20)), [RacePitWrong]);
        assert!(after(&|c| c.pit = stop(1, 18)).is_empty());
        assert_eq!(
            after(&|c| {
                c.service = 0;
                c.pit = None;
                c.fuel = 100.;
            }),
            [RacePitDone]
        );
        assert_eq!(after(&|c| c.finished = Some(9)), [RaceFinish]);
        // Watching somebody else afterwards starts afresh.
        assert!(cues.update(&v, 2).is_empty());
        assert!(cues.update(&v, 1).is_empty());
    }
}
