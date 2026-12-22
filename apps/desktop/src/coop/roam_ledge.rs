//! Where the chickens on the sidebar ledge stand and how little they move.
//!
//! Pure layout and motion in logical pixels. The server decides where chickens are, but older
//! servers report restless ones five times a second, so the calm lives here: everyone gets an
//! own slot, follows the reported position only now and then with a short slow stroll, and
//! reacts to nothing but my own clicks.

use std::time::{Duration, Instant};

/// Side of a chicken sprite.
pub const SPRITE: f32 = 32.0;
/// Room a chicken needs, so neighbours never overlap.
const MIN_SLOT: f32 = 46.0;
/// More would make a crowd out of a decoration.
const MAX_SHOWN: usize = 5;
/// Pixels per second.
const STROLL_SPEED: f32 = 14.0;
/// A chicken closer than this to its reported place stays put.
const MIN_STROLL: f32 = 8.0;
const MAX_STROLL: Duration = Duration::from_secs(6);
/// Standing time after a stroll (and after appearing).
const REST: Duration = Duration::from_secs(90);
/// Only a chicken reported asleep for this long shows it.
const DOZE_AFTER: Duration = Duration::from_secs(10);
/// A petted or fed chicken shows a heart this long.
const HEART: Duration = Duration::from_millis(1600);
const HOP: Duration = Duration::from_millis(350);
const HOP_HEIGHT: f32 = 4.0;
const EAT: Duration = Duration::from_millis(3000);
/// One peck: head down, head up.
const PECK: Duration = Duration::from_millis(500);
/// Redraw interval while something moves.
const FRAME: Duration = Duration::from_millis(50);

/// A chicken as the server reports it.
#[derive(Clone, Copy, Debug)]
pub struct Seen {
    pub session: u16,
    /// Horizontal position, `0..=1`.
    pub x: f32,
    pub facing_left: bool,
    pub asleep: bool,
    pub egg: bool,
}

/// A chicken as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spot {
    pub session: u16,
    /// Left edge of the sprite in whole pixels.
    pub x: f32,
    /// Vertical offset (negative = up).
    pub bob: f32,
    pub facing_left: bool,
    pub heart: bool,
    pub eating: bool,
    pub dozing: bool,
}

struct Actor {
    session: u16,
    x: f32,
    goal: f32,
    facing_left: bool,
    egg: bool,
    /// When the current stroll must end.
    stroll_until: Option<Instant>,
    rest_until: Instant,
    doze_from: Option<Instant>,
    petted: Option<Instant>,
    fed: Option<Instant>,
}

impl Actor {
    fn new(seen: &Seen, now: Instant) -> Self {
        Self {
            session: seen.session,
            x: 0.0,
            goal: 0.0,
            facing_left: seen.facing_left,
            egg: seen.egg,
            stroll_until: None,
            rest_until: now + REST,
            doze_from: None,
            petted: None,
            fed: None,
        }
    }

    fn eating(&self, now: Instant) -> bool {
        self.fed.is_some_and(|t| now < t + EAT)
    }

    /// When the heart shows: right after petting, or once the seeds are gone.
    fn heart(&self) -> Option<(Instant, Instant)> {
        let from = self.petted.max(self.fed.map(|t| t + EAT))?;
        Some((from, from + HEART))
    }

    fn wants_stroll(&self) -> bool {
        !self.egg && (self.goal - self.x).abs() >= MIN_STROLL
    }

    fn step(&mut self, dt: f32, now: Instant) {
        if let Some(until) = self.stroll_until {
            let left = self.goal - self.x;
            let step = STROLL_SPEED * dt;
            if left.abs() <= step || now >= until {
                if left.abs() <= step {
                    self.x = self.goal;
                }
                self.stroll_until = None;
                self.rest_until = now + REST;
            } else {
                self.facing_left = left < 0.0;
                self.x += step.copysign(left);
            }
        } else if self.wants_stroll()
            && now >= self.rest_until
            && self.doze_from.is_none()
            && !self.eating(now)
        {
            self.stroll_until = Some(now + MAX_STROLL);
        }
    }

    fn bob(&self, now: Instant) -> f32 {
        if self.eating(now) {
            let t = now.duration_since(self.fed.unwrap_or(now)).as_millis();
            return if t % PECK.as_millis() < PECK.as_millis() / 2 {
                2.0
            } else {
                0.0
            };
        }
        if let Some(t) = self.petted
            && now < t + HOP
        {
            let u = now.duration_since(t).as_secs_f32() / HOP.as_secs_f32();
            return -(HOP_HEIGHT * (u * std::f32::consts::PI).sin()).round();
        }
        if self.stroll_until.is_some() {
            // A tiny waddle, one step every few pixels.
            return -((self.x / 4.0).floor() % 2.0).abs();
        }
        0.0
    }

    /// How long until this chicken looks different, if ever.
    fn next(&self, now: Instant) -> Option<Duration> {
        let hopping = self.petted.is_some_and(|t| now < t + HOP);
        if self.stroll_until.is_some() || hopping || self.eating(now) {
            return Some(FRAME);
        }
        let heart = self.heart().map(|(_, until)| until);
        let stroll =
            (self.wants_stroll() && self.doze_from.is_none()).then_some(self.rest_until.max(now));
        [heart, self.doze_from, stroll.map(|t| t + FRAME)]
            .into_iter()
            .flatten()
            .filter(|&t| t > now)
            .min()
            .map(|t| t - now)
    }
}

/// Everyone on the ledge, left to right.
#[derive(Default)]
pub struct Ledge {
    actors: Vec<Actor>,
    width: f32,
    stepped: Option<Instant>,
}

impl Ledge {
    /// Bring the ledge up to date with the reported chickens (most important first) and advance
    /// it to `now`. Returns when to call again even if nothing new is reported.
    pub fn update(&mut self, seen: &[Seen], width: f32, now: Instant) -> Option<Duration> {
        let shown = ((width / MIN_SLOT) as usize).min(MAX_SHOWN).min(seen.len());
        let seen = &seen[..shown];
        let relaid = self.width != width
            || !self
                .actors
                .iter()
                .map(|a| a.session)
                .eq(seen.iter().map(|s| s.session));
        self.width = width;
        let slot = width / shown.max(1) as f32;
        let mut old = std::mem::take(&mut self.actors);
        for (i, s) in seen.iter().enumerate() {
            let mut actor = old
                .iter()
                .position(|a| a.session == s.session)
                .map_or_else(|| Actor::new(s, now), |at| old.swap_remove(at));
            actor.goal = (i as f32 * slot + s.x.clamp(0.0, 1.0) * (slot - SPRITE)).round();
            actor.egg = s.egg;
            if relaid {
                // Someone came or went, or the sidebar was resized: no parade, just stand there.
                actor.x = actor.goal;
                actor.stroll_until = None;
            }
            if !s.asleep || s.egg {
                actor.doze_from = None;
            } else if actor.doze_from.is_none() {
                actor.doze_from = Some(now + DOZE_AFTER);
            }
            self.actors.push(actor);
        }
        let dt = self
            .stepped
            .replace(now)
            .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32())
            .min(0.25);
        for actor in &mut self.actors {
            actor.step(dt, now);
        }
        self.actors.iter().filter_map(|a| a.next(now)).min()
    }

    /// I petted this chicken.
    pub fn pet(&mut self, session: u16, now: Instant) {
        if let Some(a) = self.wake(session) {
            a.petted = Some(now);
        }
    }

    /// I tossed this chicken some seeds.
    pub fn feed(&mut self, session: u16, now: Instant) {
        if let Some(a) = self.wake(session) {
            a.fed = Some(now);
        }
    }

    fn wake(&mut self, session: u16) -> Option<&mut Actor> {
        let actor = self.actors.iter_mut().find(|a| a.session == session)?;
        actor.doze_from = None;
        actor.stroll_until = None;
        Some(actor)
    }

    pub fn spots(&self, now: Instant) -> impl Iterator<Item = Spot> + '_ {
        self.actors.iter().map(move |a| Spot {
            session: a.session,
            x: a.x.round(),
            bob: a.bob(now),
            facing_left: a.facing_left,
            heart: a
                .heart()
                .is_some_and(|(from, until)| (from..until).contains(&now)),
            eating: a.eating(now),
            dozing: a.doze_from.is_some_and(|t| now >= t),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: f32 = 240.0;

    fn hen(session: u16, x: f32) -> Seen {
        Seen {
            session,
            x,
            facing_left: false,
            asleep: false,
            egg: false,
        }
    }

    fn secs(s: f32) -> Duration {
        Duration::from_secs_f32(s)
    }

    #[test]
    fn a_crowd_is_capped_by_width_and_never_overlaps() {
        let now = Instant::now();
        let crowd: Vec<Seen> = (0..12).map(|i| hen(i, (i % 3) as f32 / 2.0)).collect();
        for (width, count) in [(0.0, 0), (100.0, 2), (190.0, 4), (500.0, 5)] {
            let mut ledge = Ledge::default();
            ledge.update(&crowd, width, now);
            let spots: Vec<Spot> = ledge.spots(now).collect();
            assert_eq!(spots.len(), count, "{width} px");
            assert!(spots.iter().enumerate().all(|(i, s)| s.session == i as u16));
            assert!(spots.windows(2).all(|w| w[1].x - w[0].x >= SPRITE));
            assert!(spots.iter().all(|s| s.x >= 0.0 && s.x + SPRITE <= width));
        }
    }

    #[test]
    fn a_restless_server_still_gives_rare_slow_strolls() {
        let start = Instant::now();
        let mut ledge = Ledge::default();
        let mut now = start;
        let mut last = None;
        let (mut moving, mut total) = (0u32, 0u32);
        // Ten minutes of a chicken dashing about, five snapshots a second.
        while now < start + secs(600.0) {
            let x = if (total / 10).is_multiple_of(2) {
                0.0
            } else {
                1.0
            };
            ledge.update(&[hen(1, x)], WIDTH, now);
            let spot = ledge.spots(now).next().unwrap();
            assert!(!spot.heart && !spot.eating && !spot.dozing);
            assert!(spot.bob.abs() <= 1.0);
            if let Some(last) = last {
                let dx: f32 = spot.x - last;
                assert!(dx.abs() <= STROLL_SPEED * 0.2 + 1.0, "jumped {dx} px");
                moving += u32::from(dx != 0.0);
            }
            last = Some(spot.x);
            total += 1;
            now += secs(0.2);
        }
        assert!(moving > 0, "it does stroll sometimes");
        assert!(moving * 10 < total, "moved in {moving} of {total} updates");
    }

    #[test]
    fn nothing_is_scheduled_while_everyone_stands() {
        let now = Instant::now();
        let mut ledge = Ledge::default();
        let seen = [hen(1, 0.2), hen(2, 0.9)];
        assert_eq!(ledge.update(&seen, WIDTH, now), None);
        assert_eq!(ledge.update(&seen, WIDTH, now + secs(500.0)), None);

        // A new place: wait out the rest in one sleep, stroll there in frames, then stand again.
        let moved = [hen(1, 1.0), hen(2, 0.9)];
        let mut at = now + secs(1.0);
        let wait = ledge.update(&moved, WIDTH, at).expect("a later stroll");
        assert!(wait > secs(60.0));
        at += wait;
        assert_eq!(ledge.update(&moved, WIDTH, at), Some(FRAME));
        let mut frames = 0;
        while let Some(wait) = ledge.update(&moved, WIDTH, at) {
            at += wait;
            frames += 1;
            assert!(frames < 2000, "the stroll never ends");
        }
        assert_eq!(ledge.spots(at).next().unwrap().x, 88.0);
    }

    #[test]
    fn eggs_stay_put() {
        let now = Instant::now();
        let mut ledge = Ledge::default();
        let egg = |x| Seen {
            egg: true,
            asleep: true,
            ..hen(1, x)
        };
        ledge.update(&[egg(0.0)], WIDTH, now);
        let later = now + secs(400.0);
        assert_eq!(ledge.update(&[egg(1.0)], WIDTH, later), None);
        let spot = ledge.spots(later).next().unwrap();
        assert_eq!((spot.x, spot.dozing), (0.0, false));
    }

    #[test]
    fn only_long_naps_show() {
        let now = Instant::now();
        let mut ledge = Ledge::default();
        let nap = Seen {
            asleep: true,
            ..hen(1, 0.5)
        };
        assert_eq!(ledge.update(&[nap], WIDTH, now), Some(DOZE_AFTER));
        assert!(!ledge.spots(now).next().unwrap().dozing);
        let later = now + DOZE_AFTER;
        assert_eq!(ledge.update(&[nap], WIDTH, later), None);
        assert!(ledge.spots(later).next().unwrap().dozing);
        ledge.pet(1, later);
        assert!(!ledge.spots(later).next().unwrap().dozing);
    }

    #[test]
    fn petting_and_feeding_end_with_a_heart() {
        let now = Instant::now();
        let mut ledge = Ledge::default();
        let seen = [hen(1, 0.5), hen(2, 0.5)];
        ledge.update(&seen, WIDTH, now);
        ledge.pet(1, now);
        assert_eq!(ledge.update(&seen, WIDTH, now), Some(FRAME));
        let hearts = |l: &Ledge, t| l.spots(t).map(|s| s.heart).collect::<Vec<_>>();
        assert_eq!(hearts(&ledge, now), [true, false]);
        assert!(ledge.spots(now + HOP / 2).next().unwrap().bob < 0.0);
        let done = now + HEART;
        assert_eq!(ledge.update(&seen, WIDTH, done), None);
        assert_eq!(hearts(&ledge, done), [false, false]);

        ledge.feed(2, done);
        assert_eq!(ledge.update(&seen, WIDTH, done), Some(FRAME));
        let second = ledge.spots(done).nth(1).unwrap();
        assert!(second.eating && !second.heart);
        let fed = done + EAT;
        assert_eq!(ledge.update(&seen, WIDTH, fed), Some(HEART));
        assert_eq!(hearts(&ledge, fed), [false, true]);
    }

    #[test]
    fn a_join_or_resize_relays_without_walking() {
        let now = Instant::now();
        let mut ledge = Ledge::default();
        ledge.update(&[hen(1, 1.0)], WIDTH, now);
        assert_eq!(ledge.spots(now).next().unwrap().x, WIDTH - SPRITE);
        assert_eq!(ledge.update(&[hen(1, 1.0), hen(2, 0.0)], WIDTH, now), None);
        let xs: Vec<f32> = ledge.spots(now).map(|s| s.x).collect();
        assert_eq!(xs, [88.0, 120.0]);
        assert_eq!(ledge.update(&[hen(1, 1.0)], 200.0, now), None);
        assert_eq!(ledge.spots(now).next().unwrap().x, 168.0);
    }
}
