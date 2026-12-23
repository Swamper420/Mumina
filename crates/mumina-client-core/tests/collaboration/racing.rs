//! Exercise the real race stream, including disconnection, without opening a display.
use mumina_client_core::{
    ClientController, ControllerEvent,
    racing::{Draft, Driver, Tool, View, pine_bay},
};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::generate_self_signed_cert;
use mumina_protocol::racing::*;
use mumina_server::{MuminaServer, ServerConfig};
use std::time::Duration;
use tokio::sync::watch;

async fn wait(d: &mut Driver, test: impl Fn(&View) -> bool) -> View {
    tokio::time::timeout(Duration::from_secs(6), async {
        loop {
            if let Some(view) = d.poll().unwrap()
                && test(&view)
            {
                return view;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
    })
    .await
    .expect("race update")
}

#[tokio::test]
async fn non_host_builds_and_shares_track_then_drives_and_inherits_grid() {
    let dir = std::env::temp_dir().join(format!("mumina-race-test-{}", std::process::id()));
    let pw = tokio::task::spawn_blocking(|| hash_password("race"))
        .await
        .unwrap()
        .unwrap();
    let mut config = ServerConfig::default_with_data_dir(dir.join("server"), pw);
    config.listen_addr = "127.0.0.1:0".parse().unwrap();
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).unwrap();
    let fp = format_cert_fingerprint(&cert.fingerprint_sha256);
    let server = MuminaServer::bind(config, cert.cert_der, cert.key_pkcs8_der).unwrap();
    let port = server.local_addr().unwrap().port();
    let (stop, rx) = watch::channel(false);
    let server = tokio::spawn(server.run(rx));
    let a = ClientController::open_in_dir(&dir.join("a")).unwrap();
    let b = ClientController::open_in_dir(&dir.join("b")).unwrap();
    super::connect(&a, port, "race", &fp).await;
    super::connect(&b, port, "race", &fp).await;
    // The circuit library is independent of taking a slot on the grid.
    let mut grand = mumina_client_core::racing::coast_run();
    grand.name = "Long Coast".into();
    let mut bad = grand.clone();
    bad.objects[0].turns = ROTATIONS;
    assert!(a.server_tracks(TrackRequest::Save(bad)).await.is_err());
    a.server_tracks(TrackRequest::Save(grand.clone()))
        .await
        .unwrap();
    let saved = b
        .server_tracks(TrackRequest::Load(grand.name.clone()))
        .await
        .unwrap();
    assert!(matches!(saved,TrackResponse::Loaded(t) if t==grand));
    a.server_tracks(TrackRequest::Remove(grand.name))
        .await
        .unwrap();
    let paint = Paint::basic(Model::Nauris, 0xe30921);
    let mut host = a.join_race(paint).await.unwrap();
    wait(&mut host, |v| v.state.cars.len() == 1).await;
    let mut guest = b
        .join_race(Paint::basic(Model::Korolla, 0xffbb33))
        .await
        .unwrap();
    let v = wait(&mut guest, |v| v.state.cars.len() == 2).await;
    assert_eq!(v.state.cars[0].paint, paint);
    assert_eq!(v.state.cars[1].id, guest.id);

    let mut d = Draft::new(pine_bay());
    d.track.name = "Ski slope".into();
    let q = Point { x: 25, y: 55 };
    d.stroke(q, Tool::Paint(Surface::Snow), 7, true).unwrap();
    d.stroke(Point { x: 25, y: 72 }, Tool::Paint(Surface::Snow), 7, false)
        .unwrap();
    d.stroke(q, Tool::Raise, 5, true).unwrap();
    d.undo();
    assert_eq!(d.track.terrain[64 * WIDTH + 25] & 15, Surface::Snow as u8);
    d.track
        .objects
        .retain(|o| o.at.x.abs_diff(96) > 8 || o.at.y.abs_diff(27) > 20);
    d.stroke(
        Point { x: 96, y: 27 },
        Tool::Place(Prop::Bridge, 1),
        1,
        true,
    )
    .unwrap();
    let gates = d.track.gates.len();
    d.stroke(Point { x: 49, y: 67 }, Tool::Gate, 1, true)
        .unwrap();
    d.release(Point { x: 58, y: 73 }, Tool::Gate).unwrap();
    assert_eq!(d.track.gates.len(), gates + 1);
    b.save_track(d.track.clone()).await.unwrap();
    assert_eq!(b.saved_tracks().await.unwrap(), vec![d.track.clone()]);
    let catalog = b
        .server_tracks(TrackRequest::Save(d.track.clone()))
        .await
        .unwrap();
    assert!(matches!(catalog,TrackResponse::Catalog(v) if v[0].mine));
    assert!(
        a.server_tracks(TrackRequest::Save(d.track.clone()))
            .await
            .is_err()
    );
    let TrackResponse::Loaded(shared) = a
        .server_tracks(TrackRequest::Load(d.track.name.clone()))
        .await
        .unwrap()
    else {
        panic!("missing server circuit");
    };
    assert_eq!(shared, d.track);
    guest.send(Request::Circuit(shared)).unwrap();
    let view = wait(&mut host, |v| v.track.name == "Ski slope").await;
    assert_eq!(*view.track, d.track);
    // Fill the rest of the real grid serially. Only the server tick runs concurrently.
    let mut field = Vec::new();
    for slot in 3..=MAX_DRIVERS {
        let ctrl = ClientController::open_in_dir(&dir.join(slot.to_string())).unwrap();
        super::connect(&ctrl, port, "race", &fp).await;
        let mut driver = ctrl.join_race(paint).await.unwrap();
        let own = driver.id;
        let joined = wait(&mut driver, |v| v.state.cars.len() == slot).await;
        assert_eq!(joined.state.cars[slot - 1].id, own);
        assert_eq!(*joined.track, d.track);
        field.push((ctrl, driver));
    }
    host.send(Request::Start).unwrap();
    wait(&mut guest, |v| matches!(v.state.phase, Phase::Countdown(_))).await;
    guest.send(Request::Input(GAS)).unwrap();
    let v = wait(&mut host, |v| v.state.cars[1].speed > 5.).await;
    assert_eq!(v.state.cars[0].speed, 0.);
    for (_, driver) in &mut field {
        let view = wait(driver, |v| v.state.cars[1].speed > 5.).await;
        assert_eq!(view.state.phase, Phase::Racing);
        assert_eq!(view.state.cars.len(), MAX_DRIVERS);
    }
    for (ctrl, driver) in field {
        drop(driver);
        ctrl.disconnect_silent().await;
    }
    drop(host);
    wait(&mut guest, |v| v.state.cars.len() == 1).await;

    // Restart on a circuit whose crew waits right on the grid, and work through the stop
    // with separate presses over the network.
    guest.send(Request::Input(0)).unwrap();
    guest.send(Request::Lobby).unwrap();
    wait(&mut guest, |v| v.state.phase == Phase::Lobby).await;
    let mut pits = pine_bay();
    let (x, y, _) = mumina_client_core::racing::grid(&pits, 0);
    pits.objects.push(Object {
        at: Point {
            x: x as u16,
            y: y as u16,
        },
        kind: Prop::Pit,
        turns: 0,
    });
    guest.send(Request::Circuit(pits)).unwrap();
    guest.send(Request::Start).unwrap();
    let v = wait(&mut guest, |v| v.state.cars[0].pit.is_some()).await;
    for key in v.state.cars[0].pit.unwrap().keys {
        while guest.send(Request::Input(key)).is_err() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
        while guest.send(Request::Input(0)).is_err() {
            tokio::time::sleep(Duration::from_millis(5)).await;
        }
    }
    let v = wait(&mut guest, |v| v.state.cars[0].pit.is_none()).await;
    assert_eq!(v.state.cars[0].service, 0);
    guest.send(Request::Lobby).unwrap();
    wait(&mut guest, |v| v.state.phase == Phase::Lobby).await;
    drop(guest);
    a.disconnect().await;
    b.disconnect().await;
    stop.send(true).unwrap();
    server.await.unwrap().unwrap();
    let _ = tokio::fs::remove_dir_all(dir).await;
}

#[tokio::test]
async fn multi_room_lobbies_ready_laps_kick_and_saved_garage() {
    let dir = std::env::temp_dir().join(format!("mumina-lobby-test-{}", std::process::id()));
    let pw = tokio::task::spawn_blocking(|| hash_password("race"))
        .await
        .unwrap()
        .unwrap();
    let mut config = ServerConfig::default_with_data_dir(dir.join("server"), pw);
    config.listen_addr = "127.0.0.1:0".parse().unwrap();
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).unwrap();
    let fp = format_cert_fingerprint(&cert.fingerprint_sha256);
    let server = MuminaServer::bind(config, cert.cert_der, cert.key_pkcs8_der).unwrap();
    let port = server.local_addr().unwrap().port();
    let (stop, rx) = watch::channel(false);
    let server = tokio::spawn(server.run(rx));
    let a = ClientController::open_in_dir(&dir.join("a")).unwrap();
    let b = ClientController::open_in_dir(&dir.join("b")).unwrap();
    super::connect(&a, port, "race", &fp).await;
    super::connect(&b, port, "race", &fp).await;

    let custom_car = SavedCar {
        name: "Drift King".into(),
        paint: Paint {
            model: Model::Brawler,
            rgb: 0x2299ff,
            accent: 0xffd92e,
            livery: Livery::TwinStripe,
            spoiler: Spoiler::GtWing,
            front_wing: FrontWing::Splitter,
            wheel_rgb: 0xe3e9ee,
            number: 42,
            tires: Tires::OffRoad,
            tune: Tune {
                engine: 4,
                handling: 3,
                drift: 5,
            },
        },
    };
    a.save_car(custom_car.clone()).await.unwrap();
    assert_eq!(a.saved_cars().await.unwrap(), vec![custom_car.clone()]);

    let mut host = a
        .create_race_lobby("Friday Drift".into(), custom_car.paint)
        .await
        .unwrap();
    wait(&mut host, |v| v.state.cars.len() == 1).await;

    let rooms = b.list_race_lobbies().await.unwrap();
    assert_eq!(rooms.len(), 1);
    assert_eq!(rooms[0].name, "Friday Drift");
    assert_eq!(rooms[0].drivers, 1);

    let mut guest = b
        .join_race_lobby(rooms[0].id, Paint::basic(Model::Vipera, 0xf54232))
        .await
        .unwrap();
    wait(&mut guest, |v| v.state.cars.len() == 2).await;

    guest.send(Request::Ready(true)).unwrap();
    wait(&mut host, |v| v.state.cars[1].ready).await;

    host.send(Request::Laps(6)).unwrap();
    wait(&mut guest, |v| v.track.laps == 6 && !v.state.cars[1].ready).await;

    let guest_id = guest.id;
    host.send(Request::Kick(guest_id)).unwrap();
    wait(&mut host, |v| v.state.cars.len() == 1).await;

    // Kicked guest receives an error.
    let kicked = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            match guest.poll() {
                Err(_) => return true,
                Ok(_) => tokio::time::sleep(Duration::from_millis(10)).await,
            }
        }
    })
    .await
    .unwrap();
    assert!(kicked);

    drop(host);
    // Empty lobby is cleaned up.
    tokio::time::sleep(Duration::from_millis(50)).await;
    assert!(a.list_race_lobbies().await.unwrap().is_empty());

    a.delete_car("Drift King".into()).await.unwrap();
    assert!(a.saved_cars().await.unwrap().is_empty());

    a.disconnect().await;
    b.disconnect().await;
    stop.send(true).unwrap();
    server.await.unwrap().unwrap();
    let _ = tokio::fs::remove_dir_all(dir).await;
}

/// A huge circuit with hills goes from the editor to a file, the server library, a lobby and a
/// race, and comes out whole.
#[tokio::test]
async fn huge_circuit_is_saved_shared_and_raced() {
    let dir = std::env::temp_dir().join(format!("mumina-huge-test-{}", std::process::id()));
    let pw = tokio::task::spawn_blocking(|| hash_password("race"))
        .await
        .unwrap()
        .unwrap();
    let mut config = ServerConfig::default_with_data_dir(dir.join("server"), pw);
    config.listen_addr = "127.0.0.1:0".parse().unwrap();
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).unwrap();
    let fp = format_cert_fingerprint(&cert.fingerprint_sha256);
    let server = MuminaServer::bind(config, cert.cert_der, cert.key_pkcs8_der).unwrap();
    let port = server.local_addr().unwrap().port();
    let (stop, rx) = watch::channel(false);
    let server = tokio::spawn(server.run(rx));
    let a = ClientController::open_in_dir(&dir.join("a")).unwrap();
    let b = ClientController::open_in_dir(&dir.join("b")).unwrap();
    super::connect(&a, port, "race", &fp).await;
    super::connect(&b, port, "race", &fp).await;

    let mut d = Draft::new(pine_bay());
    d.clear(Layout::Huge);
    d.track.name = "Fell Ring".into();
    let at = |x, y| Point { x, y };
    let mut drag = |tool, radius, from, to| {
        d.stroke(from, tool, radius, true).unwrap();
        d.stroke(to, tool, radius, false).unwrap();
        d.release(to, tool).unwrap();
    };
    drag(Tool::RaiseHill(40), 300, at(700, 700), at(2300, 900));
    drag(Tool::Raise, 80, at(400, 1300), at(500, 1300));
    let road = Tool::Paint(Surface::Asphalt);
    for (from, to) in [
        (at(300, 300), at(2700, 300)),
        (at(2700, 300), at(2700, 1300)),
        (at(2700, 1300), at(300, 1300)),
        (at(300, 1300), at(300, 300)),
    ] {
        drag(road, 10, from, to);
    }
    drag(Tool::Start(0), 1, at(1500, 300), at(1500, 300));
    for (x, y) in [(2700, 800), (1500, 1300), (300, 800)] {
        drag(Tool::Gate, 1, at(x, y), at(x, y));
    }
    drag(Tool::Place(Prop::Pit, 0), 1, at(1600, 340), at(1600, 340));
    let track = d.track;
    assert_eq!(
        mumina_client_core::racing::problems(&track),
        Vec::<&str>::new()
    );
    assert!(track.terrain.len() > mumina_protocol::MAX_FRAME_BYTES);

    a.save_track(track.clone()).await.unwrap();
    assert_eq!(a.saved_tracks().await.unwrap(), vec![track.clone()]);
    a.server_tracks(TrackRequest::Save(track.clone()))
        .await
        .unwrap();
    let loaded = b
        .server_tracks(TrackRequest::Load(track.name.clone()))
        .await
        .unwrap();
    assert!(matches!(loaded, TrackResponse::Loaded(t) if t == track));

    let paint = Paint::basic(Model::Nauris, 0xe30921);
    let mut host = a.join_race(paint).await.unwrap();
    wait(&mut host, |v| v.state.cars.len() == 1).await;
    let mut guest = b.join_race(paint).await.unwrap();
    wait(&mut guest, |v| v.state.cars.len() == 2).await;
    host.send(Request::Circuit(track.clone())).unwrap();
    let v = wait(&mut guest, |v| v.track.layout == Layout::Huge).await;
    assert_eq!(*v.track, track);

    // Noise in every cell doesn't fit a frame. It is refused here, and the race goes on.
    let mut noise = track.clone();
    for (i, cell) in noise.terrain.iter_mut().enumerate() {
        *cell ^= (i as u8 & 1) << 4;
    }
    assert!(a.save_track(noise.clone()).await.is_err());
    assert!(
        a.server_tracks(TrackRequest::Save(noise.clone()))
            .await
            .is_err()
    );
    assert!(host.send(Request::Circuit(noise)).is_err());

    host.send(Request::Start).unwrap();
    wait(&mut guest, |v| v.state.phase == Phase::Racing).await;
    guest.send(Request::Input(GAS)).unwrap();
    let v = wait(&mut host, |v| v.state.cars[1].speed > 5.).await;
    assert_eq!(v.track.layout, Layout::Huge);
    drop((host, guest));
    a.disconnect().await;
    b.disconnect().await;
    stop.send(true).unwrap();
    server.await.unwrap().unwrap();
    let _ = tokio::fs::remove_dir_all(dir).await;
}

/// Rooms as the last event had them, and every room announced as new so far.
#[derive(Default)]
struct Heard {
    rooms: Vec<LobbySummary>,
    opened: Vec<String>,
}

async fn listen(
    events: &mut tokio::sync::broadcast::Receiver<ControllerEvent>,
    heard: &mut Heard,
    until: impl Fn(&[LobbySummary]) -> bool,
) {
    let wait = async {
        loop {
            if let ControllerEvent::RaceRooms { rooms, opened } = events.recv().await.unwrap() {
                heard.opened.extend(opened.into_iter().map(|r| r.name));
                heard.rooms = rooms;
                if until(&heard.rooms) {
                    return;
                }
            }
        }
    };
    tokio::time::timeout(Duration::from_secs(6), wait)
        .await
        .expect("a room list");
}

#[tokio::test]
async fn everybody_hears_of_race_rooms_others_open() {
    let dir = std::env::temp_dir().join(format!("mumina-rooms-test-{}", std::process::id()));
    let pw = tokio::task::spawn_blocking(|| hash_password("race"))
        .await
        .unwrap()
        .unwrap();
    let mut config = ServerConfig::default_with_data_dir(dir.join("server"), pw);
    config.listen_addr = "127.0.0.1:0".parse().unwrap();
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).unwrap();
    let fp = format_cert_fingerprint(&cert.fingerprint_sha256);
    let server = MuminaServer::bind(config, cert.cert_der, cert.key_pkcs8_der).unwrap();
    let port = server.local_addr().unwrap().port();
    let (stop, rx) = watch::channel(false);
    let server = tokio::spawn(server.run(rx));
    let [a, b, late] =
        ["a", "b", "late"].map(|n| ClientController::open_in_dir(&dir.join(n)).unwrap());
    let (mut a_events, mut b_events) = (a.subscribe_events(), b.subscribe_events());
    let (mut a_heard, mut b_heard) = (Heard::default(), Heard::default());
    super::connect(&a, port, "race", &fp).await;
    super::connect(&b, port, "race", &fp).await;
    listen(&mut a_events, &mut a_heard, <[_]>::is_empty).await;
    listen(&mut b_events, &mut b_heard, <[_]>::is_empty).await;

    let paint = Paint::basic(Model::Nauris, 0xe30921);
    let mut host = a
        .create_race_lobby("Friday cup".into(), paint)
        .await
        .unwrap();
    listen(&mut b_events, &mut b_heard, |r| r.len() == 1).await;
    listen(&mut a_events, &mut a_heard, |r| r.len() == 1).await;
    let room = b_heard.rooms[0].clone();
    assert_eq!((room.host_id, room.drivers), (host.id, 1));
    assert_eq!(b_heard.opened, ["Friday cup"]);
    assert!(a_heard.opened.is_empty(), "my own room is no news");

    // Somebody who connects now finds the room, but it isn't announced.
    let (mut late_events, mut late_heard) = (late.subscribe_events(), Heard::default());
    super::connect(&late, port, "race", &fp).await;
    listen(&mut late_events, &mut late_heard, |r| r.len() == 1).await;
    assert!(late_heard.opened.is_empty());

    // Drivers and phases show up; the ticks of a running race don't.
    let mut guest = b.join_race_lobby(room.id, paint).await.unwrap();
    listen(&mut a_events, &mut a_heard, |r| r[0].drivers == 2).await;
    host.send(Request::Ready(true)).unwrap();
    guest.send(Request::Ready(true)).unwrap();
    host.send(Request::Start).unwrap();
    listen(&mut a_events, &mut a_heard, |r| r[0].phase != Phase::Lobby).await;
    let mut lists = 0;
    let quiet = tokio::time::timeout(Duration::from_millis(1_200), async {
        while let Ok(event) = a_events.recv().await {
            lists += u32::from(matches!(event, ControllerEvent::RaceRooms { .. }));
        }
    });
    assert!(quiet.await.is_err());
    assert!(lists <= 1, "{lists} lists in a second of racing");

    drop(guest);
    drop(host);
    listen(&mut b_events, &mut b_heard, <[_]>::is_empty).await;
    let _next = b.create_race_lobby("Rematch".into(), paint).await.unwrap();
    listen(&mut late_events, &mut late_heard, |r| {
        r.first().is_some_and(|r| r.name == "Rematch")
    })
    .await;
    assert_eq!(late_heard.opened, ["Rematch"]);

    for ctrl in [&a, &b, &late] {
        ctrl.disconnect().await;
    }
    stop.send(true).unwrap();
    let _ = server.await;
    let _ = std::fs::remove_dir_all(dir);
}
