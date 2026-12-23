//! The road surface wearing in.
use super::driving::{hold, moving};
use super::*;

/// An open plain where a car laps a straight line by being put back at the start.
struct Plain {
    r: Race,
}

impl Plain {
    fn new(ground: Surface, layout: Layout) -> Self {
        let mut r = practice();
        let mut t = pine_bay();
        t.layout = layout;
        t.terrain = vec![ground as u8; layout.cells()];
        t.objects.retain(|o| o.kind == Prop::Pit);
        t.start = Point { x: 60, y: 30 };
        t.direction = 0;
        r.track = Arc::new(t);
        r.state.phase = Phase::Racing;
        Self { r }
    }

    fn pass(&mut self, keys: u8) {
        let c = &mut self.r.state.cars[0];
        (c.x, c.y, c.heading, c.tires) = (30., 60., 0., 100.);
        self.r.motion[0] = Motion {
            vx: 40.,
            keys,
            ..Default::default()
        };
        for _ in 0..120 {
            self.r.step();
            if self.r.state.cars[0].x > 90. {
                break;
            }
        }
    }
}

#[test]
fn a_line_wears_in_over_a_few_laps_of_a_handful_of_cars() {
    for layout in [Layout::Classic, Layout::Grand] {
        for (ground, low, high) in [
            (Surface::Asphalt, 3, 8),
            (Surface::Dirt, 4, 10),
            (Surface::Grass, -15, -5),
            (Surface::Water, 0, 0),
        ] {
            if ground == Surface::Water {
                continue;
            }
            let mut p = Plain::new(ground, layout);
            let mut seen = Vec::new();
            for _ in 0..15 {
                p.pass(GAS);
                seen.push(p.r.state.cars[0].line_grip);
            }
            assert!(seen[0].abs() <= 2, "{layout:?} {ground:?}: {seen:?}");
            assert!(seen.windows(2).all(|w| w[1].abs() >= w[0].abs()));
            let last = seen[14];
            assert!(
                (low..=high).contains(&last),
                "{layout:?} {ground:?}: {seen:?}"
            );
            // Beside the line nothing happened.
            p.r.state.cars[0].y = 66.;
            p.r.step();
            assert_eq!(p.r.state.cars[0].line_grip, 0);
            for _ in 0..400 {
                p.pass(GAS);
            }
            let full = p.r.state.cars[0].line_grip;
            assert!(
                full == low.min(-high) || full == high || full == low,
                "{full}"
            );
        }
    }
}

#[test]
fn skid_marks_lay_far_more_than_rolling() {
    let worn = |keys| {
        let mut p = Plain::new(Surface::Asphalt, Layout::Grand);
        p.pass(keys);
        let t = p.r.track.clone();
        (30..80)
            .flat_map(|x| (50..90).map(move |y| (x as f32, y as f32)))
            .map(|(x, y)| p.r.rubber.worn(&t, x, y))
            .sum::<f32>()
    };
    assert!(worn(GAS | HANDBRAKE | RIGHT) > 2.5 * worn(GAS));
}

#[test]
fn rubber_helps_and_churned_grass_hurts() {
    let turned = |line: f32| {
        let (t, mut c, mut m) = moving(RED, 50.);
        m.line = line;
        hold(&t, &mut c, &mut m, GAS | RIGHT, HZ);
        c.heading
    };
    assert!(turned(0.08) > 1.03 * turned(0.));
    assert!(turned(-0.15) < 0.93 * turned(0.));
}

#[test]
fn every_race_starts_on_fresh_ground_and_replays_the_same() {
    let race = || {
        let mut p = Plain::new(Surface::Asphalt, Layout::Standard);
        for _ in 0..5 {
            p.pass(GAS | RIGHT);
        }
        p
    };
    let (mut a, b) = (race(), race());
    assert_eq!(a.r.rubber.cells_for_test(), b.r.rubber.cells_for_test());
    let (x, y) = (a.r.state.cars[0].x, b.r.state.cars[0].x);
    assert_eq!(x.to_bits(), y.to_bits());
    assert!(a.r.rubber.cells_for_test().iter().any(|w| *w > 0));
    a.r.apply(1, Request::Lobby).unwrap();
    a.r.state.phase = Phase::Racing;
    a.r.step();
    assert!(a.r.rubber.cells_for_test().iter().all(|w| *w == 0));
    let mut other = pine_bay();
    other.name = "Other".into();
    a.r.apply(1, Request::Lobby).unwrap();
    a.r.apply(1, Request::Circuit(other)).unwrap();
    a.r.state.phase = Phase::Racing;
    a.r.step();
    assert_eq!(a.r.rubber.cells_for_test().len(), Layout::Classic.cells());
}

#[test]
fn nothing_wears_under_flying_cars_and_bridges() {
    let mut p = Plain::new(Surface::Asphalt, Layout::Classic);
    for _ in 0..20 {
        p.pass(GAS);
    }
    let t = p.r.track.clone();
    let mut c = p.r.state.cars[0].clone();
    c.x = 60.;
    assert!(p.r.rubber.grip(&t, &c) > 0.02);
    let before = p.r.rubber.cells_for_test().to_vec();
    for lift in [(|c| c.airborne = true) as fn(&mut Car), |c| {
        c.on_bridge = true
    }] {
        let mut c = c.clone();
        lift(&mut c);
        assert_eq!(p.r.rubber.grip(&t, &c), 0.);
        p.r.rubber.lay(&t, &c, &Motion::default(), (59., 60.));
    }
    // Being craned back onto the road is not driving either.
    p.r.rubber.lay(&t, &c, &Motion::default(), (40., 60.));
    assert_eq!(before, p.r.rubber.cells_for_test());
}
