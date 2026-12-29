//! End-to-end screensharing integration tests over a real QUIC SFU `MuminaServer`:
//! - JPEG fallback codec: keyframe + dirty-tile deltas, watcher counts, cleanup paths.
//! - H.264 (FFmpeg, hardware or software): two simultaneous presenters, one watcher pulling
//!   natively decoded pictures from both and another pulling encoded access units.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use super::support::{admin_request, invite_request, open_store};
use mumina_client_core::{
    ClientController, CodecPreference, ConnectRequest, ConnectResult, DecodedPixelFormat,
    SyntheticScreenCapturer, VideoCodec, VideoPull, VideoPullMode,
};
use mumina_crypto::format_cert_fingerprint;
use mumina_net::generate_self_signed_cert;
use mumina_protocol::{VideoFlags, VideoFrame, decode_jpeg_tiles};
use mumina_server::{MuminaServer, ServerConfig, ServerStore};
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

/// Pull encoded frames until `want` frames arrived or the deadline passes.
async fn pull_encoded(
    controller: &ClientController,
    presenter: u16,
    want: usize,
    timeout: Duration,
) -> Vec<VideoFrame> {
    let deadline = Instant::now() + timeout;
    let mut frames = Vec::new();
    while frames.len() < want && Instant::now() < deadline {
        match controller
            .pull_video(
                presenter,
                VideoPullMode::Encoded,
                0,
                Duration::from_millis(200),
            )
            .await
        {
            VideoPull::Encoded(batch) => frames.extend(batch),
            VideoPull::Empty => {}
            other => panic!("unexpected pull result: {other:?}"),
        }
    }
    frames
}

struct TestServer {
    addr: SocketAddr,
    store: ServerStore,
    fingerprint: String,
    shutdown_tx: watch::Sender<bool>,
    handle: tokio::task::JoinHandle<Result<(), mumina_server::ServerError>>,
    dir: PathBuf,
}

async fn start_server(tag: &str) -> TestServer {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let dir = temp_dir(&format!("{tag}-server"));
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = ServerConfig::default_with_data_dir(dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let addr = server.local_addr().expect("local_addr");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let handle = tokio::spawn(async move { server.run(shutdown_rx).await });
    TestServer {
        addr,
        store,
        fingerprint,
        shutdown_tx,
        handle,
        dir,
    }
}

async fn connect_client(
    server: &TestServer,
    tag: &str,
    username: &str,
    configure: impl FnOnce(&mut mumina_client_core::ClientSettings),
) -> (ClientController, u16, PathBuf) {
    let dir = temp_dir(tag);
    let _ = std::fs::remove_dir_all(&dir);
    let controller = ClientController::open_in_dir(&dir).expect("open controller");
    let mut settings = controller.settings().await;
    configure(&mut settings);
    controller
        .update_settings(settings)
        .await
        .expect("update settings");
    let ConnectResult::Connected { snapshot } = controller
        .connect(ConnectRequest {
            expected_fingerprint: Some(server.fingerprint.clone()),
            save_bookmark: false,
            bookmark_label: None,
            ..invite_request(&server.store, server.addr, username).await
        })
        .await
        .expect("connect")
    else {
        panic!("expected {username} connected");
    };
    let id = snapshot.session_id.expect("session id");
    (controller, id, dir)
}

#[tokio::test]
async fn end_to_end_jpeg_screen_share_keyframe_tiles_and_cleanup() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let addr = server.local_addr().expect("local_addr");

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_dir("alice");
    let dir_b = temp_dir("bob");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let mut alice_settings = alice.settings().await;
    alice_settings.screen_share_max_width = 320;
    alice_settings.screen_share_max_height = 180;
    alice_settings.screen_share_fps = 20;
    alice_settings.screen_share_jpeg_quality = 75;
    alice_settings.screen_share_tile_delta = true;
    alice_settings.screen_share_codec = CodecPreference::Jpeg;
    alice
        .update_settings(alice_settings)
        .await
        .expect("update alice settings");

    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");

    let ConnectResult::Connected {
        snapshot: alice_snap,
    } = alice
        .connect(ConnectRequest {
            expected_fingerprint: Some(expected_fp.clone()),
            save_bookmark: false,
            bookmark_label: None,
            ..invite_request(&store, addr, "Alice").await
        })
        .await
        .expect("alice connect")
    else {
        panic!("expected alice connected");
    };
    let alice_id = alice_snap.session_id.expect("alice session_id");

    let ConnectResult::Connected { .. } = bob
        .connect(ConnectRequest {
            expected_fingerprint: Some(expected_fp),
            save_bookmark: false,
            bookmark_label: None,
            ..invite_request(&store, addr, "Bob").await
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

    bob.watch_screen_share(alice_id, true)
        .await
        .expect("bob watch alice");

    // Bob receives a full JPEG keyframe first, then dirty-tile deltas.
    let frames = pull_encoded(&bob, alice_id, 4, Duration::from_secs(5)).await;
    assert!(frames.len() >= 2, "too few frames: {}", frames.len());
    assert_eq!(frames[0].codec, VideoCodec::Jpeg);
    assert!(frames[0].flags.contains(VideoFlags::KEYFRAME));
    assert_eq!(&frames[0].payload[..2], &[0xFF, 0xD8]);
    let mut saw_tile_delta = false;
    for frame in &frames {
        assert_eq!(frame.sender_id, alice_id);
        assert_eq!((frame.width, frame.height), (320, 180));
        if frame.codec == VideoCodec::JpegTiles {
            let tiles = decode_jpeg_tiles(frame.payload.clone(), frame.width, frame.height)
                .expect("valid tiles");
            assert!(!tiles.is_empty());
            for tile in tiles {
                assert_eq!(&tile.jpeg_payload[..2], &[0xFF, 0xD8]);
            }
            saw_tile_delta = true;
        }
    }
    assert!(
        saw_tile_delta,
        "Bob did not receive a JpegTiles dirty-tile delta frame"
    );
    assert!(
        bob.snapshot()
            .await
            .watching_session_ids
            .contains(&alice_id),
        "watch set not reflected in snapshot"
    );

    // Watcher count should be 1 on Alice's view.
    wait_for_snapshot(&alice, Duration::from_secs(3), |s| {
        s.local_screen_sharing
            .as_ref()
            .is_some_and(|sh| sh.watcher_count == 1)
    })
    .await;

    // Bob stops watching -> watcher count returns to 0.
    bob.watch_screen_share(alice_id, false)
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

    alice
        .start_screen_share_with_capturer(
            Box::new(SyntheticScreenCapturer::new(256, 144, 15)),
            Some("Preview Monitor".to_string()),
        )
        .await
        .expect("alice restart share");
    alice.set_local_video_preview(true).await;

    let preview = pull_encoded(&alice, alice_id, 1, Duration::from_secs(3)).await;
    assert!(!preview.is_empty(), "no local preview frame");
    assert_eq!(preview[0].sender_id, alice_id);
    assert!(preview[0].flags.contains(VideoFlags::KEYFRAME));

    wait_for_snapshot(&bob, Duration::from_secs(3), |s| {
        s.active_screen_shares
            .iter()
            .any(|sh| sh.session_id == alice_id)
    })
    .await;
    bob.watch_screen_share(alice_id, true)
        .await
        .expect("bob watch before disconnect");

    // Abrupt disconnect by Alice must clear Bob's watch set & active_screen_shares.
    alice.disconnect().await;
    wait_for_snapshot(&bob, Duration::from_secs(3), |s| {
        s.active_screen_shares.is_empty() && s.watching_session_ids.is_empty()
    })
    .await;
    assert!(matches!(
        bob.pull_video(
            alice_id,
            VideoPullMode::Encoded,
            0,
            Duration::from_millis(10)
        )
        .await,
        VideoPull::Gone
    ));

    bob.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = server_handle.await;
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
    let _ = std::fs::remove_dir_all(&srv_dir);
}

fn ffmpeg_available() -> bool {
    let status = mumina_video::codec_runtime_status();
    if !status.loaded {
        assert!(
            std::env::var("MUMINA_REQUIRE_FFMPEG").as_deref() != Ok("1"),
            "MUMINA_REQUIRE_FFMPEG=1 but FFmpeg failed to load: {:?}",
            status.error
        );
        eprintln!("skipping H.264 screen share test: {:?}", status.error);
    }
    status.loaded
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn h264_two_presenters_native_decode_and_encoded_watchers() {
    if !ffmpeg_available() {
        return;
    }
    let server = start_server("h264").await;
    let h264 = |s: &mut mumina_client_core::ClientSettings| {
        s.screen_share_codec = CodecPreference::H264;
        s.screen_share_max_width = 640;
        s.screen_share_max_height = 360;
        s.screen_share_fps = 30;
        s.screen_share_bitrate_kbps = 2_000;
    };
    let (alice, alice_id, dir_a) = connect_client(&server, "h264-alice", "Alice", h264).await;
    let (carol, carol_id, dir_c) = connect_client(&server, "h264-carol", "Carol", h264).await;
    let (bob, _bob_id, dir_b) = connect_client(&server, "h264-bob", "Bob", |_| {}).await;
    let (dave, _dave_id, dir_d) = connect_client(&server, "h264-dave", "Dave", |_| {}).await;

    let channel = alice.snapshot().await.channels[0].id;
    for c in [&alice, &carol] {
        c.join_channel(Some(channel)).await.expect("join");
        wait_for_snapshot(c, Duration::from_secs(3), |s| {
            s.current_channel_id == Some(channel)
        })
        .await;
    }

    let snap = alice
        .start_screen_share_with_capturer(
            Box::new(SyntheticScreenCapturer::new(640, 360, 30)),
            Some("Alice Game".to_string()),
        )
        .await
        .expect("alice share");
    let enc = snap.local_share_encoder.expect("encoder info");
    assert_eq!(
        enc.codec,
        VideoCodec::H264,
        "fallback: {:?}",
        enc.fallback_reason
    );
    eprintln!(
        "Alice encoder: {} (hardware={})",
        enc.encoder_name, enc.hardware
    );
    carol
        .start_screen_share_with_capturer(
            Box::new(SyntheticScreenCapturer::new(640, 360, 30)),
            Some("Carol Game".to_string()),
        )
        .await
        .expect("carol share");

    wait_for_snapshot(&bob, Duration::from_secs(3), |s| {
        s.active_screen_shares.len() == 2
            && s.active_screen_shares
                .iter()
                .all(|sh| sh.codec == VideoCodec::H264 && !sh.encoder_name.is_empty())
    })
    .await;

    // Bob watches BOTH presenters at once and pulls natively decoded I420 pictures.
    bob.watch_screen_share(alice_id, true)
        .await
        .expect("watch alice");
    bob.watch_screen_share(carol_id, true)
        .await
        .expect("watch carol");
    let mode = VideoPullMode::Decoded {
        format: DecodedPixelFormat::I420,
        max_width: 640,
        max_height: 360,
    };
    for presenter in [alice_id, carol_id] {
        let deadline = Instant::now() + Duration::from_secs(8);
        let mut after = 0u64;
        let mut pictures = 0;
        while pictures < 5 && Instant::now() < deadline {
            match bob
                .pull_video(presenter, mode, after, Duration::from_millis(300))
                .await
            {
                VideoPull::Decoded(frame) => {
                    assert!(frame.counter > after);
                    after = frame.counter;
                    assert_eq!((frame.picture.width, frame.picture.height), (640, 360));
                    assert_eq!(frame.picture.data.len(), 640 * 360 * 3 / 2);
                    let body = VideoPull::Decoded(frame).to_bytes();
                    assert_eq!(body[0], 2);
                    pictures += 1;
                }
                VideoPull::Empty | VideoPull::Encoded(_) => {}
                VideoPull::Gone => panic!("stream gone"),
            }
        }
        assert!(
            pictures >= 5,
            "presenter {presenter}: only {pictures} decoded pictures"
        );
    }

    // Dave pulls raw H.264 access units (the WebCodecs path): first must be a self-contained IDR.
    dave.watch_screen_share(alice_id, true)
        .await
        .expect("dave watch");
    let frames = pull_encoded(&dave, alice_id, 10, Duration::from_secs(5)).await;
    assert!(frames.len() >= 10, "dave got {} frames", frames.len());
    assert!(frames[0].flags.contains(VideoFlags::KEYFRAME));
    let codec_string = mumina_video::h264::avc_codec_string(&frames[0].payload);
    assert!(codec_string.is_some(), "keyframe lacks SPS");
    for pair in frames.windows(2) {
        assert_eq!(
            pair[1].seq,
            pair[0].seq.wrapping_add(1),
            "gap in delivered chain"
        );
    }

    wait_for_snapshot(&alice, Duration::from_secs(3), |s| {
        s.local_screen_sharing
            .as_ref()
            .is_some_and(|sh| sh.watcher_count == 2)
    })
    .await;
    let telemetry = bob.video_hub().telemetry();
    assert_eq!(telemetry.len(), 2);

    // Stopping one presenter leaves the other stream running.
    carol.stop_screen_share().await.expect("carol stop");
    wait_for_snapshot(&bob, Duration::from_secs(3), |s| {
        s.watching_session_ids == vec![alice_id] && s.active_screen_shares.len() == 1
    })
    .await;
    let more = pull_encoded(&dave, alice_id, 3, Duration::from_secs(3)).await;
    assert!(!more.is_empty(), "alice stream stalled after carol stopped");

    for c in [&alice, &carol, &bob, &dave] {
        c.disconnect().await;
    }
    let _ = server.shutdown_tx.send(true);
    let _ = server.handle.await;
    for d in [dir_a, dir_b, dir_c, dir_d, server.dir] {
        let _ = std::fs::remove_dir_all(d);
    }
}

#[tokio::test]
async fn an_admin_stops_a_share_and_the_next_one_still_runs() {
    let server = start_server("admin-stop").await;
    let jpeg = |s: &mut mumina_client_core::ClientSettings| {
        s.screen_share_codec = CodecPreference::Jpeg;
    };
    let (ann, ann_id, dir_a) = connect_client(&server, "admin-stop-ann", "Ann", jpeg).await;
    let dir_r = temp_dir("admin-stop-root");
    let _ = std::fs::remove_dir_all(&dir_r);
    let root = ClientController::open_in_dir(&dir_r).expect("open root");
    root.connect(ConnectRequest {
        expected_fingerprint: Some(server.fingerprint.clone()),
        ..admin_request(&server.store, server.addr, "Root").await
    })
    .await
    .expect("connect root");
    assert!(root.snapshot().await.can_manage_channels());
    let wait = Duration::from_secs(5);
    wait_for_snapshot(&ann, wait, |s| !s.can_manage_channels()).await;

    let channel = ann.snapshot().await.channels[0].id;
    ann.join_channel(Some(channel)).await.expect("join");
    wait_for_snapshot(&ann, wait, |s| s.current_channel_id == Some(channel)).await;
    let share = || {
        ann.start_screen_share_with_capturer(
            Box::new(SyntheticScreenCapturer::new(320, 180, 10)),
            Some("Ann's screen".to_string()),
        )
    };
    let shared = |s: &mumina_client_core::ClientSnapshot| {
        s.active_screen_shares
            .iter()
            .any(|share| share.session_id == ann_id)
    };
    share().await.expect("share");
    wait_for_snapshot(&root, wait, shared).await;
    wait_for_snapshot(&ann, wait, shared).await;
    root.stop_peer_screen_share(ann_id).await.expect("stop");
    wait_for_snapshot(&ann, wait, |s| {
        s.local_screen_sharing.is_none()
            && s.screen_share_error
                .as_ref()
                .is_some_and(|e| e.contains("admin"))
    })
    .await;
    wait_for_snapshot(&root, wait, |s| !shared(s)).await;

    // The answer to our own stop must not end the share that follows it at once.
    share().await.expect("share again");
    wait_for_snapshot(&ann, wait, shared).await;
    ann.stop_screen_share().await.expect("own stop");
    share().await.expect("a third time");
    wait_for_snapshot(&root, wait, shared).await;
    tokio::time::sleep(Duration::from_millis(300)).await;
    let now = ann.snapshot().await;
    assert!(now.local_screen_sharing.is_some(), "{now:?}");
    assert!(now.screen_share_error.is_none());

    for client in [&ann, &root] {
        client.disconnect().await;
    }
    let _ = server.shutdown_tx.send(true);
    let _ = server.handle.await;
    for dir in [dir_a, dir_r, server.dir] {
        let _ = std::fs::remove_dir_all(dir);
    }
}
