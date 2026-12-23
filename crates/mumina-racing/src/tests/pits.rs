//! Pit stops.
use super::*;

/// Press and release one button, as the input stream delivers it.
fn tap(r: &mut Race, id: SessionId, key: u8) {
    r.apply(id, Request::Input(key)).unwrap();
    r.apply(id, Request::Input(0)).unwrap();
}

fn finish_stop(r: &mut Race) {
    let keys = r.state.cars[0].pit.expect("in the pits").keys;
    for key in keys {
        tap(r, 1, key);
    }
    r.step();
}

fn parked() -> Race {
    let mut r = practice();
    r.state.phase = Phase::Racing;
    let c = &mut r.state.cars[0];
    (c.x, c.y, c.fuel, c.tires) = (108., 117., 10., 11.);
    r.step();
    r
}

#[test]
fn service_requires_slow_entry_and_only_rearms_after_exit() {
    let mut r = practice();
    let c = &mut r.state.cars[0];
    (c.x, c.y, c.fuel, c.tires, c.speed) = (108., 117., 10., 11., 22.);
    r.state.phase = Phase::Racing;
    r.step();
    assert_eq!(r.state.cars[0].service, 0);
    r.step();
    assert_eq!(r.state.cars[0].service, 1);
    finish_stop(&mut r);
    let c = &r.state.cars[0];
    assert_eq!((c.fuel, c.tires, c.service), (100., 100., 0));
    assert!(c.pit.is_none());
    r.step();
    assert_eq!(r.state.cars[0].service, 0);
}

#[test]
fn a_stop_takes_ten_presses_in_order_and_never_ends_by_waiting() {
    let mut r = parked();
    for _ in 0..10 * HZ {
        r.step();
    }
    let c = &r.state.cars[0];
    assert_eq!(c.pit.unwrap().done, 0);
    assert_eq!(c.service, 10 * HZ as u16 + 1, "the stop clock counts up");
    assert_eq!((c.x, c.y, c.speed), (108., 117., 0.));
    let keys = c.pit.unwrap().keys;
    assert!(keys.iter().all(|k| [GAS, BRAKE, LEFT, RIGHT].contains(k)));
    for (i, key) in keys.into_iter().enumerate() {
        assert_eq!(usize::from(r.state.cars[0].pit.unwrap().done), i);
        assert!(r.state.cars[0].tires < 100.);
        tap(&mut r, 1, key);
    }
    r.step();
    assert!(r.state.cars[0].pit.is_none() && r.state.cars[0].tires == 100.);
}

#[test]
fn wrong_held_and_mashed_buttons_do_not_count() {
    let mut r = practice();
    r.state.phase = Phase::Racing;
    let c = &mut r.state.cars[0];
    (c.x, c.y) = (108., 117.);
    // The brake is still down from the way in, so it has to be released first.
    r.apply(1, Request::Input(BRAKE)).unwrap();
    r.step();
    let done = |r: &Race| r.state.cars[0].pit.unwrap().done;
    r.state.cars[0].pit.as_mut().unwrap().keys = [BRAKE; PIT_KEYS];
    r.apply(1, Request::Input(BRAKE)).unwrap();
    assert_eq!(done(&r), 0);
    r.apply(1, Request::Input(0)).unwrap();
    tap(&mut r, 1, HANDBRAKE);
    assert_eq!(r.state.cars[0].pit.unwrap().fumble, 0);
    tap(&mut r, 1, BRAKE);
    assert_eq!(done(&r), 1);
    // A wrong button jams the crew for a moment but keeps the progress.
    tap(&mut r, 1, GAS);
    tap(&mut r, 1, BRAKE);
    assert_eq!(done(&r), 1);
    assert_eq!(
        r.state.cars[0].pit.unwrap().fumble,
        90,
        "a second and a half"
    );
    while r.state.cars[0].pit.unwrap().fumble > 0 {
        r.step();
    }
    tap(&mut r, 1, BRAKE);
    assert_eq!(done(&r), 2);
}

#[test]
fn every_stop_asks_for_a_different_sequence() {
    let mut seen = std::collections::HashSet::new();
    for tick in 0..50 {
        let mut r = practice();
        r.state.phase = Phase::Racing;
        r.state.ticks = tick;
        (r.state.cars[0].x, r.state.cars[0].y) = (108., 117.);
        r.step();
        seen.insert(r.state.cars[0].pit.unwrap().keys);
    }
    assert!(seen.len() >= 49, "{}", seen.len());
}

#[test]
fn adjacent_bays_work_without_driving_out_of_the_pit_lane() {
    let mut r = practice();
    let mut t = pine_bay();
    t.objects.retain(|o| o.kind != Prop::Pit);
    for x in [100, 108] {
        t.objects.push(Object {
            at: Point { x, y: 117 },
            kind: Prop::Pit,
            turns: 0,
        });
    }
    r.apply(1, Request::Circuit(t)).unwrap();
    r.state.phase = Phase::Racing;
    for x in [100., 108., 100.] {
        let c = &mut r.state.cars[0];
        c.x = x;
        c.y = 117.;
        c.fuel = 8.;
        c.tires = 17.;
        r.step();
        assert_eq!(r.state.cars[0].service, 1);
        finish_stop(&mut r);
        let c = &r.state.cars[0];
        assert_eq!((c.fuel, c.tires), (100., 100.));
        r.state.cars[0].x = 104.; // Inside both circles. Don't service twice at rest.
        r.step();
        assert_eq!(r.state.cars[0].service, 0);
    }
}

#[test]
fn different_crews_service_cars_in_parallel_and_one_crew_cannot_double_book() {
    for track in [pine_bay(), north_pass()] {
        let mut r = practice();
        r.join(2, "B".into(), RED).unwrap();
        r.join(3, "C".into(), RED).unwrap();
        let pits: Vec<_> = track
            .objects
            .iter()
            .filter_map(|o| (o.kind == Prop::Pit).then_some(o.at))
            .collect();
        assert_eq!(pits.len(), 3);
        r.apply(1, Request::Circuit(track)).unwrap();
        r.state.phase = Phase::Racing;
        for (c, p) in r.state.cars.iter_mut().zip([pits[0], pits[1], pits[0]]) {
            c.x = p.x as f32;
            c.y = p.y as f32;
        }
        r.state.cars[2].x += 4.5;
        r.step();
        assert_eq!(r.state.cars[0].service, 1);
        assert_eq!(r.state.cars[1].service, 1);
        assert_eq!(r.state.cars[2].service, 0);
    }
}

#[test]
fn the_crew_straightens_the_bodywork_after_the_last_button() {
    let stop = |damage: Damage| {
        let mut r = practice();
        r.state.phase = Phase::Racing;
        let c = &mut r.state.cars[0];
        (c.x, c.y, c.fuel, c.tires, c.damage) = (108., 117., 10., 11., damage);
        r.step();
        let planned = r.state.cars[0].pit.unwrap().repair;
        for _ in 0..60 {
            r.step();
        }
        let c = &r.state.cars[0];
        assert_eq!(c.damage, damage, "nobody works before the buttons are in");
        assert_eq!(c.pit.unwrap().repair, planned);
        for key in c.pit.unwrap().keys {
            tap(&mut r, 1, key);
        }
        let mut last = damage;
        let mut ticks = 0;
        while r.state.cars[0].pit.is_some() {
            let clock = r.state.cars[0].service;
            r.step();
            ticks += 1;
            let c = &r.state.cars[0];
            assert!(c.damage.total() <= last.total() && c.damage.worst() <= last.worst());
            assert!(
                last.worst() - c.damage.worst() <= 10 || planned < 10,
                "no jumps"
            );
            last = c.damage;
            if let Some(p) = c.pit {
                assert_eq!((p.repair, c.service), (planned - ticks, clock + 1));
                assert!(c.damage.worst() > 0 && c.tires < 100.);
            }
        }
        let c = &r.state.cars[0];
        assert_eq!((c.fuel, c.tires, c.service), (100., 100., 0));
        assert_eq!(c.damage, Damage::default());
        assert_eq!(ticks, planned.max(1));
        planned
    };
    let side = |front, rear, left, right| Damage {
        front,
        rear,
        left,
        right,
    };
    assert_eq!(stop(side(0, 0, 0, 0)), 0);
    assert_eq!(stop(side(100, 100, 100, 100)), 3 * HZ as u16);
    let (scratch, bump, crash) = (
        stop(side(0, 0, 3, 0)),
        stop(side(20, 0, 5, 0)),
        stop(side(80, 10, 0, 40)),
    );
    assert!(0 < scratch && scratch < bump && bump < crash && crash < 2 * HZ as u16);
}
