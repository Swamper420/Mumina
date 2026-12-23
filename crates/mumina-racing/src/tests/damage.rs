//! What breaks the bodywork, and what broken bodywork does to a car.
use super::contact::impact::Lot;
use super::driving::{MODELS, build, endless, hold, moving, sweep};
use super::*;
use std::f32::consts::{FRAC_PI_2, PI};

fn all(v: u8) -> Damage {
    Damage {
        front: v,
        rear: v,
        left: v,
        right: v,
    }
}

/// Damage after driving at `v` into a barrier just ahead, pointing `heading` off that way.
fn wall(v: f32, heading: f32, aside: f32) -> Damage {
    let mut lot = Lot::new(&[(80, 64)], &[(75., 64. + aside, heading, v, 0.)]);
    for _ in 0..90 {
        lot.tick();
    }
    lot.cars[0].damage
}

#[test]
fn the_side_that_was_hit_breaks_and_harder_hits_break_more() {
    let front = wall(40., 0., 0.);
    assert!(front.front > 25 && front.worst() == front.front);
    assert_eq!((front.rear, front.left, front.right), (0, 0, 0));
    let rear = wall(40., PI, 0.);
    assert_eq!((rear.rear, rear.front), (front.front, 0));
    // Sliding along with the nose to the left (up), the right side leads.
    let right = wall(40., -FRAC_PI_2, 0.);
    assert_eq!((right.right, right.left), (front.front, 0));
    let left = wall(40., FRAC_PI_2, 0.);
    assert_eq!((left.left, left.right), (front.front, 0));
    // The barrier is off to the car's left, so that corner bends as well.
    let corner = wall(40., 0., 1.6);
    assert!(corner.front > corner.left && corner.left > 3 && corner.right == 0);

    let mut last = 0;
    for v in [20., 35., 50., 70.] {
        let d = wall(v, 0., 0.).front;
        assert!(d > last, "{v}: {d}");
        last = d;
    }
    assert!((60..95).contains(&last), "{last}");
    assert!(wall(8., 0., 0.).front < 12, "a slow knock is cosmetic");
    assert_eq!(wall(2., 0., 0.), Damage::default());
}

#[test]
fn both_cars_break_where_they_touched() {
    let crash = |va: f32, vb: f32| {
        let mut lot = Lot::new(&[], &[(50., 64., 0., va, 0.), (58., 64., 0., vb, 0.)]);
        for _ in 0..60 {
            lot.tick();
        }
        (lot.cars[0].damage, lot.cars[1].damage)
    };
    let (a, b) = crash(60., 20.);
    assert!(a.front > 8 && a.front == b.rear && a.front < 30, "{a:?}");
    assert_eq!((a.rear, a.left, b.front, b.right), (0, 0, 0, 0));
    // Bump drafting and rubbing doors is racing.
    assert_eq!(crash(60., 56.), (all(0), all(0)));
    let mut lot = Lot::new(&[], &[(50., 64., 0., 50., 2.), (50., 67.1, 0., 48., -2.)]);
    for _ in 0..30 {
        lot.tick();
    }
    assert_eq!((lot.cars[0].damage, lot.cars[1].damage), (all(0), all(0)));
}

#[test]
fn leaning_on_a_wall_or_another_car_never_adds_up() {
    let mut r = practice();
    let mut t = (*r.track).clone();
    t.terrain.fill(Surface::Asphalt as u8);
    t.objects.retain(|o| o.kind == Prop::Pit);
    r.apply(1, Request::Circuit(t)).unwrap();
    r.join(2, "B".into(), RED).unwrap();
    r.state.phase = Phase::Racing;
    // Nose against the edge of the map with a second car pushing from behind, flat out.
    for (c, x) in r.state.cars.iter_mut().zip([2.8, 8.3]) {
        (c.x, c.y, c.heading) = (x, 40., PI);
    }
    for id in [1, 2] {
        r.apply(id, Request::Input(GAS)).unwrap();
    }
    for _ in 0..30 * HZ {
        r.step();
    }
    assert!(r.state.cars.iter().all(|c| c.damage == all(0)));
    assert!(r.state.cars[0].x < 3.);
}

#[test]
fn parked_and_finished_cars_are_safe() {
    let mut r = practice();
    r.join(2, "B".into(), RED).unwrap();
    r.join(3, "C".into(), RED).unwrap();
    r.state.phase = Phase::Racing;
    for (c, (x, y)) in r
        .state
        .cars
        .iter_mut()
        .zip([(108., 117.), (95., 117.), (60., 101.)])
    {
        (c.x, c.y, c.heading) = (x, y, 0.);
    }
    (r.motion[1].vx, r.state.cars[1].speed) = (50., 50.);
    r.state.cars[2].finished = Some(1);
    for _ in 0..60 {
        r.step();
    }
    let [parked, rammer, done] = r.state.cars.as_slice() else {
        panic!()
    };
    assert_eq!(parked.damage, all(0), "the crew shields its car");
    assert!(rammer.damage.front > 20);
    assert_eq!((done.x, done.y, done.damage), (60., 101., all(0)));
}

#[test]
fn only_a_long_drop_hurts() {
    let drop = |height: f32| {
        let (t, mut c, mut m) = endless(RED);
        (c.z, c.airborne, m.vx) = (height, true, 30.);
        while c.airborne {
            drive(&t, &mut c, &mut m);
        }
        c.damage
    };
    assert_eq!(drop(3.2), all(0), "off the side of a bridge");
    let hard = drop(12.);
    assert!(hard.front > 5 && hard.front < 40 && hard.rear == hard.front);
    assert_eq!((hard.left, hard.right), (0, 0));
}

#[test]
fn a_wreck_still_reaches_the_pits_at_a_fair_pace() {
    for model in MODELS {
        for (spoiler, wing) in [
            (Spoiler::None, FrontWing::None),
            (Spoiler::Biplane, FrontWing::HighDownforce),
        ] {
            let run = |damage| {
                let (t, mut c, mut m) = endless(build(model, spoiler, wing));
                c.damage = damage;
                hold(&t, &mut c, &mut m, GAS, 5 * HZ);
                let early = c.speed;
                for _ in 0..60 {
                    c.fuel = 100.;
                    hold(&t, &mut c, &mut m, GAS, HZ);
                }
                (early, c.speed)
            };
            let (fit, bruised, wreck) = (run(all(0)), run(all(30)), run(all(100)));
            assert!(
                (0.5..0.72).contains(&(wreck.1 / fit.1)),
                "{fit:?} {wreck:?}"
            );
            assert!((0.5..0.8).contains(&(wreck.0 / fit.0)), "{fit:?} {wreck:?}");
            assert!((0.88..0.98).contains(&(bruised.1 / fit.1)), "{bruised:?}");
            // It still turns and never swaps ends on its own.
            let (t, mut c, mut m) = moving(build(model, spoiler, wing), 30.);
            c.damage = all(100);
            hold(&t, &mut c, &mut m, GAS | RIGHT, HZ);
            assert!(c.heading > 0.5, "{model:?}: {}", c.heading);
        }
    }
    let (t, mut c, mut m) = endless(RED);
    (c.damage, c.fuel, c.tires) = (all(100), 0., 0.);
    hold(&t, &mut c, &mut m, GAS, 40 * HZ);
    assert!(c.speed > 12., "wrecked, dry and bald: {}", c.speed);
}

#[test]
fn a_broken_nose_washes_out_and_a_broken_tail_steps_out_later() {
    let turned = |damage: Damage| {
        let (t, mut c, mut m) = moving(
            build(Model::Korolla, Spoiler::GtWing, FrontWing::Canards),
            70.,
        );
        c.damage = damage;
        hold(&t, &mut c, &mut m, GAS | RIGHT, HZ);
        c.heading
    };
    let nose = Damage {
        front: 70,
        ..all(0)
    };
    assert!(turned(nose) < 0.85 * turned(all(0)));
    assert!(turned(all(5)) == turned(all(0)), "scratches cost nothing");
    // A wrecked tail alone may slide at speed, but it holds a straight line.
    for (spoiler, wing) in [
        (Spoiler::None, FrontWing::None),
        (Spoiler::GtWing, FrontWing::Canards),
        (Spoiler::Biplane, FrontWing::HighDownforce),
    ] {
        let tail = Damage {
            rear: 100,
            ..all(0)
        };
        let (t, mut c, mut m) = moving(build(Model::Korolla, spoiler, wing), 90.);
        c.damage = tail;
        hold(&t, &mut c, &mut m, GAS, 2 * HZ);
        assert!(c.heading.abs() < 0.01);
        let paint = build(Model::Korolla, spoiler, wing);
        assert!(sweep(paint, 90., GAS | RIGHT, 60).0 < 0.2);
    }
}

#[test]
fn uneven_flanks_pull_the_car_aside_gently() {
    let aside = |damage: Damage, speed: f32| {
        let (t, mut c, mut m) = moving(RED, speed);
        c.damage = damage;
        hold(&t, &mut c, &mut m, GAS, 2 * HZ);
        (c.heading, m.vx * c.heading.sin().abs())
    };
    for speed in [25., 60., 110.] {
        let (right, _) = aside(
            Damage {
                right: 100,
                ..all(0)
            },
            speed,
        );
        let (left, _) = aside(
            Damage {
                left: 100,
                ..all(0)
            },
            speed,
        );
        assert!((right + left).abs() < 0.002);
        eprintln!("{speed}: {right} rad in 2 s");
        assert!(right > 0.02 && right < 0.25, "{speed}: {right}");
        assert!(aside(all(100), speed).0.abs() < 0.001);
    }
}

#[test]
fn a_new_race_starts_with_straight_cars() {
    let mut r = practice();
    r.state.phase = Phase::Racing;
    r.state.cars[0].damage = all(60);
    r.apply(1, Request::Lobby).unwrap();
    assert_eq!(r.state.cars[0].damage, all(0));
}
