use super::*;

const RED: Paint = Paint::basic(Model::Korolla, 0xe32928);

mod aero;
mod contact;
mod damage;
mod driving;
mod hills;
mod pits;
mod race;
mod rubber;
mod surveyed;
mod tuning;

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
fn built_in_circuits_line_their_bends_with_fans() {
    for t in CIRCUITS.iter().map(|build| build()) {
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
