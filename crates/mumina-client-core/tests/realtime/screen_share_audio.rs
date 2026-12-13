//! Screen-share sound end to end over a real `MuminaServer`: the presenter interleaves stereo
//! Opus packets with the picture on one track, the server relays them without keyframe gating,
//! and a watcher decodes them on its own playback thread. Sound never reaches the video pull.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::{Duration, Instant};

use mumina_audio::share_audio::SyntheticShareAudio;
use mumina_client_core::{
    ClientController, ClientSnapshot, CodecPreference, ConnectRequest, ConnectResult,
    SyntheticScreenCapturer, VideoCodec, VideoPull, VideoPullMode,
};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-share-audio-{tag}-{}", std::process::id()))
}

async fn wait_for(
    controller: &ClientController,
    what: &str,
    mut pred: impl FnMut(&ClientSnapshot) -> bool,
) {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let snap = controller.snapshot().await;
        if pred(&snap) {
            return;
        }
        assert!(Instant::now() < deadline, "timed out waiting for {what}");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

async fn connect(
    port: u16,
    fingerprint: &str,
    password: &str,
    tag: &str,
) -> (ClientController, u16, PathBuf) {
    let dir = temp_dir(tag);
    let _ = std::fs::remove_dir_all(&dir);
    let controller = ClientController::open_in_dir(&dir).expect("open controller");
    let mut settings = controller.settings().await;
    settings.nickname = tag.to_string();
    // The JPEG codec needs no FFmpeg, so this test runs everywhere.
    settings.screen_share_codec = CodecPreference::Jpeg;
    settings.screen_share_max_width = 320;
    settings.screen_share_max_height = 180;
    controller
        .update_settings(settings)
        .await
        .expect("settings");
    let ConnectResult::Connected { snapshot } = controller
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
        .expect("connect")
    else {
        panic!("{tag} did not connect");
    };
    (controller, snapshot.session_id.expect("session id"), dir)
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn watcher_receives_and_decodes_shared_sound() {
    let password = "share-audio-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let server_dir = temp_dir("server");
    let _ = std::fs::remove_dir_all(&server_dir);
    let mut cfg = ServerConfig::default_with_data_dir(server_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind");
    let port = server.local_addr().expect("addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_task = tokio::spawn(async move { server.run(shutdown_rx).await });

    let (alice, alice_id, dir_a) = connect(port, &fingerprint, password, "alice").await;
    let (bob, _bob_id, dir_b) = connect(port, &fingerprint, password, "bob").await;
    let channel = alice.snapshot().await.channels[0].id;
    alice.join_channel(Some(channel)).await.expect("join");
    wait_for(&alice, "alice in channel", |s| {
        s.current_channel_id == Some(channel)
    })
    .await;

    alice
        .start_screen_share_with_audio(
            Box::new(SyntheticScreenCapturer::new(320, 180, 15)),
            Box::new(SyntheticShareAudio::new()),
            Some("Alice Game".to_string()),
        )
        .await
        .expect("start share with sound");
    wait_for(&bob, "share announced with sound", |s| {
        s.active_screen_shares
            .iter()
            .any(|sh| sh.session_id == alice_id && sh.has_audio)
    })
    .await;

    bob.set_screen_share_volume(alice_id, 250, false).await;
    assert_eq!(bob.screen_share_volume(alice_id), (200, false));
    bob.watch_screen_share(alice_id, true).await.expect("watch");

    // Pictures keep flowing and never include sound packets.
    let deadline = Instant::now() + Duration::from_secs(5);
    let mut pictures = 0;
    while pictures < 5 && Instant::now() < deadline {
        if let VideoPull::Encoded(frames) = bob
            .pull_video(
                alice_id,
                VideoPullMode::Encoded,
                0,
                Duration::from_millis(200),
            )
            .await
        {
            assert!(frames.iter().all(|f| f.codec != VideoCodec::Opus));
            pictures += frames.len();
        }
    }
    assert!(pictures >= 5, "only {pictures} pictures");

    // ~1 s of 40 ms packets decoded on bob's side (no sound device is needed for decoding).
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        let telemetry = bob.video_hub().telemetry();
        let decoded = telemetry
            .iter()
            .find(|t| t.presenter_session_id == alice_id)
            .map_or(0, |t| t.audio_decoded);
        if decoded >= 25 {
            break;
        }
        assert!(
            Instant::now() < deadline,
            "bob decoded only {decoded} sound packets"
        );
        tokio::time::sleep(Duration::from_millis(50)).await;
    }

    // Ending the share stops bob's playback.
    alice.stop_screen_share().await.expect("stop");
    wait_for(&bob, "share ended", |s| s.active_screen_shares.is_empty()).await;
    let deadline = Instant::now() + Duration::from_secs(3);
    while !bob.video_hub().telemetry().is_empty() {
        assert!(Instant::now() < deadline, "watch sink outlived the share");
        tokio::time::sleep(Duration::from_millis(25)).await;
    }

    for c in [&alice, &bob] {
        c.disconnect().await;
    }
    let _ = shutdown_tx.send(true);
    let _ = server_task.await;
    for d in [dir_a, dir_b, server_dir] {
        let _ = std::fs::remove_dir_all(d);
    }
}
