//! Every circuit built from survey data has to be raceable end to end.
use super::*;
use std::f32::consts::{PI, TAU};

/// Drive one lap with key presses only, braking for bends. Returns lap seconds.
fn lap(mut t: Track, line: &[(f32, f32)]) -> f32 {
    let n = line.len();
    let at = |i: usize| line[i % n];
    let bearing = |i: usize| {
        let (a, b) = (at(i), at(i + 1));
        (b.1 - a.1).atan2(b.0 - a.0)
    };
    let turn = |a: f32, b: f32| (b - a + PI).rem_euclid(TAU) - PI;
    // Corner speed from the bend over the surrounding 24 m, capped below any car's top speed.
    let pace: Vec<f32> = (0..n)
        .map(|i| {
            let bend = turn(bearing(i + n - 6), bearing(i + 6)).abs() / 24.;
            (27. / bend.max(0.001)).sqrt().clamp(11., 90.)
        })
        .collect();
    let mut r = practice();
    t.laps = 1;
    let name = t.name.clone();
    r.apply(1, Request::Circuit(t)).unwrap();
    r.apply(1, Request::Start).unwrap();
    let mut i = n - 3;
    let (mut top, mut air) = (0f32, 0);
    for _ in 0..300 * HZ {
        let c = &r.state().cars[0];
        let gap = |j: usize| (at(j).0 - c.x).hypot(at(j).1 - c.y);
        while gap(i + 1) < gap(i) {
            i += 1;
        }
        let (x, y) = at(i + 3 + (c.speed * 0.13) as usize);
        let delta = turn(c.heading, (y - c.y).atan2(x - c.x));
        // Brake early enough to reach the slowest point ahead at about 25 m/s².
        let limit = (0..90)
            .map(|k| (pace[(i + k) % n].powi(2) + 50. * 2. * k as f32).sqrt())
            .fold(f32::MAX, f32::min);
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
        assert!(
            gap(i) < 30.,
            "{name}: lost the road {} m into the lap",
            (i * 2) % (n * 2)
        );
        r.apply(1, Request::Input(keys)).unwrap();
        r.step();
        top = top.max(r.state.cars[0].speed * 3.6);
        air += u32::from(r.state.cars[0].airborne);
        if r.state.phase == Phase::Results {
            assert!(
                r.state.downed.is_empty(),
                "{name}: a clean lap hit the crowd"
            );
            let c = &r.state().cars[0];
            eprintln!(
                "{name}: fuel {:.0} tires {:.0} top {top:.0} km/h, {air} airborne",
                c.fuel, c.tires
            );
            return r.state.ticks as f32 / HZ as f32;
        }
    }
    let c = &r.state().cars[0];
    panic!(
        "{name}: stuck {} m into the lap after {} checkpoints: {c:?}",
        i * 2 % (n * 2),
        c.gates
    );
}

#[test]
fn surveyed_circuits_can_be_finished_with_driver_input_alone() {
    std::thread::scope(|s| {
        for (build, survey) in crate::SURVEYED {
            s.spawn(move || {
                let t = build();
                let name = t.name.clone();
                let seconds = lap(t, &Kit::driving_line(survey));
                eprintln!("{name}: {seconds:.1} s");
                assert!((60. ..240.).contains(&seconds));
            });
        }
    });
}

#[test]
fn surveyed_circuits_are_richly_dressed_and_fair() {
    for (build, survey) in crate::SURVEYED {
        let t = build();
        let count = |k: Prop| t.objects.iter().filter(|o| o.kind == k).count();
        eprintln!(
            "{}: {} fans, {} stands, {} barriers, {} trees, {} houses, {} objects",
            t.name,
            count(Prop::Spectator),
            count(Prop::Stand),
            count(Prop::Barrier),
            count(Prop::Tree),
            count(Prop::House),
            t.objects.len()
        );
        assert!(count(Prop::Spectator) >= 100, "{}: too few fans", t.name);
        assert!(count(Prop::Stand) >= 12, "{}: too few stands", t.name);
        assert!(count(Prop::Pit) >= 3, "{}: too few pit crews", t.name);
        assert!(t.gates.len() >= 12, "{}: corners can be cut", t.name);
        for (x, y) in Kit::driving_line(survey) {
            assert!(
                !matches!(surface(&t, x, y), Surface::Water | Surface::Grass),
                "{}: no road at {x},{y}",
                t.name
            );
            let solid = t.objects.iter().find(|o| {
                radius(o.kind) > 0. && distance(o.at, x, y) < survey.half + radius(o.kind)
            });
            assert!(solid.is_none(), "{}: {solid:?} on the road", t.name);
        }
    }
}

/// Suzuka's lap crosses itself. Cars anywhere across the road must stay on their own level.
#[test]
fn suzuka_carries_one_leg_over_the_other() {
    let (build, survey) = crate::SURVEYED
        .iter()
        .find(|(build, _)| build().name == "Suzuka")
        .unwrap();
    let t = build();
    let line = Kit::driving_line(survey);
    let n = line.len();
    // The two points of the lap that are furthest apart in driving order yet meet.
    let (under, over) = (0..n)
        .flat_map(|i| (i + 100..n).map(move |j| (i, j)))
        .filter(|(i, j)| n - (j - i) > 100)
        .min_by(|&(a, b), &(c, d)| {
            let gap = |i: usize, j: usize| (line[i].0 - line[j].0).hypot(line[i].1 - line[j].1);
            gap(a, b).total_cmp(&gap(c, d))
        })
        .unwrap();
    for (at, raised) in [(under, false), (over, true)] {
        for offset in -8..=8 {
            for speed in [12., 35., 65.] {
                let (a, b) = (line[at - 22], line[at - 18]);
                let heading = (b.1 - a.1).atan2(b.0 - a.0);
                let (s, co) = heading.sin_cos();
                let mut c = new_car(&t, 0, 1, "A".into(), RED);
                c.x = line[at - 20].0 - s * offset as f32;
                c.y = line[at - 20].1 + co * offset as f32;
                c.heading = heading;
                c.on_bridge = false;
                c.z = road(&t, c.x, c.y, false);
                let mut m = Motion {
                    vx: co * speed,
                    vy: s * speed,
                    keys: GAS,
                    ..Default::default()
                };
                let gap = |c: &Car, i: usize| (line[i].0 - c.x).hypot(line[i].1 - c.y);
                let mut nearest = (f32::MAX, false);
                for _ in 0..5 * HZ {
                    // Hold the same offset from the centreline.
                    let i = (at - 24..at + 24)
                        .min_by(|&i, &j| gap(&c, i).total_cmp(&gap(&c, j)))
                        .unwrap();
                    let (p, q) = (line[i + 5], line[i + 6]);
                    let aim = (q.1 - p.1).atan2(q.0 - p.0);
                    let x = p.0 - aim.sin() * offset as f32 - c.x;
                    let y = p.1 + aim.cos() * offset as f32 - c.y;
                    let delta = (y.atan2(x) - c.heading + PI).rem_euclid(TAU) - PI;
                    m.keys = GAS
                        | if delta < -0.02 {
                            LEFT
                        } else if delta > 0.02 {
                            RIGHT
                        } else {
                            0
                        };
                    drive(&t, &mut c, &mut m);
                    if gap(&c, at) < nearest.0 {
                        nearest = (gap(&c, at), c.on_bridge || c.airborne);
                    }
                    assert!(
                        raised || !c.on_bridge,
                        "a car {offset} m off centre at {speed} m/s was lifted onto the deck"
                    );
                    if i >= at + 18 {
                        break;
                    }
                }
                assert_eq!(
                    nearest.1, raised,
                    "wrong level {offset} m off centre at {speed} m/s"
                );
            }
        }
    }
}
