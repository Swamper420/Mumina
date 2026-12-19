use super::*;

const RED: Paint = Paint::basic(Model::Korolla, 0xe32928);

fn practice() -> Race {
    let mut r = Race {
        track: Arc::new(pine_bay()),
        ..Default::default()
    };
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
    place(&mut r, t.gates[1].a, 0.);
    place(&mut r, t.start, 20.);
    assert_eq!((r.state.cars[0].laps, r.state.cars[0].gates), (0, 0));
    for g in &t.gates {
        let c = &mut r.state.cars[0];
        let (x, y) = (
            (g.a.x as f32 + g.b.x as f32) * 0.5,
            (g.a.y as f32 + g.b.y as f32) * 0.5,
        );
        let (dx, dy) = (
            (g.b.y as f32 - g.a.y as f32) * 0.01,
            (g.a.x as f32 - g.b.x as f32) * 0.01,
        );
        c.x = x + dx;
        c.y = y + dy;
        progress(&t, c, &mut r.motion[0], r.state.ticks, (x - dx, y - dy));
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
fn starting_surfaces_and_clearance_for_all_circuits() {
    for t in [
        harbor_loop(),
        pine_bay(),
        north_pass(),
        coast_run(),
        laguna_seca(),
        spa_circuit(),
    ] {
        validate(&t).unwrap();
        for i in 0..MAX_DRIVERS {
            let (x, y, _) = grid(&t, i);
            assert_eq!(surface(&t, x, y), Surface::Asphalt);
        }
    }
}

#[test]
fn built_in_circuits_line_their_bends_with_fans() {
    for t in [
        harbor_loop(),
        pine_bay(),
        north_pass(),
        coast_run(),
        laguna_seca(),
        spa_circuit(),
    ] {
        let fans = t
            .objects
            .iter()
            .filter(|o| o.kind == Prop::Spectator)
            .count();
        eprintln!("{}: {fans} fans, {} objects", t.name, t.objects.len());
        assert!(fans >= 25, "{} has only {fans} fans", t.name);
        assert!(t.objects.len() <= MAX_OBJECTS);
    }
}

fn fan_run(fan: bool) -> Race {
    let mut r = practice();
    let mut t = (*r.track).clone();
    t.terrain.fill(Surface::Asphalt as u8);
    t.objects.retain(|o| o.kind == Prop::Pit);
    if fan {
        t.objects.push(Object {
            at: Point { x: 60, y: 64 },
            kind: Prop::Spectator,
            turns: 0,
        });
    }
    r.track = Arc::new(t);
    r.state.phase = Phase::Racing;
    let c = &mut r.state.cars[0];
    (c.x, c.y, c.heading) = (40., 64., 0.);
    r.motion[0].vx = 30.;
    r.apply(1, Request::Input(GAS)).unwrap();
    for _ in 0..60 {
        r.step();
    }
    r
}

#[test]
fn running_over_a_fan_costs_speed_stains_tires_and_resets_in_the_lobby() {
    let clean = fan_run(false);
    let mut hit = fan_run(true);
    assert!(clean.state.downed.is_empty());
    assert_eq!(hit.state.downed, vec![hit.track.objects.len() as u16 - 1]);
    let (fast, slow) = (clean.state.cars[0].speed, hit.state.cars[0].speed);
    assert!(slow < fast * 0.8, "{slow} vs {fast}");
    let c = &hit.state.cars[0];
    assert!(c.stained > 0 && c.stained < STAIN_TICKS);
    assert!(c.impact_tick > 0, "the knockdown registers as an impact");
    // A fallen fan only smears the tires and never counts twice.
    let fan = hit.track.objects.last().unwrap().at;
    let c = &mut hit.state.cars[0];
    (c.x, c.y, c.stained) = (fan.x as f32 - 3., fan.y as f32, 0);
    hit.motion[0].vx = 30.;
    let before = hit.motion[0].vx;
    for _ in 0..12 {
        hit.step();
    }
    assert_eq!(hit.state.downed.len(), 1);
    assert!(hit.state.cars[0].stained > STAIN_TICKS / 3);
    assert!(hit.motion[0].vx.hypot(hit.motion[0].vy) > before * 0.7);
    for _ in 0..STAIN_TICKS {
        hit.step();
    }
    assert_eq!(hit.state.cars[0].stained, 0);
    hit.apply(1, Request::Lobby).unwrap();
    assert!(hit.state.downed.is_empty());
}

#[test]
fn spectators_are_not_solid_and_stay_off_the_grid() {
    let mut t = harbor_loop();
    let (x, y, _) = grid(&t, 5);
    t.objects.push(Object {
        at: Point {
            x: x as u16,
            y: y as u16,
        },
        kind: Prop::Spectator,
        turns: 0,
    });
    assert_eq!(validate(&t), Err("Keep spectators off the starting grid"));
    assert_eq!(radius(Prop::Spectator), 0.);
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
    t.objects.push(Object {
        at: Point { x: 102, y: 99 },
        kind: Prop::Barrier,
        turns: 0,
    });
    r.apply(1, Request::Circuit(t)).unwrap();
    r.state.phase = Phase::Racing;
    r.apply(1, Request::Input(GAS)).unwrap();
    for _ in 0..60 {
        r.step();
    }
    assert!(r.state.cars[0].x < 100.);
}

#[test]
fn harbor_loop_can_be_finished_with_driver_input_alone() {
    let path = [
        (181., 124.),
        (230., 104.),
        (264., 80.),
        (276., 60.),
        (265., 25.),
        (224., 22.),
        (195., 46.),
        (166., 67.),
        (136., 56.),
        (95., 24.),
        (52., 19.),
        (31., 52.),
        (34., 81.),
        (57., 104.),
        (90., 124.),
        (160., 124.),
    ];
    drive_lap(harbor_loop(), &path, 20., 7., 75);
}

#[test]
fn pine_bay_can_be_finished_with_driver_input_alone() {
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
    drive_lap(pine_bay(), &path, 19., 6., 60);
}

#[test]
fn coast_run_can_be_finished_with_driver_input_alone() {
    let path: Vec<_> = (22..=20 * COAST.len() + 22)
        .map(|k| centerline(COAST, k / 20, (k % 20) as f32 / 20.))
        .collect();
    drive_lap(coast_run(), &path, 33., 16., 180);
}

#[test]
fn laguna_seca_can_be_finished_with_driver_input_alone() {
    let path: Vec<_> = (22..=20 * LAGUNA_SECA.len() + 22)
        .map(|k| centerline(LAGUNA_SECA, k / 20, (k % 20) as f32 / 20.))
        .collect();
    drive_lap(laguna_seca(), &path, 33., 16., 180);
}

#[test]
fn spa_circuit_can_be_finished_with_driver_input_alone() {
    let path: Vec<_> = (22..=20 * SPA_CIRCUIT.len() + 22)
        .map(|k| centerline(SPA_CIRCUIT, k / 20, (k % 20) as f32 / 20.))
        .collect();
    drive_lap(spa_circuit(), &path, 33., 16., 180);
}

#[test]
fn handbrake_initiates_drift_and_skidding() {
    let (t, mut c, mut m) = straight(40.);
    let (mut normal_c, mut normal_m) = (c.clone(), m);
    m.keys = HANDBRAKE | RIGHT;
    normal_m.keys = GAS | RIGHT;
    for _ in 0..18 {
        drive(&t, &mut c, &mut m, &[]);
        drive(&t, &mut normal_c, &mut normal_m, &[]);
    }
    let hb_slip = (c.heading - m.vy.atan2(m.vx)).abs();
    let normal_slip = (normal_c.heading - normal_m.vy.atan2(normal_m.vx)).abs();
    assert!(c.skidding, "handbrake must mark car as skidding");
    assert!(
        c.heading > normal_c.heading && hb_slip > normal_slip,
        "expected stronger rotation & slip with handbrake: {hb_slip:.3} vs {normal_slip:.3}"
    );
}

#[test]
fn mild_crest_stays_grounded_with_denser_gravity() {
    let (mut t, mut c, mut m) = straight(40.);
    for row in t.terrain.chunks_mut(WIDTH) {
        for (x, tile) in row.iter_mut().enumerate().take(55).skip(35) {
            let h = if (42..=48).contains(&x) { 2 } else { 1 };
            *tile = Surface::Asphalt as u8 | (h << 4);
        }
    }
    let mut ever_airborne = false;
    for _ in 0..50 {
        drive(&t, &mut c, &mut m, &[]);
        ever_airborne |= c.airborne;
    }
    assert!(
        !ever_airborne,
        "mild 1-2m crest should not launch a dense car"
    );
}

#[test]
fn lobby_ready_laps_and_kick_rules() {
    let mut r = practice();
    r.join(
        2,
        "B".into(),
        Paint {
            model: Model::Brawler,
            rgb: 0x0102_0304,
            accent: 0xff11_2233,
            wheel_rgb: 0x4455_6677,
            number: 150,
            tune: Tune {
                engine: 6,
                handling: 6,
                drift: 6,
            },
            ..Paint::default()
        },
    )
    .unwrap();
    let b_paint = r.state().cars[1].paint;
    assert_eq!(b_paint.rgb, 0x0002_0304);
    assert_eq!(b_paint.number, 99);
    assert!(b_paint.tune.engine + b_paint.tune.handling + b_paint.tune.drift <= TUNE_BUDGET);

    r.apply(2, Request::Ready(true)).unwrap();
    assert!(r.state().cars[1].ready);
    assert!(r.apply(2, Request::Laps(5)).is_err());
    r.apply(1, Request::Laps(5)).unwrap();
    assert_eq!(r.track().laps, 5);
    assert!(!r.state().cars[1].ready);
    assert!(r.apply(2, Request::Kick(1)).is_err());
    assert!(r.apply(1, Request::Kick(1)).is_err());
    r.apply(1, Request::Kick(2)).unwrap();
    assert!(!r.has_driver(2));
    assert_eq!(r.state().cars.len(), 1);
}

fn drive_lap(mut t: Track, path: &[(f32, f32)], speed: f32, range: f32, timeout: u32) {
    use std::f32::consts::{PI, TAU};
    let mut r = practice();
    t.laps = 1;
    r.apply(1, Request::Circuit(t)).unwrap();
    r.apply(1, Request::Start).unwrap();
    let mut target = 0;
    for _ in 0..timeout * HZ {
        let c = &r.state().cars[0];
        let (x, y) = path[target];
        let (dx, dy) = (x - c.x, y - c.y);
        if dx.hypot(dy) < range && target + 1 < path.len() {
            target += 1;
        }
        let delta = (dy.atan2(dx) - c.heading + PI).rem_euclid(TAU) - PI;
        let mut keys = if c.speed < speed { GAS } else { 0 };
        if delta.abs() > 0.03 {
            keys |= if delta < 0. { LEFT } else { RIGHT };
        }
        r.apply(1, Request::Input(keys)).unwrap();
        r.step();
        if r.state.phase == Phase::Results {
            assert!(
                r.state.downed.is_empty(),
                "a clean lap ran through the crowd: {:?}",
                r.state.downed
            );
            return;
        }
    }
    panic!("failed to reach target {target}: {:?}", r.state());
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
    assert!(a.impact_speed > 20. && b.impact_speed == a.impact_speed);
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
        assert_eq!(r.state.cars[0].service, 120);
        assert_eq!(r.state.cars[1].service, 120);
        assert_eq!(r.state.cars[2].service, 0);
    }
}

#[test]
fn gate_crossings_are_finite_and_work_in_either_direction() {
    let g = Gate {
        a: Point { x: 10, y: 15 },
        b: Point { x: 20, y: 25 },
    };
    assert!(crosses(g, (14., 20.), (16., 20.)));
    assert!(crosses(g, (16., 20.), (14., 20.)));
    assert!(!crosses(g, (20., 26.), (22., 26.)));
    assert!(!crosses(g, (11., 16.), (12., 17.)));
    assert!(!crosses(g, (15., 20.), (15., 20.)));
    assert_eq!(gate_distance(g, 15., 20.), 0.);
}

fn straight(speed: f32) -> (Track, Car, Motion) {
    let mut t = pine_bay();
    t.objects.clear();
    t.terrain.fill(Surface::Asphalt as u8);
    let mut c = new_car(&t, 0, 1, "A".into(), RED);
    c.x = 30.;
    c.y = 64.;
    c.speed = speed;
    (
        t,
        c,
        Motion {
            vx: speed,
            keys: GAS,
            ..Default::default()
        },
    )
}

#[test]
fn fast_crest_launches_and_lands_without_air_steering() {
    let (mut t, mut c, mut m) = straight(44.);
    for row in t.terrain.chunks_mut(WIDTH) {
        for (i, tile) in row[35..51].iter_mut().enumerate() {
            *tile |= ((i / 2 + 1) as u8) << 4;
        }
    }
    for _ in 0..50 {
        drive(&t, &mut c, &mut m, &[]);
        if c.airborne {
            break;
        }
    }
    assert!(c.airborne);
    let launch = m.vx;
    m.keys = BRAKE | RIGHT;
    drive(&t, &mut c, &mut m, &[]);
    assert_eq!((m.vx, m.vy), (launch, 0.));
    let mut peak = c.z;
    for _ in 0..100 {
        drive(&t, &mut c, &mut m, &[]);
        peak = peak.max(c.z);
        if !c.airborne {
            break;
        }
    }
    assert!(peak > 8. && !c.airborne && c.z == 0. && c.speed < launch);
}

#[test]
fn bridge_supports_both_axes_and_clearance_underneath() {
    for turns in [0, 6] {
        let (mut t, mut c, mut m) = straight(12.);
        t.terrain.fill(Surface::Water as u8);
        t.objects.push(Object {
            at: Point { x: 50, y: 64 },
            kind: Prop::Bridge,
            turns,
        });
        let mut highest = 0f32;
        for _ in 0..250 {
            drive(&t, &mut c, &mut m, &[]);
            highest = highest.max(c.z);
            if c.x > 70. {
                break;
            }
        }
        assert!(c.x > 70. && !c.on_bridge);
        assert_eq!(highest >= 3., turns == 0);
    }
}

#[test]
fn high_speed_turns_slide_and_braking_rotates_the_rear() {
    let (t, mut c, mut m) = straight(48.);
    let (mut slow, mut coast) = (c.clone(), m);
    m.keys = GAS | RIGHT;
    coast.keys = BRAKE | RIGHT;
    for _ in 0..14 {
        drive(&t, &mut c, &mut m, &[]);
        drive(&t, &mut slow, &mut coast, &[]);
    }
    assert!(c.skidding && c.heading - m.vy.atan2(m.vx) > 0.18);
    assert!(slow.heading > c.heading);
}

#[test]
fn separate_levels_can_cross_without_contact() {
    let (mut t, c, m) = straight(0.);
    t.objects.push(Object {
        at: Point { x: 30, y: 64 },
        kind: Prop::Bridge,
        turns: 0,
    });
    let mut cars = [c.clone(), c];
    cars[0].on_bridge = true;
    cars[0].z = 3.2;
    cars[1].heading = std::f32::consts::FRAC_PI_2;
    collision::resolve(&t, &crowd::Index::new(&t), &mut cars, &mut [m, m]);
    assert!(cars.iter().all(|c| c.x == 30. && c.y == 64.));
}

#[test]
fn speed_unloads_tires_on_a_crest_and_increases_grip_in_a_dip() {
    let retained_slip = |peak: u8, speed: f32| {
        let (mut t, mut c, mut m) = straight(speed);
        for row in t.terrain.chunks_mut(WIDTH) {
            for tile in &mut row[26..35] {
                *tile |= 2 << 4;
            }
            row[30] = Surface::Asphalt as u8 | (peak << 4);
        }
        c.z = road(&t, c.x, c.y, false);
        m.vy = 2.;
        drive(&t, &mut c, &mut m, &[]);
        m.vy
    };
    assert!(retained_slip(3, 40.) > retained_slip(2, 40.));
    assert!(retained_slip(2, 40.) > retained_slip(1, 40.));
    assert!(retained_slip(3, 40.) > retained_slip(3, 8.));
}

#[test]
fn sink_then_recover_without_checkpoint_credit() {
    let mut r = practice();
    let t = Arc::make_mut(&mut r.track);
    t.objects.clear();
    for row in t.terrain.chunks_mut(WIDTH) {
        row[100..].fill(Surface::Water as u8);
    }
    r.state.phase = Phase::Racing;
    r.apply(1, Request::Input(GAS)).unwrap();
    for _ in 0..90 {
        r.step();
        if r.state.cars[0].sinking > 0 {
            break;
        }
    }
    let c = &r.state.cars[0];
    assert_eq!(c.sinking, SINK_TICKS);
    let at = c.x;
    for _ in 1..SINK_TICKS {
        r.step();
    }
    assert!(r.state.cars[0].x > at && r.state.cars[0].z < -1.5);
    r.step();
    let c = &r.state.cars[0];
    assert!(c.x < 96. && c.sinking == 0 && c.gates == 0 && c.speed == 0.);
}

#[test]
fn angled_bridge_and_boundary_impacts() {
    let o = Object {
        at: Point { x: 30, y: 30 },
        kind: Prop::Bridge,
        turns: 3,
    };
    assert!(bridge_lift(o, 40., 40.).is_some());
    assert!(bridge_lift(o, 40., 20.).is_none());
    assert!(!fits(
        Layout::Grand,
        Object {
            at: Point { x: 30, y: 16 },
            ..o
        }
    ));
    let mut r = practice();
    r.state.phase = Phase::Racing;
    r.state.cars[0].x = 2.;
    r.motion[0].vx = -20.;
    r.step();
    assert!(r.state.cars[0].impact_speed > 15.);
    assert_eq!(r.state.cars[0].impact_tick, 1);
}

#[test]
fn jump_and_diagonal_bridge_clear_water_but_landing_below_sinks() {
    let mut r = practice();
    let t = Arc::make_mut(&mut r.track);
    t.objects = vec![Object {
        at: Point { x: 50, y: 64 },
        kind: Prop::Bridge,
        turns: 3,
    }];
    t.terrain.fill(Surface::Water as u8);
    r.state.phase = Phase::Racing;
    let c = &mut r.state.cars[0];
    c.x = 50.;
    c.y = 64.;
    c.z = 3.2;
    c.on_bridge = true;
    r.step();
    assert_eq!(r.state.cars[0].sinking, 0);
    let c = &mut r.state.cars[0];
    c.x = 61.;
    c.airborne = true;
    r.step();
    assert!(!r.state.cars[0].on_bridge && r.state.cars[0].sinking == 0);
    for _ in 0..36 {
        r.step();
    }
    assert!(r.state.cars[0].sinking > 0);
}
