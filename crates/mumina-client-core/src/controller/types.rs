//! Public DTOs, snapshot structs, events, and invite URI parser for `ClientController`.

use mumina_audio::{AudioDeviceInventory, DenoiserStatus};
use mumina_crypto::{format_cert_fingerprint, parse_cert_fingerprint};
use mumina_net::DEFAULT_PORT;
use mumina_protocol::{ChannelId, ChannelInfo, ScreenShareInfo, SessionId};
use serde::{Deserialize, Serialize};

use crate::chat::{ChatMessageDeletedEvent, ChatMessageView};
use crate::hotkeys::HotkeyBackendStatus;
use crate::models::ModelInstallStatus;
use crate::settings::ClientSettings;
use crate::video::VideoStreamTelemetry;
use crate::{ClientError, ConnectionState};

use super::watch_party::WatchPartyPlayerView;

/// Peer view DTO exposed to the UI channel tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerView {
    pub pubkey: mumina_protocol::PublicKeyBytes,
    pub session_id: SessionId,
    pub pubkey_fingerprint: String,
    pub nickname: String,
    pub channel_id: Option<ChannelId>,
    pub self_muted: bool,
    pub self_deafened: bool,
    pub server_muted: bool,
    pub is_admin: bool,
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
    pub identity_fingerprint: String,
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
    pub settings: ClientSettings,
    pub devices: AudioDeviceInventory,
    pub audio_error: Option<String>,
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
    /// Non-fatal screen share information (e.g. codec fallback).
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
    /// Open Draw & Guess games in every channel.
    #[serde(default)]
    pub draw_games: Vec<mumina_protocol::DrawGameSummary>,
    /// Channel of the Draw & Guess game we play in.
    #[serde(default)]
    pub draw_game_channel_id: Option<ChannelId>,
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
    pub host: String,
    pub port: u16,
    pub password: Option<String>,
    pub expected_fingerprint: Option<String>,
    pub save_bookmark: bool,
    pub bookmark_label: Option<String>,
    /// Store `password` in the server's bookmark for next time (clears it when `false`).
    #[serde(default)]
    pub remember_password: bool,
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
    pub packet_loss_pct: f32,
    pub tx_kbps: f32,
    pub rx_kbps: f32,
    pub active_talkers: u16,
    pub plc_frames: u64,
    pub late_dropped: u64,
    #[serde(default)]
    pub video_tx_kbps: f32,
    #[serde(default)]
    pub video_rx_kbps: f32,
    #[serde(default)]
    pub video_encode_ms: f32,
    #[serde(default)]
    pub video_fps: f32,
    /// Current adaptive H.264 target bitrate of our outgoing share (0 = not sharing / JPEG).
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
            packet_loss_pct: 0.0,
            tx_kbps: 0.0,
            rx_kbps: 0.0,
            active_talkers: 0,
            plc_frames: 0,
            late_dropped: 0,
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
    /// A Draw & Guess event for the game window.
    DrawGame(crate::draw_game::DrawGameEnvelope),
    /// The race rooms on the server, sent when they change. `opened` are those somebody else
    /// just opened. Only from servers 8.5 and later.
    RaceRooms {
        rooms: Vec<mumina_protocol::racing::LobbySummary>,
        opened: Vec<mumina_protocol::racing::LobbySummary>,
    },
    /// The Shared Files list or its status changed (read it with `shared_files`).
    SharedFilesChanged,
    /// A bot panel was published, changed or removed (read them with `bot_panels`).
    BotPanelsChanged,
}

/// Parsed components of a `mumina://host:port#sha256:...` invite URI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParsedInviteUri {
    pub host: String,
    pub port: u16,
    pub fingerprint: Option<String>,
}

/// Parse an invite URI (`mumina://host[:port][#sha256:...]`).
pub fn parse_invite_uri(uri: &str) -> Result<ParsedInviteUri, ClientError> {
    let trimmed = uri.trim();
    let rest = trimmed
        .strip_prefix("mumina://")
        .ok_or_else(|| ClientError::InvalidAddress("URI must start with mumina://".into()))?;

    let (authority_raw, fragment) = match rest.split_once('#') {
        Some((auth, frag)) => (auth, Some(frag.trim())),
        None => (rest, None),
    };

    let authority = authority_raw.trim_end_matches('/');
    if authority.is_empty() {
        return Err(ClientError::InvalidAddress("missing server host".into()));
    }

    let (host, port) = if let Some(after_open) = authority.strip_prefix('[') {
        let (ipv6, tail) = after_open
            .split_once(']')
            .ok_or_else(|| ClientError::InvalidAddress("unclosed IPv6 bracket".into()))?;
        let port = if let Some(port_str) = tail.strip_prefix(':') {
            port_str
                .parse::<u16>()
                .map_err(|_| ClientError::InvalidAddress("invalid port".into()))?
        } else if tail.is_empty() {
            DEFAULT_PORT
        } else {
            return Err(ClientError::InvalidAddress(
                "invalid characters after IPv6 host".into(),
            ));
        };
        (ipv6.to_string(), port)
    } else if let Some((h, p)) = authority.rsplit_once(':') {
        if h.is_empty() {
            return Err(ClientError::InvalidAddress("missing server host".into()));
        }
        let port = p
            .parse::<u16>()
            .map_err(|_| ClientError::InvalidAddress("invalid port".into()))?;
        (h.to_string(), port)
    } else {
        (authority.to_string(), DEFAULT_PORT)
    };

    let fingerprint = match fragment {
        Some(f) if !f.is_empty() => {
            let parsed = parse_cert_fingerprint(f)?;
            Some(format_cert_fingerprint(&parsed))
        }
        _ => None,
    };

    Ok(ParsedInviteUri {
        host,
        port,
        fingerprint,
    })
}
