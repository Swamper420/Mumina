//! Smooth relief: it has to be felt, and it must not throw cars about.
use super::driving::slip;
use super::*;
use std::{f32::consts::PI, time::Instant};

/// Hills from a height in metres over world x.
fn relief(layout: Layout, height: impl Fn(f32) -> f32) -> Track {
    let mut t = pine_bay();
    t.objects.clear();
    t.layout = layout;
    t.terrain = vec![Surface::Asphalt as u8; layout.cells()];
    let (columns, rows) = layout.hill_grid();
    t.hills = (0..columns * rows)
        .map(|i| (height(((i % columns) * HILL_PITCH) as f32) / HILL_STEP).round() as u8)
        .collect();
    t
}

fn at(t: &Track, x: f32, speed: f32) -> (Car, Motion) {
    let mut c = new_car(t, 0, 1, "A".into(), RED);
    (c.x, c.y, c.heading, c.speed) = (x, 400., 0., speed);
    c.z = road(t, c.x, c.y, false);
    let m = Motion {
        vx: speed,
        keys: GAS,
        ..Default::default()
    };
    (c, m)
}

fn waves(length: f32, height: f32) -> impl Fn(f32) -> f32 {
    move |x| 0.5 * height * (1. - (x * std::f32::consts::TAU / length).cos())
}

#[test]
fn climbing_costs_speed_and_descending_gives_it_back() {
    let run = |grade: f32, keys: u8, speed: f32| {
        let from = if grade < 0. { 60. } else { 0. };
        let t = relief(Layout::Grand, |x| {
            (from + grade * (x - 200.)).clamp(0., 60.)
        });
        let (mut c, mut m) = at(&t, 230., speed);
        m.keys = keys;
        while c.x < 580. {
            drive(&t, &mut c, &mut m);
            assert!(!c.airborne);
        }
        c.speed
    };
    let (up, flat, down) = (run(0.15, GAS, 90.), run(0., GAS, 90.), run(-0.15, GAS, 90.));
    eprintln!("350 m from 324 km/h: up {up:.1}, flat {flat:.1}, down {down:.1} m/s");
    assert!(flat - up > 4. && down - flat > 4.);
    let (up, flat, down) = (run(0.15, 0, 90.), run(0., 0, 90.), run(-0.15, 0, 90.));
    assert!(flat - up > 6. && down - flat > 6., "{up} {flat} {down}");
}

#[test]
fn crests_unload_the_tires_and_dips_load_them() {
    let t = relief(Layout::Grand, waves(400., 24.));
    // Crests at 200, 600, 1000 and dips at 400, 800.
    let turned = |x: f32| {
        let (mut c, mut m) = at(&t, x - 25., 55.);
        m.keys = GAS | RIGHT;
        for _ in 0..50 {
            drive(&t, &mut c, &mut m);
        }
        m.vy.atan2(m.vx)
    };
    let (crest, dip) = (turned(600.), turned(400.));
    eprintln!("turned {crest:.2} over the crest, {dip:.2} through the dip");
    assert!(dip > 1.15 * crest, "{dip} {crest}");
}

#[test]
fn smooth_hills_keep_the_wheels_down_without_bouncing() {
    for (length, height) in [(200., 10.), (400., 40.), (800., 63.), (300., 25.)] {
        let t = relief(Layout::Grand, waves(length, height));
        for speed in [20., 60., 100., 140.] {
            let (mut c, mut m) = at(&t, 60., speed);
            let mut flights = 0;
            let mut up = c.airborne;
            let mut rates = Vec::new();
            for _ in 0..600 {
                let z = c.z;
                drive(&t, &mut c, &mut m);
                flights += u32::from(c.airborne && !up);
                up = c.airborne;
                rates.push(c.z - z);
                if c.x > 1400. {
                    break;
                }
            }
            // Height is a smooth curve too: its rate never jitters from tick to tick.
            let jerk = rates
                .windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0., f32::max);
            eprintln!("{height} m over {length} m at {speed}: {flights} flights, {jerk:.3}");
            assert_eq!(flights, 0, "{height} m over {length} m at {speed} m/s");
            assert!(jerk < 0.12, "{jerk}");
            assert!(c.damage == Damage::default() && slip(&c, &m).abs() < 0.01);
        }
    }
}

#[test]
fn cars_at_rest_stay_put_on_a_slope() {
    for heading in [0f32, 0.8, 1.6, PI, 4.5] {
        // Steeper than any road.
        let t = relief(Layout::Grand, |x| (0.3 * (x - 300.)).clamp(0., 60.));
        let (mut c, mut m) = at(&t, 400., 0.);
        (c.heading, m.keys) = (heading, 0);
        for _ in 0..60 * HZ {
            drive(&t, &mut c, &mut m);
        }
        let moved = (c.x - 400.).hypot(c.y - 400.);
        assert!(moved < 0.05, "rolled {moved} m, heading {heading}");
        // Stopping on the slope works as well, and it can drive off uphill.
        (m.vx, c.speed) = (-3., 3.);
        for _ in 0..3 * HZ {
            drive(&t, &mut c, &mut m);
        }
        let x = c.x;
        for _ in 0..HZ {
            drive(&t, &mut c, &mut m);
        }
        assert!((c.x - x).abs() < 0.01 && c.speed < 0.01, "{}", c.speed);
        c.heading = 0.;
        m.keys = GAS;
        for _ in 0..HZ {
            drive(&t, &mut c, &mut m);
        }
        assert!(c.x > x + 4.);
    }
}

#[test]
fn contact_and_slipstream_work_on_steep_ground() {
    let t = relief(Layout::Grand, |x| (0.35 * (x - 200.)).clamp(0., 60.));
    let mut r = practice();
    r.join(2, "B".into(), RED).unwrap();
    r.track = Arc::new(t);
    r.state.phase = Phase::Racing;
    for (i, x) in [280., 286.].into_iter().enumerate() {
        let (mut c, m) = at(&r.track, x, 60. - 30. * i as f32);
        c.id = i as SessionId + 1;
        (r.state.cars[i], r.motion[i]) = (c, m);
    }
    for _ in 0..20 {
        r.step();
        assert!(r.state.cars[0].x < r.state.cars[1].x, "drove through");
    }
    assert!(r.state.cars[1].damage.rear > 0 && r.state.cars[0].draft > 0.2);
}

#[test]
fn a_full_grid_on_a_huge_hilly_map_is_quick() {
    let mut t = relief(Layout::Huge, waves(500., 40.));
    t.objects = (0..MAX_OBJECTS as u16)
        .map(|i| Object {
            at: Point {
                x: 100 + (i % 64) * 40,
                y: 60 + (i / 64) * 60,
            },
            kind: [Prop::Tree, Prop::Spectator, Prop::Barrier][usize::from(i % 3)],
            turns: 0,
        })
        .collect();
    let mut r = practice();
    for id in 2..=16 {
        r.join(id, format!("{id}"), RED).unwrap();
    }
    r.track = Arc::new(t);
    r.state.phase = Phase::Racing;
    for (i, c) in r.state.cars.iter_mut().enumerate() {
        (c.x, c.y) = (300. + 7. * (i / 4) as f32, 400. + 4. * (i % 4) as f32);
        c.z = road(&r.track, c.x, c.y, false);
    }
    for id in 1..=16 {
        r.apply(id, Request::Input(GAS)).unwrap();
    }
    r.step();
    let from = Instant::now();
    for tick in 0..600 {
        let keys = GAS | [LEFT, RIGHT][tick / 40 % 2];
        for id in 1..=16 {
            r.apply(id, Request::Input(keys)).unwrap();
        }
        r.step();
    }
    let each = from.elapsed().as_secs_f64() / 600.;
    eprintln!("{:.0} µs per tick for 16 cars", each * 1e6);
    // A quarter of a tick, even unoptimised on a busy machine.
    assert!(each < 0.25 / f64::from(HZ), "{each} s per tick");
}
