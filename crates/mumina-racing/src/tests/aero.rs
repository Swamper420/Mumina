//! Wings, slipstream and turbulence.
use super::*;

const SPOILERS: [Spoiler; 7] = [
    Spoiler::None,
    Spoiler::Lip,
    Spoiler::LowDrag,
    Spoiler::Ducktail,
    Spoiler::GtWing,
    Spoiler::SwanNeck,
    Spoiler::Biplane,
];
const FRONTS: [FrontWing; 5] = [
    FrontWing::None,
    FrontWing::LowDrag,
    FrontWing::Splitter,
    FrontWing::Canards,
    FrontWing::HighDownforce,
];

fn wings(spoiler: Spoiler, front_wing: FrontWing) -> Paint {
    Paint {
        spoiler,
        front_wing,
        ..RED
    }
}

#[test]
fn every_wing_trades_speed_for_grip() {
    // Both lists run from least to most drag. More drag always has to buy more downforce.
    let builds = [
        SPOILERS.map(|s| wings(s, FrontWing::None)).to_vec(),
        FRONTS.map(|f| wings(Spoiler::None, f)).to_vec(),
    ];
    for pair in builds.iter().flat_map(|b| b.windows(2)) {
        let [a, b] = [pair[0], pair[1]].map(|p| crate::aero::package(&p));
        assert!(b.drag > a.drag && b.front + b.rear > a.front + a.rear);
        assert!(stats(pair[1]).top_speed < stats(pair[0]).top_speed);
    }
    let (bare, full) = (
        stats(wings(Spoiler::None, FrontWing::None)),
        stats(wings(Spoiler::Biplane, FrontWing::HighDownforce)),
    );
    assert!(full.cornering > bare.cornering * 1.15);
    assert!((0.8..0.93).contains(&(full.top_speed / bare.top_speed)));
    // Wings on one end only shift the balance: the nose washes out, or the tail gets light.
    assert!(stats(wings(Spoiler::Biplane, FrontWing::None)).balance < 0.25);
    assert!(stats(wings(Spoiler::None, FrontWing::HighDownforce)).balance > 0.7);
}

#[test]
fn garage_numbers_match_the_road() {
    for (model, tires) in [
        (Model::Korolla, Tires::Road),
        (Model::Nauris, Tires::Road),
        (Model::Vipera, Tires::Road),
        (Model::Brawler, Tires::Road),
        (Model::Vipera, Tires::OffRoad),
    ] {
        let paint = Paint {
            model,
            tires,
            ..wings(Spoiler::GtWing, FrontWing::Splitter)
        };
        let want = stats(paint);
        let (t, mut c, mut m) = driving::endless(paint);
        m.keys = GAS;
        let mut sprint = None;
        for tick in 1..=90 * HZ {
            (c.fuel, c.tires) = (50., 100.);
            drive(&t, &mut c, &mut m);
            c.x = 100.;
            if c.speed * 3.6 >= 100. {
                sprint.get_or_insert(tick as f32 / HZ as f32);
            }
        }
        assert!(
            (c.speed - want.top_speed).abs() < 1.,
            "{want:?} {}",
            c.speed
        );
        assert!((sprint.unwrap() - want.sprint).abs() < 0.15, "{want:?}");
    }
}

/// A leader at full speed with a follower `gap` metres behind and `aside` metres over.
fn pair(gap: f32, aside: f32) -> [Car; 2] {
    let (_, mut lead, _) = driving::endless(wings(Spoiler::Biplane, FrontWing::Canards));
    lead.speed = 70.;
    let mut c = lead.clone();
    c.id = 2;
    c.x -= gap;
    c.y += aside;
    [lead, c]
}

fn settled(mut cars: [Car; 2]) -> (f32, f32) {
    let t = driving::endless(RED).0;
    for _ in 0..90 {
        crate::aero::wakes(&t, &mut cars);
    }
    assert_eq!((cars[0].draft, cars[0].dirty_air), (0., 0.));
    (cars[1].draft, cars[1].dirty_air)
}

#[test]
fn wakes_trail_behind_fast_cars_only() {
    let t = driving::endless(RED).0;
    let (tow, dirt) = settled(pair(6., 0.));
    assert!(tow > 0.95 && dirt > 0.7, "{tow} {dirt}");
    let (far_tow, far_dirt) = settled(pair(30., 0.));
    assert!(far_tow > 0.2 && far_tow < tow && far_dirt == 0.);
    assert_eq!(settled(pair(50., 0.)), (0., 0.));
    // Pulling out loses the tow before the turbulence.
    let (tow, dirt) = settled(pair(10., 3.));
    assert!(tow == 0. && dirt > 0.1, "{tow} {dirt}");
    assert_eq!(settled(pair(10., 8.)), (0., 0.));
    // Bare bodywork leaves calmer air.
    let mut bare = pair(6., 0.);
    bare[0].paint = RED;
    assert!(settled(bare).1 < 0.7);
    for spoil in [
        (|c| c.speed = 10.) as fn(&mut Car),
        |c| c.airborne = true,
        |c| c.finished = Some(1),
        |c| c.sinking = 5,
        |c| c.service = 5,
        |c| c.z += 3.2,
        |c| c.heading += std::f32::consts::PI,
    ] {
        let mut cars = pair(8., 0.);
        spoil(&mut cars[0]);
        for _ in 0..90 {
            crate::aero::wakes(&t, &mut cars);
        }
        assert_eq!((cars[1].draft, cars[1].dirty_air), (0., 0.));
    }
    // A train adds up without passing full strength.
    let [a, b] = pair(8., 0.);
    let mut c = b.clone();
    c.x -= 8.;
    let mut train = [a, b, c];
    crate::aero::wakes(&t, &mut train);
    assert!(train[2].draft < 0.2, "wakes build up over a few ticks");
    for _ in 0..90 {
        crate::aero::wakes(&t, &mut train);
    }
    assert!(train[2].draft >= train[1].draft);
    assert!(train[2].draft <= 1. && train[2].dirty_air <= 1.);
}

#[test]
fn slipstream_adds_speed_and_turbulence_takes_cornering() {
    let run = |draft: f32, dirty: f32, keys: u8, paint: Paint| {
        let (t, mut c, mut m) = driving::endless(paint);
        (m.vx, c.speed) = (75., 75.);
        m.keys = keys;
        for _ in 0..2 * HZ {
            (c.draft, c.dirty_air) = (draft, dirty);
            drive(&t, &mut c, &mut m);
            (c.x, c.y) = (100., 100.);
        }
        c
    };
    let gain = run(1., 0., GAS, RED).speed - run(0., 0., GAS, RED).speed;
    assert!(gain > 1.5, "a tow gained only {gain} m/s");
    let loss = |paint| {
        run(0., 0., GAS | RIGHT, paint).heading / run(0., 1., GAS | RIGHT, paint).heading - 1.
    };
    let (winged, bare) = (
        loss(wings(Spoiler::Biplane, FrontWing::HighDownforce)),
        loss(RED),
    );
    assert!(winged > 0.08 && winged > 2. * bare, "{winged} {bare}");
}
