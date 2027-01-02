//! End-to-end Milestone 2 integration test for `ClientController`:
//! - Real QUIC server + TOFU first-use prompt, mismatch rejection, and bookmark persistence
//! - Two controllers connecting, joining channels, verifying peer rosters, mute/deafen,
//!   per-peer local volume overrides, live settings updates, PTT state, and clean disconnect.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use super::support::{invite_request, invite_token, open_store, request};
use mumina_client_core::{
    AuthErrorCode, ClientController, ClientError, ConnectCredential, ConnectRequest, ConnectResult,
    ConnectionState, ControllerEvent, InviteKind, InviteSecret, Role, ServerBookmark,
    parse_invite_uri,
};
use mumina_crypto::format_cert_fingerprint;
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-ctrl-mvp-{tag}-{}", std::process::id()))
}

#[tokio::test]
async fn controller_tofu_lifecycle_channel_roster_and_controls() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp_str = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let server_addr = server.local_addr().expect("local_addr");

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_dir("alice");
    let dir_b = temp_dir("bob");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");

    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");

    // 1. Unpinned first connect yields TofuPrompt without sending the invite: the same
    //    single-use invite still works in step 3.
    let first_time = invite_request(&store, server_addr, "Alice").await;
    let first_attempt = alice
        .connect(ConnectRequest {
            expected_fingerprint: None,
            save_bookmark: true,
            bookmark_label: Some("Loopback".to_string()),
            ..first_time.clone()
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
            assert_eq!(p, server_addr.port());
            assert_eq!(fingerprint, expected_fp_str);
        }
        other => panic!("expected TofuPrompt, got {other:?}"),
    }

    // 2. Wrong pinned fingerprint yields TofuMismatch.
    let wrong_fp = format_cert_fingerprint(&[0x55; 32]);
    let mismatch = alice
        .connect(ConnectRequest {
            expected_fingerprint: Some(wrong_fp.clone()),
            save_bookmark: false,
            bookmark_label: None,
            ..first_time.clone()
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
            expected_fingerprint: Some(expected_fp_str.clone()),
            save_bookmark: true,
            bookmark_label: Some("Loopback".to_string()),
            ..first_time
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
            && b.port == server_addr.port()
            && b.pinned_fingerprint.as_deref() == Some(expected_fp_str.as_str())
    }));

    let account = snap_a.account.clone().expect("alice's account");
    assert_eq!(
        (account.username.as_str(), account.role),
        ("Alice", Role::Member)
    );

    // 4. Reconnect Alice with nothing but the bookmark: its pin and this device's key.
    alice.disconnect().await;
    assert_eq!(alice.snapshot().await.account, None);
    let bookmarked = request(server_addr, ConnectCredential::Enrolled);
    let reconnected_a = alice.connect(bookmarked).await;
    let ConnectResult::Connected { snapshot: snap_a } =
        reconnected_a.expect("alice reconnect with saved pin")
    else {
        panic!("expected Connected");
    };
    assert_eq!(snap_a.account, Some(account));

    // 5. Connect Bob using an invite link, as shared from Alice's client.
    let role = Role::Member;
    let token = invite_token(&store, InviteKind::NewAccount { role }).await;
    let invite = alice
        .share_uri(InviteSecret::Invite(token))
        .expect("alice is connected");
    let parsed = parse_invite_uri(&invite).expect("parse invite");
    assert_eq!(
        parsed.fingerprint.as_deref(),
        Some(expected_fp_str.as_str())
    );
    let Some(InviteSecret::Invite(token)) = parsed.secret else {
        panic!("expected an invite in {:?}", parsed);
    };
    let connected_b = bob
        .connect(ConnectRequest {
            address: parsed.address,
            credential: ConnectCredential::Invite {
                token,
                username: "Bob".to_string(),
                display_name: "Bob".to_string(),
            },
            expected_fingerprint: parsed.fingerprint,
            save_bookmark: false,
            bookmark_label: None,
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

    // A focused fallback key can toggle several actions together. Bot audio is
    // local and changing it must never change our microphone or deafen state.
    bob.edit_settings(|s| {
        s.linux_hotkey_mode = mumina_client_core::LinuxHotkeyMode::X11;
        s.mute_hotkey = "F8".into();
        s.deafen_hotkey = "F8".into();
        s.mute_bots_hotkey = "F9".into();
    })
    .await
    .unwrap();
    #[cfg(target_os = "linux")]
    {
        bob.set_mute(false).await.unwrap();
        bob.shortcut_context(true, false);
        bob.press_voice_shortcut("F8").await;
        assert!(!bob.snapshot().await.self_deafened);
        bob.shortcut_context(false, false);
        bob.press_voice_shortcut("F8").await;
        let snap = bob.snapshot().await;
        assert!(snap.self_muted && snap.self_deafened && !snap.bots_muted);
        bob.press_voice_shortcut("F9").await;
        let snap = bob.snapshot().await;
        assert!(snap.self_muted && snap.self_deafened && snap.bots_muted);
        bob.press_voice_shortcut("F8").await;
        let snap = bob.snapshot().await;
        assert!(!snap.self_deafened && snap.bots_muted);
        assert!(!bob.toggle_mute_bots().await.unwrap().bots_muted);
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
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("new certificate");
    let new_pin = format_cert_fingerprint(&cert.fingerprint_sha256);
    let old_pin = format_cert_fingerprint(&[0x55; 32]);
    let srv_dir = temp_dir("reset-server");
    let client_dir = temp_dir("reset-client");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&client_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let addr = server.local_addr().expect("local_addr");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let client = ClientController::open_in_dir(&client_dir).expect("open client");
    let mut settings = client.settings().await;
    let mut bookmark = ServerBookmark {
        id: "reset-server".to_string(),
        label: "Reset Test Server".to_string(),
        host: "127.0.0.1".to_string(),
        port: addr.port(),
        pinned_fingerprint: Some(old_pin.clone()),
    };
    settings.bookmarks.push(bookmark.clone());
    client
        .update_settings(settings)
        .await
        .expect("save old pin");

    let mut request = invite_request(&store, addr, "Alice").await;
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
    let stranger = ConnectRequest {
        credential: ConnectCredential::Enrolled,
        ..request.clone()
    };
    assert!(matches!(
        client.connect(stranger).await,
        Err(ClientError::Auth {
            code: AuthErrorCode::NotEnrolled,
            ..
        })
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
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp_str = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("domain-server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let addr = server.local_addr().expect("local_addr");

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_c = temp_dir("domain-client");
    let _ = std::fs::remove_dir_all(&dir_c);
    let client = ClientController::open_in_dir(&dir_c).expect("open client");

    let res = client
        .connect(ConnectRequest {
            address: format!("localhost:{}", addr.port()),
            expected_fingerprint: Some(expected_fp_str),
            save_bookmark: false,
            bookmark_label: None,
            ..invite_request(&store, addr, "Alice").await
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
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp_str = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("ch-crud-server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));

    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let addr = server.local_addr().expect("local_addr");

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_dir("ch-crud-alice");
    let dir_b = temp_dir("ch-crud-bob");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");

    for (client, name) in [(&alice, "Alice"), (&bob, "Bob")] {
        let res = client
            .connect(ConnectRequest {
                expected_fingerprint: Some(expected_fp_str.clone()),
                ..invite_request(&store, addr, name).await
            })
            .await
            .expect("connect");
        assert!(matches!(res, ConnectResult::Connected { .. }));
    }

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
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp = cert.fingerprint_display.clone();

    let srv_dir = temp_dir("srv-peer-prefs");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server =
        MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone()).expect("bind");
    let addr = server.local_addr().expect("local_addr");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let dir_a = temp_dir("alice-peer-prefs");
    let dir_b = temp_dir("bob-peer-prefs");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
    let alice = ClientController::open_in_dir(&dir_a).expect("alice open");
    let bob = ClientController::open_in_dir(&dir_b).expect("bob open");

    let trusted = |request: ConnectRequest| ConnectRequest {
        expected_fingerprint: Some(expected_fp.clone()),
        save_bookmark: true,
        bookmark_label: Some("Test".to_string()),
        ..request
    };

    alice
        .connect(trusted(invite_request(&store, addr, "Alice").await))
        .await
        .expect("alice connect");
    let bob_sid_1 = match bob
        .connect(trusted(invite_request(&store, addr, "Bob").await))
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
        .connect(request(addr, ConnectCredential::Enrolled))
        .await
        .expect("alice reconnect");

    let bob_sid_2 = match bob
        .connect(request(addr, ConnectCredential::Enrolled))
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

#[tokio::test]
async fn joining_again_at_once_is_not_taken_for_a_move_by_an_admin() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp = format_cert_fingerprint(&cert.fingerprint_sha256);
    let dir = temp_dir("rejoin");
    let _ = std::fs::remove_dir_all(&dir);
    let mut cfg = ServerConfig::default_with_data_dir(dir.join("server"));
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let addr = server.local_addr().expect("local_addr");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(server.run(shutdown_rx));

    let ctrl = ClientController::open_in_dir(&dir.join("client")).expect("open client");
    let res = ctrl
        .connect(ConnectRequest {
            expected_fingerprint: Some(expected_fp),
            ..invite_request(&store, addr, "Hasty").await
        })
        .await
        .expect("connect");
    assert!(matches!(res, ConnectResult::Connected { .. }));

    // The answers to all of these arrive after the last request.
    ctrl.set_mute(true).await.expect("mute");
    ctrl.set_mute(false).await.expect("unmute");
    for channel in [Some(1), None, Some(2), Some(1)] {
        ctrl.join_channel(channel).await.expect("join");
    }
    for _ in 0..50 {
        let snap = ctrl.snapshot().await;
        assert_eq!(snap.current_channel_id, Some(1));
        tokio::time::sleep(Duration::from_millis(10)).await;
    }
    // Without a microphone it is listen-only, which mutes too.
    let snap = ctrl.snapshot().await;
    assert!(!snap.self_muted || snap.audio_error.is_some());

    ctrl.disconnect().await;
    let _ = shutdown_tx.send(true);
    server_handle
        .await
        .expect("server join")
        .expect("server clean shutdown");
    let _ = std::fs::remove_dir_all(&dir);
}
