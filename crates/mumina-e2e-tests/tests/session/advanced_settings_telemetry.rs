//! Milestone 5 integration tests:
//! 1. Exhaustive `ClientSettings::sanitize()` bounds across all Advanced Mode fields.
//! 2. Ed25519 identity export/import round-trip via `ClientController` + persistence.
//! 3. Live `VoiceTelemetry` emission + redacted diagnostic bundle export (never leaking secrets).
//! 4. Bounded exponential backoff auto-reconnect and automatic channel re-join after server restart.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use super::support::{invite_request, open_store};
use mumina_client_core::{
    ClientController, ClientSettings, ConnectCredential, ConnectRequest, ConnectResult,
    ConnectionState, ControllerEvent, InviteSecret, InviteUri,
};
use mumina_crypto::format_cert_fingerprint;
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-m5-test-{tag}-{}", std::process::id()))
}

#[test]
fn settings_sanitize_clamps_all_advanced_fields() {
    let mut s = ClientSettings {
        nickname: "   ".to_string(),
        preferred_sample_rate_hz: 123_456,
        audio_buffer_ms: 2,
        high_pass_filter_hz: 900,
        dpdfnet_attenuation_limit_db: f32::NAN,
        dpdfnet_wet_mix_pct: 250,
        vad_open_threshold_db: 12.0,
        vad_close_threshold_db: -120.0,
        vad_hold_ms: 9999,
        vad_release_ms: 9999,
        ptt_release_delay_ms: 9999,
        opus_bitrate_kbps: 999,
        opus_expected_packet_loss_pct: 99,
        jitter_min_ms: 200,
        jitter_max_ms: 50,
        quic_keepalive_secs: 1,
        max_datagram_bytes: 9999,
        reconnect_max_backoff_secs: 999,
        log_level: "VERBOSE".to_string(),
        ..ClientSettings::default()
    };

    s.sanitize();

    assert_eq!(s.nickname, "Guest");
    assert_eq!(s.preferred_sample_rate_hz, 48_000);
    assert_eq!(s.audio_buffer_ms, 5);
    assert_eq!(s.high_pass_filter_hz, 300);
    assert_eq!(s.dpdfnet_attenuation_limit_db, 100.0);
    assert_eq!(s.dpdfnet_wet_mix_pct, 100);
    assert_eq!(s.vad_open_threshold_db, 0.0);
    assert_eq!(s.vad_close_threshold_db, -80.0);
    assert_eq!(s.vad_hold_ms, 2000);
    assert_eq!(s.vad_release_ms, 500);
    assert_eq!(s.ptt_release_delay_ms, 1000);
    assert_eq!(s.opus_bitrate_kbps, 128);
    assert_eq!(s.opus_expected_packet_loss_pct, 50);
    assert_eq!(s.jitter_min_ms, 160);
    assert_eq!(s.jitter_max_ms, 160);
    assert_eq!(s.quic_keepalive_secs, 2);
    assert_eq!(s.max_datagram_bytes, 1450);
    assert_eq!(s.reconnect_max_backoff_secs, 120);
    assert_eq!(s.log_level, "info");

    s.preferred_sample_rate_hz = 44_100;
    s.log_level = "  DeBuG ".to_string();
    s.sanitize();
    assert_eq!(s.preferred_sample_rate_hz, 44_100);
    assert_eq!(s.log_level, "debug");
}

#[tokio::test]
async fn identity_export_import_persists_and_rejects_invalid() {
    let dir_a = temp_dir("id-a");
    let dir_b = temp_dir("id-b");
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let ctrl_a = ClientController::open_in_dir(&dir_a).expect("open a");
    let ctrl_b = ClientController::open_in_dir(&dir_b).expect("open b");

    let fp_a = ctrl_a.snapshot().await.identity_fingerprint;
    let fp_b = ctrl_b.snapshot().await.identity_fingerprint;
    assert_ne!(fp_a, fp_b);

    let exported_a = ctrl_a.export_identity_key().await;
    assert!(exported_a.starts_with("mumina-id-v1:"));

    assert!(
        ctrl_b
            .import_identity_key("not-a-key".to_string())
            .await
            .is_err()
    );

    let imported_snap = ctrl_b
        .import_identity_key(exported_a)
        .await
        .expect("import valid key");
    assert_eq!(imported_snap.identity_fingerprint, fp_a);

    let reopened_b = ClientController::open_in_dir(&dir_b).expect("reopen b");
    assert_eq!(reopened_b.snapshot().await.identity_fingerprint, fp_a);

    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

#[tokio::test]
async fn telemetry_and_redacted_diagnostics_bundle_work_end_to_end() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("diag-srv");
    let cli_dir = temp_dir("diag-cli");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);

    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let addr = server.local_addr().expect("addr");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let ctrl = ClientController::open_in_dir(&cli_dir).expect("open client");
    let mut settings = ctrl.settings().await;
    settings.nickname = "DiagUser".to_string();
    settings.show_telemetry_overlay = true;
    settings.log_level = "debug".to_string();
    ctrl.update_settings(settings).await.expect("save settings");

    let mut events = ctrl.subscribe_events();
    let request = invite_request(&store, addr, "DiagUser").await;
    let ConnectCredential::Invite { token, .. } = request.credential.clone() else {
        unreachable!("invite_request makes invites");
    };
    let link = InviteUri {
        address: request.address.clone(),
        fingerprint: Some(expected_fp.clone()),
        secret: Some(InviteSecret::Invite(token.clone())),
    };
    let res = ctrl
        .connect(ConnectRequest {
            expected_fingerprint: Some(expected_fp),
            save_bookmark: true,
            bookmark_label: Some("DiagSrv".to_string()),
            ..request
        })
        .await
        .expect("connect");
    assert!(matches!(res, ConnectResult::Connected { .. }));

    // Wait for at least one VoiceTelemetry event with an RTT value.
    let tel = tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if let Ok(ControllerEvent::VoiceTelemetry(t)) = events.recv().await
                && t.rtt_ms.is_some()
            {
                return t;
            }
        }
    })
    .await
    .expect("received live VoiceTelemetry");
    assert!(tel.rtt_ms.is_some());
    assert!(tel.tx_kbps >= 0.0);
    assert!(tel.rx_kbps >= 0.0);

    // Write a simulated log line containing a secret key to verify redaction.
    let log_dir = PathBuf::from(ctrl.log_dir_path().await);
    std::fs::create_dir_all(&log_dir).expect("create log dir");
    let exported_secret = ctrl.export_identity_key().await;
    std::fs::write(
        log_dir.join("mumina.log"),
        format!(
            "INFO booted\nWARN leaked={exported_secret} end\nINFO opened {}\n",
            link.to_uri()
        ),
    )
    .expect("write log");

    let bundle_info = ctrl
        .export_diagnostic_bundle()
        .await
        .expect("export diagnostic bundle");
    let bundle_raw = std::fs::read_to_string(&bundle_info.path).expect("read bundle");

    let fp = ctrl.snapshot().await.identity_fingerprint;
    assert!(bundle_raw.contains(&fp));
    assert!(bundle_raw.contains("DiagUser"));
    assert!(bundle_raw.contains("mumina-id-v1:[REDACTED]"));
    assert!(
        !bundle_raw.contains(&exported_secret),
        "diagnostic bundle must never leak identity secret key"
    );
    assert!(
        !bundle_raw.contains(&token),
        "diagnostic bundle must never contain an invite"
    );

    ctrl.disconnect().await;
    let _ = shutdown_tx.send(true);
    server_handle
        .await
        .expect("server join")
        .expect("server shutdown");

    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);
}

#[tokio::test]
async fn auto_reconnect_recovers_session_and_rejoins_channel() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let expected_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("reconn-srv");
    let cli_dir = temp_dir("reconn-cli");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);

    let mut cfg1 = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg1.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg1);
    let server1 = MuminaServer::bind(cfg1, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server1");
    let addr = server1.local_addr().expect("addr1");
    let (shutdown1_tx, shutdown1_rx) = watch::channel(false);
    let handle1 = tokio::spawn(async move { server1.run(shutdown1_rx).await });

    let ctrl = ClientController::open_in_dir(&cli_dir).expect("open client");
    let mut settings = ctrl.settings().await;
    settings.reconnect_max_backoff_secs = 2;
    settings.max_datagram_bytes = 512;
    ctrl.update_settings(settings).await.expect("save settings");

    let mut events = ctrl.subscribe_events();
    let res = ctrl
        .connect(ConnectRequest {
            expected_fingerprint: Some(expected_fp.clone()),
            save_bookmark: true,
            bookmark_label: None,
            ..super::support::admin_request(&store, addr, "ReconnUser").await
        })
        .await
        .expect("connect");
    assert!(matches!(res, ConnectResult::Connected { .. }));

    let joined = ctrl.join_channel(Some(1)).await.expect("join ch 1");
    assert_eq!(joined.current_channel_id, Some(1));

    // Increasing a persisted limit cannot renegotiate an existing session.
    let err = ctrl
        .edit_settings(|s| {
            s.max_datagram_bytes = 1200;
            s.opus_bitrate_kbps = 128;
            s.opus_frame_duration = mumina_client_core::OpusFrameDurationMs::Ms40;
        })
        .await
        .unwrap_err();
    assert!(err.to_string().contains("reconnect"));

    // Exercise a server-initiated channel move, without a second local join.
    ctrl.move_peer(joined.session_id.unwrap(), Some(2))
        .await
        .unwrap();
    tokio::time::timeout(Duration::from_secs(3), async {
        while ctrl.snapshot().await.current_channel_id != Some(2) {
            let _ = events.recv().await;
        }
    })
    .await
    .expect("admin move to channel 2");
    ctrl.set_deafen(true).await.expect("deafen before outage");

    // Shut down server1 to simulate outage.
    let _ = shutdown1_tx.send(true);
    handle1
        .await
        .expect("server1 join")
        .expect("server1 shutdown");

    // Client should transition into Connecting state for auto-reconnect.
    tokio::time::timeout(Duration::from_secs(3), async {
        loop {
            if let Ok(ControllerEvent::StateChanged(snap)) = events.recv().await
                && matches!(snap.connection, ConnectionState::Connecting { .. })
            {
                break;
            }
        }
    })
    .await
    .expect("client enters Connecting state");

    // Restart server on the same port with the same cert.
    let mut cfg2 = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg2.listen_addr = addr;
    let server2 = MuminaServer::bind(cfg2, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server2");
    let (shutdown2_tx, shutdown2_rx) = watch::channel(false);
    let handle2 = tokio::spawn(async move { server2.run(shutdown2_rx).await });

    // The last authoritative channel wins over the previous local selection.
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            let snap = ctrl.snapshot().await;
            if matches!(snap.connection, ConnectionState::Connected { .. })
                && snap.current_channel_id == Some(2)
                && snap.self_muted
                && snap.self_deafened
                && snap.peers.iter().any(|peer| {
                    Some(peer.session_id) == snap.session_id
                        && peer.self_muted
                        && peer.self_deafened
                })
            {
                break;
            }
            let _ = events.recv().await;
        }
    })
    .await
    .expect("client auto-reconnected and rejoined channel 2");
    let _ = shutdown2_tx.send(true);
    handle2
        .await
        .expect("server2 join")
        .expect("server2 shutdown");

    let new_cert = generate_self_signed_cert(vec!["localhost".to_owned()]).unwrap();
    let new_pin = format_cert_fingerprint(&new_cert.fingerprint_sha256);
    let mut cfg3 = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg3.listen_addr = addr;
    let server3 = MuminaServer::bind(
        cfg3,
        new_cert.cert_der.clone(),
        new_cert.key_pkcs8_der.clone(),
    )
    .unwrap();
    let (shutdown3_tx, shutdown3_rx) = watch::channel(false);
    let handle3 = tokio::spawn(server3.run(shutdown3_rx));
    tokio::time::timeout(Duration::from_secs(8), async {
        loop {
            if let Ok(ControllerEvent::CertificateChanged {
                expected, actual, ..
            }) = events.recv().await
            {
                assert_eq!(expected, expected_fp);
                assert_eq!(actual, new_pin);
                break;
            }
        }
    })
    .await
    .expect("automatic reconnect surfaces certificate change");
    assert_eq!(
        ctrl.snapshot().await.connection,
        ConnectionState::Disconnected
    );
    assert!(
        ctrl.settings()
            .await
            .bookmarks
            .iter()
            .any(|b| b.pinned_fingerprint.as_ref() == Some(&expected_fp))
    );
    ctrl.disconnect().await;
    let _ = shutdown3_tx.send(true);
    handle3.await.unwrap().unwrap();

    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);
}
