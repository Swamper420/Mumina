use mumina_net::DEFAULT_PORT;

use crate::VoiceActivationMode;

use super::connect::interleave_addrs;
use super::*;

#[tokio::test]
async fn audio_restart_restores_voice_route_without_reviving_old_sender() {
    let dir = std::env::temp_dir().join(format!("mumina-route-{}", std::process::id()));
    let ctrl = ClientController::open_in_dir(&dir).unwrap();
    let mut state = ctrl.state.write().await;
    state.current_channel_id = Some(7);
    let old = state.start_voice_route();
    state.stop_audio();
    let new = state.start_voice_route();
    assert_eq!(old.load(Ordering::Acquire), 0);
    assert_eq!(new.load(Ordering::Acquire), 7);
    state.current_channel_id = None;
    state.stop_audio();
    assert_eq!(new.load(Ordering::Acquire), 0);
    std::fs::remove_dir_all(dir).unwrap();
}

#[tokio::test]
async fn manual_ptt_edges_and_rebinding_cannot_latch_the_microphone() {
    let dir = std::env::temp_dir().join(format!("mumina-ptt-{}", std::process::id()));
    let ctrl = ClientController::open_in_dir(&dir).unwrap();
    {
        let _busy = ctrl.state.write().await;
        ctrl.set_manual_ptt_now(true);
        ctrl.set_manual_ptt_now(false);
    }
    assert!(!ctrl.manual_ptt.load(Ordering::Acquire));
    ctrl.set_manual_ptt_now(true);
    ctrl.edit_settings(|s| s.output_volume_pct = 51)
        .await
        .unwrap();
    assert!(ctrl.manual_ptt.load(Ordering::Acquire));
    ctrl.edit_settings(|s| s.ptt_hotkey = "KeyV".into())
        .await
        .unwrap();
    assert!(!ctrl.manual_ptt.load(Ordering::Acquire));
    assert!(ctrl.edit_settings(|s| s.ptt_hotkey.clear()).await.is_err());
    assert_eq!(ctrl.settings().await.ptt_hotkey, "KeyV");
    ctrl.edit_settings(|s| s.voice_mode = VoiceActivationMode::PushToTalk)
        .await
        .unwrap();
    ctrl.set_manual_ptt_now(true);
    ctrl.edit_settings(|s| s.voice_mode = VoiceActivationMode::VoiceActivity)
        .await
        .unwrap();
    assert!(!ctrl.manual_ptt.load(Ordering::Acquire));
    std::fs::remove_dir_all(dir).unwrap();
}

#[test]
fn parse_invite_uri_variants() {
    let hex_fp = "a".repeat(64);
    let uri = format!("mumina://voice.example.org:7474#sha256:{hex_fp}");
    let parsed = parse_invite_uri(&uri).expect("valid uri");
    assert_eq!(parsed.host, "voice.example.org");
    assert_eq!(parsed.port, 7474);
    assert_eq!(
        parsed.fingerprint.as_deref(),
        Some(format!("sha256:{hex_fp}").as_str())
    );

    let v6 = parse_invite_uri("mumina://[::1]:8443").expect("ipv6 uri");
    assert_eq!(v6.host, "::1");
    assert_eq!(v6.port, 8443);
    assert!(v6.fingerprint.is_none());

    let default_port = parse_invite_uri("mumina://10.0.0.5").expect("default port");
    assert_eq!(default_port.host, "10.0.0.5");
    assert_eq!(default_port.port, DEFAULT_PORT);

    assert!(parse_invite_uri("https://example.com").is_err());
    assert!(parse_invite_uri("mumina://host#sha256:bad").is_err());
}

#[test]
fn interleave_addrs_alternates_families() {
    let v6_1: std::net::SocketAddr = "[2001:db8::1]:7474".parse().unwrap();
    let v6_2: std::net::SocketAddr = "[2001:db8::2]:7474".parse().unwrap();
    let v4_1: std::net::SocketAddr = "192.0.2.1:7474".parse().unwrap();
    let v4_2: std::net::SocketAddr = "192.0.2.2:7474".parse().unwrap();

    assert_eq!(
        interleave_addrs(vec![v6_1, v6_2, v4_1]),
        vec![v6_1, v4_1, v6_2]
    );
    assert_eq!(
        interleave_addrs(vec![v4_1, v4_2, v6_1]),
        vec![v4_1, v6_1, v4_2]
    );
    assert_eq!(interleave_addrs(vec![v4_1]), vec![v4_1]);
    assert_eq!(interleave_addrs(vec![]), Vec::<std::net::SocketAddr>::new());
}
