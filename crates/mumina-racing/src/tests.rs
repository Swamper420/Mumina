use super::*;

const RED: Paint = Paint {
    model: Model::Korolla,
    rgb: 0xe32928,
};

fn practice() -> Race {
    let mut r = Race::default();
    validate(r.track()).unwrap();
    r.join(1, "A".into(), RED).unwrap();
    r
}

#[test]
fn full_grid_and_host_transfer() {
    let mut r = practice();
    for i in 2..=16 {
        r.join(i, format!("Car {i}"), RED).unwrap();
    }
    assert!(r.join(17, "Overflow".into(), RED).is_err());
    assert!(r.join(1, "Duplicate".into(), RED).is_err());
    assert!(r.apply(2, Request::Start).is_err());
    r.apply(1, Request::Start).unwrap();
    assert!(r.apply(2, Request::Circuit(pine_bay())).is_err());
    for id in 1..=16 {
        r.apply(id, Request::Input(GAS)).unwrap();
    }
    for _ in 0..3 * HZ {
        r.step();
    }
    assert_eq!(r.state.phase, Phase::Racing);
    assert_eq!(r.state.ticks, 0);
    for _ in 0..120 {
        r.step();
    }
    assert!(
        r.state
            .cars
            .iter()
            .all(|c| c.speed.is_finite() && c.fuel < 100. && c.tires < 100.)
    );
    r.leave(1);
    r.apply(2, Request::Lobby).unwrap();
    assert_eq!(r.state.cars.len(), 15);
    assert_eq!(r.state.cars[0].id, 2);
    assert_eq!(r.state.cars[0].x, grid(r.track(), 0).0);
}

#[test]
fn gates_in_order_then_forward_crossing_only() {
    let mut r = practice();
    Arc::make_mut(&mut r.track).laps = 1;
    r.state.phase = Phase::Racing;
    let place = |r: &mut Race, p: Point, v: f32| {
        let c = &mut r.state.cars[0];
        c.x = p.x as f32 - v.signum() * 0.1;
        c.y = p.y as f32;
        r.motion[0].vx = v;
        r.step();
    };
    let t = r.track.clone();
    place(&mut r, t.gates[1], 0.);
    place(&mut r, t.start, 20.);
    assert_eq!((r.state.cars[0].laps, r.state.cars[0].gates), (0, 0));
    for &p in &t.gates {
        place(&mut r, p, 0.);
    }
    place(&mut r, t.start, -20.);
    assert_eq!(r.state.cars[0].laps, 0);
    place(&mut r, t.start, 20.);
    assert_eq!(r.state.phase, Phase::Results);
    assert_eq!(r.state.cars[0].best_lap, Some(r.state.ticks));
    assert_eq!(r.state.cars[0].finished, Some(r.state.ticks));
}

#[test]
fn service_requires_slow_entry_and_only_rearms_after_exit() {
    let mut r = practice();
    let c = &mut r.state.cars[0];
    c.x = 108.;
    c.y = 117.;
    c.fuel = 10.;
    c.tires = 11.;
    c.speed = 22.;
    r.state.phase = Phase::Racing;
    r.step();
    assert_eq!(r.state.cars[0].service, 0);
    r.step();
    assert_eq!(r.state.cars[0].service, 120);
    for _ in 0..120 {
        r.step();
    }
    let c = &r.state.cars[0];
    assert_eq!((c.fuel, c.tires), (100., 100.));
    r.step();
    assert_eq!(r.state.cars[0].service, 0);
}

#[test]
fn reject_malformed_maps_without_replacing_current_track() {
    let mut r = practice();
    let base = r.track.clone();
    let mut t = (*base).clone();
    t.terrain.pop();
    assert!(r.apply(1, Request::Circuit(t)).is_err());
    let mut t = (*base).clone();
    t.terrain[1] = 0x1f;
    assert!(validate(&t).is_err());
    t.terrain[1] = 0;
    t.gates.push(t.gates[0]);
    assert!(validate(&t).is_err());
    t.gates.pop();
    t.start.x = 5;
    assert!(validate(&t).is_err());
    assert!(Arc::ptr_eq(&base, r.track()));
}

#[test]
fn surfaces_and_models_change_handling() {
    let speed = |s: Surface, model: Model| {
        let mut r = practice();
        r.state.phase = Phase::Racing;
        r.state.cars[0].paint.model = model;
        Arc::make_mut(&mut r.track).terrain.fill(s as u8);
        r.apply(1, Request::Input(GAS)).unwrap();
        for _ in 0..120 {
            r.step();
        }
        r.state.cars[0].speed
    };
    assert!(speed(Surface::Asphalt, Model::Korolla) > speed(Surface::Sand, Model::Korolla));
    assert!(speed(Surface::Concrete, Model::Nauris) > speed(Surface::Asphalt, Model::Korolla));
    assert!(handling(Surface::Oil).1 < handling(Surface::Snow).1);
}

#[test]
fn starting_surfaces_and_clearance_for_both_circuits() {
    for t in [pine_bay(), north_pass()] {
        validate(&t).unwrap();
        for i in 0..MAX_DRIVERS {
            let (x, y, _) = grid(&t, i);
            assert_eq!(surface(&t, x, y), Surface::Asphalt);
        }
    }
}

#[test]
fn impacts_and_elevation_affect_the_same_throttle_input() {
    let mut r = practice();
    let mut t = (*r.track).clone();
    t.terrain.fill(Surface::Asphalt as u8);
    let mut flat = new_car(&t, 0, 1, "A".into(), RED);
    let mut hill = flat.clone();
    let mut m = Motion {
        keys: GAS,
        ..Default::default()
    };
    let mut flat_motion = m;
    drive(&t, &mut flat, &mut flat_motion, &[]);
    let i = hill.y as usize * WIDTH + hill.x as usize;
    t.terrain[i + 1] |= 3 << 4;
    drive(&t, &mut hill, &mut m, &[]);
    assert!(hill.speed < flat.speed);

    // Drive into a barrier, bounce, and keep the car on the approach side.
    t.objects.push((Point { x: 102, y: 99 }, Prop::Barrier));
    r.apply(1, Request::Circuit(t)).unwrap();
    r.state.phase = Phase::Racing;
    r.apply(1, Request::Input(GAS)).unwrap();
    for _ in 0..60 {
        r.step();
    }
    assert!(r.state.cars[0].x < 100.);
}

#[test]
fn pine_bay_can_be_finished_with_driver_input_alone() {
    use std::f32::consts::{PI, TAU};
    let mut r = practice();
    let mut t = pine_bay();
    t.laps = 1;
    r.apply(1, Request::Circuit(t)).unwrap();
    r.apply(1, Request::Start).unwrap();
    let path = [
        (162., 90.),
        (170., 54.),
        (156., 26.),
        (131., 29.),
        (96., 51.),
        (66., 29.),
        (40., 23.),
        (20., 44.),
        (22., 77.),
        (46., 96.),
        (75., 101.),
        (110., 101.),
    ];
    let mut target = 0;
    for _ in 0..60 * HZ {
        let c = &r.state().cars[0];
        let (x, y) = path[target];
        let (dx, dy) = (x - c.x, y - c.y);
        if dx.hypot(dy) < 6. && target + 1 < path.len() {
            target += 1;
        }
        let delta = (dy.atan2(dx) - c.heading + PI).rem_euclid(TAU) - PI;
        let mut keys = if c.speed < 19. { GAS } else { 0 };
        if delta.abs() > 0.03 {
            keys |= if delta < 0. { LEFT } else { RIGHT };
        }
        r.apply(1, Request::Input(keys)).unwrap();
        r.step();
        if r.state.phase == Phase::Results {
            return;
        }
    }
    panic!("failed to reach target {target}: {:?}", r.state());
}

#[test]
fn adjacent_bays_work_without_driving_out_of_the_pit_lane() {
    let mut r = practice();
    let mut t = pine_bay();
    t.objects.retain(|(_, k)| *k != Prop::Pit);
    for x in [100, 108] {
        t.objects.push((Point { x, y: 117 }, Prop::Pit));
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
        assert_eq!(r.state.cars[0].service, 120);
        for _ in 0..120 {
            r.step();
        }
        let c = &r.state.cars[0];
        assert_eq!((c.fuel, c.tires), (100., 100.));
        r.state.cars[0].x = 104.; // Inside both circles. Don't service twice at rest.
        r.step();
        assert_eq!(r.state.cars[0].service, 0);
    }
}

#[test]
fn bumper_contact_transfers_speed_without_passing_through() {
    let mut r = practice();
    r.join(2, "B".into(), RED).unwrap();
    r.state.phase = Phase::Racing;
    r.state.cars[1].y = r.state.cars[0].y;
    r.state.cars[1].x = r.state.cars[0].x + 4.1;
    r.motion[0].vx = 40.;
    r.step();
    let [a, b] = r.state.cars.as_slice() else {
        panic!()
    };
    assert!(b.x - a.x >= 2. * (AXLE_OFFSET + CAR_RADIUS) - 0.001);
    assert!(b.speed > a.speed && a.speed > 0.);
}

#[test]
fn side_by_side_clearance_and_contact_with_a_servicing_car() {
    let mut r = practice();
    r.join(2, "B".into(), RED).unwrap();
    r.state.phase = Phase::Racing;
    r.state.cars[0].x = 108.;
    r.state.cars[0].y = 117.;
    r.state.cars[1].x = 108.;
    r.state.cars[1].y = 117. + 2. * CAR_RADIUS + 0.25;
    r.motion[1].vy = -12.;
    r.state.cars[1].speed = 12.;
    r.step();
    assert!(r.motion[1].vy < 0.);
    r.step();
    assert_eq!(r.state.cars[0].y, 117.);
    assert!(r.state.cars[0].service > 0);
    assert!(r.motion[1].vy > 0.);
    assert!(r.state.cars[1].y >= 117. + 2. * CAR_RADIUS - 0.001);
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
            .filter_map(|(p, k)| (*k == Prop::Pit).then_some(*p))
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
        assert_eq!(r.state.cars[0].service, 120);
        assert_eq!(r.state.cars[1].service, 120);
        assert_eq!(r.state.cars[2].service, 0);
    }
}
