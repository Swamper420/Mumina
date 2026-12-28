//! End-to-end watch party queue test against a real `mumina-server` on loopback: "watch
//! together" queues behind a running clip, queued clips can be removed, skipping plays the next
//! clip for everyone, finishing the last clip ends the party, and the party volume is remembered.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use super::{connect, support::open_store};
use mumina_client_core::{ClientController, ClientSnapshot, DEFAULT_WATCH_PARTY_VOLUME_PCT};
use mumina_crypto::format_cert_fingerprint;
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-party-queue-{tag}-{}", std::process::id()))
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
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let dir_a = temp_dir("alice");
    let dir_b = temp_dir("bob");
    let dir_c = temp_dir("carol");
    for d in [&srv_dir, &dir_a, &dir_b, &dir_c] {
        let _ = std::fs::remove_dir_all(d);
    }

    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");
    connect(&alice, &store, port, "Alice", &cert_fp).await;
    connect(&bob, &store, port, "Bob", &cert_fp).await;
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
    // Wait for the server to commit Bob's queue entry before Alice sends hers over a
    // separate QUIC connection, otherwise the two frames can race on a busy runner.
    wait_for(&alice, "clip two queued", |s| {
        s.watch_parties.first().is_some_and(|p| p.queue.len() == 1)
    })
    .await;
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
    assert_eq!(party.queue[0].added_by_nickname, "Bob");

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
    // Race login against a party change. Either AuthOk or the subscriber queue
    // must contain the start, even for an observer outside the voice channel.
    let carol = ClientController::open_in_dir(&dir_c).unwrap();
    let (_, start) = tokio::join!(
        connect(&carol, &store, port, "Carol", &cert_fp),
        alice.watch_together(clips[0].clone())
    );
    start.unwrap();
    wait_for(&carol, "party at login", |s| !s.watch_parties.is_empty()).await;
    alice.join_channel(None).await.unwrap();
    bob.join_channel(None).await.unwrap();
    wait_for(&carol, "empty channel", |s| s.watch_parties.is_empty()).await;

    // Delete an occupied channel with a running party.
    let other = alice.snapshot().await.channels[1].id;
    alice.join_channel(Some(other)).await.unwrap();
    alice.watch_together(clips[0].clone()).await.unwrap();
    wait_for(&carol, "new party", |s| {
        s.watch_parties.iter().any(|p| p.channel_id == other)
    })
    .await;
    bob.delete_channel(other).await.unwrap();
    wait_for(&carol, "deleted channel", |s| {
        s.watch_parties.is_empty() && s.channels.iter().all(|c| c.id != other)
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
    for d in [&srv_dir, &dir_a, &dir_b, &dir_c] {
        let _ = std::fs::remove_dir_all(d);
    }
}
