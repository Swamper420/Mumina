//! Typed client settings (Basic + exhaustive Advanced Mode) persisted as TOML.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use mumina_video::{CodecPreference, EncoderPreference};
use serde::{Deserialize, Serialize};

use crate::ClientError;

/// Highest configurable file transfer speed limit (1 GiB/s in KiB/s; `0` = unlimited).
pub const MAX_TRANSFER_SPEED_LIMIT_KIB_S: u32 = 1_048_576;

/// Highest Opus voice bitrate the client exposes (and the default). Mono 48 kHz voice is
/// transparent here, and a 40 ms frame (~640 bytes) still fits the default 1200-byte datagram.
pub const MAX_OPUS_BITRATE_KBPS: u16 = 128;

/// Current on-disk settings schema version. Bump when a default changes and old files need a
/// one-time migration in [`ClientSettings::migrate`].
pub const SETTINGS_SCHEMA_VERSION: u32 = 4;

/// Settings files written before `schema_version` existed are treated as version 1.
const fn legacy_schema_version() -> u32 {
    1
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceActivationMode {
    PushToTalk,
    VoiceActivity,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DenoiserBackend {
    DpdfNet,
    Bypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OpusFrameDurationMs {
    Ms10,
    Ms20,
    Ms40,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LinuxHotkeyMode {
    Auto,
    WaylandPortal,
    X11,
    Evdev,
}

/// How the desktop UI renders H.264 screen shares.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VideoRenderMode {
    /// Browser WebCodecs hardware decode when the webview supports H.264, else native decode.
    #[default]
    Auto,
    /// Always decode natively with FFmpeg (hardware hwaccel when available).
    Native,
    /// Always use WebCodecs in the webview (fails if H.264 is unsupported there).
    Browser,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerBookmark {
    pub id: String,
    pub label: String,
    pub host: String,
    pub port: u16,
    pub pinned_fingerprint: Option<String>,
    /// Server password remembered for this bookmark (opt-in via "Remember password").
    /// Kept in the user-only settings file and masked in diagnostic bundles.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub saved_password: Option<String>,
}

/// Highest local playback volume for one peer's voice (matches `mumina_audio::MAX_SENDER_GAIN`).
pub const MAX_PEER_VOLUME_PCT: u16 = 1000;

/// Starting watch party volume (quiet, so a clip does not drown out voice chat).
pub const DEFAULT_WATCH_PARTY_VOLUME_PCT: u8 = 20;

/// Persisted per-user audio preferences placed on another peer, keyed by their Ed25519
/// public key fingerprint so volume/mute choices survive reconnects and restarts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PeerPreference {
    pub volume_pct: u16,
    pub muted: bool,
    pub screen_share_volume_pct: u16,
    pub screen_share_muted: bool,
}

impl Default for PeerPreference {
    fn default() -> Self {
        Self {
            volume_pct: 100,
            muted: false,
            screen_share_volume_pct: 100,
            screen_share_muted: false,
        }
    }
}

impl PeerPreference {
    #[must_use]
    pub const fn is_default(&self) -> bool {
        self.volume_pct == 100
            && !self.muted
            && self.screen_share_volume_pct == 100
            && !self.screen_share_muted
    }

    pub fn sanitize(&mut self) {
        self.volume_pct = self.volume_pct.min(MAX_PEER_VOLUME_PCT);
        self.screen_share_volume_pct = self.screen_share_volume_pct.min(200);
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientSettings {
    #[serde(default = "legacy_schema_version")]
    pub schema_version: u32,

    // --- Basic Mode ---
    pub nickname: String,
    pub advanced_mode: bool,
    pub input_device_id: Option<String>,
    pub output_device_id: Option<String>,
    pub input_volume_pct: u16,
    pub output_volume_pct: u16,
    /// Automatically even out how loud each remote peer sounds (per-sender playback AGC).
    pub voice_normalization_enabled: bool,
    pub voice_mode: VoiceActivationMode,
    pub ptt_hotkey: String,
    pub vad_sensitivity_db: f32,
    pub noise_suppression_enabled: bool,
    /// Install the selected DPDFNet model automatically (bundled copy first, then a
    /// SHA-256-verified download) when it is missing.
    pub auto_install_models: bool,
    /// Check GitHub Releases for signed client updates on startup.
    pub auto_check_updates: bool,
    pub desktop_notifications: bool,
    pub sound_cues: bool,
    /// Watch party playback volume (0-100%), remembered from the party panel's slider.
    pub watch_party_volume_pct: u8,
    pub bookmarks: Vec<ServerBookmark>,
    /// Per-user local volume and mute overrides keyed by peer Ed25519 fingerprint.
    #[serde(default)]
    pub peer_preferences: BTreeMap<String, PeerPreference>,

    // --- Advanced Mode: Audio I/O ---
    pub preferred_sample_rate_hz: u32,
    pub audio_buffer_ms: u16,
    pub wasapi_exclusive_mode: bool,
    pub high_pass_filter_hz: u16,
    pub soft_limiter_enabled: bool,
    /// Long-term speech level every peer is normalized toward (dBFS RMS).
    pub voice_normalization_target_dbfs: f32,
    /// Largest boost normalization may give a quiet peer (dB).
    pub voice_normalization_max_boost_db: f32,

    // --- Advanced Mode: DPDFNet Noise Cancellation ---
    pub denoiser_backend: DenoiserBackend,
    pub dpdfnet_model: String,
    pub dpdfnet_attenuation_limit_db: f32,
    pub dpdfnet_wet_mix_pct: u8,

    // --- Advanced Mode: VAD & PTT Fine Tuning ---
    pub vad_open_threshold_db: f32,
    pub vad_close_threshold_db: f32,
    pub vad_hold_ms: u32,
    pub vad_release_ms: u32,
    pub ptt_release_delay_ms: u32,
    pub linux_hotkey_mode: LinuxHotkeyMode,

    // --- Advanced Mode: Opus & Jitter Buffer ---
    pub opus_frame_duration: OpusFrameDurationMs,
    pub opus_bitrate_kbps: u16,
    pub opus_vbr: bool,
    pub opus_inband_fec: bool,
    pub opus_expected_packet_loss_pct: u8,
    pub opus_dtx: bool,
    pub jitter_min_ms: u16,
    pub jitter_target_ms: u16,
    pub jitter_max_ms: u16,

    // --- Advanced Mode: Network & Telemetry ---
    pub quic_keepalive_secs: u16,
    pub max_datagram_bytes: u16,
    pub reconnect_max_backoff_secs: u16,
    pub show_telemetry_overlay: bool,
    /// Maximum file upload speed in KiB/s (`0` = unlimited). Applied live to active transfers.
    pub upload_speed_limit_kib_s: u32,
    /// Maximum file download speed in KiB/s (`0` = unlimited). Applied live to active transfers.
    pub download_speed_limit_kib_s: u32,

    // --- Screen Sharing ---
    pub screen_share_max_width: u16,
    pub screen_share_max_height: u16,
    pub screen_share_fps: u8,
    pub screen_share_jpeg_quality: u8,
    pub screen_share_tile_delta: bool,
    /// H.264 (hardware-first) or the legacy JPEG tile codec.
    pub screen_share_codec: CodecPreference,
    pub screen_share_encoder: EncoderPreference,
    /// Exact FFmpeg encoder to try first (e.g. `h264_nvenc`); empty = automatic.
    pub screen_share_forced_encoder: String,
    /// Target (maximum) H.264 bitrate.
    pub screen_share_bitrate_kbps: u32,
    /// Lower the bitrate automatically when the uplink or a watcher falls behind.
    pub screen_share_adaptive_bitrate: bool,
    /// Periodic IDR safety net; watchers also get on-demand keyframes when they join.
    pub screen_share_keyframe_interval_secs: u16,
    /// Fastest encoder presets (gameplay) instead of best compression.
    pub screen_share_low_latency: bool,
    /// Share sound along with the screen (pre-ticks the box in the Share Screen dialog).
    pub screen_share_audio: bool,
    /// Linux: application last chosen to share sound from (PipeWire app key); empty = none.
    pub screen_share_audio_app: String,
    /// Use GPU decoding (VA-API / D3D11VA / NVDEC) for watched streams.
    pub video_hardware_decode: bool,
    pub video_render_mode: VideoRenderMode,

    // --- Advanced Mode: Diagnostics ---
    pub log_level: String,
}

impl Default for ClientSettings {
    fn default() -> Self {
        Self {
            schema_version: SETTINGS_SCHEMA_VERSION,
            nickname: "Guest".to_string(),
            advanced_mode: false,
            input_device_id: None,
            output_device_id: None,
            input_volume_pct: 100,
            output_volume_pct: 100,
            voice_normalization_enabled: true,
            voice_mode: VoiceActivationMode::PushToTalk,
            ptt_hotkey: "ControlLeft".to_string(),
            vad_sensitivity_db: -38.0,
            noise_suppression_enabled: true,
            auto_install_models: true,
            auto_check_updates: true,
            desktop_notifications: true,
            sound_cues: true,
            watch_party_volume_pct: DEFAULT_WATCH_PARTY_VOLUME_PCT,
            bookmarks: vec![ServerBookmark {
                id: "local-dev".to_string(),
                label: "Local Test Server".to_string(),
                host: "127.0.0.1".to_string(),
                port: mumina_net::DEFAULT_PORT,
                pinned_fingerprint: None,
                saved_password: None,
            }],
            peer_preferences: BTreeMap::new(),
            preferred_sample_rate_hz: mumina_audio::INTERNAL_SAMPLE_RATE_HZ,
            audio_buffer_ms: 10,
            wasapi_exclusive_mode: false,
            high_pass_filter_hz: 80,
            soft_limiter_enabled: true,
            voice_normalization_target_dbfs: mumina_audio::normalizer::DEFAULT_TARGET_DBFS,
            voice_normalization_max_boost_db: mumina_audio::normalizer::DEFAULT_MAX_BOOST_DB,
            denoiser_backend: DenoiserBackend::DpdfNet,
            dpdfnet_model: "dpdfnet2_48khz_hr".to_string(),
            dpdfnet_attenuation_limit_db: 100.0,
            dpdfnet_wet_mix_pct: 100,
            vad_open_threshold_db: -36.0,
            vad_close_threshold_db: -44.0,
            vad_hold_ms: 250,
            vad_release_ms: 80,
            ptt_release_delay_ms: 120,
            linux_hotkey_mode: LinuxHotkeyMode::Auto,
            opus_frame_duration: OpusFrameDurationMs::Ms20,
            opus_bitrate_kbps: MAX_OPUS_BITRATE_KBPS,
            opus_vbr: true,
            opus_inband_fec: true,
            opus_expected_packet_loss_pct: 5,
            opus_dtx: true,
            jitter_min_ms: 20,
            jitter_target_ms: 40,
            jitter_max_ms: 160,
            quic_keepalive_secs: mumina_net::DEFAULT_KEEPALIVE_SECS,
            max_datagram_bytes: 1200,
            reconnect_max_backoff_secs: 15,
            show_telemetry_overlay: false,
            upload_speed_limit_kib_s: 0,
            download_speed_limit_kib_s: 0,
            screen_share_max_width: 1920,
            screen_share_max_height: 1080,
            screen_share_fps: 60,
            screen_share_jpeg_quality: 75,
            screen_share_tile_delta: true,
            screen_share_codec: CodecPreference::H264,
            screen_share_encoder: EncoderPreference::Auto,
            screen_share_forced_encoder: String::new(),
            screen_share_bitrate_kbps: 8000,
            screen_share_adaptive_bitrate: true,
            screen_share_keyframe_interval_secs: 5,
            screen_share_low_latency: true,
            screen_share_audio: true,
            screen_share_audio_app: String::new(),
            video_hardware_decode: true,
            video_render_mode: VideoRenderMode::Auto,
            log_level: "info".to_string(),
        }
    }
}

impl ClientSettings {
    /// Upgrade settings written by an older client to the current schema, changing only
    /// values the user never customised (i.e. values still equal to the old default).
    pub fn migrate(&mut self) {
        if self.schema_version < 2 {
            // v1 defaulted to 48 kbps; v2 defaults to the highest quality voice bitrate.
            if self.opus_bitrate_kbps == 48 {
                self.opus_bitrate_kbps = MAX_OPUS_BITRATE_KBPS;
            }
        }
        if self.schema_version < 3 {
            // v3 switched screen sharing to hardware H.264: 1080p60 replaces the JPEG-era
            // 720p15 defaults (only when the user never changed them).
            if self.screen_share_fps == 15 {
                self.screen_share_fps = 60;
            }
            if self.screen_share_max_width == 1280 && self.screen_share_max_height == 720 {
                self.screen_share_max_width = 1920;
                self.screen_share_max_height = 1080;
            }
        }
        if self.schema_version < 4 && self.quic_keepalive_secs == 10 {
            self.quic_keepalive_secs = mumina_net::DEFAULT_KEEPALIVE_SECS;
        }
        self.schema_version = SETTINGS_SCHEMA_VERSION;
    }

    /// Playback level normalization parameters for the voice mixer (sanitized).
    #[must_use]
    pub fn normalizer_config(&self) -> mumina_audio::NormalizerConfig {
        mumina_audio::NormalizerConfig {
            enabled: self.voice_normalization_enabled,
            target_dbfs: self.voice_normalization_target_dbfs,
            max_boost_db: self.voice_normalization_max_boost_db,
        }
        .sanitized()
    }

    /// Clamp invariants so corrupted or out-of-range UI inputs stay safe.
    pub fn sanitize(&mut self) {
        self.nickname = self.nickname.trim().chars().take(32).collect();
        if self.nickname.is_empty() {
            self.nickname = "Guest".to_string();
        }
        self.input_volume_pct = self.input_volume_pct.min(200);
        self.output_volume_pct = self.output_volume_pct.min(200);
        self.peer_preferences.retain(|fp, pref| {
            pref.sanitize();
            !fp.trim().is_empty() && !pref.is_default()
        });

        if self.preferred_sample_rate_hz != 44_100 && self.preferred_sample_rate_hz != 48_000 {
            self.preferred_sample_rate_hz = mumina_audio::INTERNAL_SAMPLE_RATE_HZ;
        }
        self.audio_buffer_ms = self.audio_buffer_ms.clamp(5, 60);
        self.watch_party_volume_pct = self.watch_party_volume_pct.min(100);
        self.high_pass_filter_hz = self.high_pass_filter_hz.min(300);

        if !self.dpdfnet_attenuation_limit_db.is_finite() {
            self.dpdfnet_attenuation_limit_db = 100.0;
        } else {
            self.dpdfnet_attenuation_limit_db = self.dpdfnet_attenuation_limit_db.clamp(6.0, 100.0);
        }
        self.dpdfnet_wet_mix_pct = self.dpdfnet_wet_mix_pct.min(100);

        let normalizer = self.normalizer_config();
        self.voice_normalization_target_dbfs = normalizer.target_dbfs;
        self.voice_normalization_max_boost_db = normalizer.max_boost_db;

        if !self.vad_sensitivity_db.is_finite() {
            self.vad_sensitivity_db = -38.0;
        } else {
            self.vad_sensitivity_db = self.vad_sensitivity_db.clamp(-80.0, 0.0);
        }
        if !self.vad_open_threshold_db.is_finite() {
            self.vad_open_threshold_db = -36.0;
        } else {
            self.vad_open_threshold_db = self.vad_open_threshold_db.clamp(-80.0, 0.0);
        }
        if !self.vad_close_threshold_db.is_finite() {
            self.vad_close_threshold_db = -44.0;
        }
        self.vad_close_threshold_db = self
            .vad_close_threshold_db
            .clamp(-80.0, self.vad_open_threshold_db);
        self.vad_hold_ms = self.vad_hold_ms.min(2000);
        self.vad_release_ms = self.vad_release_ms.min(500);
        self.ptt_release_delay_ms = self.ptt_release_delay_ms.min(1000);

        self.opus_bitrate_kbps = self.opus_bitrate_kbps.clamp(16, MAX_OPUS_BITRATE_KBPS);
        self.opus_expected_packet_loss_pct = self.opus_expected_packet_loss_pct.min(50);
        self.jitter_min_ms = self.jitter_min_ms.clamp(10, 120);
        self.jitter_max_ms = self.jitter_max_ms.clamp(self.jitter_min_ms, 500);
        self.jitter_target_ms = self
            .jitter_target_ms
            .clamp(self.jitter_min_ms, self.jitter_max_ms);

        self.quic_keepalive_secs = self.quic_keepalive_secs.clamp(2, 60);
        self.max_datagram_bytes = self.max_datagram_bytes.clamp(512, 1450);
        self.reconnect_max_backoff_secs = self.reconnect_max_backoff_secs.clamp(2, 120);
        self.upload_speed_limit_kib_s = self
            .upload_speed_limit_kib_s
            .min(MAX_TRANSFER_SPEED_LIMIT_KIB_S);
        self.download_speed_limit_kib_s = self
            .download_speed_limit_kib_s
            .min(MAX_TRANSFER_SPEED_LIMIT_KIB_S);

        self.screen_share_max_width = self.screen_share_max_width.clamp(320, 3840) & !1;
        self.screen_share_max_height = self.screen_share_max_height.clamp(240, 2160) & !1;
        self.screen_share_fps = self.screen_share_fps.clamp(1, 120);
        self.screen_share_jpeg_quality = self.screen_share_jpeg_quality.clamp(30, 95);
        self.screen_share_bitrate_kbps = self.screen_share_bitrate_kbps.clamp(500, 80_000);
        self.screen_share_keyframe_interval_secs =
            self.screen_share_keyframe_interval_secs.clamp(1, 30);
        self.screen_share_forced_encoder = self
            .screen_share_forced_encoder
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | ':'))
            .take(32)
            .collect();
        self.screen_share_audio_app = self
            .screen_share_audio_app
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(128)
            .collect();

        let lvl = self.log_level.trim().to_ascii_lowercase();
        self.log_level = match lvl.as_str() {
            "error" | "warn" | "info" | "debug" | "trace" => lvl,
            _ => "info".to_string(),
        };
    }

    pub fn load_or_default(path: &Path) -> Result<Self, ClientError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)?;
        let mut settings: Self = toml::from_str(&raw)?;
        settings.migrate();
        settings.sanitize();
        Ok(settings)
    }

    pub fn save(&self, path: &Path) -> Result<(), ClientError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let rendered = toml::to_string_pretty(self)?;
        write_user_private(path, rendered.as_bytes())?;
        Ok(())
    }

    /// Copy of these settings with secrets (saved server passwords) masked, for diagnostics.
    #[must_use]
    pub fn redacted(&self) -> Self {
        let mut out = self.clone();
        for bm in &mut out.bookmarks {
            if bm.saved_password.is_some() {
                bm.saved_password = Some("[REDACTED]".to_string());
            }
        }
        out
    }
}

/// Write `bytes` so only the current user can read them: the settings file may hold saved
/// server passwords. Pre-existing files are tightened too.
#[cfg(unix)]
fn write_user_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};

    let mut file = fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
    file.set_permissions(fs::Permissions::from_mode(0o600))?;
    file.write_all(bytes)
}

/// On Windows the settings live under the per-user `%APPDATA%`, which is user-only by ACL.
#[cfg(not(unix))]
fn write_user_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    fs::write(path, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings_path(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("mumina-settings-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("create temp dir");
        dir.join("settings.toml")
    }

    #[test]
    fn default_uses_highest_opus_bitrate() {
        let s = ClientSettings::default();
        assert_eq!(s.opus_bitrate_kbps, MAX_OPUS_BITRATE_KBPS);
        assert_eq!(s.schema_version, SETTINGS_SCHEMA_VERSION);
        assert!(s.auto_install_models);
    }

    #[test]
    fn legacy_file_with_old_default_bitrate_is_migrated() {
        let path = settings_path("legacy-default");
        fs::write(&path, "nickname = \"Old\"\nopus_bitrate_kbps = 48\n").expect("write");
        let loaded = ClientSettings::load_or_default(&path).expect("load");
        assert_eq!(loaded.opus_bitrate_kbps, MAX_OPUS_BITRATE_KBPS);
        assert_eq!(loaded.schema_version, SETTINGS_SCHEMA_VERSION);
    }

    #[test]
    fn legacy_file_with_custom_bitrate_is_preserved() {
        let path = settings_path("legacy-custom");
        fs::write(&path, "opus_bitrate_kbps = 64\n").expect("write");
        let loaded = ClientSettings::load_or_default(&path).expect("load");
        assert_eq!(loaded.opus_bitrate_kbps, 64);
    }

    #[test]
    fn legacy_jpeg_era_screen_share_defaults_upgrade_to_1080p60() {
        let path = settings_path("legacy-screen");
        fs::write(
            &path,
            "schema_version = 2\nscreen_share_fps = 15\nscreen_share_max_width = 1280\nscreen_share_max_height = 720\n",
        )
        .expect("write");
        let loaded = ClientSettings::load_or_default(&path).expect("load");
        assert_eq!(loaded.screen_share_fps, 60);
        assert_eq!(
            (
                loaded.screen_share_max_width,
                loaded.screen_share_max_height
            ),
            (1920, 1080)
        );
        assert_eq!(loaded.screen_share_codec, CodecPreference::H264);

        let custom = settings_path("custom-screen");
        fs::write(&custom, "schema_version = 2\nscreen_share_fps = 24\n").expect("write");
        assert_eq!(
            ClientSettings::load_or_default(&custom)
                .expect("load")
                .screen_share_fps,
            24
        );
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
    fn saved_passwords_are_redacted_and_settings_file_is_user_only() {
        let dir = std::env::temp_dir().join(format!("mumina-settings-pw-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let path = dir.join("settings.toml");

        let mut s = ClientSettings::default();
        s.bookmarks[0].saved_password = Some("hunter2".to_string());
        s.save(&path).expect("save");

        let loaded = ClientSettings::load_or_default(&path).expect("load");
        assert_eq!(
            loaded.bookmarks[0].saved_password.as_deref(),
            Some("hunter2")
        );
        let redacted = loaded.redacted();
        assert_eq!(
            redacted.bookmarks[0].saved_password.as_deref(),
            Some("[REDACTED]")
        );
        assert!(
            !toml::to_string(&redacted)
                .expect("toml")
                .contains("hunter2")
        );

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&path).expect("meta").permissions().mode() & 0o777;
            assert_eq!(mode, 0o600);
        }
        let _ = fs::remove_dir_all(&dir);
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

    #[test]
    fn legacy_keepalive_migrates_to_fast_dead_peer_detection() {
        let path = settings_path("legacy-ka");
        fs::write(&path, "schema_version = 3\nquic_keepalive_secs = 10\n").expect("write");
        let loaded = ClientSettings::load_or_default(&path).expect("load");
        assert_eq!(
            loaded.quic_keepalive_secs,
            mumina_net::DEFAULT_KEEPALIVE_SECS
        );
        assert_eq!(loaded.schema_version, SETTINGS_SCHEMA_VERSION);

        let custom = settings_path("current-ka");
        let raw = format!("schema_version = {SETTINGS_SCHEMA_VERSION}\nquic_keepalive_secs = 10\n");
        fs::write(&custom, raw).expect("write");
        let loaded_custom = ClientSettings::load_or_default(&custom).expect("load");
        assert_eq!(loaded_custom.quic_keepalive_secs, 10);
    }
}
