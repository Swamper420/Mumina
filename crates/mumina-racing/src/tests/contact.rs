//! Contact with cars, scenery, the crowd, water and checkpoints.
use super::*;
pub(super) mod impact;
use std::f32::consts::PI;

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
        progress(&t, c, &mut r.motion[0], r.state.ticks, (x - dx, y - dy, 0.));
    }
    place(&mut r, t.start, -20.);
    assert_eq!(r.state.cars[0].laps, 0);
    place(&mut r, t.start, 20.);
    assert_eq!(r.state.phase, Phase::Results);
    assert_eq!(r.state.cars[0].best_lap, Some(r.state.ticks));
    assert_eq!(r.state.cars[0].finished, Some(r.state.ticks));
}

#[test]
fn starting_surfaces_and_clearance_for_all_circuits() {
    for t in CIRCUITS.iter().map(|build| build()) {
        validate(&t).unwrap();
        for i in 0..MAX_DRIVERS {
            let (x, y, _) = grid(&t, i);
            assert_eq!(surface(&t, x, y), Surface::Asphalt);
        }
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
    // Felt, but no more than a dab on the brakes.
    assert!(slow < fast * 0.98 && slow > fast * 0.86, "{slow} vs {fast}");
    assert_eq!(hit.state.cars[0].damage, Damage::default());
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
    assert!(hit.motion[0].vx.hypot(hit.motion[0].vy) > before * 0.93);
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
fn bumper_contact_transfers_speed_without_passing_through() {
    let mut r = practice();
    r.join(2, "B".into(), RED).unwrap();
    r.state.phase = Phase::Racing;
    r.state.cars[1].y = r.state.cars[0].y;
    r.state.cars[1].x = r.state.cars[0].x + CAR_LENGTH + 0.2;
    r.motion[0].vx = 40.;
    r.step();
    let [a, b] = r.state.cars.as_slice() else {
        panic!()
    };
    assert!(b.x - a.x >= CAR_LENGTH - 0.001);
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
    r.state.cars[1].y = 117. + CAR_WIDTH + 0.25;
    r.motion[1].vy = -12.;
    r.state.cars[1].speed = 12.;
    r.step();
    assert!(r.motion[1].vy < 0.);
    r.step();
    assert_eq!(r.state.cars[0].y, 117.);
    assert!(r.state.cars[0].service > 0);
    assert!(r.motion[1].vy > 0.);
    assert!(r.state.cars[1].y >= 117. + CAR_WIDTH - 0.001);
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

#[test]
fn a_corner_on_the_end_of_a_checkpoint_counts_and_order_is_kept() {
    let gate = |x, a, b| Gate {
        a: Point { x, y: a },
        b: Point { x, y: b },
    };
    let (mut t, c, mut m) = straight(0.);
    t.gates = vec![gate(60, 50, 60), gate(63, 50, 60), gate(90, 50, 60)];
    let mut go = |c: &mut Car, to: (f32, f32), heading: f32| {
        let old = (c.x, c.y, c.heading);
        (c.x, c.y, c.heading) = (to.0, to.1, heading);
        progress(&t, c, &mut m, 1, old);
        c.gates
    };
    // The centre passes a metre and a half beyond the end; the side of the car clips it.
    let mut clip = Car {
        x: 57.,
        y: 61.4,
        ..c.clone()
    };
    assert_eq!(go(&mut clip, (57.2, 61.4), 0.), 0);
    assert_eq!(go(&mut clip, (58.6, 61.4), 0.), 1, "nose first");
    let mut miss = Car {
        x: 57.,
        y: 61.6,
        ..c.clone()
    };
    for x in 58..70 {
        assert_eq!(go(&mut miss, (x as f32, 61.6), 0.), 0);
    }
    // Driving the wrong way over the last one first earns nothing, then both close ones
    // count for the car standing across them.
    let mut order = Car {
        x: 94.,
        y: 55.,
        heading: PI,
        ..c.clone()
    };
    assert_eq!(go(&mut order, (90., 55.), PI), 0);
    let mut both = Car {
        x: 66.5,
        y: 55.,
        heading: PI,
        ..c.clone()
    };
    assert_eq!(go(&mut both, (64.6, 55.), PI), 0, "second checkpoint only");
    assert_eq!(go(&mut both, (62.6, 55.), PI), 2);
    // A recovery is not driving, so nothing in between counts.
    let mut lifted = Car {
        x: 50.,
        y: 55.,
        ..c
    };
    assert_eq!(go(&mut lifted, (75., 55.), 0.), 0);
}

#[test]
fn the_nose_takes_the_line_once_and_only_forwards() {
    let (mut t, c, mut m) = straight(0.);
    (t.start, t.direction, t.laps) = (Point { x: 100, y: 64 }, 0, 3);
    let done = t.gates.len() as u8;
    let mut go = |c: &mut Car, x: f32| {
        let old = (c.x, c.y, c.heading);
        c.x = x;
        progress(&t, c, &mut m, 1, old);
        c.laps
    };
    let ready = Car {
        x: 96.,
        gates: done,
        ..c
    };
    let mut car = ready.clone();
    assert_eq!(go(&mut car, 97.2), 0);
    assert_eq!(go(&mut car, 97.4), 1, "front bumper on the line");
    assert_eq!(car.gates, 0);
    for x in [99., 102., 96., 101.] {
        assert_eq!(go(&mut car, x), 1, "rocking over the line");
    }
    let mut back = Car {
        x: 104.,
        ..ready.clone()
    };
    assert_eq!(go(&mut back, 100.), 0);
    assert_eq!(go(&mut back, 100.), 0, "parked on it");
    let mut wide = Car {
        y: 64. + 10. + 1.6,
        ..ready
    };
    assert_eq!(go(&mut wide, 99.), 0, "beyond the end of the line");
}

#[test]
fn a_parked_car_leaves_a_leaning_fan_standing() {
    let mut r = fan_run(true);
    r.state.downed.clear();
    let c = &mut r.state.cars[0];
    (c.x, c.y, c.heading) = (57., 64., 0.);
    r.motion[0] = Motion::default();
    r.apply(1, Request::Input(0)).unwrap();
    r.step();
    assert!(r.state.downed.is_empty());
}
