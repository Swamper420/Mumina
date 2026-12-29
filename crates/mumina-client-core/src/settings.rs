//! Typed client settings (Basic + exhaustive Advanced Mode) persisted as TOML.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::Path;

use mumina_audio::{DeviceChoice, SoundCue, resolve_legacy_choice};
use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::{AccountId, MAX_DEVICE_LABEL_CHARS};
use mumina_video::EncoderPreference;
use serde::{Deserialize, Serialize};

use crate::ClientError;
use crate::share::{Quality, Resolution};

/// Highest configurable file transfer speed limit (1 GiB/s in KiB/s; `0` = unlimited).
pub const MAX_TRANSFER_SPEED_LIMIT_KIB_S: u32 = 1_048_576;

/// Highest Opus voice bitrate the client exposes (and the default). Mono 48 kHz voice is
/// transparent here, and a 40 ms frame (~640 bytes) still fits the default 1200-byte datagram.
pub const MAX_OPUS_BITRATE_KBPS: u16 = 128;

/// Default voice activation mode for fresh installs on this platform.
/// Android defaults to Push-to-Talk (on-screen Hold to talk); desktop defaults to VAD.
#[cfg(target_os = "android")]
pub const DEFAULT_VOICE_MODE: VoiceActivationMode = VoiceActivationMode::PushToTalk;

/// Default voice activation mode for fresh installs on this platform.
/// Android defaults to Push-to-Talk (on-screen Hold to talk); desktop defaults to VAD.
#[cfg(not(target_os = "android"))]
pub const DEFAULT_VOICE_MODE: VoiceActivationMode = VoiceActivationMode::VoiceActivity;

/// Current on-disk settings schema version.
pub const SETTINGS_SCHEMA_VERSION: u32 = 8;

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

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VoiceRedundancyMode {
    /// 1x RED by default, automatically escalating to 2x RED when listeners report loss.
    #[default]
    Auto,
    /// Disable packet-level RED redundancy (still uses Opus in-band FEC if enabled).
    Off,
    /// Always piggyback 1 previous Opus frame (`N-1`).
    Single,
    /// Always piggyback 2 previous Opus frames (`N-1`, `N-2`) when MTU permits.
    Double,
}

impl VoiceRedundancyMode {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        match self {
            Self::Auto => 0,
            Self::Off => 1,
            Self::Single => 2,
            Self::Double => 3,
        }
    }

    #[must_use]
    pub const fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::Off,
            2 => Self::Single,
            3 => Self::Double,
            _ => Self::Auto,
        }
    }

    /// Resolve the active RED depth (`0..=2`) given the SFU's channel advice (`1` or `2`).
    #[must_use]
    pub const fn resolve_depth(self, advised_depth: u8) -> u8 {
        match self {
            Self::Auto => {
                if advised_depth >= 2 {
                    2
                } else {
                    1
                }
            }
            Self::Off => 0,
            Self::Single => 1,
            Self::Double => 2,
        }
    }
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
}

/// Highest local playback volume for one peer's voice (matches `mumina_audio::MAX_SENDER_GAIN`).
pub const MAX_PEER_VOLUME_PCT: u16 = 1000;

/// Starting watch party volume (quiet, so a clip does not drown out voice chat).
pub const DEFAULT_WATCH_PARTY_VOLUME_PCT: u8 = 20;

/// How one sound cue is set.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct SoundPref {
    pub enabled: bool,
    /// 0 to [`MAX_SOUND_VOLUME_PCT`].
    pub volume_pct: u16,
    /// Play the bundled sound even if the active sound pack has one.
    pub bundled: bool,
}

/// The loudest a single cue can be set.
pub const MAX_SOUND_VOLUME_PCT: u16 = 200;
const MAX_SOUND_PREFS: usize = 256;

impl Default for SoundPref {
    fn default() -> Self {
        Self {
            enabled: true,
            volume_pct: 100,
            bundled: false,
        }
    }
}

impl SoundPref {
    /// How `cue` is set until the user changes it.
    #[must_use]
    pub fn of(cue: SoundCue) -> Self {
        Self {
            enabled: cue.on_by_default(),
            ..Self::default()
        }
    }
}

/// How loud somebody plays here. Saved per device, so two devices of one person have sliders of
/// their own (see [`ClientSettings::peer_preference`]).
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
    pub sound_cues: bool,
    pub classic_sounds: bool,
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
            sound_cues: true,
            classic_sounds: false,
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

        if self.dpdfnet_model.trim().is_empty() {
            self.dpdfnet_model = mumina_audio::DEFAULT_DPDFNET_MODEL.to_string();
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

    pub fn load_or_default(path: &Path) -> Result<Self, ClientError> {
        if !path.exists() {
            return Ok(Self::default());
        }
        let raw = fs::read_to_string(path)?;
        let mut settings: Self = toml::from_str(&raw)?;
        if settings.schema_version < 8 {
            settings.set_screen_share_quality(quality_before_v8(&raw));
        }
        // Protocol v10 prioritizes robustness: migrate untouched v5/v6 10 ms + tight jitter
        // defaults once to 20 ms frames and 35–240 ms adaptive jitter limits.
        if settings.schema_version < 7 {
            if settings.opus_frame_duration == OpusFrameDurationMs::Ms10 {
                settings.opus_frame_duration = OpusFrameDurationMs::Ms20;
            }
            if settings.jitter_min_ms == 20 && settings.jitter_max_ms == 160 {
                settings.jitter_min_ms = 40;
                settings.jitter_max_ms = 240;
            }
        }
        settings.schema_version = SETTINGS_SCHEMA_VERSION;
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
}

/// The quality in a settings file from before schema 8, which had free sizes and frame rates (and
/// bitrates and codecs that no longer exist). Anything but a pair of today's table is dropped.
fn quality_before_v8(raw: &str) -> Quality {
    #[derive(Deserialize)]
    #[serde(default)]
    struct Old {
        screen_share_max_width: u16,
        screen_share_max_height: u16,
        screen_share_fps: u8,
    }
    impl Default for Old {
        fn default() -> Self {
            Self {
                screen_share_max_width: 1920,
                screen_share_max_height: 1080,
                screen_share_fps: 60,
            }
        }
    }
    let old: Old = toml::from_str(raw).unwrap_or_default();
    Resolution::from_size(old.screen_share_max_width, old.screen_share_max_height)
        .map(|resolution| Quality::new(resolution, old.screen_share_fps))
        .filter(|quality| quality.video_bps().is_some())
        .unwrap_or(Quality::new(Resolution::P1080, 60))
}

fn clean_device_label(raw: &str) -> String {
    let label: String = raw
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_DEVICE_LABEL_CHARS)
        .collect();
    label.trim().to_string()
}

/// The system's name, cut to what a label may hold.
fn default_device_label() -> String {
    clean_device_label(&crate::device_label::default_device_label())
}

/// Publish a complete file in one rename. A failed autosave must leave the
/// previous settings intact.
pub(crate) fn write_user_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT: AtomicU64 = AtomicU64::new(0);
    let mut options = fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let (temp, mut file) = loop {
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let temp = path.with_extension(format!("{}.{}.tmp", std::process::id(), id));
        match options.open(&temp) {
            Ok(file) => break (temp, file),
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(e),
        }
    };
    let written = file.write_all(bytes);
    drop(file);
    let result = written.and_then(|()| fs::rename(&temp, path));
    if result.is_err() {
        let _ = fs::remove_file(temp);
    }
    result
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
    fn sound_pack_defaults_to_dial_up_and_persists_independently_of_mute() {
        let mut settings: ClientSettings = toml::from_str("sound_cues = false").unwrap();
        assert!(!settings.classic_sounds);
        settings.classic_sounds = true;
        let saved = toml::to_string(&settings).unwrap();
        let restored: ClientSettings = toml::from_str(&saved).unwrap();
        assert!(restored.classic_sounds);
        assert!(!restored.sound_cues);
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
        let old: ClientSettings =
            toml::from_str("nickname = \"Aino\"\njitter_target_ms = 60").unwrap();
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
}
