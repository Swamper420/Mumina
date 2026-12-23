//! A whole race: a full field on one circuit, bumping, sliding and wearing the road in.
use super::*;
use std::f32::consts::{PI, TAU};

/// Where a driver who only looks a little ahead steers and brakes.
struct Driver {
    line: Arc<Vec<(f32, f32)>>,
    pace: Arc<Vec<f32>>,
    i: usize,
    /// Metres right of the line this driver prefers, and how brave it is.
    aside: f32,
    nerve: f32,
}

fn turn(a: f32, b: f32) -> f32 {
    (b - a + PI).rem_euclid(TAU) - PI
}

impl Driver {
    fn keys(&mut self, c: &Car) -> u8 {
        let n = self.line.len();
        let at = |i: usize| self.line[i % n];
        let gap = |j: usize| (at(j).0 - c.x).hypot(at(j).1 - c.y);
        while gap(self.i + 1) < gap(self.i) {
            self.i += 1;
        }
        let j = self.i + 4 + (c.speed * 0.13) as usize;
        let (p, q) = (at(j), at(j + 1));
        let aim = (q.1 - p.1).atan2(q.0 - p.0);
        let (x, y) = (p.0 - aim.sin() * self.aside, p.1 + aim.cos() * self.aside);
        let delta = turn(c.heading, (y - c.y).atan2(x - c.x));
        let limit = (0..90)
            .map(|k| (self.pace[(self.i + k) % n].powi(2) + 100. * k as f32).sqrt())
            .fold(f32::MAX, f32::min)
            * self.nerve;
        let mut keys = if c.speed < limit {
            GAS
        } else if c.speed > limit + 3. {
            BRAKE
        } else {
            0
        };
        if delta.abs() > 0.03 {
            keys |= if delta < 0. { LEFT } else { RIGHT };
        }
        keys
    }
}

#[test]
fn a_bumpy_race_leaves_scars_and_a_racing_line_but_no_wrecks() {
    // Two metres apart, near enough.
    let line: Vec<_> = (0..COAST.len() * 120)
        .map(|k| centerline(COAST, 1 + k / 120, (k % 120) as f32 / 120.))
        .collect();
    let n = line.len();
    let bearing = |i: usize| {
        let (a, b) = (line[i % n], line[(i + 1) % n]);
        (b.1 - a.1).atan2(b.0 - a.0)
    };
    let pace = (0..n).map(|i| {
        let bend = turn(bearing(i + n - 6), bearing(i + 6)).abs() / 24.;
        (27. / bend.max(0.001)).sqrt().clamp(11., 90.)
    });
    let pace = Arc::new(pace.collect::<Vec<_>>());
    let line = Arc::new(line);
    let mut t = coast_run();
    t.laps = 2;
    let mut r = practice();
    for id in 2..=12 {
        let paint = Paint {
            model: driving::MODELS[usize::from(id % 4)],
            ..RED
        };
        r.join(id, format!("{id}"), paint).unwrap();
    }
    r.apply(1, Request::Circuit(t)).unwrap();
    r.apply(1, Request::Start).unwrap();
    let mut drivers: Vec<_> = (0..12)
        .map(|i| Driver {
            line: line.clone(),
            pace: pace.clone(),
            i: n - 15,
            aside: [-3., -1., 1., 3.][i % 4],
            nerve: 0.85 + 0.03 * (i % 6) as f32,
        })
        .collect();
    let mut grip = 0;
    for _ in 0..400 * HZ {
        for (i, d) in drivers.iter_mut().enumerate() {
            let c = &r.state.cars[i];
            let (id, keys) = (c.id, d.keys(c));
            if c.finished.is_none() {
                grip = grip.max(c.line_grip);
            }
            r.apply(id, Request::Input(keys)).unwrap();
        }
        r.step();
        if r.state.phase == Phase::Results {
            break;
        }
    }
    let mut hits = Vec::new();
    for c in &r.state.cars {
        eprintln!(
            "{:>2} {:?}: {:?} {:?}, tires {:.0}",
            c.id, c.paint.model, c.finished, c.damage, c.tires
        );
        assert!(c.x.is_finite() && c.y.is_finite());
        hits.push(c.damage.worst());
    }
    let home = r.state.cars.iter().filter(|c| c.finished.is_some()).count();
    eprintln!("{home} finished, up to {grip} % more grip on the line");
    assert_eq!(home, 12);
    hits.sort_unstable();
    assert!(hits[6] < 40, "a typical car is no wreck: {hits:?}");
    assert!(hits[11] > 0, "a pack of twelve touches somewhere");
    assert!((3..=10).contains(&grip), "{grip}");
}
