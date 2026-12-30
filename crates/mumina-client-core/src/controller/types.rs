//! Public DTOs, snapshot structs, and events for `ClientController`.

use mumina_audio::{AudioDeviceInventory, DenoiserStatus};
use mumina_protocol::{
    AccountEvent, AccountId, ChannelId, ChannelInfo, Role, ScreenShareInfo, ServerCapabilities,
    SessionId,
};
use serde::{Deserialize, Serialize};

use crate::ConnectionState;
use crate::chat::{ChatMessageDeletedEvent, ChatMessageView};
use crate::hotkeys::HotkeyBackendStatus;
use crate::models::ModelInstallStatus;
use crate::session::AccountSnapshot;
use crate::settings::ClientSettings;
use crate::video::VideoStreamTelemetry;

use super::invite::ConnectCredential;
use super::watch_party::WatchPartyPlayerView;

/// Peer view DTO exposed to the UI channel tree. One per connection: an account that is
/// online on two devices has two.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerView {
    /// The account id (what chat senders and mentions carry), the same for all its devices.
    pub pubkey: AccountId,
    pub session_id: SessionId,
    /// Fingerprint of the account id, the key of avatars.
    pub pubkey_fingerprint: String,
    /// Unique on the server; `@username` mentions the account.
    #[serde(default)]
    pub username: String,
    /// The account's display name.
    pub nickname: String,
    /// Which of the account's devices this is.
    #[serde(default)]
    pub device_label: String,
    pub channel_id: Option<ChannelId>,
    pub self_muted: bool,
    pub self_deafened: bool,
    pub server_muted: bool,
    pub is_admin: bool,
    #[serde(default)]
    pub is_superuser: bool,
    pub speaking: bool,
    pub local_volume_pct: u16,
    pub local_muted: bool,
    #[serde(default = "default_volume_pct")]
    pub screen_share_volume_pct: u16,
    #[serde(default)]
    pub screen_share_muted: bool,
    #[serde(default)]
    pub screen_sharing: bool,
    #[serde(default)]
    pub is_bot: bool,
}

const fn default_volume_pct() -> u16 {
    100
}

/// Complete client state snapshot pushed to the desktop UI or headless test harness.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientSnapshot {
    pub app_version: String,
    /// Fingerprint of this device's key (not of the account).
    pub identity_fingerprint: String,
    /// The account we are signed in to while connected.
    #[serde(default)]
    pub account: Option<AccountSnapshot>,
    /// What the connected server offers (nothing while disconnected).
    #[serde(default)]
    pub capabilities: ServerCapabilities,
    pub connection: ConnectionState,
    pub session_id: Option<SessionId>,
    pub server_fingerprint: Option<[u8; 32]>,
    pub server_name: Option<String>,
    pub max_upload_bytes: Option<u64>,
    pub current_channel_id: Option<ChannelId>,
    pub channels: Vec<ChannelInfo>,
    pub peers: Vec<PeerView>,
    pub self_muted: bool,
    pub self_deafened: bool,
    pub denoiser_status: DenoiserStatus,
    pub models: Vec<ModelInstallStatus>,
    pub loopback_active: bool,
    /// Whether the active loopback test plays the mic back (false = silent level monitor).
    pub loopback_playback: bool,
    pub model_auto_install: ModelAutoInstallState,
    pub hotkey_status: HotkeyBackendStatus,
    #[serde(default)]
    pub bots_muted: bool,
    #[serde(default)]
    pub shortcut_status: Vec<String>,
    pub settings: ClientSettings,
    pub devices: AudioDeviceInventory,
    pub audio_error: Option<String>,
    /// Sound works, but not on the device the user chose.
    #[serde(default)]
    pub audio_notice: Option<String>,
    #[serde(default)]
    pub active_screen_shares: Vec<ScreenShareInfo>,
    #[serde(default)]
    pub local_screen_sharing: Option<ScreenShareInfo>,
    /// Presenters we currently receive video from (any number at once).
    #[serde(default)]
    pub watching_session_ids: Vec<SessionId>,
    /// Encoder actually used for our outgoing share (codec, implementation, hardware).
    #[serde(default)]
    pub local_share_encoder: Option<mumina_video::EncoderInfo>,
    /// What our outgoing share currently sends, and why that is less than was picked.
    #[serde(default)]
    pub local_share_status: Option<crate::share::LocalShareStatus>,
    /// Non-fatal screen share information (e.g. sharing without sound).
    #[serde(default)]
    pub screen_share_notice: Option<String>,
    #[serde(default)]
    pub local_video_preview: bool,
    #[serde(default)]
    pub screen_share_error: Option<String>,
    /// Running watch parties in every channel (positions valid when the snapshot was built).
    #[serde(default)]
    pub watch_parties: Vec<crate::watch_party::WatchPartyView>,
    /// Our local player following the current channel's party, when joined.
    #[serde(default)]
    pub watch_party_player: Option<WatchPartyPlayerView>,
    /// The last connection attempt found a server on a newer protocol: update this client.
    #[serde(default)]
    pub server_requires_update: bool,
}

/// Where an automatic DPDFNet model install is sourcing its weights from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ModelInstallSource {
    /// Weights shipped inside the desktop installer (copied + SHA-256 verified).
    Bundled,
    /// SHA-256-verified download from the URL pinned in `models/manifest.json`.
    Download,
}

impl ClientSnapshot {
    /// Signed in with an admin account.
    #[must_use]
    pub fn is_admin(&self) -> bool {
        self.account.as_ref().is_some_and(|a| a.role == Role::Admin)
    }

    /// Signed in with a SuperUser account.
    #[must_use]
    pub fn is_superuser(&self) -> bool {
        self.account.as_ref().is_some_and(|a| a.superuser)
    }

    /// May change the server itself, and the server lets clients do that.
    #[must_use]
    pub fn can_run_server(&self) -> bool {
        self.is_superuser() && self.capabilities.server_admin
    }

    /// May create, edit, reorder and delete channels.
    #[must_use]
    pub fn can_manage_channels(&self) -> bool {
        self.is_admin() || (self.account.is_some() && self.capabilities.open_channels)
    }
}

/// Background auto-install state of the selected DPDFNet model, surfaced to the UI.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ModelAutoInstallState {
    #[default]
    Idle,
    Installing {
        model_id: String,
        source: ModelInstallSource,
        expected_size_bytes: u64,
    },
    Failed {
        model_id: String,
        reason: String,
    },
}

/// Request parameters for connecting to a Mumina server.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ConnectRequest {
    /// `host[:port]`, with an IPv6 host in brackets.
    pub address: String,
    pub credential: ConnectCredential,
    pub expected_fingerprint: Option<String>,
    pub save_bookmark: bool,
    pub bookmark_label: Option<String>,
}

/// Explicit outcome of a TOFU-verified connection attempt.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum ConnectResult {
    Connected {
        snapshot: Box<ClientSnapshot>,
    },
    TofuPrompt {
        host: String,
        port: u16,
        fingerprint: String,
    },
    TofuMismatch {
        host: String,
        port: u16,
        expected_fingerprint: String,
        actual_fingerprint: String,
    },
}

/// High-frequency voice telemetry emitted to update speaking LEDs, meters, and network diagnostics.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct VoiceTelemetry {
    pub local_speaking: bool,
    pub input_level_db: f32,
    pub input_peak_db: f32,
    pub pre_denoise_level_db: f32,
    pub denoiser_inference_ms: f32,
    pub loopback_active: bool,
    pub speaking_session_ids: Vec<SessionId>,
    pub rtt_ms: Option<u32>,
    pub jitter_ms: f32,
    #[serde(default)]
    pub jitter_target_ms: f32,
    #[serde(default)]
    pub measured_jitter_ms: f32,
    pub packet_loss_pct: f32,
    pub tx_kbps: f32,
    pub rx_kbps: f32,
    pub active_talkers: u16,
    #[serde(default)]
    pub red_recovered: u64,
    #[serde(default)]
    pub fec_recovered: u64,
    pub plc_frames: u64,
    pub late_dropped: u64,
    #[serde(default)]
    pub oversized_voice: u64,
    #[serde(default)]
    pub failed_voice: u64,
    #[serde(default)]
    pub voice_queue_drops: u64,
    #[serde(default)]
    pub capture_overruns: u32,
    #[serde(default)]
    pub playback_depth_ms: u32,
    #[serde(default)]
    pub playback_underruns: u32,
    #[serde(default)]
    pub voice_transport_dedicated: bool,

    #[serde(default)]
    pub video_tx_kbps: f32,
    #[serde(default)]
    pub video_rx_kbps: f32,
    #[serde(default)]
    pub video_encode_ms: f32,
    #[serde(default)]
    pub video_fps: f32,
    /// Current adaptive H.264 target bitrate of our outgoing share (0 = not sharing).
    #[serde(default)]
    pub video_target_kbps: u32,
    /// Outgoing frames dropped locally because the uplink could not keep up.
    #[serde(default)]
    pub video_dropped_frames: u64,
    /// Per watched stream (and local preview) receive/decode statistics.
    #[serde(default)]
    pub video_streams: Vec<VideoStreamTelemetry>,
}

impl Default for VoiceTelemetry {
    fn default() -> Self {
        Self {
            local_speaking: false,
            input_level_db: -100.0,
            input_peak_db: -100.0,
            pre_denoise_level_db: -100.0,
            denoiser_inference_ms: 0.0,
            loopback_active: false,
            speaking_session_ids: Vec::new(),
            rtt_ms: None,
            jitter_ms: 0.0,
            jitter_target_ms: 0.0,
            measured_jitter_ms: 0.0,
            packet_loss_pct: 0.0,
            tx_kbps: 0.0,
            rx_kbps: 0.0,
            active_talkers: 0,
            red_recovered: 0,
            fec_recovered: 0,
            plc_frames: 0,
            late_dropped: 0,
            oversized_voice: 0,
            failed_voice: 0,
            voice_queue_drops: 0,
            capture_overruns: 0,
            playback_depth_ms: 0,
            playback_underruns: 0,
            voice_transport_dedicated: false,

            video_tx_kbps: 0.0,
            video_rx_kbps: 0.0,
            video_encode_ms: 0.0,
            video_fps: 0.0,
            video_target_kbps: 0,
            video_dropped_frames: 0,
            video_streams: Vec::new(),
        }
    }
}

/// Events emitted by `ClientController` to subscribers (e.g. the desktop UI event pump).
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", content = "payload", rename_all = "snake_case")]
pub enum ControllerEvent {
    VoiceWarning {
        message: String,
    },
    CertificateChanged {
        address: String,
        expected: String,
        actual: String,
    },
    StateChanged(Box<ClientSnapshot>),
    VoiceTelemetry(VoiceTelemetry),
    ChatMessage(ChatMessageView),
    PinChanged {
        channel_id: ChannelId,
        message_id: i64,
        pinned: bool,
    },
    AvatarChanged {
        fingerprint: String,
        rgba: Vec<u8>,
    },
    Social(mumina_protocol::SocialEvent),
    ChatMessageUpdated(ChatMessageView),
    ChatMessageDeleted(ChatMessageDeletedEvent),
    ChatError {
        message: String,
    },
    /// The setup of the next screen share changed.
    ShareSetupChanged(Box<crate::share::ShareSetup>),
    /// The Shared Files list or its status changed (read it with `shared_files`).
    SharedFilesChanged,
    /// A bot panel was published, changed or removed (read them with `bot_panels`).
    BotPanelsChanged,
    /// An answer to `ClientController::account_request`, or a list that changed since.
    Account(AccountEvent),
}
