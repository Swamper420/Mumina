//! Value types, enums, and constants for [`super::ClientSettings`].

use mumina_audio::SoundCue;
use serde::{Deserialize, Serialize};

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

/// Highest local playback volume for one peer's voice (matches `mumina_audio::MAX_SENDER_GAIN`).
pub const MAX_PEER_VOLUME_PCT: u16 = 1000;

/// Starting watch party volume (quiet, so a clip does not drown out voice chat).
pub const DEFAULT_WATCH_PARTY_VOLUME_PCT: u8 = 20;

/// The loudest a single cue can be set.
pub const MAX_SOUND_VOLUME_PCT: u16 = 200;
pub(super) const MAX_SOUND_PREFS: usize = 256;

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
/// their own (see [`super::ClientSettings::peer_preference`]).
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
