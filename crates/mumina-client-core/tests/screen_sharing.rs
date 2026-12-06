//! End-to-end Milestone 6 screensharing integration test:
//! - Real QUIC SFU `MuminaServer` + two headless `ClientController`s (Alice & Bob)
//! - Alice shares a `SyntheticScreenCapturer` over `StreamKind::VideoTrack`
//! - Bob discovers the share, subscribes to watch, receives a real JPEG keyframe + dirty-tile delta
//! - Verifies watcher count updates, stop-watching, and automatic cleanup on leaving voice channel.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use mumina_client_core::{
    ClientController, ConnectRequest, ConnectResult, SyntheticScreenCapturer, VideoCodec,
};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-screen-share-{tag}-{}", std::process::id()))
}

async fn wait_for_snapshot<F>(controller: &ClientController, timeout: Duration, mut pred: F)
where
    F: FnMut(&mumina_client_core::ClientSnapshot) -> bool,
{
    let deadline = Instant::now() + timeout;
    loop {
        let snap = controller.snapshot().await;
        if pred(&snap) {
            return;
        }
        assert!(
            Instant::now() < deadline,
            "timed out waiting for expected controller snapshot: {snap:?}"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

#[tokio::test]
async fn end_to_end_screen_share_sfu_keyframe_tiles_and_cleanup() {
    let password = "screen-share-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");

    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let port = server.local_addr().expect("local_addr").port();

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_dir("alice");
    let dir_b = temp_dir("bob");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let mut alice_settings = alice.settings().await;
    alice_settings.nickname = "Alice".to_string();
    alice_settings.screen_share_max_width = 320;
    alice_settings.screen_share_max_height = 180;
    alice_settings.screen_share_fps = 20;
    alice_settings.screen_share_jpeg_quality = 75;
    alice_settings.screen_share_tile_delta = true;
    alice
        .update_settings(alice_settings)
        .await
        .expect("update alice settings");

    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");
    let mut bob_settings = bob.settings().await;
    bob_settings.nickname = "Bob".to_string();
    bob.update_settings(bob_settings)
        .await
        .expect("update bob settings");

    let ConnectResult::Connected {
        snapshot: alice_snap,
    } = alice
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: Some(expected_fp.clone()),
            save_bookmark: false,
            bookmark_label: None,
        })
        .await
        .expect("alice connect")
    else {
        panic!("expected alice connected");
    };
    let alice_id = alice_snap.session_id.expect("alice session_id");

    let ConnectResult::Connected { .. } = bob
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: Some(expected_fp),
            save_bookmark: false,
            bookmark_label: None,
        })
        .await
        .expect("bob connect")
    else {
        panic!("expected bob connected");
    };

    // Alice joins Voice channel 1 (or first channel) and starts sharing a synthetic screen.
    let target_channel = alice_snap.channels[0].id;
    alice
        .join_channel(Some(target_channel))
        .await
        .expect("alice join channel");
    wait_for_snapshot(&alice, Duration::from_secs(3), |s| {
        s.current_channel_id == Some(target_channel)
    })
    .await;

    let capturer = Box::new(SyntheticScreenCapturer::new(320, 180, 20));
    let share_snap = alice
        .start_screen_share_with_capturer(capturer, Some("Alice Monitor".to_string()))
        .await
        .expect("alice start screen share");
    assert!(share_snap.local_screen_sharing.is_some());

    // Bob observes Alice's active screen share & peer.screen_sharing == true.
    wait_for_snapshot(&bob, Duration::from_secs(3), |s| {
        s.active_screen_shares
            .iter()
            .any(|sh| sh.session_id == alice_id && sh.source_name == "Alice Monitor")
            && s.peers
                .iter()
                .any(|p| p.session_id == alice_id && p.screen_sharing)
    })
    .await;

    // Subscribe to Bob's video frames BEFORE watching so we don't miss the first keyframe.
    let mut bob_video_rx = bob.subscribe_video_frames();
    bob.watch_screen_share(Some(alice_id))
        .await
        .expect("bob watch alice");

    // Verify Bob receives both a full JPEG keyframe AND at least one dirty-tile delta frame!
    let mut saw_keyframe = false;
    let mut saw_tile_delta = false;
    let frame_deadline = Instant::now() + Duration::from_secs(5);
    while (!saw_keyframe || !saw_tile_delta) && Instant::now() < frame_deadline {
        let remaining = frame_deadline.saturating_duration_since(Instant::now());
        match tokio::time::timeout(remaining, bob_video_rx.recv()).await {
            Ok(Ok(frame)) => {
                assert_eq!(frame.sender_session_id, alice_id);
                assert!(!frame.local_preview);
                assert_eq!(frame.width, 320);
                assert_eq!(frame.height, 180);
                match frame.codec {
                    VideoCodec::Jpeg => {
                        assert!(frame.is_keyframe);
                        let raw = BASE64_STANDARD
                            .decode(frame.data_base64.as_deref().expect("jpeg b64"))
                            .expect("valid base64");
                        assert_eq!(&raw[..2], &[0xFF, 0xD8]);
                        assert_eq!(&raw[raw.len() - 2..], &[0xFF, 0xD9]);
                        saw_keyframe = true;
                    }
                    VideoCodec::JpegTiles => {
                        assert!(!frame.tiles.is_empty());
                        for tile in &frame.tiles {
                            let raw = BASE64_STANDARD
                                .decode(&tile.data_base64)
                                .expect("valid tile base64");
                            assert_eq!(&raw[..2], &[0xFF, 0xD8]);
                            assert_eq!(&raw[raw.len() - 2..], &[0xFF, 0xD9]);
                        }
                        saw_tile_delta = true;
                    }
                }
            }
            Ok(Err(tokio::sync::broadcast::error::RecvError::Lagged(_))) => continue,
            Ok(Err(tokio::sync::broadcast::error::RecvError::Closed)) => {
                panic!("video channel closed unexpectedly");
            }
            Err(_) => break,
        }
    }
    assert!(saw_keyframe, "Bob did not receive a JPEG keyframe");
    assert!(
        saw_tile_delta,
        "Bob did not receive a JpegTiles dirty-tile delta frame"
    );

    // Watcher count should be 1 on Alice's view.
    wait_for_snapshot(&alice, Duration::from_secs(3), |s| {
        s.local_screen_sharing
            .as_ref()
            .is_some_and(|sh| sh.watcher_count == 1)
    })
    .await;

    // Bob stops watching -> watcher count returns to 0.
    bob.watch_screen_share(None)
        .await
        .expect("bob stop watching");
    wait_for_snapshot(&alice, Duration::from_secs(3), |s| {
        s.local_screen_sharing
            .as_ref()
            .is_some_and(|sh| sh.watcher_count == 0)
    })
    .await;

    // Leaving voice automatically stops Alice's screen share and notifies Bob.
    alice.join_channel(None).await.expect("alice leave voice");
    wait_for_snapshot(&bob, Duration::from_secs(3), |s| {
        s.active_screen_shares.is_empty()
            && s.peers
                .iter()
                .any(|p| p.session_id == alice_id && !p.screen_sharing)
    })
    .await;

    // Local preview + abrupt presenter disconnect cleanup.
    alice
        .join_channel(Some(target_channel))
        .await
        .expect("alice rejoin");
    wait_for_snapshot(&alice, Duration::from_secs(3), |s| {
        s.current_channel_id == Some(target_channel)
    })
    .await;

    let mut alice_video_rx = alice.subscribe_video_frames();
    alice
        .start_screen_share_with_capturer(
            Box::new(SyntheticScreenCapturer::new(256, 144, 15)),
            Some("Preview Monitor".to_string()),
        )
        .await
        .expect("alice restart share");
    alice.set_local_video_preview(true).await;

    let preview_frame = tokio::time::timeout(Duration::from_secs(3), alice_video_rx.recv())
        .await
        .expect("preview frame timeout")
        .expect("preview frame recv");
    assert!(preview_frame.local_preview);
    assert_eq!(preview_frame.sender_session_id, alice_id);

    wait_for_snapshot(&bob, Duration::from_secs(3), |s| {
        s.active_screen_shares
            .iter()
            .any(|sh| sh.session_id == alice_id)
    })
    .await;
    bob.watch_screen_share(Some(alice_id))
        .await
        .expect("bob watch before disconnect");

    // Abrupt disconnect by Alice must clear Bob's watching_session_id & active_screen_shares.
    alice.disconnect().await;
    wait_for_snapshot(&bob, Duration::from_secs(3), |s| {
        s.active_screen_shares.is_empty() && s.watching_session_id.is_none()
    })
    .await;

    bob.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = server_handle.await;
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
    let _ = std::fs::remove_dir_all(&srv_dir);
}
