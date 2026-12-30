use std::fs;

use mumina_protocol::MAX_DEVICE_LABEL_CHARS;

use super::*;

fn settings_path(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("mumina-settings-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir.join("settings.toml")
}

#[test]
fn retired_sound_setting_does_not_reset_preferences() {
    let settings: ClientSettings =
        toml::from_str("sound_cues = false\nclassic_sounds = true\nsound_pack = 'custom'").unwrap();
    let saved = toml::to_string(&settings).unwrap();
    assert!(!saved.contains("classic_sounds"));
    assert_eq!(settings.sound_pack.as_deref(), Some("custom"));
    assert!(!settings.sound_cues);
    assert!(!settings.minimize_to_tray && !settings.close_to_tray);
    assert!(settings.mute_hotkey.is_empty());
}

#[test]
fn a_file_from_before_v9_with_roaming_chickens_still_loads() {
    let path = settings_path("roaming-chickens");
    fs::write(
        &path,
        "nickname = \"Aino\"\nroaming_chickens = false\nsound_cues = false\n",
    )
    .unwrap();
    let settings = ClientSettings::load_or_default(&path).expect("old settings load");
    assert_eq!(
        (settings.nickname.as_str(), settings.sound_cues),
        ("Aino", false)
    );
    settings.save(&path).unwrap();
    assert!(!fs::read_to_string(&path).unwrap().contains("roaming"));
}

#[test]
fn default_uses_highest_opus_bitrate() {
    let s = ClientSettings::default();
    assert_eq!(s.opus_bitrate_kbps, MAX_OPUS_BITRATE_KBPS);
    assert_eq!(s.schema_version, SETTINGS_SCHEMA_VERSION);
    assert_eq!(s.voice_mode, DEFAULT_VOICE_MODE);
    assert!(s.auto_install_models);
}

#[test]
fn current_schema_file_keeps_explicit_48_kbps() {
    let path = settings_path("current-48");
    let raw = format!("schema_version = {SETTINGS_SCHEMA_VERSION}\nopus_bitrate_kbps = 48\n");
    fs::write(&path, raw).expect("write");
    let loaded = ClientSettings::load_or_default(&path).expect("load");
    assert_eq!(loaded.opus_bitrate_kbps, 48);
}

#[test]
fn a_saved_v8_password_is_dropped_and_the_file_is_user_only() {
    let path = settings_path("old-password");
    fs::write(
        &path,
        "nickname = \"Aino\"\n\n[[bookmarks]]\nid = \"bm\"\nlabel = \"Home\"\n\
         host = \"example.org\"\nport = 7474\nsaved_password = \"hunter2\"\n",
    )
    .unwrap();
    let settings = ClientSettings::load_or_default(&path).expect("old settings load");
    assert_eq!(settings.bookmarks.len(), 1);
    assert_eq!(settings.bookmarks[0].host, "example.org");
    settings.save(&path).expect("save");
    let saved = fs::read_to_string(&path).unwrap();
    assert!(!saved.contains("hunter2") && !saved.contains("password"));

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn the_device_label_is_never_empty_or_too_long() {
    let mut s = ClientSettings::default();
    assert!(!s.device_label.is_empty());
    let default = s.device_label.clone();
    s.device_label = " \n\t ".into();
    s.sanitize();
    assert_eq!(s.device_label, default);
    s.device_label = format!(" Laptop\n{}", "ä".repeat(60));
    s.sanitize();
    assert!(s.device_label.starts_with("Laptopä"));
    assert!(s.device_label.chars().count() <= MAX_DEVICE_LABEL_CHARS);
    // `jitter_target_ms` was a setting until the jitter buffer became adaptive.
    let old: ClientSettings = toml::from_str("nickname = \"Aino\"\njitter_target_ms = 60").unwrap();
    assert_eq!(old.device_label, default);
}

#[test]
fn share_settings_from_schema_7_keep_a_legal_pair_and_lose_the_manual_rates() {
    let old = |width: u16, height: u16, fps: u8| {
        let path = settings_path(&format!("share-{width}-{fps}"));
        fs::write(
            &path,
            format!(
                "schema_version = 7\nopus_bitrate_kbps = 48\n\
                 screen_share_max_width = {width}\nscreen_share_max_height = {height}\n\
                 screen_share_fps = {fps}\nscreen_share_codec = \"jpeg\"\n\
                 screen_share_jpeg_quality = 60\nscreen_share_bitrate_kbps = 70000\n\
                 screen_share_adaptive_bitrate = false\nscreen_share_audio = false\n\
                 screen_share_audio_app = \"mpv\"\n"
            ),
        )
        .expect("write");
        let loaded = ClientSettings::load_or_default(&path).expect("load");
        loaded.save(&path).expect("save");
        let saved = fs::read_to_string(&path).expect("read");
        for gone in ["share_bitrate", "jpeg", "adaptive", "max_width", "codec"] {
            assert!(!saved.contains(gone), "{gone} survived");
        }
        assert_eq!(
            ClientSettings::load_or_default(&path).expect("again"),
            loaded
        );
        loaded
    };
    let kept = old(2560, 1440, 30);
    assert_eq!(
        kept.screen_share_quality(),
        Quality::new(Resolution::P1440, 30)
    );
    assert!(!kept.screen_share_audio);
    assert_eq!(kept.screen_share_audio_app, "mpv");
    assert_eq!(kept.opus_bitrate_kbps, 48, "voice is a separate matter");
    let default = Quality::new(Resolution::P1080, 60);
    assert_eq!(old(1600, 900, 60).screen_share_quality(), default);
    assert_eq!(old(3840, 2160, 120).screen_share_quality(), default);

    // A pair edited into the file by hand has to exist, too.
    let path = settings_path("share-hand-edited");
    fs::write(
        &path,
        "schema_version = 8\nscreen_share_resolution = \"p2160\"\nscreen_share_fps = 120\n",
    )
    .expect("write");
    let loaded = ClientSettings::load_or_default(&path).expect("load");
    assert_eq!(loaded.screen_share_quality(), default);
}

#[test]
fn nominal_voice_packet_includes_header_and_repairs_old_limits() {
    let mut settings = ClientSettings {
        max_datagram_bytes: 512,
        opus_bitrate_kbps: 128,
        ..Default::default()
    };
    for (frame, bytes) in [
        (OpusFrameDurationMs::Ms10, 178),
        (OpusFrameDurationMs::Ms20, 338),
        (OpusFrameDurationMs::Ms40, 658),
    ] {
        settings.opus_frame_duration = frame;
        settings.sanitize();
        assert_eq!(settings.nominal_voice_bytes(), bytes);
        assert_eq!(settings.max_datagram_bytes, bytes.max(512));
    }
}

#[test]
fn old_v5_v6_tight_defaults_migrate_to_v7_robust_defaults_once() {
    let path = settings_path("frame-duration");
    for (raw, expected_frame, expected_min, expected_max) in [
        (
            "schema_version = 6\nopus_frame_duration = \"ms10\"\njitter_min_ms = 20\njitter_max_ms = 160",
            OpusFrameDurationMs::Ms20,
            40,
            240,
        ),
        (
            "schema_version = 6\nopus_frame_duration = \"ms40\"\njitter_min_ms = 30\njitter_max_ms = 200",
            OpusFrameDurationMs::Ms40,
            30,
            200,
        ),
        (
            "schema_version = 7\nopus_frame_duration = \"ms10\"\njitter_min_ms = 20\njitter_max_ms = 160",
            OpusFrameDurationMs::Ms10,
            20,
            160,
        ),
    ] {
        fs::write(&path, raw).unwrap();
        let settings = ClientSettings::load_or_default(&path).unwrap();
        assert_eq!(settings.opus_frame_duration, expected_frame, "{raw}");
        assert_eq!(
            (settings.jitter_min_ms, settings.jitter_max_ms),
            (expected_min, expected_max),
            "{raw}"
        );
    }
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn a_sound_device_saved_by_name_is_kept_and_a_new_choice_survives_saving() {
    let path = settings_path("sound-devices");
    let old = "schema_version = 5\ninput_device_id = \"Old headset\"\ninput_volume_pct = 70";
    fs::write(&path, old).unwrap();
    let mut settings = ClientSettings::load_or_default(&path).unwrap();
    assert_eq!(
        settings.input_device,
        Some(DeviceChoice::legacy("Old headset"))
    );
    assert_eq!(
        (settings.input_volume_pct, &settings.output_device),
        (70, &None)
    );
    // It isn't connected, so there is nothing to upgrade it to.
    assert!(!settings.upgrade_devices());

    settings.output_device = Some(DeviceChoice {
        id: "wasapi:{0.0.0}.{guid}".into(),
        name: "Speakers".into(),
    });
    settings.save(&path).unwrap();
    assert_eq!(ClientSettings::load_or_default(&path).unwrap(), settings);
    let _ = fs::remove_dir_all(path.parent().unwrap());
}

#[test]
fn devices_of_one_account_have_their_own_volume() {
    let quiet = PeerPreference {
        volume_pct: 40,
        ..PeerPreference::default()
    };
    let (aino, normal) = ([7; 32], PeerPreference::default());
    let mut s = ClientSettings::default();
    // As v8 saved it: for the whole account.
    s.peer_preferences
        .insert(format_pubkey_fingerprint(&aino), quiet);
    assert_eq!(s.peer_preference(&aino, "Laptop"), quiet);
    assert_eq!(s.peer_preference(&aino, "Phone"), quiet);
    assert_eq!(s.peer_preference(&[8; 32], "Phone"), normal);

    // Back to normal on one device sticks, and leaves the other alone.
    s.set_peer_preference(&aino, "Phone", normal);
    s.sanitize();
    assert_eq!(s.peer_preference(&aino, "Phone"), normal);
    assert_eq!(s.peer_preference(&aino, "Laptop"), quiet);

    // An entry that says nothing is not kept.
    s.set_peer_preference(&[8; 32], "Phone", normal);
    s.sanitize();
    assert_eq!(s.peer_preferences.len(), 2);
}

#[test]
fn peer_volume_cap_matches_mixer_gain_cap() {
    assert!(
        (f32::from(MAX_PEER_VOLUME_PCT) / 100.0 - mumina_audio::MAX_SENDER_GAIN).abs()
            < f32::EPSILON
    );
}

#[test]
fn peer_preferences_round_trip_and_sanitize() {
    let path = settings_path("peer-prefs");
    let mut s = ClientSettings::default();
    s.peer_preferences.insert(
        "ed25519:alice".to_string(),
        PeerPreference {
            volume_pct: 1500,
            muted: true,
            screen_share_volume_pct: 40,
            screen_share_muted: false,
        },
    );
    s.peer_preferences
        .insert("ed25519:default".to_string(), PeerPreference::default());
    s.peer_preferences.insert(
        "   ".to_string(),
        PeerPreference {
            volume_pct: 50,
            muted: false,
            screen_share_volume_pct: 100,
            screen_share_muted: false,
        },
    );
    s.sanitize();
    assert_eq!(s.peer_preferences.len(), 1);
    assert_eq!(
        s.peer_preferences["ed25519:alice"].volume_pct,
        MAX_PEER_VOLUME_PCT
    );
    s.save(&path).expect("save");

    let loaded = ClientSettings::load_or_default(&path).expect("load");
    assert_eq!(
        loaded.peer_preferences.get("ed25519:alice"),
        Some(&PeerPreference {
            volume_pct: MAX_PEER_VOLUME_PCT,
            muted: true,
            screen_share_volume_pct: 40,
            screen_share_muted: false,
        })
    );
}
