//! Exercise the real race stream, including disconnection, without opening a display.
use mumina_client_core::{
    ClientController,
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
    let paint = Paint {
        model: Model::Nauris,
        rgb: 0xe30921,
    };
    let mut host = a.join_race(paint).await.unwrap();
    wait(&mut host, |v| v.state.cars.len() == 1).await;
    let mut guest = b
        .join_race(Paint {
            model: Model::Korolla,
            rgb: 0xffbb33,
        })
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
    guest.send(Request::Lobby).unwrap();
    wait(&mut guest, |v| v.state.phase == Phase::Lobby).await;
    drop(guest);
    a.disconnect().await;
    b.disconnect().await;
    stop.send(true).unwrap();
    server.await.unwrap().unwrap();
    let _ = tokio::fs::remove_dir_all(dir).await;
}
