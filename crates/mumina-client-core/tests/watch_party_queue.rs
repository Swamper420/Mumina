//! End-to-end watch party queue test against a real `mumina-server` on loopback: "watch
//! together" queues behind a running clip, queued clips can be removed, skipping plays the next
//! clip for everyone, finishing the last clip ends the party, and the party volume is remembered.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use mumina_client_core::{
    ClientController, ClientSnapshot, ConnectRequest, ConnectResult, DEFAULT_WATCH_PARTY_VOLUME_PCT,
};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-party-queue-{tag}-{}", std::process::id()))
}

async fn connect(ctrl: &ClientController, port: u16, password: &str, fingerprint: &str) {
    let res = ctrl
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: Some(fingerprint.to_string()),
            save_bookmark: false,
            bookmark_label: None,
            remember_password: false,
        })
        .await
        .expect("connect");
    assert!(
        matches!(res, ConnectResult::Connected { .. }),
        "expected Connected, got {res:?}"
    );
}

async fn wait_for(
    ctrl: &ClientController,
    what: &str,
    mut pred: impl FnMut(&ClientSnapshot) -> bool,
) -> ClientSnapshot {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let snap = ctrl.snapshot().await;
        if pred(&snap) {
            return snap;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for {what}; parties: {:?}",
            snap.watch_parties
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test]
async fn watch_party_queue_end_to_end() {
    let password = "queue-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let dir_a = temp_dir("alice");
    let dir_b = temp_dir("bob");
    for d in [&srv_dir, &dir_a, &dir_b] {
        let _ = std::fs::remove_dir_all(d);
    }

    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");
    connect(&alice, port, password, &cert_fp).await;
    connect(&bob, port, password, &cert_fp).await;
    let channel = alice.snapshot().await.channels[0].id;
    for c in [&alice, &bob] {
        c.join_channel(Some(channel)).await.expect("join");
    }

    let mut clips = Vec::new();
    for name in ["one.webm", "two.webm", "three.webm"] {
        let meta = alice
            .upload_media_bytes(channel, name.into(), "video/webm".into(), vec![1; 2048])
            .await
            .expect("upload clip");
        clips.push(meta.media_id);
    }

    // The first "watch together" starts the party; later ones queue behind it.
    alice.watch_together(clips[0].clone()).await.expect("start");
    wait_for(&bob, "the party starts", |s| {
        s.watch_parties.iter().any(|p| p.media.media_id == clips[0])
    })
    .await;
    bob.watch_together(clips[1].clone())
        .await
        .expect("queue two");
    alice
        .watch_together(clips[2].clone())
        .await
        .expect("queue three");
    let snap = wait_for(&alice, "two queued clips", |s| {
        s.watch_parties.first().is_some_and(|p| p.queue.len() == 2)
    })
    .await;
    let party = &snap.watch_parties[0];
    assert_eq!(
        party.media.media_id, clips[0],
        "the running clip kept playing"
    );
    assert_eq!(party.queue[0].media.media_id, clips[1]);
    assert_eq!(party.queue[0].added_by_nickname, "Guest");

    // Anyone can remove a queued clip.
    alice
        .remove_from_watch_party_queue(party.queue[0].entry_id)
        .await
        .expect("remove");
    wait_for(&bob, "clip two removed", |s| {
        s.watch_parties
            .first()
            .is_some_and(|p| p.queue.len() == 1 && p.queue[0].media.media_id == clips[2])
    })
    .await;

    // Skipping plays the next clip for everyone, from the start.
    bob.skip_watch_party_clip().await.expect("skip");
    let snap = wait_for(&alice, "clip three plays", |s| {
        s.watch_parties
            .first()
            .is_some_and(|p| p.media.media_id == clips[2] && p.queue.is_empty())
    })
    .await;
    assert!(snap.watch_parties[0].playing);
    assert!(snap.watch_parties[0].position_ms < 2_000);

    // Finishing the last clip ends the party (the desktop panel closes with it).
    alice.skip_watch_party_clip().await.expect("finish");
    wait_for(&bob, "the party ends", |s| s.watch_parties.is_empty()).await;
    assert!(
        alice.skip_watch_party_clip().await.is_err(),
        "nothing to skip"
    );

    // Two simultaneous starts of the same file must produce two distinct plays.
    let (a, b) = tokio::join!(
        alice.watch_together(clips[0].clone()),
        bob.watch_together(clips[0].clone())
    );
    a.unwrap();
    b.unwrap();
    let repeated = wait_for(&alice, "both starts", |s| {
        s.watch_parties.first().is_some_and(|p| p.queue.len() == 1)
    })
    .await;
    let first = &repeated.watch_parties[0];
    let next = first.queue[0].entry_id;
    assert_ne!(first.entry_id, next);
    use mumina_protocol::WatchPartyQueueRequest as Q;
    for _ in 0..2 {
        alice
            .edit_party_queue(Q::Advance {
                entry_id: first.entry_id,
            })
            .await
            .unwrap();
    }
    wait_for(&alice, "second occurrence", |s| {
        s.watch_parties.first().is_some_and(|p| p.entry_id == next)
    })
    .await;
    alice
        .edit_party_queue(Q::Viewer {
            entry_id: next,
            ready: Some(true),
            duration_ms: Some(500),
        })
        .await
        .unwrap();
    wait_for(&alice, "server advances at duration", |s| {
        s.watch_parties.is_empty()
    })
    .await;
    // The party volume is remembered in the settings.
    assert_eq!(
        bob.settings().await.watch_party_volume_pct,
        DEFAULT_WATCH_PARTY_VOLUME_PCT
    );
    bob.set_watch_party_volume(65).await.expect("volume");
    drop(bob);
    let reopened = ClientController::open_in_dir(&dir_b).expect("reopen bob");
    assert_eq!(reopened.settings().await.watch_party_volume_pct, 65);

    let _ = shutdown_tx.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(5), server_handle).await;
    for d in [&srv_dir, &dir_a, &dir_b] {
        let _ = std::fs::remove_dir_all(d);
    }
}
