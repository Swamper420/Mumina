//! End-to-end Milestone 2 integration test for `ClientController`:
//! - Real QUIC server + TOFU first-use prompt, mismatch rejection, and bookmark persistence
//! - Two controllers connecting, joining channels, verifying peer rosters, mute/deafen,
//!   per-peer local volume overrides, live settings updates, PTT state, and clean disconnect.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use mumina_client_core::{
    ClientController, ConnectRequest, ConnectResult, ConnectionState, ControllerEvent,
    ServerBookmark, parse_invite_uri,
};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-ctrl-mvp-{tag}-{}", std::process::id()))
}

#[tokio::test]
async fn controller_tofu_lifecycle_channel_roster_and_controls() {
    let password = "mvp-secret-password";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");

    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp_str = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let server_addr = server.local_addr().expect("local_addr");
    let port = server_addr.port();

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_dir("alice");
    let dir_b = temp_dir("bob");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let mut alice_settings = alice.settings().await;
    alice_settings.nickname = "Alice".to_string();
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

    // 1. Unpinned first connect yields TofuPrompt without sending credentials.
    let first_attempt = alice
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: None,
            save_bookmark: true,
            bookmark_label: Some("Loopback".to_string()),
            remember_password: false,
        })
        .await
        .expect("probe attempt");

    match first_attempt {
        ConnectResult::TofuPrompt {
            host,
            port: p,
            fingerprint,
        } => {
            assert_eq!(host, "127.0.0.1");
            assert_eq!(p, port);
            assert_eq!(fingerprint, expected_fp_str);
        }
        other => panic!("expected TofuPrompt, got {other:?}"),
    }

    // 2. Wrong pinned fingerprint yields TofuMismatch.
    let wrong_fp = format_cert_fingerprint(&[0x55; 32]);
    let mismatch = alice
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: Some(wrong_fp.clone()),
            save_bookmark: false,
            bookmark_label: None,
            remember_password: false,
        })
        .await
        .expect("mismatch attempt");

    match mismatch {
        ConnectResult::TofuMismatch {
            expected_fingerprint,
            actual_fingerprint,
            ..
        } => {
            assert_eq!(expected_fingerprint, wrong_fp);
            assert_eq!(actual_fingerprint, expected_fp_str);
        }
        other => panic!("expected TofuMismatch, got {other:?}"),
    }

    // 3. Trust & pin certificate, connect, and verify bookmark persistence.
    let connected_a = alice
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: Some(expected_fp_str.clone()),
            save_bookmark: true,
            bookmark_label: Some("Loopback".to_string()),
            remember_password: false,
        })
        .await
        .expect("alice connect");
    let snap_a = match connected_a {
        ConnectResult::Connected { snapshot } => snapshot,
        other => panic!("expected Connected, got {other:?}"),
    };
    assert!(matches!(
        snap_a.connection,
        ConnectionState::Connected { .. }
    ));
    assert!(!snap_a.channels.is_empty());
    assert!(snap_a.settings.bookmarks.iter().any(|b| {
        b.host == "127.0.0.1"
            && b.port == port
            && b.pinned_fingerprint.as_deref() == Some(expected_fp_str.as_str())
    }));

    assert!(
        snap_a
            .settings
            .bookmarks
            .iter()
            .all(|b| b.saved_password.is_none()),
        "password must not be stored unless requested"
    );

    // 4. Reconnect Alice with expected_fingerprint: None -> succeeds via saved bookmark pin,
    //    and "Remember password" stores the password on that bookmark.
    alice.disconnect().await;
    let reconnected_a = alice
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: None,
            save_bookmark: false,
            bookmark_label: None,
            remember_password: true,
        })
        .await
        .expect("alice reconnect with saved pin");
    let ConnectResult::Connected { snapshot: snap_a } = reconnected_a else {
        panic!("expected Connected, got {reconnected_a:?}");
    };
    let saved_bm = |snap: &mumina_client_core::ClientSnapshot| {
        snap.settings
            .bookmarks
            .iter()
            .find(|b| b.host == "127.0.0.1" && b.port == port)
            .and_then(|b| b.saved_password.clone())
    };
    assert_eq!(saved_bm(&snap_a).as_deref(), Some(password));
    assert_eq!(
        alice
            .settings()
            .await
            .redacted()
            .bookmarks
            .iter()
            .find(|b| b.port == port)
            .and_then(|b| b.saved_password.clone())
            .as_deref(),
        Some("[REDACTED]")
    );

    // Unticking "Remember password" forgets it again.
    alice.disconnect().await;
    let reconnected_a = alice
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: None,
            save_bookmark: false,
            bookmark_label: None,
            remember_password: false,
        })
        .await
        .expect("alice reconnect forgetting password");
    let ConnectResult::Connected { snapshot: snap_a } = reconnected_a else {
        panic!("expected Connected, got {reconnected_a:?}");
    };
    assert_eq!(saved_bm(&snap_a), None);

    // 5. Connect Bob using invite URI parser.
    let invite = format!("mumina://127.0.0.1:{port}#{expected_fp_str}");
    let parsed = parse_invite_uri(&invite).expect("parse invite");
    let connected_b = bob
        .connect(ConnectRequest {
            host: parsed.host,
            port: parsed.port,
            password: Some(password.to_string()),
            expected_fingerprint: parsed.fingerprint,
            save_bookmark: false,
            bookmark_label: None,
            remember_password: false,
        })
        .await
        .expect("bob connect");
    assert!(matches!(connected_b, ConnectResult::Connected { .. }));

    // 6. Both join channel 1 (Lobby) and verify peer roster + controls.
    let mut alice_events = alice.subscribe_events();
    alice.join_channel(Some(1)).await.expect("alice join 1");
    bob.join_channel(Some(1)).await.expect("bob join 1");

    let bob_sid = bob.snapshot().await.session_id.expect("bob session id");
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            let snap = alice.snapshot().await;
            let both_in_1 = snap
                .peers
                .iter()
                .any(|p| p.nickname == "Alice" && p.channel_id == Some(1))
                && snap
                    .peers
                    .iter()
                    .any(|p| p.nickname == "Bob" && p.channel_id == Some(1));
            if both_in_1 {
                break;
            }
            let _ = alice_events.recv().await;
        }
    })
    .await
    .expect("both peers visible in channel 1");

    // With a virtual capture device, verify actual forwarded Opus after each
    // restart. Never transmit a developer's physical microphone by default.
    if std::env::var_os("MUMINA_TEST_VIRTUAL_AUDIO").is_some() {
        async fn expect_voice(receiver: &ClientController, expected: bool) {
            // Discard both the current and previous 250 ms telemetry windows.
            tokio::time::sleep(Duration::from_millis(650)).await;
            let mut events = receiver.subscribe_events();
            tokio::time::timeout(Duration::from_secs(3), async {
                loop {
                    if let ControllerEvent::VoiceTelemetry(t) = events.recv().await.unwrap() {
                        assert_eq!(t.rx_kbps > 0.0, expected, "received {} kbps", t.rx_kbps);
                        break;
                    }
                }
            })
            .await
            .expect("receiver telemetry");
        }

        alice.set_manual_ptt(true).await;
        for enabled in [false, true] {
            let snap = alice
                .edit_settings(|s| {
                    s.opus_dtx = false;
                    s.noise_suppression_enabled = enabled;
                })
                .await
                .unwrap();
            assert_eq!(snap.audio_error, None);
            assert_eq!(snap.current_channel_id, Some(1));
            expect_voice(&bob, true).await;
        }
        // Rebinding while held must silence the old key. The new key must
        // still work after an audio restart during a silent microphone test.
        alice
            .edit_settings(|s| s.ptt_hotkey = "KeyV".into())
            .await
            .unwrap();
        expect_voice(&bob, false).await;
        alice.set_mic_test(true, false).await.unwrap();
        alice.set_manual_ptt(true).await;
        let testing = alice
            .edit_settings(|s| s.opus_bitrate_kbps = 64)
            .await
            .unwrap();
        assert!(testing.loopback_active && !testing.loopback_playback);
        expect_voice(&bob, false).await;
        alice.set_mic_test(false, false).await.unwrap();
        expect_voice(&bob, true).await;
        alice.set_manual_ptt(false).await;
    }

    // Test mute/deafen state propagation + per-peer local volume override + manual PTT.
    let muted_snap = bob.set_mute(true).await.expect("bob mute");
    assert!(muted_snap.self_muted);
    let deaf_snap = bob.set_deafen(true).await.expect("bob deafen");
    assert!(deaf_snap.self_deafened);
    assert!(deaf_snap.self_muted);

    let vol_snap = alice
        .set_peer_volume(bob_sid, 150, true)
        .await
        .expect("set peer volume");
    let bob_view = vol_snap
        .peers
        .iter()
        .find(|p| p.session_id == bob_sid)
        .expect("bob in peers");
    assert_eq!(bob_view.local_volume_pct, 150);
    assert!(bob_view.local_muted);

    alice.set_manual_ptt(true).await;
    alice.set_manual_ptt(false).await;

    // Verify controller emits StateChanged events on disconnect.
    let disc_snap = alice.disconnect().await;
    assert_eq!(disc_snap.connection, ConnectionState::Disconnected);
    assert!(disc_snap.peers.is_empty());
    bob.disconnect().await;

    // Drain at least one StateChanged event to verify broadcast channel.
    let mut saw_state_event = false;
    while let Ok(evt) = alice_events.try_recv() {
        if matches!(evt, ControllerEvent::StateChanged(_)) {
            saw_state_event = true;
            break;
        }
    }
    assert!(saw_state_event);

    let _ = shutdown_tx.send(true);
    server_handle
        .await
        .expect("server join")
        .expect("server shutdown");

    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

#[tokio::test]
async fn reconnecting_with_approved_replacement_certificate_updates_saved_pin() {
    let password = "reset-test-password";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");

    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("new certificate");
    let new_pin = format_cert_fingerprint(&cert.fingerprint_sha256);
    let old_pin = format_cert_fingerprint(&[0x55; 32]);
    let srv_dir = temp_dir("reset-server");
    let client_dir = temp_dir("reset-client");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&client_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let client = ClientController::open_in_dir(&client_dir).expect("open client");
    let mut settings = client.settings().await;
    let mut bookmark = ServerBookmark {
        id: "reset-server".to_string(),
        label: "Reset Test Server".to_string(),
        host: "127.0.0.1".to_string(),
        port,
        pinned_fingerprint: Some(old_pin.clone()),
        saved_password: Some(password.to_string()),
    };
    settings.bookmarks.push(bookmark.clone());
    client
        .update_settings(settings)
        .await
        .expect("save old pin");

    let mut request = ConnectRequest {
        host: bookmark.host.clone(),
        port,
        password: Some(password.to_string()),
        expected_fingerprint: None,
        save_bookmark: false,
        bookmark_label: None,
        remember_password: true,
    };
    let result = client.connect(request.clone()).await.expect("try old pin");
    let ConnectResult::TofuMismatch {
        expected_fingerprint,
        actual_fingerprint,
        ..
    } = result
    else {
        panic!("expected TofuMismatch, got {result:?}");
    };
    assert_eq!(expected_fingerprint, old_pin);
    assert_eq!(actual_fingerprint, new_pin);

    request.expected_fingerprint = Some(actual_fingerprint);
    let mut wrong_password = request.clone();
    wrong_password.password = Some("wrong password".to_string());
    assert!(matches!(
        client.connect(wrong_password).await,
        Err(mumina_client_core::ClientError::AuthRejected(_))
    ));
    assert!(client.settings().await.bookmarks.contains(&bookmark));

    let result = client.connect(request.clone()).await.expect("try new pin");
    let ConnectResult::Connected { snapshot } = result else {
        panic!("expected Connected, got {result:?}");
    };
    bookmark.pinned_fingerprint = Some(new_pin);
    assert!(snapshot.settings.bookmarks.contains(&bookmark));
    client.disconnect().await;
    drop(client);

    let client = ClientController::open_in_dir(&client_dir).expect("reload saved pin");
    request.expected_fingerprint = None;
    let result = client
        .connect(request)
        .await
        .expect("reconnect with saved pin");
    assert!(matches!(result, ConnectResult::Connected { .. }));
    client.disconnect().await;
    shutdown_tx.send(true).expect("stop server");
    server_handle
        .await
        .expect("server join")
        .expect("server shutdown");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&client_dir);
}

#[tokio::test]
async fn connect_via_localhost_domain_name_falls_back_across_resolved_addrs() {
    let password = "domain-test-password";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");

    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp_str = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("domain-server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let port = server.local_addr().expect("local_addr").port();

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_c = temp_dir("domain-client");
    let _ = std::fs::remove_dir_all(&dir_c);
    let client = ClientController::open_in_dir(&dir_c).expect("open client");

    let res = client
        .connect(ConnectRequest {
            host: "localhost".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: Some(expected_fp_str),
            save_bookmark: false,
            bookmark_label: None,
            remember_password: false,
        })
        .await
        .expect("connect via localhost");

    assert!(
        matches!(res, ConnectResult::Connected { .. }),
        "expected Connected, got {res:?}"
    );
    client.disconnect().await;

    let _ = shutdown_tx.send(true);
    server_handle
        .await
        .expect("server join")
        .expect("server shutdown");

    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&dir_c);
}

#[tokio::test]
async fn channel_crud_broadcasts_and_evicts_on_delete() {
    let password = "channel-crud-password";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");

    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp_str = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("ch-crud-server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind server");
    let port = server.local_addr().expect("local_addr").port();

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_dir("ch-crud-alice");
    let dir_b = temp_dir("ch-crud-bob");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");

    let req = ConnectRequest {
        host: "127.0.0.1".to_string(),
        port,
        password: Some(password.to_string()),
        expected_fingerprint: Some(expected_fp_str),
        save_bookmark: false,
        bookmark_label: None,
        remember_password: false,
    };
    assert!(matches!(
        alice.connect(req.clone()).await.expect("alice connect"),
        ConnectResult::Connected { .. }
    ));
    assert!(matches!(
        bob.connect(req).await.expect("bob connect"),
        ConnectResult::Connected { .. }
    ));

    // Alice creates a new channel; Bob should see it broadcast.
    alice
        .create_channel("Squad".to_string(), "Co-op voice".to_string())
        .await
        .expect("create channel");

    let mut created_id = None;
    for _ in 0..40 {
        let snap = bob.snapshot().await;
        if let Some(ch) = snap.channels.iter().find(|c| c.name == "Squad") {
            assert_eq!(ch.description, "Co-op voice");
            created_id = Some(ch.id);
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let ch_id = created_id.expect("bob should receive ChannelCreated");

    // Bob joins the new channel, then Alice renames it.
    bob.join_channel(Some(ch_id)).await.expect("bob join");
    alice
        .update_channel(ch_id, "Squad 2".to_string(), "Renamed".to_string())
        .await
        .expect("update channel");

    let mut saw_rename = false;
    for _ in 0..40 {
        let snap = bob.snapshot().await;
        if snap
            .channels
            .iter()
            .any(|c| c.id == ch_id && c.name == "Squad 2" && c.description == "Renamed")
        {
            saw_rename = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert!(saw_rename, "bob should receive ChannelUpdated");

    // Alice deletes the channel; Bob should be evicted from voice and channel removed.
    alice.delete_channel(ch_id).await.expect("delete channel");

    let mut saw_delete = false;
    for _ in 0..40 {
        let snap = bob.snapshot().await;
        if !snap.channels.iter().any(|c| c.id == ch_id) && snap.current_channel_id.is_none() {
            saw_delete = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert!(saw_delete, "bob should be evicted and see ChannelDeleted");

    alice.disconnect().await;
    bob.disconnect().await;
    let _ = shutdown_tx.send(true);
    server_handle
        .await
        .expect("server join")
        .expect("server shutdown");

    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

#[tokio::test]
async fn peer_audio_preferences_persist_across_restarts_and_reconnects() {
    let password = "peer-pref-password";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");

    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp = cert.fingerprint_display.clone();

    let srv_dir = temp_dir("srv-peer-prefs");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_dir("alice-peer-prefs");
    let dir_b = temp_dir("bob-peer-prefs");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
    let alice = ClientController::open_in_dir(&dir_a).expect("alice open");
    let bob = ClientController::open_in_dir(&dir_b).expect("bob open");

    let mut sa = alice.settings().await;
    sa.nickname = "Alice".to_string();
    alice.update_settings(sa).await.expect("alice settings");
    let mut sb = bob.settings().await;
    sb.nickname = "Bob".to_string();
    bob.update_settings(sb).await.expect("bob settings");

    let conn_req = |fp: &str| ConnectRequest {
        host: "127.0.0.1".to_string(),
        port,
        password: Some(password.to_string()),
        expected_fingerprint: Some(fp.to_string()),
        save_bookmark: true,
        bookmark_label: Some("Test".to_string()),
        remember_password: false,
    };

    alice
        .connect(conn_req(&expected_fp))
        .await
        .expect("alice connect");
    let bob_sid_1 = match bob
        .connect(conn_req(&expected_fp))
        .await
        .expect("bob connect")
    {
        ConnectResult::Connected { snapshot } => snapshot.session_id.expect("bob sid"),
        other => panic!("unexpected connect result: {other:?}"),
    };

    // Wait for Alice to see Bob, then customize Bob's voice volume, mute, and stream audio volume.
    let mut saw_bob = false;
    for _ in 0..40 {
        if alice
            .snapshot()
            .await
            .peers
            .iter()
            .any(|p| p.session_id == bob_sid_1)
        {
            saw_bob = true;
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    assert!(saw_bob, "alice should see bob");

    alice
        .set_peer_volume(bob_sid_1, 45, true)
        .await
        .expect("set peer volume");
    alice.set_screen_share_volume(bob_sid_1, 30, true).await;

    // Restart Alice (fresh ClientController from the same config dir) and reconnect Bob with a new session_id.
    alice.disconnect().await;
    drop(alice);
    bob.disconnect().await;

    let alice_restarted = ClientController::open_in_dir(&dir_a).expect("alice reopen");
    alice_restarted
        .connect(conn_req(&expected_fp))
        .await
        .expect("alice reconnect");

    let bob_sid_2 = match bob
        .connect(conn_req(&expected_fp))
        .await
        .expect("bob reconnect")
    {
        ConnectResult::Connected { snapshot } => snapshot.session_id.expect("bob sid 2"),
        other => panic!("unexpected reconnect result: {other:?}"),
    };
    assert_ne!(bob_sid_1, bob_sid_2, "bob gets a fresh session id");

    let mut restored = None;
    for _ in 0..40 {
        let snap = alice_restarted.snapshot().await;
        if let Some(p) = snap.peers.iter().find(|p| p.session_id == bob_sid_2) {
            restored = Some(p.clone());
            break;
        }
        tokio::time::sleep(std::time::Duration::from_millis(25)).await;
    }
    let bob_view = restored.expect("alice should see reconnected bob");
    assert_eq!(bob_view.local_volume_pct, 45);
    assert!(bob_view.local_muted);
    assert_eq!(bob_view.screen_share_volume_pct, 30);
    assert!(bob_view.screen_share_muted);
    assert_eq!(alice_restarted.screen_share_volume(bob_sid_2), (30, true));

    alice_restarted.disconnect().await;
    bob.disconnect().await;
    let _ = shutdown_tx.send(true);
    server_handle
        .await
        .expect("server join")
        .expect("server shutdown");

    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}
