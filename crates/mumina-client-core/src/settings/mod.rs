//! Typed client settings (Basic + exhaustive Advanced Mode) persisted as TOML.

use std::collections::{BTreeMap, BTreeSet};

use mumina_audio::{DeviceChoice, SoundCue, resolve_legacy_choice};
use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::AccountId;
use mumina_video::EncoderPreference;
use serde::{Deserialize, Serialize};

use crate::share::{Quality, Resolution};

mod migrate;
mod types;

pub(crate) use migrate::write_user_private;
use migrate::{clean_device_label, default_device_label};
pub use types::*;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ClientSettings {
    pub schema_version: u32,

    // --- Basic Mode ---
    /// Suggested display name when creating an account.
    pub nickname: String,
    /// What this device is called in the account's device list.
    pub device_label: String,
    pub advanced_mode: bool,
    /// `None` is the system default.
    #[serde(alias = "input_device_id")]
    pub input_device: Option<DeviceChoice>,
    #[serde(alias = "output_device_id")]
    pub output_device: Option<DeviceChoice>,
    pub input_volume_pct: u16,
    pub output_volume_pct: u16,
    /// Automatically even out how loud each remote peer sounds (per-sender playback AGC).
    pub voice_normalization_enabled: bool,
    pub voice_mode: VoiceActivationMode,
    pub ptt_hotkey: String,
    pub vad_sensitivity_db: f32,
    pub noise_suppression_enabled: bool,
    /// Take out of the microphone what our own speakers play. Delays the voice by about 9 ms, so
    /// it is only on by default on phones, which mostly use their loudspeaker.
    pub echo_cancellation: bool,
    /// Install the selected DPDFNet model automatically (bundled copy first, then a
    /// SHA-256-verified download) when it is missing.
    pub auto_install_models: bool,
    /// Check GitHub Releases for signed client updates on startup.
    pub auto_check_updates: bool,
    pub desktop_notifications: bool,
    /// Take the location, camera details and other hidden data out of photos, and the location
    /// out of videos, before they are sent.
    pub remove_hidden_data: bool,
    pub sound_cues: bool,
    pub minimize_to_tray: bool,
    pub close_to_tray: bool,
    pub mute_hotkey: String,
    pub deafen_hotkey: String,
    pub mute_bots_hotkey: String,
    /// Which cues are off, louder or quieter, by `SoundCue::file_stem`. Cues that aren't listed
    /// have [`SoundPref::of`].
    pub sounds: BTreeMap<String, SoundPref>,
    /// The sound pack in use, by its id in the pack folder.
    pub sound_pack: Option<String>,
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
    pub voice_redundancy: VoiceRedundancyMode,
    pub jitter_min_ms: u16,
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
    /// Last picked quality. Only a wish: what a share may use is decided when it is set up.
    pub screen_share_resolution: Resolution,
    pub screen_share_fps: u8,
    pub screen_share_encoder: EncoderPreference,
    /// Exact FFmpeg encoder to try first (e.g. `h264_nvenc`); empty = automatic.
    pub screen_share_forced_encoder: String,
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
            device_label: default_device_label(),
            advanced_mode: false,
            input_device: None,
            output_device: None,
            input_volume_pct: 100,
            output_volume_pct: 100,
            voice_normalization_enabled: true,
            voice_mode: DEFAULT_VOICE_MODE,
            ptt_hotkey: "ControlLeft".to_string(),
            vad_sensitivity_db: -38.0,
            noise_suppression_enabled: true,
            echo_cancellation: cfg!(target_os = "android"),
            auto_install_models: true,
            auto_check_updates: true,
            desktop_notifications: true,
            remove_hidden_data: true,
            sound_cues: true,
            minimize_to_tray: bool::default(),
            close_to_tray: bool::default(),
            mute_hotkey: String::default(),
            deafen_hotkey: String::default(),
            mute_bots_hotkey: String::default(),
            sounds: BTreeMap::new(),
            sound_pack: None,
            watch_party_volume_pct: DEFAULT_WATCH_PARTY_VOLUME_PCT,
            bookmarks: vec![ServerBookmark {
                id: "local-dev".to_string(),
                label: "Local Test Server".to_string(),
                host: "127.0.0.1".to_string(),
                port: mumina_net::DEFAULT_PORT,
                pinned_fingerprint: None,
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
            dpdfnet_model: mumina_audio::DEFAULT_DPDFNET_MODEL.to_string(),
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
            voice_redundancy: VoiceRedundancyMode::Auto,
            jitter_min_ms: 40,
            jitter_max_ms: 240,
            quic_keepalive_secs: mumina_net::DEFAULT_KEEPALIVE_SECS,
            max_datagram_bytes: 1200,
            reconnect_max_backoff_secs: 15,
            show_telemetry_overlay: false,
            upload_speed_limit_kib_s: 0,
            download_speed_limit_kib_s: 0,
            screen_share_resolution: Resolution::P1080,
            screen_share_fps: 60,
            screen_share_encoder: EncoderPreference::Auto,
            screen_share_forced_encoder: String::new(),
            screen_share_audio: true,
            screen_share_audio_app: String::new(),
            video_hardware_decode: true,
            video_render_mode: VideoRenderMode::Auto,
            log_level: "info".to_string(),
        }
    }
}

impl ClientSettings {
    /// Nominal payload plus wire header. VBR peaks are counted at send time.
    pub(crate) fn nominal_voice_bytes(&self) -> u16 {
        let ms = match self.opus_frame_duration {
            OpusFrameDurationMs::Ms10 => 10,
            OpusFrameDurationMs::Ms20 => 20,
            OpusFrameDurationMs::Ms40 => 40,
        };
        (self.opus_bitrate_kbps.clamp(16, MAX_OPUS_BITRATE_KBPS) * ms).div_ceil(8)
            + mumina_protocol::VOICE_DATAGRAM_HEADER_LEN as u16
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
        for key in [
            &mut self.mute_hotkey,
            &mut self.deafen_hotkey,
            &mut self.mute_bots_hotkey,
        ] {
            *key = crate::normalize_keybind(key).unwrap_or_default();
        }
        self.nickname = self.nickname.trim().chars().take(32).collect();
        if self.nickname.is_empty() {
            self.nickname = "Guest".to_string();
        }
        self.device_label = clean_device_label(&self.device_label);
        if self.device_label.is_empty() {
            self.device_label = default_device_label();
        }
        self.input_volume_pct = self.input_volume_pct.min(200);
        self.output_volume_pct = self.output_volume_pct.min(200);
        let accounts: BTreeSet<String> = self
            .peer_preferences
            .iter()
            .filter(|(key, pref)| !key.contains('/') && !pref.is_default())
            .map(|(key, _)| key.clone())
            .collect();
        self.peer_preferences.retain(|key, pref| {
            pref.sanitize();
            // A device set back to normal still has to win over its account's own entry.
            let hides_account = key
                .split_once('/')
                .is_some_and(|(a, _)| accounts.contains(a));
            !key.trim().is_empty() && (!pref.is_default() || hides_account)
        });

        // Entries of cues this version doesn't know are kept for the one that wrote them.
        self.sounds.retain(|stem, pref| {
            pref.volume_pct = pref.volume_pct.min(MAX_SOUND_VOLUME_PCT);
            match SoundCue::from_stem(stem) {
                Some(cue) => *pref != SoundPref::of(cue),
                None => stem.len() <= 64,
            }
        });
        while self.sounds.len() > MAX_SOUND_PREFS {
            self.sounds.pop_last();
        }
        if self
            .sound_pack
            .as_ref()
            .is_some_and(|id| !crate::sound_pack::valid_pack_id(id))
        {
            self.sound_pack = None;
        }

        if self.preferred_sample_rate_hz != 44_100 && self.preferred_sample_rate_hz != 48_000 {
            self.preferred_sample_rate_hz = mumina_audio::INTERNAL_SAMPLE_RATE_HZ;
        }
        self.audio_buffer_ms = self.audio_buffer_ms.clamp(5, 60);
        self.watch_party_volume_pct = self.watch_party_volume_pct.min(100);
        self.high_pass_filter_hz = self.high_pass_filter_hz.min(300);

        let model = self.dpdfnet_model.trim();
        if model.is_empty() || mumina_audio::find_model(model).is_none() {
            self.dpdfnet_model = mumina_audio::DEFAULT_DPDFNET_MODEL.to_string();
        } else if model != self.dpdfnet_model {
            self.dpdfnet_model = model.to_string();
        }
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
        self.jitter_min_ms = self.jitter_min_ms.clamp(15, 160);
        self.jitter_max_ms = self.jitter_max_ms.clamp(self.jitter_min_ms, 500);

        self.quic_keepalive_secs = self.quic_keepalive_secs.clamp(2, 60);
        self.max_datagram_bytes = self
            .max_datagram_bytes
            .clamp(self.nominal_voice_bytes().max(512), 1450);
        self.reconnect_max_backoff_secs = self.reconnect_max_backoff_secs.clamp(2, 120);
        self.upload_speed_limit_kib_s = self
            .upload_speed_limit_kib_s
            .min(MAX_TRANSFER_SPEED_LIMIT_KIB_S);
        self.download_speed_limit_kib_s = self
            .download_speed_limit_kib_s
            .min(MAX_TRANSFER_SPEED_LIMIT_KIB_S);

        if self.screen_share_quality().video_bps().is_none() {
            self.set_screen_share_quality(Quality::new(Resolution::P1080, 60));
        }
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

    /// The quality picked for the last screen share.
    #[must_use]
    pub const fn screen_share_quality(&self) -> Quality {
        Quality::new(self.screen_share_resolution, self.screen_share_fps)
    }

    pub const fn set_screen_share_quality(&mut self, quality: Quality) {
        self.screen_share_resolution = quality.resolution;
        self.screen_share_fps = quality.fps;
    }

    /// How loud `device_label` of `account` plays here. A device never touched plays the way
    /// its account does, which is where versions before v9 kept these.
    #[must_use]
    pub fn peer_preference(&self, account: &AccountId, device_label: &str) -> PeerPreference {
        let account = format_pubkey_fingerprint(account);
        self.peer_preferences
            .get(&format!("{account}/{device_label}"))
            .or_else(|| self.peer_preferences.get(&account))
            .copied()
            .unwrap_or_default()
    }

    /// Remember how loud one device of `account` plays. [`Self::sanitize`] drops entries that
    /// say nothing.
    pub fn set_peer_preference(
        &mut self,
        account: &AccountId,
        device_label: &str,
        pref: PeerPreference,
    ) {
        let account = format_pubkey_fingerprint(account);
        self.peer_preferences
            .insert(format!("{account}/{device_label}"), pref);
    }

    /// How `cue` is set.
    #[must_use]
    pub fn sound_pref(&self, cue: SoundCue) -> SoundPref {
        self.sounds
            .get(cue.file_stem())
            .copied()
            .unwrap_or_else(|| SoundPref::of(cue))
    }

    pub fn set_sound_pref(&mut self, cue: SoundCue, pref: SoundPref) {
        self.sounds.insert(cue.file_stem().to_string(), pref);
    }

    /// Make devices saved by an older version identify one device, as far as they are connected.
    /// Returns whether anything changed.
    pub(crate) fn upgrade_devices(&mut self) -> bool {
        let mut changed = false;
        for (is_input, saved) in [
            (true, &mut self.input_device),
            (false, &mut self.output_device),
        ] {
            let resolved = saved
                .as_ref()
                .and_then(|choice| resolve_legacy_choice(is_input, choice));
            if resolved.is_some() {
                *saved = resolved;
                changed = true;
            }
        }
        changed
    }
}

#[cfg(test)]
mod tests;
