//! Garage choices: tuning points and tires.
use super::driving::{MODELS, endless, hold, moving, slip, sweep};
use super::*;

fn tuned(model: Model, engine: u8, handling: u8, drift: u8) -> Paint {
    Paint {
        tune: Tune {
            engine,
            handling,
            drift,
        },
        ..Paint::basic(model, 0)
    }
}

#[test]
fn ten_points_are_felt_and_none_are_not_hopeless() {
    for model in MODELS {
        let mid = stats(tuned(model, 6, 6, 6));
        let engine = |n| stats(tuned(model, n, 4, 4));
        let handling = |n| stats(tuned(model, 4, n, 4));
        let drift = |n| stats(tuned(model, 4, 4, n));
        for (low, high) in (0..TUNE_MAX).map(|n| (n, n + 1)) {
            assert!(engine(high).top_speed > engine(low).top_speed);
            assert!(engine(high).sprint <= engine(low).sprint);
            assert!(handling(high).cornering > handling(low).cornering);
            assert!(drift(high).drift > drift(low).drift);
        }
        eprintln!(
            "{model:?}: {:.0} / {:.0} / {:.0} km/h, {:.1} / {:.1} / {:.1} m/s²",
            engine(0).top_speed * 3.6,
            mid.top_speed * 3.6,
            engine(10).top_speed * 3.6,
            handling(0).cornering,
            mid.cornering,
            handling(10).cornering,
        );
        let ratio = engine(10).top_speed / mid.top_speed;
        assert!((1.05..1.1).contains(&ratio), "{ratio}");
        assert!(engine(10).top_speed * 3.6 < 560.);
        assert!(engine(0).top_speed > 0.85 * mid.top_speed);
        assert!(handling(10).cornering > 1.1 * mid.cornering);
        assert!(handling(0).cornering > 0.8 * mid.cornering);
    }
}

#[test]
fn every_extreme_build_can_be_driven() {
    for model in MODELS {
        for tune in [
            (10, 8, 0),
            (10, 0, 8),
            (8, 10, 0),
            (0, 10, 8),
            (0, 8, 10),
            (8, 0, 10),
            (0, 0, 0),
        ] {
            let paint = tuned(model, tune.0, tune.1, tune.2);
            assert_eq!(
                (paint.normalized().tune.engine, paint.tires),
                (tune.0, Tires::Road)
            );
            for speed in [25., 60., 110.] {
                let name = format!("{model:?} {tune:?} at {speed}");
                assert!(sweep(paint, speed, GAS, 120).0 < 0.01, "{name}: wanders");
                let (t, mut c, mut m) = moving(paint, speed);
                hold(&t, &mut c, &mut m, GAS | RIGHT, 60);
                assert!(c.heading > 0.35, "{name}: turned {}", c.heading);
                assert!(slip(&c, &m).abs() < 0.5, "{name}: {}", slip(&c, &m));
                hold(&t, &mut c, &mut m, GAS, 60);
                assert!(slip(&c, &m).abs() < 0.05 && !c.skidding, "{name}: stuck");
            }
        }
    }
}

#[test]
fn off_road_tires_give_up_asphalt_for_everything_loose() {
    let kinds = |s| [Tires::Road, Tires::OffRoad].map(|t| handling(s, t));
    for s in [Surface::Asphalt, Surface::Concrete] {
        let [road, off] = kinds(s);
        assert!((0.85..0.89).contains(&(off.grip / road.grip)));
        assert!(off.drive < road.drive && off.drag > road.drag);
    }
    for s in [
        Surface::Grass,
        Surface::Dirt,
        Surface::Sand,
        Surface::Gravel,
        Surface::Snow,
        Surface::Mud,
    ] {
        let [road, off] = kinds(s);
        assert!(off.grip > 1.2 * road.grip && off.drive > 1.15 * road.drive);
        assert!(off.drag < 0.6 * road.drag, "{s:?}");
        // Loose ground stays slower than a hard road on either tire.
        assert!(off.grip < handling(Surface::Asphalt, Tires::OffRoad).grip);
    }
    let off = Paint {
        tires: Tires::OffRoad,
        ..RED
    };
    let (road_stats, off_stats) = (stats(RED), stats(off));
    assert!((0.85..0.89).contains(&(off_stats.cornering / road_stats.cornering)));
    assert!(off_stats.top_speed < road_stats.top_speed && off_stats.sprint > road_stats.sprint);
    assert!(off_stats.top_speed > 0.95 * road_stats.top_speed);
    let used = |paint, ground: Surface| {
        let (mut t, mut c, mut m) = endless(paint);
        t.terrain.fill(ground as u8);
        hold(&t, &mut c, &mut m, GAS, 10 * HZ);
        (100. - c.tires, c.speed)
    };
    let (road, soft) = (used(RED, Surface::Asphalt), used(off, Surface::Asphalt));
    assert!(soft.0 > 1.25 * road.0, "{soft:?} {road:?}");
    for (ground, gain) in [
        (Surface::Grass, 1.25),
        (Surface::Mud, 1.25),
        (Surface::Dirt, 1.05),
    ] {
        let (road, soft) = (used(RED, ground), used(off, ground));
        assert!(soft.1 > gain * road.1, "{ground:?}: {soft:?} {road:?}");
    }
}
