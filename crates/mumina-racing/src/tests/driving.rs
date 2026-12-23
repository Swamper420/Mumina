//! Engine, tires, aero and flight.
use super::*;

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
    assert!(handling(Surface::Oil, Tires::Road).grip < handling(Surface::Snow, Tires::Road).grip);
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
    drive(&t, &mut flat, &mut flat_motion);
    let i = hill.y as usize * WIDTH + hill.x as usize;
    t.terrain[i + 1] |= 3 << 4;
    drive(&t, &mut hill, &mut m);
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
fn handbrake_initiates_drift_and_skidding() {
    let (t, mut c, mut m) = straight(40.);
    let (mut normal_c, mut normal_m) = (c.clone(), m);
    m.keys = HANDBRAKE | RIGHT;
    normal_m.keys = GAS | RIGHT;
    for _ in 0..18 {
        drive(&t, &mut c, &mut m);
        drive(&t, &mut normal_c, &mut normal_m);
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
        drive(&t, &mut c, &mut m);
        ever_airborne |= c.airborne;
    }
    assert!(
        !ever_airborne,
        "mild 1-2m crest should not launch a dense car"
    );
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
fn fast_crest_launches_and_lands_without_air_steering() {
    let (mut t, mut c, mut m) = straight(44.);
    for row in t.terrain.chunks_mut(WIDTH) {
        for (i, tile) in row[35..51].iter_mut().enumerate() {
            *tile |= ((i / 2 + 1) as u8) << 4;
        }
    }
    for _ in 0..50 {
        drive(&t, &mut c, &mut m);
        if c.airborne {
            break;
        }
    }
    assert!(c.airborne);
    let launch = m.vx;
    m.keys = BRAKE | RIGHT;
    drive(&t, &mut c, &mut m);
    assert_eq!((m.vx, m.vy), (launch, 0.));
    let mut peak = c.z;
    for _ in 0..100 {
        drive(&t, &mut c, &mut m);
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
            drive(&t, &mut c, &mut m);
            highest = highest.max(c.z);
            if c.x > 70. {
                break;
            }
        }
        assert!(c.x > 70. && !c.on_bridge);
        assert_eq!(highest >= 3., turns == 0);
    }
}

/// Slip angle between where the car points and where it goes.
pub(super) fn slip(c: &Car, m: &Motion) -> f32 {
    let (s, co) = c.heading.sin_cos();
    (m.vy * co - m.vx * s).atan2(m.vx * co + m.vy * s)
}

/// Hold `keys` for `ticks` on an endless plain.
pub(super) fn hold(t: &Track, c: &mut Car, m: &mut Motion, keys: u8, ticks: u32) {
    m.keys = keys;
    for _ in 0..ticks {
        drive(t, c, m);
        (c.x, c.y) = (100., 100.);
    }
}

pub(super) fn moving(paint: Paint, speed: f32) -> (Track, Car, Motion) {
    let (t, mut c, mut m) = endless(paint);
    c.speed = speed;
    m.vx = speed;
    (t, c, m)
}

pub(super) const MODELS: [Model; 4] =
    [Model::Korolla, Model::Nauris, Model::Vipera, Model::Brawler];

pub(super) fn build(model: Model, spoiler: Spoiler, front_wing: FrontWing) -> Paint {
    Paint {
        spoiler,
        front_wing,
        ..Paint::basic(model, 0)
    }
}

#[test]
fn balanced_cars_take_full_lock_at_any_speed_and_braking_swings_the_tail() {
    for model in MODELS {
        for (spoiler, front_wing) in [
            (Spoiler::None, FrontWing::None),
            (Spoiler::GtWing, FrontWing::Canards),
            (Spoiler::Biplane, FrontWing::HighDownforce),
        ] {
            for speed in [25., 48., 70., 90., 120.] {
                let (t, mut c, mut m) = moving(build(model, spoiler, front_wing), speed);
                let name = format!("{model:?} {spoiler:?} {speed}");
                hold(&t, &mut c, &mut m, GAS | RIGHT, 60);
                assert!(c.heading > 0.6, "{name}: turned only {}", c.heading);
                assert!(slip(&c, &m).abs() < 0.2, "{name}: {}", slip(&c, &m));
                let (mut b, mut n) = (c.clone(), m);
                let (mut g, mut k) = (c.clone(), m);
                hold(&t, &mut b, &mut n, BRAKE | RIGHT, 12);
                hold(&t, &mut g, &mut k, GAS | RIGHT, 12);
                // Big wings keep the fastest cars planted, and slow ones have stopped already.
                if (40. ..80.).contains(&speed) {
                    assert!(
                        b.skidding && b.heading > g.heading,
                        "{name}: the tail stayed put"
                    );
                }
                // Letting go of the wheel straightens the car within half a second.
                hold(&t, &mut c, &mut m, GAS, 30);
                assert!(slip(&c, &m).abs() < 0.03 && m.yaw.abs() < 0.08, "{name}");
            }
        }
    }
}

/// Deepest slide and total rotation over `ticks` of held keys.
pub(super) fn sweep(paint: Paint, speed: f32, keys: u8, ticks: u32) -> (f32, f32, f32) {
    let (t, mut c, mut m) = moving(paint, speed);
    let (mut deepest, mut fastest) = (0f32, 0f32);
    for _ in 0..ticks {
        hold(&t, &mut c, &mut m, keys, 1);
        deepest = deepest.max(slip(&c, &m).abs());
        fastest = fastest.max(m.yaw.abs());
    }
    (deepest, c.heading, fastest)
}

#[test]
fn a_big_front_wing_alone_spins_the_car_at_speed_but_not_in_slow_bends() {
    for model in MODELS {
        let paint = build(model, Spoiler::None, FrontWing::HighDownforce);
        for speed in [60., 80., 110.] {
            let (angle, _, yaw) = sweep(paint, speed, GAS | RIGHT, 120);
            // Rear-drive cars go right round. Driven front wheels hold the Nauris sideways
            // until the wings overpower them too.
            let spun = match (model, speed) {
                (_, 110.) => 1.8,
                (Model::Nauris, _) => 1.1,
                (_, 80.) => 1.8,
                _ => 1.4,
            };
            assert!(angle > spun, "{model:?} at {speed} only slid {angle}");
            // The tail comes round once and heavily. It is no spinning top.
            assert!(yaw < 7., "{model:?} at {speed} span at {yaw} rad/s");
            // It still runs straight, so the driver can choose when to turn.
            assert!(sweep(paint, speed, GAS, 60).0 < 0.01);
        }
        let (angle, ..) = sweep(paint, 20., RIGHT, 60);
        assert!(angle < 0.5, "{model:?} spun in a slow bend: {angle}");
    }
}

#[test]
fn a_big_rear_wing_alone_barely_turns_at_speed() {
    for model in MODELS {
        let rear = build(model, Spoiler::Biplane, FrontWing::None);
        let both = build(model, Spoiler::Biplane, FrontWing::HighDownforce);
        let turned = |paint, speed| sweep(paint, speed, GAS | RIGHT, 60).1;
        assert!(turned(rear, 25.) > 1.2, "slow bends are still fine");
        assert!(turned(rear, 83.) < 0.4 * turned(both, 83.));
        let fast = turned(rear, 115.);
        assert!(fast < 0.12, "{model:?} still turned {fast} rad in a second");
        assert!(turned(both, 115.) > 1.2);
    }
}

#[test]
fn a_flick_and_the_handbrake_start_a_drift_that_power_holds_and_release_ends() {
    for model in MODELS {
        for speed in [40., 55., 75.] {
            let name = format!("{model:?} {speed}");
            let (t, mut c, mut m) = moving(Paint::basic(model, 0), speed);
            hold(&t, &mut c, &mut m, GAS | LEFT, 18);
            hold(&t, &mut c, &mut m, GAS | HANDBRAKE | RIGHT, 20);
            hold(&t, &mut c, &mut m, GAS | RIGHT, 20);
            let early = slip(&c, &m).abs();
            hold(&t, &mut c, &mut m, GAS | RIGHT, 60);
            let late = slip(&c, &m).abs();
            for angle in [early, late] {
                assert!((0.25..0.85).contains(&angle), "{name}: {angle}");
            }
            assert!(c.skidding && m.yaw > 0.8, "{name}: {}", m.yaw);
            assert!(c.speed > 0.7 * speed, "{name}: scrubbed to {}", c.speed);
            hold(&t, &mut c, &mut m, GAS, 40);
            assert!(slip(&c, &m).abs() < 0.08 && !c.skidding, "{name}: stuck");
        }
    }
}

#[test]
fn throwing_the_weight_across_brings_the_tail_out_further() {
    let swung = |flick: u32| {
        let (t, mut c, mut m) = moving(RED, 60.);
        hold(&t, &mut c, &mut m, GAS | LEFT, flick);
        // Measure from the moment the car starts to turn in.
        while m.yaw <= 0. {
            hold(&t, &mut c, &mut m, HANDBRAKE | RIGHT, 1);
        }
        let from = c.heading;
        hold(&t, &mut c, &mut m, HANDBRAKE | RIGHT, 12);
        c.heading - from
    };
    let (flicked, straight) = (swung(18), swung(0));
    assert!(flicked > 1.25 * straight, "{flicked} {straight}");
}

#[test]
fn a_crash_spin_lasts_and_counter_steering_catches_it_sooner() {
    let spin = |keys| {
        let (t, mut c, mut m) = moving(RED, 45.);
        m.yaw = 4.5;
        m.shake(4.5);
        hold(&t, &mut c, &mut m, keys, 15);
        let turned = c.heading;
        hold(&t, &mut c, &mut m, GAS, 120);
        assert!(m.yaw.abs() < 0.1 && !c.skidding, "never recovered");
        turned
    };
    let (free, caught) = (spin(GAS), spin(GAS | LEFT));
    assert!(free > 0.8, "the spin died after {free} rad");
    assert!(caught < 0.85 * free, "{caught} vs {free}");
}

#[test]
fn speed_keeps_building_for_a_long_time() {
    let run = |paint: Paint| {
        let (t, mut c, mut m) = endless(paint);
        let mut at = [f32::MAX; 3];
        let mut late = 0.;
        for tick in 1..=60 * HZ {
            hold(&t, &mut c, &mut m, GAS, 1);
            for (k, time) in at.iter_mut().enumerate() {
                if c.speed * 3.6 >= 100. * (k + 1) as f32 {
                    *time = time.min(tick as f32 / HZ as f32);
                }
            }
            if tick == 12 * HZ {
                late = c.speed;
            }
        }
        eprintln!("{:?}: {at:.1?} s, {:.0} km/h", paint.model, c.speed * 3.6);
        (at, late * 3.6, c.speed * 3.6)
    };
    let (at, late, top) = run(RED);
    assert!((0.7..1.2).contains(&at[0]), "{at:?}");
    assert!((1.8..2.8).contains(&at[1]), "{at:?}");
    assert!((4. ..5.5).contains(&at[2]), "{at:?}");
    assert!(
        (465. ..490.).contains(&top) && late < top - 1.,
        "{late} {top}"
    );
    let nauris = run(Paint::basic(Model::Nauris, 0));
    let vipera = run(Paint::basic(Model::Vipera, 0));
    let brawler = run(Paint::basic(Model::Brawler, 0));
    assert!(nauris.0[0] < at[0] && nauris.2 < top);
    assert!(vipera.2 > top && vipera.2 > brawler.2);
    assert!(brawler.0[1] < at[1] && brawler.2 < top);
    let tuned_for_speed = Tune {
        engine: TUNE_MAX,
        handling: 4,
        drift: 4,
    };
    let mut tuned = RED;
    tuned.tune = tuned_for_speed;
    let tuned = run(tuned);
    let mut quickest = Paint::basic(Model::Vipera, 0);
    quickest.tune = tuned_for_speed;
    assert!((515. ..535.).contains(&run(quickest).2));
    assert!(tuned.0[2] < at[2] - 0.3 && tuned.2 > top);
}

/// Distance from 60 m/s to a stop.
fn braking(tires: f32, fuel: f32) -> f32 {
    let (t, mut c, mut m) = moving(RED, 60.);
    (c.tires, c.fuel) = (tires, fuel);
    let mut far = 0.;
    while c.speed > 1. {
        hold(&t, &mut c, &mut m, BRAKE, 1);
        far += c.speed / HZ as f32;
    }
    far
}

/// Heading change over a second of full lock at 50 m/s.
fn turning(tires: f32, fuel: f32) -> f32 {
    let (t, mut c, mut m) = moving(RED, 50.);
    for _ in 0..HZ {
        (c.tires, c.fuel) = (tires, fuel);
        hold(&t, &mut c, &mut m, GAS | RIGHT, 1);
    }
    c.heading
}

fn launch(tires: f32, fuel: f32) -> f32 {
    let (t, mut c, mut m) = endless(RED);
    (c.tires, c.fuel) = (tires, fuel);
    hold(&t, &mut c, &mut m, GAS, 90);
    c.speed
}

#[test]
fn burning_fuel_only_ever_makes_the_car_quicker() {
    let pace = |fuel| {
        let (t, mut c, mut m) = moving(RED, 60.);
        c.fuel = fuel;
        hold(&t, &mut c, &mut m, GAS, 120);
        c.speed
    };
    for (more, less) in [(100., 75.), (75., 50.), (50., 25.), (25., 5.)] {
        assert!(launch(100., less) > launch(100., more));
        assert!(braking(100., less) < braking(100., more));
        assert!(turning(100., less) > turning(100., more));
        assert!(pace(less) > pace(more));
    }
    // An empty tank still crawls to the pits, even uphill on grass.
    let (mut t, mut c, mut m) = endless(RED);
    c.fuel = 0.;
    hold(&t, &mut c, &mut m, GAS, 40 * HZ);
    assert!((15. ..35.).contains(&c.speed), "{}", c.speed);
    for (i, tile) in t.terrain.iter_mut().enumerate() {
        let x = i % Layout::Grand.columns();
        *tile = Surface::Grass as u8 | ((x.saturating_sub(50) / 2).min(12) as u8) << 4;
    }
    let (_, mut c, mut m) = endless(RED);
    (c.x, c.y, c.fuel) = (90., 100., 0.);
    m.keys = GAS;
    for _ in 0..30 * HZ {
        drive(&t, &mut c, &mut m);
    }
    assert!(c.x > 160., "stuck on the hill at {}", c.x);
}

#[test]
fn worn_tires_lose_grip_everywhere() {
    for (fresh, worn) in [(100., 70.), (70., 40.), (40., 10.), (10., 0.)] {
        assert!(launch(worn, 50.) < launch(fresh, 50.));
        assert!(braking(worn, 50.) > braking(fresh, 50.));
        assert!(turning(worn, 50.) < turning(fresh, 50.));
    }
    assert!(turning(0., 50.) < 0.7 * turning(100., 50.));
    assert!(braking(0., 50.) > 1.5 * braking(100., 50.));
    // Sliding eats rubber, cruising hardly does.
    let used = |keys| {
        let (t, mut c, mut m) = moving(RED, 50.);
        hold(&t, &mut c, &mut m, keys, 60);
        100. - c.tires
    };
    assert!(used(GAS | RIGHT) > 2. * used(GAS));
    assert!(used(GAS | RIGHT | HANDBRAKE) > 1.4 * used(GAS | RIGHT));
}

#[test]
fn braking_and_cornering_share_the_same_tires() {
    let shed = |keys| {
        let (t, mut c, mut m) = moving(RED, 60.);
        // Settle into the corner first, then measure the brakes alone.
        hold(&t, &mut c, &mut m, keys & !BRAKE, 40);
        let v = c.speed;
        hold(&t, &mut c, &mut m, keys, 10);
        v - c.speed
    };
    // Cornering scrubs off speed by itself, so compare what the brakes add.
    assert!(shed(BRAKE) - shed(0) > 1.1 * (shed(BRAKE | RIGHT) - shed(RIGHT)));
    // And the car runs wider while it brakes than it would at the same speed off the brakes.
    let bend = |keys| {
        let (t, mut c, mut m) = moving(RED, 60.);
        hold(&t, &mut c, &mut m, RIGHT, 40);
        let before = m.vy.atan2(m.vx);
        hold(&t, &mut c, &mut m, keys, 6);
        m.vy.atan2(m.vx) - before
    };
    assert!(bend(BRAKE | RIGHT) < 0.95 * bend(RIGHT));
}

#[test]
fn speed_unloads_tires_on_a_crest_and_increases_grip_in_a_dip() {
    let retained_slip = |peak: u8, speed: f32| {
        let (mut t, mut c, mut m) = straight(speed);
        for row in t.terrain.chunks_mut(WIDTH) {
            for tile in &mut row[20..41] {
                *tile |= 2 << 4;
            }
            row[30] = Surface::Asphalt as u8 | (peak << 4);
        }
        c.z = road(&t, c.x, c.y, false);
        m.vy = 2.;
        drive(&t, &mut c, &mut m);
        m.vy
    };
    assert!(retained_slip(3, 40.) > retained_slip(2, 40.));
    assert!(retained_slip(2, 40.) > retained_slip(1, 40.));
    assert!(retained_slip(3, 40.) > retained_slip(3, 8.));
}

/// A flat asphalt plain with a car at rest, for tests that put it back after each step.
pub(super) fn endless(paint: Paint) -> (Track, Car, Motion) {
    let (mut t, mut c, m) = straight(0.);
    t.layout = Layout::Grand;
    t.terrain = vec![Surface::Asphalt as u8; t.layout.cells()];
    c.paint = paint;
    c.x = 100.;
    (t, c, m)
}
