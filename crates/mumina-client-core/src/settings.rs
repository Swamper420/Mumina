//! Typed client settings (Basic + exhaustive Advanced Mode) persisted as TOML.

use std::fs;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::ClientError;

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

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerBookmark {
    pub id: String,
    pub label: String,
    pub host: String,
    pub port: u16,
    pub pinned_fingerprint: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientSettings {
    // --- Basic Mode ---
    pub nickname: String,
    pub advanced_mode: bool,
    pub input_device_id: Option<String>,
    pub output_device_id: Option<String>,
    pub input_volume_pct: u16,
    pub output_volume_pct: u16,
    pub voice_mode: VoiceActivationMode,
    pub ptt_hotkey: String,
    pub vad_sensitivity_db: f32,
    pub noise_suppression_enabled: bool,
    pub desktop_notifications: bool,
    pub sound_cues: bool,
    pub bookmarks: Vec<ServerBookmark>,

    // --- Advanced Mode: Audio I/O ---
    pub preferred_sample_rate_hz: u32,
    pub audio_buffer_ms: u16,
    pub wasapi_exclusive_mode: bool,
    pub high_pass_filter_hz: u16,
    pub soft_limiter_enabled: bool,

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

    // --- Advanced Mode: Diagnostics ---
    pub log_level: String,
}

impl Default for ClientSettings {
    fn default() -> Self {
        Self {
            nickname: "Guest".to_string(),
            advanced_mode: false,
            input_device_id: None,
            output_device_id: None,
            input_volume_pct: 100,
            output_volume_pct: 100,
            voice_mode: VoiceActivationMode::PushToTalk,
            ptt_hotkey: "ControlLeft".to_string(),
            vad_sensitivity_db: -38.0,
            noise_suppression_enabled: true,
            desktop_notifications: true,
            sound_cues: true,
            bookmarks: vec![ServerBookmark {
                id: "local-dev".to_string(),
                label: "Local Test Server".to_string(),
                host: "127.0.0.1".to_string(),
                port: mumina_net::DEFAULT_PORT,
                pinned_fingerprint: None,
            }],
            preferred_sample_rate_hz: mumina_audio::INTERNAL_SAMPLE_RATE_HZ,
            audio_buffer_ms: 10,
            wasapi_exclusive_mode: false,
            high_pass_filter_hz: 80,
            soft_limiter_enabled: true,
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
            opus_bitrate_kbps: 48,
            opus_vbr: true,
            opus_inband_fec: true,
            opus_expected_packet_loss_pct: 5,
            opus_dtx: true,
            jitter_min_ms: 20,
            jitter_target_ms: 40,
            jitter_max_ms: 160,
            quic_keepalive_secs: 10,
            max_datagram_bytes: 1200,
            reconnect_max_backoff_secs: 15,
            show_telemetry_overlay: false,
            log_level: "info".to_string(),
        }
    }
}

impl ClientSettings {
    /// Clamp invariants so corrupted or out-of-range UI inputs stay safe.
    pub fn sanitize(&mut self) {
        self.nickname = self.nickname.trim().chars().take(32).collect();
        if self.nickname.is_empty() {
            self.nickname = "Guest".to_string();
        }
        self.input_volume_pct = self.input_volume_pct.min(200);
        self.output_volume_pct = self.output_volume_pct.min(200);

        if self.preferred_sample_rate_hz != 44_100 && self.preferred_sample_rate_hz != 48_000 {
            self.preferred_sample_rate_hz = mumina_audio::INTERNAL_SAMPLE_RATE_HZ;
        }
        self.audio_buffer_ms = self.audio_buffer_ms.clamp(5, 60);
        self.high_pass_filter_hz = self.high_pass_filter_hz.min(300);

        if !self.dpdfnet_attenuation_limit_db.is_finite() {
            self.dpdfnet_attenuation_limit_db = 100.0;
        } else {
            self.dpdfnet_attenuation_limit_db = self.dpdfnet_attenuation_limit_db.clamp(6.0, 100.0);
        }
        self.dpdfnet_wet_mix_pct = self.dpdfnet_wet_mix_pct.min(100);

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

        self.opus_bitrate_kbps = self.opus_bitrate_kbps.clamp(16, 128);
        self.opus_expected_packet_loss_pct = self.opus_expected_packet_loss_pct.min(50);
        self.jitter_min_ms = self.jitter_min_ms.clamp(10, 120);
        self.jitter_max_ms = self.jitter_max_ms.clamp(self.jitter_min_ms, 500);
        self.jitter_target_ms = self
            .jitter_target_ms
            .clamp(self.jitter_min_ms, self.jitter_max_ms);

        self.quic_keepalive_secs = self.quic_keepalive_secs.clamp(2, 60);
        self.max_datagram_bytes = self.max_datagram_bytes.clamp(512, 1450);
        self.reconnect_max_backoff_secs = self.reconnect_max_backoff_secs.clamp(2, 120);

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
        settings.sanitize();
        Ok(settings)
    }

    pub fn save(&self, path: &Path) -> Result<(), ClientError> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let rendered = toml::to_string_pretty(self)?;
        fs::write(path, rendered)?;
        Ok(())
    }
}
