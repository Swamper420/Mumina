//! High-level headless client controller orchestrating QUIC sessions, TOFU pinning,
//! live `AudioEngine` lifecycle, PTT hotkeys, and typed UI state/telemetry snapshots.

use std::collections::{BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU16, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use directories::UserDirs;
use mumina_audio::{
    AudioDeviceInventory, AudioEngine, AudioEngineConfig, DenoiserEngineConfig, DenoiserStatus,
    EncodedVoiceFrame, JitterBufferConfig, JitterPacket, LiveAudioParams, MixerTelemetry,
    OpusConfig, OpusFrameDuration, SoundCue, list_audio_devices,
};
use mumina_crypto::{
    IdentityKeypair, format_cert_fingerprint, format_pubkey_fingerprint, parse_cert_fingerprint,
};
use mumina_net::{DEFAULT_PORT, TofuProbePolicy};
use mumina_protocol::{
    AttachmentMetaDto, ChannelId, ChannelInfo, PeerInfo, PublicKeyBytes, ScreenShareInfo, SessionId,
};
use serde::{Deserialize, Serialize};
use tokio::sync::{Mutex, Notify, RwLock, broadcast};
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};

use crate::chat::{
    ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia,
    LocalFileInspection, SavedMediaInfo, inspect_local_file as core_inspect_local_file,
    to_chat_message_view, unique_destination_path,
};
use crate::diagnostics::{
    DiagnosticBundle, DiagnosticBundleInfo, now_unix_ms, read_log_tail, write_diagnostic_bundle,
};
use crate::hotkeys::{HotkeyBackend, HotkeyBackendStatus, create_hotkey_backend};
use crate::media_player::MediaPlayerHub;
use crate::models::ModelInstallStatus;
use crate::session::{ClientSession, ConnectParams, SessionEvent};
use crate::settings::{
    ClientSettings, DenoiserBackend, MAX_PEER_VOLUME_PCT, OpusFrameDurationMs, PeerPreference,
    ServerBookmark, VoiceActivationMode,
};
use crate::{ClientEngine, ClientError, ConnectionState};

mod bot_panel;
mod cues;
mod draw_game;
mod files;
mod media_playback;
mod model_install;
mod screen_share;
mod share_audio;
mod watch_party;

pub use bot_panel::{BotPanelView, BotPanelsView, panel_request_timeout};
use cues::CueRouter;
pub use files::{SharedFileView, SharedFilesView};
use screen_share::ActiveLocalShare;
pub use screen_share::{EncoderProbe, VideoCodecStatus};
pub use share_audio::{ShareAudioOptions, ShareAudioRequest};
use watch_party::PartyPlayer;
pub use watch_party::WatchPartyPlayerView;

use crate::video::{VideoSinkHub, VideoStreamTelemetry};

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

#[derive(Debug, Clone)]
struct ReconnectTarget {
    host: String,
    port: u16,
    password: Option<String>,
    pinned_fingerprint: [u8; 32],
    last_channel_id: Option<ChannelId>,
}

struct ControllerState {
    engine: ClientEngine,
    downloads_dir: PathBuf,
    session: Option<Arc<ClientSession>>,
    audio: Option<AudioEngine>,
    hotkey: Box<dyn HotkeyBackend>,
    manual_ptt: Arc<AtomicBool>,
    active_channel_atomic: Arc<AtomicU16>,
    peer_overrides: HashMap<SessionId, PeerPreference>,
    /// Last known voice channel per peer session, used to trigger peer join/leave sound cues.
    peer_channels: HashMap<SessionId, Option<ChannelId>>,
    /// Bot peers in the roster; their audio skips automatic level normalization.
    bot_sessions: HashSet<SessionId>,
    self_muted: bool,
    self_deafened: bool,
    current_channel_id: Option<ChannelId>,
    connected_endpoint: Option<String>,
    rtt_ms: Option<u32>,
    audio_error: Option<String>,
    devices: AudioDeviceInventory,
    models: Vec<ModelInstallStatus>,
    loopback_active: bool,
    loopback_playback: bool,
    loopback_task: Option<JoinHandle<()>>,
    bundled_models_dir: Option<PathBuf>,
    model_auto_install_enabled: bool,
    model_auto_install: ModelAutoInstallState,
    local_speaking: bool,
    speaking_senders: Vec<SessionId>,
    last_telemetry: Arc<std::sync::Mutex<VoiceTelemetry>>,
    reconnect_target: Option<ReconnectTarget>,
    reconnect_task: Option<JoinHandle<()>>,
    server_requires_update: bool,
    local_share: Option<ActiveLocalShare>,
    watching: BTreeSet<SessionId>,
    local_video_preview: bool,
    screen_share_error: Option<String>,
    screen_share_notice: Option<String>,
    video_hub: Arc<VideoSinkHub>,
    party_player: Option<PartyPlayer>,
    known_watch_party_channels: BTreeSet<ChannelId>,
    draw_game: crate::draw_game::LocalDrawGame,
    known_draw_games: BTreeSet<u32>,
    /// The Files stream, opened when the library is first used.
    shared_files: Option<files::SharedFilesHandle>,
    /// The BotPanel stream, opened when bot panels are first read.
    bot_panels: Option<bot_panel::BotPanelsHandle>,
    cue_router: Arc<CueRouter>,
    tasks: Vec<JoinHandle<()>>,
}

impl ControllerState {
    fn clear_session_tasks(&mut self) {
        for handle in self.tasks.drain(..) {
            handle.abort();
        }
    }

    /// Forget every watched stream and the watch-party player (disconnect / reconnect / session
    /// loss).
    fn reset_video_receive(&mut self) {
        self.leave_watch_party();
        self.watching.clear();
        self.video_hub.close_all();
        self.video_hub.set_session(None);
    }

    fn stop_local_screen_share(&mut self) -> bool {
        self.local_video_preview = false;
        if let Some(share) = self.local_share.take() {
            share.shutdown();
            true
        } else {
            false
        }
    }

    /// A stopped sender may still be draining queued frames. Leave its route
    /// disabled and give the replacement its own route to the joined channel.
    fn start_voice_route(&mut self) -> Arc<AtomicU16> {
        self.active_channel_atomic = Arc::new(AtomicU16::new(self.current_channel_id.unwrap_or(0)));
        Arc::clone(&self.active_channel_atomic)
    }

    fn stop_audio(&mut self) {
        self.active_channel_atomic.store(0, Ordering::Release);
        if self.current_channel_id.is_none() || self.reconnect_target.is_none() {
            self.manual_ptt.store(false, Ordering::Release);
        }
        if let Some(handle) = self.loopback_task.take() {
            handle.abort();
        }
        self.cue_router.set_audio_handle(None);
        if let Some(mut audio) = self.audio.take() {
            audio.stop();
        }
        self.loopback_active = false;
        self.local_speaking = false;
        self.speaking_senders.clear();
    }

    /// Enable monitoring without routing even the first silent-test frame to speakers.
    fn resume_loopback(&mut self) {
        if let Some(audio) = &self.audio {
            audio.set_loopback_playback(self.loopback_playback);
            audio.set_loopback_enabled(true);
            self.loopback_active = true;
        }
    }

    /// Play a synthesized sound cue when `ClientSettings::sound_cues` is enabled.
    fn play_cue(&self, cue: SoundCue) {
        self.cue_router.play(cue);
    }

    fn hydrate_peer_preferences(&mut self, peers: &[PeerInfo]) {
        for peer in peers {
            self.peer_channels.insert(peer.session_id, peer.channel_id);
            let fp = format_pubkey_fingerprint(&peer.pubkey);
            let pref = self
                .engine
                .settings()
                .peer_preferences
                .get(&fp)
                .copied()
                .unwrap_or_default();
            if pref.is_default() {
                self.peer_overrides.remove(&peer.session_id);
            } else {
                self.peer_overrides.insert(peer.session_id, pref);
            }
            // Session ids can be reused, so record bot-ness both ways on every join.
            if peer.is_bot {
                self.bot_sessions.insert(peer.session_id);
            } else {
                self.bot_sessions.remove(&peer.session_id);
            }
            if let Some(audio) = &self.audio {
                audio.set_sender_gain(peer.session_id, f32::from(pref.volume_pct) / 100.0);
                audio.set_sender_muted(peer.session_id, pref.muted);
                audio.set_sender_normalization(peer.session_id, !peer.is_bot);
            }
            self.video_hub.audio.set_level(
                peer.session_id,
                pref.screen_share_volume_pct,
                pref.screen_share_muted,
            );
        }
    }

    async fn build_snapshot(&self) -> ClientSnapshot {
        let settings = self.engine.settings().clone();
        let (session_id, server_name, max_upload_bytes, channels, raw_peers, active_screen_shares) =
            match &self.session {
                Some(sess) => (
                    Some(sess.session_id()),
                    Some(sess.server_name().to_string()),
                    Some(sess.max_upload_bytes()),
                    sess.channels().await,
                    sess.peers().await,
                    sess.screen_shares().await,
                ),
                None => (None, None, None, Vec::new(), Vec::new(), Vec::new()),
            };
        let (watch_parties, draw_games) = match &self.session {
            Some(sess) => (sess.watch_parties().await, sess.draw_games().await),
            None => (Vec::new(), Vec::new()),
        };

        let speaking_set: HashSet<SessionId> = self.speaking_senders.iter().copied().collect();
        let peers = raw_peers
            .into_iter()
            .map(|p| {
                to_peer_view(
                    p,
                    session_id,
                    &speaking_set,
                    self.local_speaking,
                    &self.peer_overrides,
                    &settings.peer_preferences,
                )
            })
            .collect();

        let connection = match (&self.session, &self.connected_endpoint) {
            (Some(_), Some(ep)) => ConnectionState::Connected {
                server: ep.clone(),
                rtt_ms: self.rtt_ms.unwrap_or(0),
            },
            _ => match self.engine.connection() {
                ConnectionState::Connecting { server } => ConnectionState::Connecting {
                    server: server.clone(),
                },
                _ => ConnectionState::Disconnected,
            },
        };

        let denoiser_status = match &self.audio {
            Some(audio) => audio.denoiser_status(),
            None => self.engine.denoiser_status(),
        };

        let local_screen_sharing = self.local_share.as_ref().map(|local| {
            active_screen_shares
                .iter()
                .find(|s| s.session_id == local.info.session_id)
                .cloned()
                .unwrap_or_else(|| local.info.clone())
        });

        ClientSnapshot {
            server_fingerprint: self.session.as_ref().map(|s| s.server_cert_fingerprint()),
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            identity_fingerprint: self.engine.identity_fingerprint(),
            connection,
            session_id,
            server_name,
            max_upload_bytes,
            current_channel_id: self.current_channel_id,
            channels,
            peers,
            self_muted: self.self_muted,
            self_deafened: self.self_deafened,
            denoiser_status,
            models: self.models.clone(),
            loopback_active: self.loopback_active,
            loopback_playback: self.loopback_playback,
            model_auto_install: self.model_auto_install.clone(),
            hotkey_status: self.hotkey.status(),
            settings,
            devices: self.devices.clone(),
            audio_error: self.audio_error.clone(),
            active_screen_shares,
            local_screen_sharing,
            watching_session_ids: self.watching.iter().copied().collect(),
            local_share_encoder: self
                .local_share
                .as_ref()
                .and_then(ActiveLocalShare::encoder_info),
            screen_share_notice: self.screen_share_notice.clone(),
            local_video_preview: self.local_video_preview,
            screen_share_error: self.screen_share_error.clone(),
            watch_parties,
            watch_party_player: self.party_player.as_ref().map(PartyPlayer::view),
            draw_games,
            draw_game_channel_id: self.draw_game.channel_id(),
            server_requires_update: self.server_requires_update,
        }
    }
}

fn peer_join_channel_cue(peer: &PeerInfo) -> SoundCue {
    if peer.is_bot {
        return SoundCue::BotJoinedChannel;
    }
    match peer.nickname.trim().to_ascii_lowercase().as_str() {
        "kalle" => SoundCue::PeerJoinedKalle,
        "linuxinvuosi2026" => SoundCue::PeerJoinedLinuxinvuosi2026,
        "tappi" => SoundCue::PeerJoinedTappi,
        "tomu" => SoundCue::PeerJoinedTomu,
        _ => SoundCue::PeerJoined,
    }
}

fn to_peer_view(
    peer: PeerInfo,
    local_session_id: Option<SessionId>,
    speaking_set: &HashSet<SessionId>,
    local_speaking: bool,
    overrides: &HashMap<SessionId, PeerPreference>,
    persisted: &std::collections::BTreeMap<String, PeerPreference>,
) -> PeerView {
    let pubkey_fingerprint = format_pubkey_fingerprint(&peer.pubkey);
    let ov = overrides
        .get(&peer.session_id)
        .or_else(|| persisted.get(&pubkey_fingerprint))
        .copied()
        .unwrap_or_default();
    let speaking = if Some(peer.session_id) == local_session_id {
        local_speaking
    } else {
        speaking_set.contains(&peer.session_id)
    };
    PeerView {
        pubkey: peer.pubkey,
        session_id: peer.session_id,
        pubkey_fingerprint,
        nickname: peer.nickname,
        channel_id: peer.channel_id,
        self_muted: peer.self_muted,
        self_deafened: peer.self_deafened,
        server_muted: peer.server_muted,
        is_admin: peer.is_admin,
        speaking,
        local_volume_pct: ov.volume_pct,
        local_muted: ov.muted,
        screen_share_volume_pct: ov.screen_share_volume_pct,
        screen_share_muted: ov.screen_share_muted,
        screen_sharing: peer.screen_sharing,
        is_bot: peer.is_bot,
    }
}

/// Thread-safe, GUI-independent client controller for Desktop Voice MVP and headless tests.
pub struct ClientController {
    state: Arc<RwLock<ControllerState>>,
    manual_ptt: Arc<AtomicBool>,
    connect_lock: Mutex<()>,
    /// Wakes an in-flight `connect` so it gives up (Cancel button, Disconnect, newer request).
    connect_cancel: Notify,
    events_tx: broadcast::Sender<ControllerEvent>,
    video_hub: Arc<VideoSinkHub>,
    media_players: Arc<MediaPlayerHub>,
    /// Live upload speed cap in bytes/sec (`0` = unlimited), synced with `ClientSettings`.
    upload_limit_bps: Arc<AtomicU64>,
    /// Live download speed cap in bytes/sec (`0` = unlimited), synced with `ClientSettings`.
    download_limit_bps: Arc<AtomicU64>,
    /// Lock-free sound cue router shared with `ControllerState` for instant UI feedback.
    cue_router: Arc<CueRouter>,
}

impl ClientController {
    pub fn open_default() -> Result<Self, ClientError> {
        let engine = ClientEngine::open_default()?;
        let downloads_dir = UserDirs::new()
            .and_then(|u| u.download_dir().map(Path::to_path_buf))
            .unwrap_or_else(|| engine.config_dir().join("downloads"));
        Ok(Self::from_engine(engine, downloads_dir))
    }

    pub fn open_in_dir(config_dir: &Path) -> Result<Self, ClientError> {
        let engine = ClientEngine::open_in_dir(config_dir)?;
        let downloads_dir = config_dir.join("downloads");
        Ok(Self::from_engine(engine, downloads_dir))
    }

    fn from_engine(engine: ClientEngine, downloads_dir: PathBuf) -> Self {
        let settings = engine.settings().clone();
        let manual_ptt = Arc::new(AtomicBool::new(false));
        let hotkey = create_hotkey_backend(
            settings.linux_hotkey_mode,
            &settings.ptt_hotkey,
            Arc::new(AtomicBool::new(false)),
        );
        let devices = list_audio_devices();
        let models = engine.model_manager().list_models();
        // Roomy: Draw & Guess strokes stream through here (a lagging UI resyncs its canvas).
        let (events_tx, _) = broadcast::channel(1024);
        let video_hub = VideoSinkHub::new();
        video_hub.set_prefer_hardware_decode(settings.video_hardware_decode);
        video_hub
            .audio
            .set_output_device(settings.output_device_id.clone());
        mumina_audio::set_custom_sound_dir(Some(engine.config_dir().join("sounds")));
        let cue_router = Arc::new(CueRouter::new(&settings));

        let state = ControllerState {
            engine,
            downloads_dir,
            session: None,
            audio: None,
            hotkey,
            manual_ptt: Arc::clone(&manual_ptt),
            active_channel_atomic: Arc::new(AtomicU16::new(0)),
            peer_overrides: HashMap::new(),
            peer_channels: HashMap::new(),
            bot_sessions: HashSet::new(),
            self_muted: false,
            self_deafened: false,
            current_channel_id: None,
            connected_endpoint: None,
            rtt_ms: None,
            audio_error: None,
            devices,
            models,
            loopback_active: false,
            loopback_playback: true,
            loopback_task: None,
            bundled_models_dir: None,
            model_auto_install_enabled: false,
            model_auto_install: ModelAutoInstallState::Idle,
            local_speaking: false,
            speaking_senders: Vec::new(),
            last_telemetry: Arc::new(std::sync::Mutex::new(VoiceTelemetry::default())),
            reconnect_target: None,
            reconnect_task: None,
            server_requires_update: false,
            local_share: None,
            watching: BTreeSet::new(),
            local_video_preview: false,
            screen_share_error: None,
            screen_share_notice: None,
            video_hub: Arc::clone(&video_hub),
            party_player: None,
            known_watch_party_channels: BTreeSet::new(),
            draw_game: crate::draw_game::LocalDrawGame::default(),
            known_draw_games: BTreeSet::new(),
            shared_files: None,
            bot_panels: None,
            cue_router: Arc::clone(&cue_router),
            tasks: Vec::new(),
        };

        let upload_limit_bps = Arc::new(AtomicU64::new(
            u64::from(settings.upload_speed_limit_kib_s) * 1024,
        ));
        let download_limit_bps = Arc::new(AtomicU64::new(
            u64::from(settings.download_speed_limit_kib_s) * 1024,
        ));
        Self {
            state: Arc::new(RwLock::new(state)),
            manual_ptt,
            connect_lock: Mutex::new(()),
            connect_cancel: Notify::new(),
            events_tx,
            video_hub,
            media_players: Arc::new(MediaPlayerHub::new()),
            upload_limit_bps,
            download_limit_bps,
            cue_router,
        }
    }

    /// Play a UI or notification sound cue immediately without blocking the caller.
    ///
    /// Safe to invoke directly from the desktop UI thread; respects `ClientSettings::sound_cues`.
    pub fn play_cue_now(&self, cue: SoundCue) {
        self.cue_router.play(cue);
    }

    /// Play a sound cue synchronously until finished (used on app shutdown for `SoundCue::AppClose`).
    pub fn play_cue_blocking(&self, cue: SoundCue) {
        self.cue_router.play_blocking(cue);
    }

    #[must_use]
    pub fn subscribe_events(&self) -> broadcast::Receiver<ControllerEvent> {
        self.events_tx.subscribe()
    }

    pub async fn snapshot(&self) -> ClientSnapshot {
        self.state.read().await.build_snapshot().await
    }

    pub async fn settings(&self) -> ClientSettings {
        self.state.read().await.engine.settings().clone()
    }

    /// The audio devices found by the last [`Self::refresh_devices`] (or at startup).
    pub async fn devices(&self) -> AudioDeviceInventory {
        self.state.read().await.devices.clone()
    }

    pub async fn refresh_devices(&self) -> AudioDeviceInventory {
        // Device enumeration talks to the OS audio stack and can take a while.
        let devices = tokio::task::spawn_blocking(list_audio_devices)
            .await
            .unwrap_or_default();
        let mut guard = self.state.write().await;
        guard.devices = devices.clone();
        let snap = guard.build_snapshot().await;
        drop(guard);
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
        devices
    }

    /// Abort a `connect` that is still resolving or handshaking; it returns
    /// [`ClientError::Cancelled`]. Does nothing when no attempt is in flight.
    pub fn cancel_connect(&self) {
        self.connect_cancel.notify_waiters();
    }

    pub async fn connect(&self, req: ConnectRequest) -> Result<ConnectResult, ClientError> {
        // A newer request supersedes one still waiting on an unreachable address.
        self.cancel_connect();
        let _conn_guard = self.connect_lock.lock().await;
        // Created before the first await below so no cancellation can slip past unnoticed.
        let cancelled = self.connect_cancel.notified();
        tokio::pin!(cancelled);
        let host = req
            .host
            .trim()
            .trim_matches(['[', ']'])
            .trim_end_matches('.')
            .to_string();
        if host.is_empty() || req.port == 0 {
            return Err(ClientError::InvalidAddress(
                "host and non-zero port are required".into(),
            ));
        }

        // Clean up any existing active session before connecting.
        let _ = self.disconnect_locked(false).await;

        let addr_display = format!("{host}:{}", req.port);
        // Only the network phase is cancellable: nothing in it touches controller state.
        let attempt = async {
            let raw_addrs: Vec<std::net::SocketAddr> =
                tokio::net::lookup_host((host.as_str(), req.port))
                    .await?
                    .collect();
            let addrs = interleave_addrs(raw_addrs);
            if addrs.is_empty() {
                return Err(ClientError::InvalidAddress(format!(
                    "could not resolve {addr_display}"
                )));
            }

            let (identity, settings) = {
                let guard = self.state.read().await;
                (
                    IdentityKeypair::from_secret_bytes(guard.engine.identity_secret_bytes()),
                    guard.engine.settings().clone(),
                )
            };

            let explicit_fp = match req.expected_fingerprint.as_deref() {
                Some(raw) if !raw.trim().is_empty() => Some(parse_cert_fingerprint(raw)?),
                _ => None,
            };
            let bookmarked_fp = settings
                .bookmarks
                .iter()
                .find(|b| b.host.eq_ignore_ascii_case(&host) && b.port == req.port)
                .and_then(|b| b.pinned_fingerprint.as_deref())
                .and_then(|raw| parse_cert_fingerprint(raw).ok());

            let pinned_fp = explicit_fp.or(bookmarked_fp);
            connect_resolved_addrs(
                &identity,
                &settings,
                &addrs,
                &host,
                &req.password,
                pinned_fp,
            )
            .await
        };
        let outcome = tokio::select! {
            res = attempt => match res {
                Ok(outcome) => outcome,
                Err(err) => {
                    self.note_server_protocol(&err).await;
                    return Err(err);
                }
            },
            () = &mut cancelled => {
                info!(server = %addr_display, "connection attempt cancelled");
                return Err(ClientError::Cancelled);
            }
        };
        let session = match outcome {
            ConnectAttemptOutcome::Connected(sess) => sess,
            ConnectAttemptOutcome::TofuMismatch { expected, actual } => {
                return Ok(ConnectResult::TofuMismatch {
                    host,
                    port: req.port,
                    expected_fingerprint: expected,
                    actual_fingerprint: actual,
                });
            }
            ConnectAttemptOutcome::TofuPrompt { fingerprint } => {
                return Ok(ConnectResult::TofuPrompt {
                    host,
                    port: req.port,
                    fingerprint,
                });
            }
        };

        let server_fp_bytes = session.server_cert_fingerprint();
        let server_fp_str = format_cert_fingerprint(&server_fp_bytes);
        let password_to_save = if req.remember_password {
            req.password.clone().filter(|p| !p.is_empty())
        } else {
            None
        };
        let snapshot = {
            let mut guard = self.state.write().await;
            guard.server_requires_update = false;
            let mut next_settings = guard.engine.settings().clone();
            let mut settings_changed = false;

            if let Some(existing) = next_settings
                .bookmarks
                .iter_mut()
                .find(|b| b.host.eq_ignore_ascii_case(&host) && b.port == req.port)
            {
                if existing.pinned_fingerprint.as_deref() != Some(server_fp_str.as_str()) {
                    existing.pinned_fingerprint = Some(server_fp_str);
                    settings_changed = true;
                }
                if let Some(label) = req.bookmark_label.as_deref()
                    && !label.trim().is_empty()
                {
                    existing.label = label.trim().to_string();
                    settings_changed = true;
                }
                if existing.saved_password != password_to_save {
                    existing.saved_password = password_to_save;
                    settings_changed = true;
                }
            } else if req.save_bookmark {
                let label = req
                    .bookmark_label
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| session.server_name().to_string());
                let id = format!("bm-{}-{}", host.to_lowercase().replace(':', "-"), req.port);
                next_settings.bookmarks.push(ServerBookmark {
                    id,
                    label,
                    host: host.clone(),
                    port: req.port,
                    pinned_fingerprint: Some(server_fp_str),
                    saved_password: password_to_save,
                });
                settings_changed = true;
            }

            if settings_changed {
                guard.engine.update_settings(next_settings)?;
            }

            guard.engine.set_connection(ConnectionState::Connected {
                server: addr_display.clone(),
                rtt_ms: 0,
            });
            guard.connected_endpoint = Some(addr_display);
            guard.session = Some(Arc::clone(&session));
            guard.current_channel_id = None;
            guard.self_muted = false;
            guard.self_deafened = false;
            self.video_hub.audio.set_deafened(false);
            guard.rtt_ms = None;
            guard.audio_error = None;
            guard.peer_overrides.clear();
            guard.peer_channels.clear();
            guard.bot_sessions.clear();
            let initial_peers = session.peers().await;
            guard.hydrate_peer_preferences(&initial_peers);
            guard.known_watch_party_channels = session
                .watch_parties()
                .await
                .into_iter()
                .map(|p| p.channel_id)
                .collect();
            guard.known_draw_games = session
                .draw_games()
                .await
                .into_iter()
                .map(|g| g.game_id)
                .collect();
            guard.reconnect_target = Some(ReconnectTarget {
                host,
                port: req.port,
                password: req.password,
                pinned_fingerprint: server_fp_bytes,
                last_channel_id: None,
            });
            guard.tasks = Self::spawn_session_tasks(
                Arc::clone(&self.state),
                self.events_tx.clone(),
                Arc::clone(&self.video_hub),
                Arc::clone(&session),
            );
            guard.play_cue(SoundCue::Connect);
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        info!(server = %session.server_name(), session_id = session.session_id(), "connected to Mumina server");
        Ok(ConnectResult::Connected {
            snapshot: Box::new(snapshot),
        })
    }

    pub async fn disconnect(&self) -> ClientSnapshot {
        // Disconnect must work while a connect is still waiting on an unreachable server.
        self.cancel_connect();
        let _conn_guard = self.connect_lock.lock().await;
        self.disconnect_locked(true).await
    }

    /// Disconnect without playing the disconnect sound cue (used during application shutdown).
    pub async fn disconnect_silent(&self) -> ClientSnapshot {
        self.cancel_connect();
        let _conn_guard = self.connect_lock.lock().await;
        self.disconnect_locked(false).await
    }

    /// Flag (and publish) that the server needs a newer client, when `err` says so.
    async fn note_server_protocol(&self, err: &ClientError) {
        if err.server_protocol_newer().is_none() {
            return;
        }
        let snap = {
            let mut guard = self.state.write().await;
            guard.server_requires_update = true;
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
    }

    async fn disconnect_locked(&self, play_cue: bool) -> ClientSnapshot {
        let (session_opt, snapshot) = {
            let mut guard = self.state.write().await;
            guard.reconnect_target = None;
            if let Some(handle) = guard.reconnect_task.take() {
                handle.abort();
            }
            guard.clear_session_tasks();
            guard.stop_local_screen_share();
            guard.reset_video_receive();
            guard.known_watch_party_channels.clear();
            guard.draw_game.reset();
            guard.known_draw_games.clear();
            guard.shared_files = None;
            guard.bot_panels = None;
            guard.screen_share_error = None;
            guard.screen_share_notice = None;
            guard.stop_audio();
            let sess = guard.session.take();
            if play_cue && sess.is_some() {
                guard.play_cue(SoundCue::Disconnect);
            }
            guard.current_channel_id = None;
            guard.connected_endpoint = None;
            guard.self_muted = false;
            guard.self_deafened = false;
            self.video_hub.audio.set_deafened(false);
            guard.rtt_ms = None;
            guard.audio_error = None;
            guard.peer_overrides.clear();
            guard.peer_channels.clear();
            guard.bot_sessions.clear();
            guard.engine.set_connection(ConnectionState::Disconnected);
            let snap = guard.build_snapshot().await;
            (sess, snap)
        };

        if let Some(sess) = session_opt {
            sess.close_gracefully(Duration::from_millis(150)).await;
        }
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        snapshot
    }

    pub async fn join_channel(
        &self,
        channel_id: Option<ChannelId>,
    ) -> Result<ClientSnapshot, ClientError> {
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };

        if let Some(cid) = channel_id
            && !session.channels().await.iter().any(|c| c.id == cid)
        {
            return Err(ClientError::InvalidInput(format!(
                "unknown channel id {cid}"
            )));
        }

        session.join_channel(channel_id).await?;

        let snapshot = {
            let mut guard = self.state.write().await;
            let prev_channel = guard.current_channel_id;
            if prev_channel != channel_id {
                guard.stop_local_screen_share();
            }
            guard.current_channel_id = channel_id;
            if let Some(target) = &mut guard.reconnect_target {
                target.last_channel_id = channel_id;
            }
            match channel_id {
                Some(cid) => {
                    // A standalone mic test has no voice sender, even if a
                    // roster event already updated current_channel_id.
                    if guard.loopback_task.is_some() {
                        guard.stop_audio();
                    }
                    if let Some(audio) = &guard.audio {
                        guard.active_channel_atomic.store(cid, Ordering::Release);
                        audio.clear_mixer();
                    } else {
                        Self::start_audio_locked(&mut guard, Arc::clone(&session));
                    }
                    if prev_channel != Some(cid) {
                        guard.play_cue(SoundCue::JoinChannel);
                    }
                }
                None => {
                    guard.stop_audio();
                    guard.audio_error = None;
                    if prev_channel.is_some() {
                        guard.play_cue(SoundCue::LeaveChannel);
                    }
                }
            }
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    pub async fn create_channel(
        &self,
        name: String,
        description: String,
    ) -> Result<(), ClientError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(ClientError::InvalidInput(
                "channel name cannot be empty".into(),
            ));
        }
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };
        session.create_channel(trimmed, description).await
    }

    pub async fn update_channel(
        &self,
        channel_id: ChannelId,
        name: String,
        description: String,
    ) -> Result<(), ClientError> {
        let trimmed = name.trim().to_string();
        if trimmed.is_empty() {
            return Err(ClientError::InvalidInput(
                "channel name cannot be empty".into(),
            ));
        }
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };
        session
            .update_channel(channel_id, trimmed, description)
            .await
    }

    pub async fn delete_channel(&self, channel_id: ChannelId) -> Result<(), ClientError> {
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };
        session.delete_channel(channel_id).await
    }

    pub async fn fetch_chat_history(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        limit: u16,
    ) -> Result<ChatHistoryPageView, ClientError> {
        self.query_chat_history(
            channel_id,
            mumina_protocol::HistoryQuery::Before(before_id),
            limit,
        )
        .await
    }
    pub async fn query_chat_history(
        &self,
        channel_id: ChannelId,
        query: mumina_protocol::HistoryQuery,
        limit: u16,
    ) -> Result<ChatHistoryPageView, ClientError> {
        let (session, own_pubkey) = self.active_session_and_pubkey().await?;
        let page = session.query_chat_history(channel_id, query, limit).await?;
        let messages = page
            .messages
            .into_iter()
            .map(|dto| to_chat_message_view(dto, &own_pubkey))
            .collect();
        Ok(ChatHistoryPageView {
            channel_id: page.channel_id,
            messages,
            has_more: page.has_more,
        })
    }

    pub async fn send_chat_message(
        &self,
        channel_id: ChannelId,
        body: String,
        attachment_id: Option<String>,
    ) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session
            .send_chat_message(channel_id, body, attachment_id)
            .await
    }

    pub async fn set_server_emoji(
        &self,
        name: String,
        frame_delay_ms: u16,
        frames: Vec<Vec<u8>>,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_server_emoji(name, frame_delay_ms, frames)
            .await
    }

    pub async fn create_video_emoji(
        &self,
        name: String,
        media_id: String,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .create_video_emoji(name, media_id)
            .await
    }

    pub async fn fetch_emojis(&self, names: Vec<String>) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .fetch_emojis(names)
            .await
    }

    pub async fn reorder_channels(&self, channel_ids: Vec<ChannelId>) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .reorder_channels(channel_ids)
            .await
    }

    pub async fn server_mute_peer(
        &self,
        session_id: SessionId,
        muted: bool,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .server_mute_peer(session_id, muted)
            .await
    }

    pub async fn move_peer(
        &self,
        session_id: SessionId,
        channel_id: Option<ChannelId>,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .move_peer(session_id, channel_id)
            .await
    }

    pub async fn kick_peer(
        &self,
        session_id: SessionId,
        reason: Option<String>,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .kick_peer(session_id, reason)
            .await
    }

    pub async fn set_typing(&self, channel_id: ChannelId, typing: bool) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_typing(channel_id, typing)
            .await
    }

    pub async fn mark_channel_read(
        &self,
        channel_id: ChannelId,
        last_read_message_id: i64,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .mark_channel_read(channel_id, last_read_message_id)
            .await
    }

    pub async fn fetch_edit_history(
        &self,
        message_id: i64,
    ) -> Result<Vec<mumina_protocol::MessageEdit>, ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .fetch_edit_history(message_id)
            .await
    }
    pub async fn set_reaction(
        &self,
        channel_id: ChannelId,
        message_id: i64,
        emoji: String,
        selected: bool,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_reaction(channel_id, message_id, emoji, selected)
            .await
    }
    /// Never replay a queued message under a different identity or on a different server.
    pub async fn send_post_to(
        &self,
        server: [u8; 32],
        identity: &str,
        post: mumina_protocol::ChatPost,
    ) -> Result<i64, ClientError> {
        let (session, public) = self.active_session_and_pubkey().await?;
        if session.server_cert_fingerprint() != server
            || format_pubkey_fingerprint(&public) != identity
        {
            return Err(ClientError::InvalidInput(
                "The active server or identity changed".into(),
            ));
        }
        session.send_post(post).await
    }
    pub async fn send_post(&self, post: mumina_protocol::ChatPost) -> Result<i64, ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .send_post(post)
            .await
    }
    pub async fn set_avatar(&self, rgba: Vec<u8>) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_avatar(rgba)
            .await
    }
    pub async fn set_chat_pin(
        &self,
        channel_id: ChannelId,
        message_id: i64,
        pinned: bool,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .set_chat_pin(channel_id, message_id, pinned)
            .await
    }
    pub async fn send_chat_reply(
        &self,
        channel_id: ChannelId,
        body: String,
        attachment_id: Option<String>,
        reply_to: Option<i64>,
    ) -> Result<(), ClientError> {
        self.active_session_and_pubkey()
            .await?
            .0
            .send_chat_reply(channel_id, body, attachment_id, reply_to)
            .await
    }

    pub async fn edit_chat_message(
        &self,
        message_id: i64,
        body: String,
    ) -> Result<(), ClientError> {
        self.edit_with_mentions(message_id, body, vec![]).await
    }

    pub async fn edit_with_mentions(
        &self,
        message_id: i64,
        body: String,
        mentions: Vec<mumina_protocol::Mention>,
    ) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session.edit_with_mentions(message_id, body, mentions).await
    }

    pub async fn delete_chat_message(&self, message_id: i64) -> Result<(), ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session.delete_chat_message(message_id).await
    }

    pub async fn upload_media_bytes(
        &self,
        channel_id: ChannelId,
        filename: String,
        mime_type: String,
        bytes: Vec<u8>,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session
            .upload_media_bytes(channel_id, filename, mime_type, bytes)
            .await
    }

    pub async fn upload_media_file(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let outcome = self
            .upload_media_file_with_progress(
                channel_id,
                path,
                mime_type,
                &crate::TransferObserver::default(),
            )
            .await?;
        Ok(outcome.meta)
    }

    pub async fn upload_media_file_with_progress(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
        observer: &crate::TransferObserver,
    ) -> Result<crate::UploadOutcome, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        let obs = observer.with_default_limit(Arc::clone(&self.upload_limit_bps));
        session
            .upload_media_file_with_progress(channel_id, path, mime_type, &obs)
            .await
    }

    /// Inspect a local file (drag-and-drop / clipboard path) against the active server's upload
    /// limit and Mumina's supported media formats.
    pub async fn inspect_local_file(
        &self,
        path: PathBuf,
    ) -> Result<LocalFileInspection, ClientError> {
        let max_upload_bytes = {
            let guard = self.state.read().await;
            guard.session.as_ref().map(|s| s.max_upload_bytes())
        };
        tokio::task::spawn_blocking(move || core_inspect_local_file(&path, max_upload_bytes))
            .await
            .map_err(|e| ClientError::MediaError(format!("file inspection task failed: {e}")))?
    }

    pub async fn download_media_bytes(
        &self,
        media_id: &str,
    ) -> Result<DownloadedMedia, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session.download_media_bytes(media_id).await
    }

    pub async fn save_media_to_downloads(
        &self,
        media_id: &str,
    ) -> Result<SavedMediaInfo, ClientError> {
        self.save_media_to_downloads_with_progress(media_id, &crate::TransferObserver::default())
            .await
    }

    pub async fn save_media_to_downloads_with_progress(
        &self,
        media_id: &str,
        observer: &crate::TransferObserver,
    ) -> Result<SavedMediaInfo, ClientError> {
        let (session, downloads_dir) = {
            let guard = self.state.read().await;
            let sess = guard.session.clone().ok_or(ClientError::NotConnected)?;
            (sess, guard.downloads_dir.clone())
        };

        tokio::fs::create_dir_all(&downloads_dir).await?;
        let tmp_dest = downloads_dir.join(format!(".{media_id}.download.{}", std::process::id()));
        let obs = observer.with_default_limit(Arc::clone(&self.download_limit_bps));
        let meta = session
            .download_media_to_path_with_progress(media_id, &tmp_dest, &obs)
            .await?;
        let final_dest = unique_destination_path(&downloads_dir, &meta.filename);
        if let Err(err) = tokio::fs::rename(&tmp_dest, &final_dest).await {
            let _ = tokio::fs::remove_file(&tmp_dest).await;
            return Err(ClientError::Io(err));
        }

        Ok(SavedMediaInfo {
            media_id: meta.media_id,
            filename: meta.filename,
            path: final_dest.display().to_string(),
            byte_len: meta.byte_len,
        })
    }

    async fn active_session_and_pubkey(
        &self,
    ) -> Result<(Arc<ClientSession>, PublicKeyBytes), ClientError> {
        let guard = self.state.read().await;
        let session = guard.session.clone().ok_or(ClientError::NotConnected)?;
        let pubkey = IdentityKeypair::from_secret_bytes(guard.engine.identity_secret_bytes())
            .public_key_bytes();
        Ok((session, pubkey))
    }

    pub async fn set_mute(&self, muted: bool) -> Result<ClientSnapshot, ClientError> {
        let (session, deafened) = {
            let mut guard = self.state.write().await;
            let sess = guard.session.clone().ok_or(ClientError::NotConnected)?;
            let prev_muted = guard.self_muted;
            guard.self_muted = muted;
            if let Some(audio) = &guard.audio {
                audio.set_muted(muted);
            }
            if prev_muted != muted {
                guard.play_cue(if muted {
                    SoundCue::Mute
                } else {
                    SoundCue::Unmute
                });
            }
            (sess, guard.self_deafened)
        };

        session.set_voice_state(muted, deafened).await?;
        let snap = self.state.read().await.build_snapshot().await;
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap.clone())));
        Ok(snap)
    }

    pub async fn set_deafen(&self, deafened: bool) -> Result<ClientSnapshot, ClientError> {
        let (session, muted) = {
            let mut guard = self.state.write().await;
            let sess = guard.session.clone().ok_or(ClientError::NotConnected)?;
            let prev_deafened = guard.self_deafened;
            guard.self_deafened = deafened;
            self.video_hub.audio.set_deafened(deafened);
            if deafened {
                guard.self_muted = true;
            }
            if let Some(audio) = &guard.audio {
                audio.set_deafened(deafened);
                audio.set_muted(guard.self_muted);
            }
            if prev_deafened != deafened {
                guard.play_cue(if deafened {
                    SoundCue::Deafen
                } else {
                    SoundCue::Undeafen
                });
            }
            (sess, guard.self_muted)
        };

        session.set_voice_state(muted, deafened).await?;
        let snap = self.state.read().await.build_snapshot().await;
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap.clone())));
        Ok(snap)
    }

    pub async fn set_peer_volume(
        &self,
        session_id: SessionId,
        volume_pct: u16,
        local_muted: bool,
    ) -> Result<ClientSnapshot, ClientError> {
        let clamped_pct = volume_pct.min(MAX_PEER_VOLUME_PCT);
        let peer_fp = {
            let session = self.state.read().await.session.clone();
            if let Some(sess) = session {
                sess.peers()
                    .await
                    .into_iter()
                    .find(|p| p.session_id == session_id)
                    .map(|p| format_pubkey_fingerprint(&p.pubkey))
            } else {
                None
            }
        };
        let snapshot = {
            let mut guard = self.state.write().await;
            let mut pref = guard
                .peer_overrides
                .get(&session_id)
                .copied()
                .or_else(|| {
                    peer_fp
                        .as_deref()
                        .and_then(|fp| guard.engine.settings().peer_preferences.get(fp).copied())
                })
                .unwrap_or_default();
            let prev_muted = pref.muted;
            pref.volume_pct = clamped_pct;
            pref.muted = local_muted;
            if prev_muted != local_muted {
                guard.play_cue(if local_muted {
                    SoundCue::Mute
                } else {
                    SoundCue::Unmute
                });
            }
            if pref.is_default() {
                guard.peer_overrides.remove(&session_id);
            } else {
                guard.peer_overrides.insert(session_id, pref);
            }
            if let Some(audio) = &guard.audio {
                audio.set_sender_gain(session_id, f32::from(clamped_pct) / 100.0);
                audio.set_sender_muted(session_id, local_muted);
            }
            if let Some(fp) = peer_fp {
                let mut next = guard.engine.settings().clone();
                if pref.is_default() {
                    next.peer_preferences.remove(&fp);
                } else {
                    next.peer_preferences.insert(fp, pref);
                }
                if let Err(err) = guard.engine.update_settings(next) {
                    warn!(error = %err, "failed to persist peer audio preference");
                }
            }
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    /// Record focused-window key edges in delivery order, even while a settings
    /// write holds the controller lock. The session tick also reads this flag.
    pub fn set_manual_ptt_now(&self, pressed: bool) {
        self.manual_ptt.store(pressed, Ordering::Release);
        if let Ok(guard) = self.state.try_read()
            && let Some(audio) = &guard.audio
        {
            audio.set_ptt_pressed(pressed || guard.hotkey.is_pressed());
        }
    }

    pub async fn set_manual_ptt(&self, pressed: bool) {
        self.set_manual_ptt_now(pressed);
    }

    /// Update only the file transfer speed limits (in KiB/s, `0` = unlimited), persisting to
    /// `settings.toml` and applying immediately to any active upload or download.
    pub async fn set_transfer_speed_limits(
        &self,
        upload_kib_s: u32,
        download_kib_s: u32,
    ) -> Result<ClientSnapshot, ClientError> {
        self.edit_settings(|next| {
            next.upload_speed_limit_kib_s = upload_kib_s;
            next.download_speed_limit_kib_s = download_kib_s;
        })
        .await
    }

    pub async fn update_settings(
        &self,
        next: ClientSettings,
    ) -> Result<ClientSnapshot, ClientError> {
        self.edit_settings(move |settings| *settings = next).await
    }

    /// Edit the latest settings under the controller lock so concurrent, unrelated
    /// changes (e.g. bookmarks and volume) cannot overwrite each other.
    pub async fn edit_settings(
        &self,
        edit: impl FnOnce(&mut ClientSettings),
    ) -> Result<ClientSnapshot, ClientError> {
        let (snapshot, model_recheck) = {
            let mut guard = Arc::clone(&self.state).write_owned().await;
            let prev = guard.engine.settings().clone();
            let mut next = prev.clone();
            edit(&mut next);
            let rebind = prev.linux_hotkey_mode != next.linux_hotkey_mode
                || prev.ptt_hotkey != next.ptt_hotkey;
            if rebind && crate::normalize_keybind(&next.ptt_hotkey).is_none() {
                return Err(ClientError::InvalidInput(
                    "Unsupported push-to-talk key".into(),
                ));
            }
            let reset_ptt = rebind || prev.voice_mode != next.voice_mode;
            let (mut guard, saved) = tokio::task::spawn_blocking(move || {
                let saved = guard.engine.update_settings(next)?;
                if reset_ptt {
                    guard.manual_ptt.store(false, Ordering::Release);
                    if let Some(audio) = &guard.audio {
                        audio.reset_ptt();
                    }
                }
                if rebind {
                    // The retired input worker may still report a key edge
                    // while stopping. Never share its flag with a new binding.
                    guard.hotkey = create_hotkey_backend(
                        saved.linux_hotkey_mode,
                        &saved.ptt_hotkey,
                        Arc::new(AtomicBool::new(false)),
                    );
                }
                Ok::<_, ClientError>((guard, saved))
            })
            .await
            .map_err(std::io::Error::other)??;

            if prev.nickname != saved.nickname
                && let Some(session) = &guard.session
            {
                session.set_nickname(saved.nickname.clone()).await?;
            }
            guard
                .video_hub
                .set_prefer_hardware_decode(saved.video_hardware_decode);
            guard
                .video_hub
                .audio
                .set_output_device(saved.output_device_id.clone());
            if prev.output_device_id != saved.output_device_id
                || prev.audio_buffer_ms != saved.audio_buffer_ms
            {
                self.media_players
                    .change_output(saved.output_device_id.as_deref(), saved.audio_buffer_ms);
            }
            self.upload_limit_bps.store(
                u64::from(saved.upload_speed_limit_kib_s) * 1024,
                Ordering::Relaxed,
            );
            self.download_limit_bps.store(
                u64::from(saved.download_speed_limit_kib_s) * 1024,
                Ordering::Relaxed,
            );
            self.cue_router.sync_settings(&saved);

            let model_recheck = guard.model_auto_install_enabled
                && model_install::model_settings_changed(&prev, &saved);
            if model_recheck
                && matches!(
                    guard.model_auto_install,
                    ModelAutoInstallState::Failed { .. }
                )
            {
                guard.model_auto_install = ModelAutoInstallState::Idle;
            }

            let needs_audio_restart = prev.input_device_id != saved.input_device_id
                || prev.output_device_id != saved.output_device_id
                || prev.preferred_sample_rate_hz != saved.preferred_sample_rate_hz
                || prev.audio_buffer_ms != saved.audio_buffer_ms
                || prev.wasapi_exclusive_mode != saved.wasapi_exclusive_mode
                || prev.noise_suppression_enabled != saved.noise_suppression_enabled
                || prev.denoiser_backend != saved.denoiser_backend
                || prev.dpdfnet_model != saved.dpdfnet_model
                || prev.opus_frame_duration != saved.opus_frame_duration
                || prev.opus_bitrate_kbps != saved.opus_bitrate_kbps
                || prev.opus_vbr != saved.opus_vbr
                || prev.opus_inband_fec != saved.opus_inband_fec
                || prev.opus_expected_packet_loss_pct != saved.opus_expected_packet_loss_pct
                || prev.opus_dtx != saved.opus_dtx
                || prev.jitter_min_ms != saved.jitter_min_ms
                || prev.jitter_target_ms != saved.jitter_target_ms
                || prev.jitter_max_ms != saved.jitter_max_ms;

            if guard.current_channel_id.is_some()
                && let Some(session) = guard.session.clone()
            {
                if needs_audio_restart || guard.audio.is_none() {
                    Self::start_audio_locked(&mut guard, session);
                } else if let Some(audio) = &guard.audio {
                    audio.apply_live_params(live_params_from_settings(&saved));
                }
            } else if guard.loopback_active {
                if needs_audio_restart || guard.audio.is_none() {
                    guard.stop_audio();
                    self.start_loopback_locked(&mut guard);
                } else if let Some(audio) = &guard.audio {
                    audio.apply_live_params(live_params_from_settings(&saved));
                }
            }

            (guard.build_snapshot().await, model_recheck)
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        if model_recheck {
            self.spawn_model_auto_install();
        }
        Ok(snapshot)
    }

    pub async fn list_models(&self) -> Vec<ModelInstallStatus> {
        let manager = {
            let guard = self.state.read().await;
            guard.engine.model_manager()
        };
        let models = tokio::task::spawn_blocking(move || manager.list_models())
            .await
            .unwrap_or_default();
        let snap = {
            let mut guard = self.state.write().await;
            guard.models.clone_from(&models);
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
        models
    }

    pub async fn delete_model(&self, model_id: String) -> Result<ClientSnapshot, ClientError> {
        let manager = {
            let guard = self.state.read().await;
            guard.engine.model_manager()
        };
        let del_id = model_id.clone();
        let models =
            tokio::task::spawn_blocking(move || -> Result<Vec<ModelInstallStatus>, ClientError> {
                manager.delete_model(&del_id)?;
                Ok(manager.list_models())
            })
            .await
            .map_err(|e| ClientError::InvalidInput(format!("model task panicked: {e}")))??;

        let snapshot = {
            let mut guard = self.state.write().await;
            guard.models = models;
            if guard.engine.settings().dpdfnet_model == model_id {
                if guard.current_channel_id.is_some()
                    && let Some(session) = guard.session.clone()
                {
                    Self::start_audio_locked(&mut guard, session);
                } else if guard.loopback_active {
                    guard.stop_audio();
                    self.start_loopback_locked(&mut guard);
                }
            }
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    pub async fn set_loopback_test(&self, enabled: bool) -> Result<ClientSnapshot, ClientError> {
        self.set_mic_test(enabled, true).await
    }

    /// Start/stop the local mic self-test. With `playback == false` the capture pipeline and
    /// level meters run without playing the mic back (VAD calibration through speakers).
    /// Self-test audio is never transmitted to the channel.
    pub async fn set_mic_test(
        &self,
        enabled: bool,
        playback: bool,
    ) -> Result<ClientSnapshot, ClientError> {
        let mut start_err: Option<String> = None;
        let snapshot = {
            let mut guard = self.state.write().await;
            if enabled {
                guard.loopback_playback = playback;
                if guard.loopback_active
                    && let Some(audio) = &guard.audio
                {
                    audio.set_loopback_playback(playback);
                } else if guard.current_channel_id.is_some()
                    && let Some(session) = guard.session.clone()
                {
                    if guard.audio.is_some() {
                        guard.resume_loopback();
                    } else {
                        guard.loopback_active = true;
                        Self::start_audio_locked(&mut guard, session);
                    }
                } else {
                    guard.stop_audio();
                    self.start_loopback_locked(&mut guard);
                }
                if !guard.loopback_active {
                    start_err = guard.audio_error.clone();
                }
            } else if guard.current_channel_id.is_some() {
                if let Some(audio) = &guard.audio {
                    audio.set_loopback_enabled(false);
                }
                guard.loopback_active = false;
            } else {
                guard.stop_audio();
                guard.audio_error = None;
            }
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));

        if let Some(err) = start_err {
            return Err(ClientError::Audio(mumina_audio::AudioError::DeviceError(
                err,
            )));
        }
        Ok(snapshot)
    }

    fn start_loopback_locked(&self, guard: &mut ControllerState) {
        Self::start_loopback_with(&self.state, &self.events_tx, guard);
    }

    fn start_loopback_with(
        state: &Arc<RwLock<ControllerState>>,
        events_tx: &broadcast::Sender<ControllerEvent>,
        guard: &mut ControllerState,
    ) {
        let mut cfg = audio_config(guard);
        cfg.mic_test_playback = Some(guard.loopback_playback);
        match AudioEngine::start_loopback(cfg) {
            Ok(audio) => {
                guard.cue_router.set_audio_handle(audio.cue_handle());
                guard.audio = Some(audio);
                guard.audio_error = None;
                guard.loopback_active = true;

                let state_tick = Arc::clone(state);
                let tx_tick = events_tx.clone();
                let last_telemetry = Arc::clone(&guard.last_telemetry);
                guard.loopback_task = Some(tokio::spawn(async move {
                    let mut interval = tokio::time::interval(Duration::from_millis(60));
                    loop {
                        interval.tick().await;
                        let telemetry = {
                            let guard = state_tick.read().await;
                            if !guard.loopback_active || guard.session.is_some() {
                                break;
                            }
                            if let Some(audio) = &guard.audio {
                                let ls = audio.local_speaking();
                                VoiceTelemetry {
                                    local_speaking: ls,
                                    input_level_db: audio.input_level_db(),
                                    input_peak_db: audio.input_peak_db(),
                                    pre_denoise_level_db: audio.pre_denoise_level_db(),
                                    denoiser_inference_ms: audio.denoiser_inference_ms(),
                                    loopback_active: true,
                                    speaking_session_ids: Vec::new(),
                                    rtt_ms: None,
                                    jitter_ms: 0.0,
                                    packet_loss_pct: 0.0,
                                    tx_kbps: 0.0,
                                    rx_kbps: 0.0,
                                    active_talkers: u16::from(ls),
                                    plc_frames: 0,
                                    late_dropped: 0,
                                    ..VoiceTelemetry::default()
                                }
                            } else {
                                break;
                            }
                        };
                        if let Ok(mut lt) = last_telemetry.lock() {
                            *lt = telemetry.clone();
                        }
                        let _ = tx_tick.send(ControllerEvent::VoiceTelemetry(telemetry));
                    }
                }));
            }
            Err(err) => {
                warn!(error = %err, "failed to start loopback audio engine");
                guard.cue_router.set_audio_handle(None);
                guard.audio = None;
                guard.loopback_active = false;
                guard.audio_error = Some(err.to_string());
            }
        }
    }

    fn start_audio_locked(guard: &mut ControllerState, session: Arc<ClientSession>) {
        let cfg = audio_config(guard);
        let testing = cfg.mic_test_playback.is_some();
        guard.stop_audio();
        let (encoded_tx, encoded_rx) = std::sync::mpsc::sync_channel::<EncodedVoiceFrame>(128);

        match AudioEngine::start(cfg, encoded_tx) {
            Ok(audio) => {
                guard.loopback_active = testing;
                for (&sid, ov) in &guard.peer_overrides {
                    audio.set_sender_gain(sid, f32::from(ov.volume_pct) / 100.0);
                    audio.set_sender_muted(sid, ov.muted);
                }
                for &sid in &guard.bot_sessions {
                    audio.set_sender_normalization(sid, false);
                }
                guard.cue_router.set_audio_handle(audio.cue_handle());
                guard.audio = Some(audio);
                guard.audio_error = None;

                let active_channel = guard.start_voice_route();
                let generation = session.restart_voice_stream();
                let tx_session = session;
                let _ = std::thread::Builder::new()
                    .name("mumina-voice-tx".to_string())
                    .spawn(move || {
                        while let Ok(frame) = encoded_rx.recv() {
                            let cid = active_channel.load(Ordering::Acquire);
                            if cid != 0 {
                                let _ = tx_session.send_voice_in_generation(cid, frame, generation);
                            }
                        }
                    });
            }
            Err(err) => {
                warn!(error = %err, "failed to start live audio engine");
                guard.cue_router.set_audio_handle(None);
                guard.audio = None;
                guard.audio_error = Some(err.to_string());
            }
        }
    }

    /// Export the local Ed25519 identity secret key (`mumina-id-v1:<hex>`) for machine migration.
    pub async fn export_identity_key(&self) -> String {
        self.state.read().await.engine.export_identity_key()
    }

    /// Replace the local Ed25519 identity keypair, disconnecting any active session first.
    pub async fn import_identity_key(&self, raw: String) -> Result<ClientSnapshot, ClientError> {
        let _conn_guard = self.connect_lock.lock().await;
        let _ = self.disconnect_locked(false).await;
        let snapshot = {
            let mut guard = self.state.write().await;
            guard.engine.import_identity_key(&raw)?;
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    /// Return the resolved client log directory path.
    pub async fn log_dir_path(&self) -> String {
        self.state
            .read()
            .await
            .engine
            .log_dir()
            .display()
            .to_string()
    }

    /// Export a redacted JSON diagnostic bundle into the client log directory.
    pub async fn export_diagnostic_bundle(&self) -> Result<DiagnosticBundleInfo, ClientError> {
        let (snapshot, telemetry, log_dir) = {
            let guard = self.state.read().await;
            let snapshot = guard.build_snapshot().await;
            let telemetry = guard
                .last_telemetry
                .lock()
                .map(|g| g.clone())
                .unwrap_or_default();
            let log_dir = guard.engine.log_dir();
            (snapshot, telemetry, log_dir)
        };

        tokio::task::spawn_blocking(move || {
            let recent_logs = read_log_tail(&log_dir.join("mumina.log"), 200);
            let bundle = DiagnosticBundle {
                app_version: snapshot.app_version,
                os: std::env::consts::OS.to_string(),
                arch: std::env::consts::ARCH.to_string(),
                created_at_unix_ms: now_unix_ms(),
                identity_fingerprint: snapshot.identity_fingerprint,
                connection: snapshot.connection,
                server_name: snapshot.server_name,
                current_channel_id: snapshot.current_channel_id,
                denoiser_status: snapshot.denoiser_status,
                hotkey_status: snapshot.hotkey_status,
                devices: snapshot.devices,
                models: snapshot.models,
                settings: snapshot.settings.redacted(),
                telemetry,
                recent_logs,
            };
            write_diagnostic_bundle(&log_dir, &bundle)
        })
        .await
        .map_err(|e| ClientError::InvalidInput(format!("diagnostics task panicked: {e}")))?
    }

    fn spawn_session_tasks(
        state: Arc<RwLock<ControllerState>>,
        events_tx: broadcast::Sender<ControllerEvent>,
        video_hub: Arc<VideoSinkHub>,
        session: Arc<ClientSession>,
    ) -> Vec<JoinHandle<()>> {
        video_hub.set_session(Some(Arc::clone(&session)));

        // 1. Control Event Pump
        let state_ctrl = Arc::clone(&state);
        let sess_ctrl = Arc::clone(&session);
        let tx_ctrl = events_tx.clone();
        let hub_ctrl = Arc::clone(&video_hub);
        let ctrl_task = tokio::spawn(async move {
            while let Some(evt) = sess_ctrl.recv_event().await {
                match evt {
                    SessionEvent::PeerJoined(peer) => {
                        let mut guard = state_ctrl.write().await;
                        let peer_sid = peer.session_id;
                        let peer_ch = peer.channel_id;
                        let channel_join_cue = peer_join_channel_cue(&peer);
                        guard.hydrate_peer_preferences(&[peer]);
                        let prev_channel = guard.current_channel_id;
                        let next_channel = sess_ctrl.current_channel().await;
                        guard.current_channel_id = next_channel;
                        guard.drop_party_player_outside(next_channel);
                        if prev_channel.is_some() && next_channel.is_none() {
                            if let Some(target) = &mut guard.reconnect_target {
                                target.last_channel_id = None;
                            }
                            guard.stop_local_screen_share();
                            guard.stop_audio();
                            guard.audio_error = None;
                        }
                        if peer_sid != sess_ctrl.session_id() && !guard.self_deafened {
                            if next_channel.is_some() && peer_ch == next_channel {
                                guard.play_cue(channel_join_cue);
                            } else {
                                guard.play_cue(SoundCue::PeerJoinedServer);
                            }
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::PeerUpdated(peer) => {
                        let mut guard = state_ctrl.write().await;
                        let prev_peer_ch = guard
                            .peer_channels
                            .insert(peer.session_id, peer.channel_id)
                            .flatten();
                        let prev_channel = guard.current_channel_id;
                        let next_channel = sess_ctrl.current_channel().await;
                        guard.current_channel_id = next_channel;
                        guard.drop_party_player_outside(next_channel);
                        if prev_channel.is_some() && next_channel.is_none() {
                            if let Some(target) = &mut guard.reconnect_target {
                                target.last_channel_id = None;
                            }
                            guard.stop_local_screen_share();
                            guard.stop_audio();
                            guard.audio_error = None;
                        }
                        if peer.session_id != sess_ctrl.session_id()
                            && !guard.self_deafened
                            && prev_peer_ch != peer.channel_id
                            && let Some(my_ch) = next_channel
                        {
                            if peer.channel_id == Some(my_ch) {
                                guard.play_cue(peer_join_channel_cue(&peer));
                            } else if prev_peer_ch == Some(my_ch) {
                                guard.play_cue(SoundCue::PeerLeft);
                            }
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::PeerLeft { session_id } => {
                        let mut guard = state_ctrl.write().await;
                        guard.peer_overrides.remove(&session_id);
                        let prev_peer_ch = guard.peer_channels.remove(&session_id).flatten();
                        if let Some(audio) = &guard.audio {
                            audio.remove_sender(session_id);
                        }
                        if guard.watching.remove(&session_id) {
                            hub_ctrl.close_sink(session_id);
                        }
                        if !guard.self_deafened
                            && prev_peer_ch.is_some()
                            && prev_peer_ch == guard.current_channel_id
                        {
                            guard.play_cue(SoundCue::PeerLeft);
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ScreenShareStarted(info) => {
                        let guard = state_ctrl.read().await;
                        if !guard.self_deafened && guard.current_channel_id == Some(info.channel_id)
                        {
                            guard.play_cue(SoundCue::ScreenShareStart);
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ScreenShareUpdated(_) => {
                        let guard = state_ctrl.read().await;
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ScreenShareStopped { session_id, .. } => {
                        let mut guard = state_ctrl.write().await;
                        if guard.watching.remove(&session_id) {
                            hub_ctrl.close_sink(session_id);
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::WatchPartyUpdated(party) => {
                        let mut guard = state_ctrl.write().await;
                        if guard.known_watch_party_channels.insert(party.channel_id)
                            && !guard.self_deafened
                            && guard.current_channel_id == Some(party.channel_id)
                        {
                            guard.play_cue(SoundCue::WatchPartyStart);
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::WatchPartyEnded { channel_id } => {
                        let mut guard = state_ctrl.write().await;
                        guard.known_watch_party_channels.remove(&channel_id);
                        if guard
                            .party_player
                            .as_ref()
                            .is_some_and(|p| p.channel_id() == channel_id)
                        {
                            guard.leave_watch_party();
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::DrawGame(event) => {
                        draw_game::on_draw_game_event(&state_ctrl, &tx_ctrl, event).await;
                    }
                    SessionEvent::RequestVideoKeyframe => {
                        let guard = state_ctrl.read().await;
                        if let Some(local) = &guard.local_share {
                            local.request_keyframe();
                        }
                    }
                    SessionEvent::VideoUplinkReport {
                        queue_delay_ms,
                        watcher_resyncs,
                    } => {
                        let guard = state_ctrl.read().await;
                        if let Some(local) = &guard.local_share {
                            local.on_uplink_report(queue_delay_ms, watcher_resyncs);
                        }
                    }
                    SessionEvent::ChannelCreated(_)
                    | SessionEvent::ChannelUpdated(_)
                    | SessionEvent::ChannelsReordered(_) => {
                        let guard = state_ctrl.read().await;
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::Kicked { reason } => {
                        {
                            let mut guard = state_ctrl.write().await;
                            guard.reconnect_target = None;
                        }
                        let _ = tx_ctrl.send(ControllerEvent::ChatError {
                            message: format!("Kicked from server: {reason}"),
                        });
                    }
                    SessionEvent::ChannelDeleted { channel_id } => {
                        let mut guard = state_ctrl.write().await;
                        if let Some(target) = &mut guard.reconnect_target
                            && target.last_channel_id == Some(channel_id)
                        {
                            target.last_channel_id = None;
                        }
                        if guard.current_channel_id == Some(channel_id) {
                            guard.current_channel_id = None;
                            guard.stop_local_screen_share();
                            guard.stop_audio();
                            guard.audio_error = None;
                        }
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ControlError { message } => {
                        let _ = tx_ctrl.send(ControllerEvent::ChatError { message });
                    }
                    SessionEvent::Pong { rtt, .. } => {
                        let mut guard = state_ctrl.write().await;
                        guard.rtt_ms = Some(rtt.as_millis() as u32);
                        let snap = guard.build_snapshot().await;
                        drop(guard);
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                    SessionEvent::ChatMessage(dto) => {
                        let own_pubkey = {
                            let guard = state_ctrl.read().await;
                            IdentityKeypair::from_secret_bytes(guard.engine.identity_secret_bytes())
                                .public_key_bytes()
                        };
                        let view = to_chat_message_view(dto, &own_pubkey);
                        let _ = tx_ctrl.send(ControllerEvent::ChatMessage(view));
                    }
                    SessionEvent::Social(event) => {
                        let _ = tx_ctrl.send(ControllerEvent::Social(event));
                    }
                    SessionEvent::PinChanged {
                        channel_id,
                        message_id,
                        pinned,
                    } => {
                        let _ = tx_ctrl.send(ControllerEvent::PinChanged {
                            channel_id,
                            message_id,
                            pinned,
                        });
                    }
                    SessionEvent::AvatarChanged { fingerprint, rgba } => {
                        let _ = tx_ctrl.send(ControllerEvent::AvatarChanged { fingerprint, rgba });
                    }
                    SessionEvent::ChatMessageUpdated(dto) => {
                        let own_pubkey = {
                            let guard = state_ctrl.read().await;
                            IdentityKeypair::from_secret_bytes(guard.engine.identity_secret_bytes())
                                .public_key_bytes()
                        };
                        let view = to_chat_message_view(dto, &own_pubkey);
                        let _ = tx_ctrl.send(ControllerEvent::ChatMessageUpdated(view));
                    }
                    SessionEvent::ChatMessageDeleted {
                        channel_id,
                        message_id,
                        deleted_at_unix_ms,
                    } => {
                        let _ = tx_ctrl.send(ControllerEvent::ChatMessageDeleted(
                            ChatMessageDeletedEvent {
                                channel_id,
                                message_id,
                                deleted_at_unix_ms,
                            },
                        ));
                    }
                    SessionEvent::ChatError { message } => {
                        let _ = tx_ctrl.send(ControllerEvent::ChatError { message });
                    }
                    SessionEvent::Disconnected { reason } => {
                        debug!(reason = %reason, "session control stream ended");
                        let snap = {
                            let mut guard = state_ctrl.write().await;
                            guard.stop_local_screen_share();
                            guard.reset_video_receive();
                            guard.draw_game.reset();
                            guard.manual_ptt.store(false, Ordering::Release);
                            guard.stop_audio();
                            guard.session = None;
                            guard.current_channel_id = None;
                            guard.connected_endpoint = None;
                            guard.rtt_ms = None;
                            if let Some(target) = guard.reconnect_target.clone() {
                                let server_label = format!("{}:{}", target.host, target.port);
                                guard.engine.set_connection(ConnectionState::Connecting {
                                    server: server_label,
                                });
                                if let Some(prev) = guard.reconnect_task.take() {
                                    prev.abort();
                                }
                                let state_reconn = Arc::clone(&state_ctrl);
                                let tx_reconn = tx_ctrl.clone();
                                let hub_reconn = Arc::clone(&hub_ctrl);
                                guard.reconnect_task = Some(tokio::spawn(async move {
                                    run_reconnect_loop(state_reconn, tx_reconn, hub_reconn, target)
                                        .await;
                                }));
                            } else {
                                guard.engine.set_connection(ConnectionState::Disconnected);
                            }
                            guard.build_snapshot().await
                        };
                        let _ = tx_ctrl.send(ControllerEvent::StateChanged(Box::new(snap)));
                        break;
                    }
                }
            }
        });

        // 2. Periodic Ping / RTT Loop (5 s)
        let sess_ping = Arc::clone(&session);
        let ping_task = tokio::spawn(async move {
            let mut nonce: u64 = 1;
            let mut interval = tokio::time::interval(Duration::from_secs(5));
            loop {
                interval.tick().await;
                if sess_ping.ping(nonce).await.is_err() {
                    break;
                }
                nonce = nonce.wrapping_add(1);
            }
        });

        // 3. Voice Datagram RX Pump
        let state_rx = Arc::clone(&state);
        let sess_rx = Arc::clone(&session);
        let voice_rx_task = tokio::spawn(async move {
            while let Some(dgram) = sess_rx.recv_voice_datagram().await {
                let guard = state_rx.read().await;
                if let Some(audio) = &guard.audio {
                    audio.push_remote_packet(
                        dgram.sender_id,
                        JitterPacket {
                            generation: dgram.generation,
                            seq: dgram.seq,
                            timestamp: dgram.timestamp,
                            flags: dgram.flags,
                            payload: dgram.opus_payload,
                        },
                    );
                }
            }
        });

        // 3b. Video Track RX Pump
        let sess_vrx = Arc::clone(&session);
        let hub_rx = Arc::clone(&video_hub);
        let video_rx_task = tokio::spawn(async move {
            // Frames for presenters we are not watching are ignored by the hub (no open sink).
            while let Some(received) = sess_vrx.recv_video_frame().await {
                hub_rx.push_remote(received);
            }
        });

        // 4. PTT Sync & Speaking/Telemetry Ticker (15 ms PTT sync, ~60 ms telemetry or instant edge)
        let state_tick = Arc::clone(&state);
        let sess_tick = Arc::clone(&session);
        let tx_tick = events_tx;
        let hub_tick = Arc::clone(&video_hub);
        let tick_task = tokio::spawn(async move {
            let mut interval = tokio::time::interval(Duration::from_millis(15));
            let mut tick_count: u32 = 0;
            let mut prev_bw_at = Instant::now();
            let mut prev_tx_bytes: u64 = 0;
            let mut prev_rx_bytes: u64 = 0;
            let mut prev_vtx_bytes: u64 = 0;
            let mut prev_vrx_bytes: u64 = 0;
            let mut prev_vframes: u64 = 0;
            let mut cached_tx_kbps: f32 = 0.0;
            let mut cached_rx_kbps: f32 = 0.0;
            let mut cached_video_tx_kbps: f32 = 0.0;
            let mut cached_video_rx_kbps: f32 = 0.0;
            let mut cached_video_fps: f32 = 0.0;
            let mut cached_video_streams: Vec<VideoStreamTelemetry> = Vec::new();

            loop {
                interval.tick().await;
                tick_count = tick_count.wrapping_add(1);

                let net_stats = sess_tick.network_stats();
                let (
                    local_speaking,
                    input_level_db,
                    input_peak_db,
                    pre_denoise_level_db,
                    denoiser_inference_ms,
                    loopback_active,
                    speaking_senders,
                    rtt_ms,
                    mixer_telemetry,
                    video_encode_ms,
                    total_vframes,
                    last_telemetry_arc,
                    changed,
                ) = {
                    let guard = state_tick.read().await;
                    if !guard
                        .session
                        .as_ref()
                        .is_some_and(|s| Arc::ptr_eq(s, &sess_tick))
                    {
                        break;
                    }
                    let pressed =
                        guard.hotkey.is_pressed() || guard.manual_ptt.load(Ordering::Acquire);
                    let effective_rtt = guard.rtt_ms.or(Some(net_stats.quic_rtt_ms));
                    let video_encode_ms = guard.local_share.as_ref().map_or((0.0, 0, 0), |l| {
                        (l.last_encode_ms(), l.target_kbps(), l.frames_dropped())
                    });
                    let total_vframes = guard
                        .local_share
                        .as_ref()
                        .map_or(0, ActiveLocalShare::frames_sent);
                    if let Some(audio) = &guard.audio {
                        audio.set_ptt_pressed(pressed);
                        let ls = audio.local_speaking();
                        let lvl = audio.input_level_db();
                        let peak = audio.input_peak_db();
                        let pre_lvl = audio.pre_denoise_level_db();
                        let inf_ms = audio.denoiser_inference_ms();
                        let ss = audio.speaking_senders();
                        let mixer = audio.mixer_telemetry();
                        let edge = ls != guard.local_speaking || ss != guard.speaking_senders;
                        (
                            ls,
                            lvl,
                            peak,
                            pre_lvl,
                            inf_ms,
                            guard.loopback_active,
                            ss,
                            effective_rtt,
                            mixer,
                            video_encode_ms,
                            total_vframes,
                            Arc::clone(&guard.last_telemetry),
                            edge,
                        )
                    } else {
                        let edge = guard.local_speaking || !guard.speaking_senders.is_empty();
                        (
                            false,
                            -100.0,
                            -100.0,
                            -100.0,
                            0.0,
                            guard.loopback_active,
                            Vec::new(),
                            effective_rtt,
                            MixerTelemetry::default(),
                            video_encode_ms,
                            total_vframes,
                            Arc::clone(&guard.last_telemetry),
                            edge,
                        )
                    }
                };

                let now = Instant::now();
                let dt_secs = now.duration_since(prev_bw_at).as_secs_f32();
                if dt_secs >= 0.25 {
                    let tx_delta = net_stats.voice_tx_bytes.saturating_sub(prev_tx_bytes);
                    let rx_delta = net_stats.voice_rx_bytes.saturating_sub(prev_rx_bytes);
                    let vtx_delta = net_stats.video_tx_bytes.saturating_sub(prev_vtx_bytes);
                    let vrx_delta = net_stats.video_rx_bytes.saturating_sub(prev_vrx_bytes);
                    let vf_delta = total_vframes.saturating_sub(prev_vframes);
                    cached_tx_kbps = (tx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                    cached_rx_kbps = (rx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                    cached_video_tx_kbps = (vtx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                    cached_video_rx_kbps = (vrx_delta as f32 * 8.0) / (dt_secs * 1000.0);
                    cached_video_streams = hub_tick.telemetry();
                    cached_video_fps = if total_vframes > 0 {
                        vf_delta as f32 / dt_secs
                    } else {
                        cached_video_streams
                            .iter()
                            .filter(|s| !s.local_preview)
                            .map(|s| s.fps)
                            .fold(0.0, f32::max)
                    };
                    prev_tx_bytes = net_stats.voice_tx_bytes;
                    prev_rx_bytes = net_stats.voice_rx_bytes;
                    prev_vtx_bytes = net_stats.video_tx_bytes;
                    prev_vrx_bytes = net_stats.video_rx_bytes;
                    prev_vframes = total_vframes;
                    prev_bw_at = now;
                }

                if changed {
                    let mut guard = state_tick.write().await;
                    guard.local_speaking = local_speaking;
                    guard.speaking_senders.clone_from(&speaking_senders);
                    let snap = guard.build_snapshot().await;
                    drop(guard);
                    let _ = tx_tick.send(ControllerEvent::StateChanged(Box::new(snap)));
                }

                if changed || tick_count.is_multiple_of(4) {
                    let active_talkers = u16::from(local_speaking)
                        + u16::try_from(speaking_senders.len()).unwrap_or(0);
                    let telemetry = VoiceTelemetry {
                        local_speaking,
                        input_level_db,
                        input_peak_db,
                        pre_denoise_level_db,
                        denoiser_inference_ms,
                        loopback_active,
                        speaking_session_ids: speaking_senders,
                        rtt_ms,
                        jitter_ms: mixer_telemetry.avg_jitter_buffer_ms,
                        packet_loss_pct: mixer_telemetry.packet_loss_pct,
                        tx_kbps: cached_tx_kbps,
                        rx_kbps: cached_rx_kbps,
                        active_talkers,
                        plc_frames: mixer_telemetry.plc_frames,
                        late_dropped: mixer_telemetry.late_dropped,
                        video_tx_kbps: cached_video_tx_kbps,
                        video_rx_kbps: cached_video_rx_kbps,
                        video_encode_ms: video_encode_ms.0,
                        video_fps: cached_video_fps,
                        video_target_kbps: video_encode_ms.1,
                        video_dropped_frames: video_encode_ms.2,
                        video_streams: cached_video_streams.clone(),
                    };
                    if let Ok(mut lt) = last_telemetry_arc.lock() {
                        *lt = telemetry.clone();
                    }
                    let _ = tx_tick.send(ControllerEvent::VoiceTelemetry(telemetry));
                }
            }
        });

        vec![
            ctrl_task,
            ping_task,
            voice_rx_task,
            video_rx_task,
            tick_task,
        ]
    }
}

enum ConnectAttemptOutcome {
    Connected(Arc<ClientSession>),
    TofuPrompt { fingerprint: String },
    TofuMismatch { expected: String, actual: String },
}

fn interleave_addrs(addrs: Vec<std::net::SocketAddr>) -> Vec<std::net::SocketAddr> {
    if addrs.len() <= 1 {
        return addrs;
    }
    let first_is_v4 = addrs[0].is_ipv4();
    let mut v4 = Vec::new();
    let mut v6 = Vec::new();
    for addr in addrs {
        if addr.is_ipv4() {
            v4.push(addr);
        } else {
            v6.push(addr);
        }
    }
    let (mut primary, mut secondary) = if first_is_v4 {
        (v4.into_iter(), v6.into_iter())
    } else {
        (v6.into_iter(), v4.into_iter())
    };
    let mut out = Vec::new();
    loop {
        match (primary.next(), secondary.next()) {
            (Some(a), Some(b)) => {
                out.push(a);
                out.push(b);
            }
            (Some(a), None) => out.push(a),
            (None, Some(b)) => out.push(b),
            (None, None) => break,
        }
    }
    out
}

/// Handshake budget per resolved address when more addresses remain to try.
const NEXT_ADDR_CONNECT_TIMEOUT: Duration = Duration::from_secs(4);
/// Handshake budget for the last (or only) address. A QUIC + auth handshake takes a few round
/// trips, so a live server answers well within this even over a slow link.
const LAST_ADDR_CONNECT_TIMEOUT: Duration = Duration::from_secs(5);

async fn connect_resolved_addrs(
    identity: &IdentityKeypair,
    settings: &ClientSettings,
    addrs: &[std::net::SocketAddr],
    host: &str,
    password: &Option<String>,
    pinned_fp: Option<[u8; 32]>,
) -> Result<ConnectAttemptOutcome, ClientError> {
    let mut last_err: Option<ClientError> = None;
    for (idx, &server_addr) in addrs.iter().enumerate() {
        let is_last = idx + 1 == addrs.len();
        let policy = match pinned_fp {
            Some(fp) => Arc::new(TofuProbePolicy::pinned(fp)),
            None => Arc::new(TofuProbePolicy::probe()),
        };
        let connect_fut = ClientSession::connect(
            identity,
            settings,
            ConnectParams {
                server_addr,
                server_name: host.to_string(),
                password: password.clone(),
                tofu_policy: Arc::clone(&policy) as _,
                is_bot: false,
            },
        );

        // Without a limit an unreachable address waits out the full QUIC idle timeout (30 s).
        let limit = if is_last {
            LAST_ADDR_CONNECT_TIMEOUT
        } else {
            NEXT_ADDR_CONNECT_TIMEOUT
        };
        let attempt = match tokio::time::timeout(limit, connect_fut).await {
            Ok(res) => res,
            Err(_) => {
                debug!(addr = %server_addr, "connect attempt timed out");
                last_err = Some(ClientError::Io(std::io::Error::new(
                    std::io::ErrorKind::TimedOut,
                    format!(
                        "no answer from {server_addr} within {} s; check the address and port",
                        limit.as_secs()
                    ),
                )));
                continue;
            }
        };

        match attempt {
            Ok(session) => return Ok(ConnectAttemptOutcome::Connected(Arc::new(session))),
            Err(err) => {
                if let Some(observed) = policy.observed() {
                    let observed_str = format_cert_fingerprint(&observed);
                    if let Some(expected) = pinned_fp {
                        if observed != expected {
                            return Ok(ConnectAttemptOutcome::TofuMismatch {
                                expected: format_cert_fingerprint(&expected),
                                actual: observed_str,
                            });
                        }
                    } else {
                        return Ok(ConnectAttemptOutcome::TofuPrompt {
                            fingerprint: observed_str,
                        });
                    }
                }
                if matches!(
                    err,
                    ClientError::AuthRejected(_)
                        | ClientError::Protocol(_)
                        | ClientError::ProtocolMismatch { .. }
                ) {
                    return Err(err);
                }
                debug!(addr = %server_addr, error = %err, "connect attempt failed, trying next resolved address");
                if matches!(
                    err,
                    ClientError::Net(mumina_net::NetError::Connection(
                        mumina_net::quinn::ConnectionError::TimedOut
                    ))
                ) {
                    last_err = Some(ClientError::Io(std::io::Error::new(
                        std::io::ErrorKind::TimedOut,
                        format!(
                            "no answer from {server_addr} within {} s; check the address and port",
                            limit.as_secs()
                        ),
                    )));
                } else {
                    last_err = Some(err);
                }
            }
        }
    }

    Err(last_err
        .unwrap_or_else(|| ClientError::InvalidAddress("no resolved addresses".to_string())))
}

async fn run_reconnect_loop(
    state: Arc<RwLock<ControllerState>>,
    events_tx: broadcast::Sender<ControllerEvent>,
    video_hub: Arc<VideoSinkHub>,
    target: ReconnectTarget,
) {
    let mut backoff_secs: u64 = 1;
    let addr_display = format!("{}:{}", target.host, target.port);

    loop {
        tokio::time::sleep(Duration::from_secs(backoff_secs)).await;

        let (identity, settings, active_target) = {
            let guard = state.read().await;
            if guard.session.is_some() {
                return;
            }
            let Some(cur_target) = guard.reconnect_target.clone() else {
                return;
            };
            (
                IdentityKeypair::from_secret_bytes(guard.engine.identity_secret_bytes()),
                guard.engine.settings().clone(),
                cur_target,
            )
        };

        let max_backoff = u64::from(settings.reconnect_max_backoff_secs.clamp(2, 120));
        let Ok(raw_addrs) =
            tokio::net::lookup_host((active_target.host.as_str(), active_target.port)).await
        else {
            backoff_secs = backoff_secs.saturating_mul(2).min(max_backoff);
            continue;
        };
        let addrs = interleave_addrs(raw_addrs.collect());
        if addrs.is_empty() {
            backoff_secs = backoff_secs.saturating_mul(2).min(max_backoff);
            continue;
        };

        match connect_resolved_addrs(
            &identity,
            &settings,
            &addrs,
            &active_target.host,
            &active_target.password,
            Some(active_target.pinned_fingerprint),
        )
        .await
        {
            Ok(ConnectAttemptOutcome::Connected(session)) => {
                let mut rejoined_channel = None;
                if let Some(cid) = active_target.last_channel_id
                    && session.channels().await.iter().any(|c| c.id == cid)
                    && session.join_channel(Some(cid)).await.is_ok()
                {
                    rejoined_channel = Some(cid);
                }

                let snap = {
                    let mut guard = state.write().await;
                    if guard.reconnect_target.is_none() || guard.session.is_some() {
                        session.close();
                        return;
                    }
                    // A fresh server session defaults to unmuted and hearing.
                    // Restore presence before starting any replacement audio.
                    if (guard.self_muted || guard.self_deafened)
                        && session
                            .set_voice_state(guard.self_muted, guard.self_deafened)
                            .await
                            .is_err()
                    {
                        session.close();
                        continue;
                    }
                    guard.clear_session_tasks();
                    guard.engine.set_connection(ConnectionState::Connected {
                        server: addr_display.clone(),
                        rtt_ms: 0,
                    });
                    guard.connected_endpoint = Some(addr_display);
                    guard.session = Some(Arc::clone(&session));
                    guard.current_channel_id = rejoined_channel;
                    guard.rtt_ms = None;
                    guard.audio_error = None;
                    guard.server_requires_update = false;
                    guard.peer_overrides.clear();
                    guard.peer_channels.clear();
                    guard.bot_sessions.clear();
                    let initial_peers = session.peers().await;
                    guard.hydrate_peer_preferences(&initial_peers);
                    guard.reconnect_task = None;
                    if rejoined_channel.is_some() {
                        ClientController::start_audio_locked(&mut guard, Arc::clone(&session));
                    }
                    guard.tasks = ClientController::spawn_session_tasks(
                        Arc::clone(&state),
                        events_tx.clone(),
                        Arc::clone(&video_hub),
                        Arc::clone(&session),
                    );
                    guard.build_snapshot().await
                };
                info!(server = %session.server_name(), "reconnected to Mumina server");
                let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
                return;
            }
            Ok(
                ConnectAttemptOutcome::TofuPrompt { .. }
                | ConnectAttemptOutcome::TofuMismatch { .. },
            ) => {
                debug!("reconnect aborted due to server certificate change");
                return;
            }
            Err(err) => {
                debug!(error = %err, backoff_secs, "reconnect attempt failed");
                if err.server_protocol_newer().is_some() {
                    let mut guard = state.write().await;
                    if !guard.server_requires_update {
                        warn!("{err}");
                        guard.server_requires_update = true;
                        let snap = guard.build_snapshot().await;
                        let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                }
                backoff_secs = backoff_secs.saturating_mul(2).min(max_backoff);
            }
        }
    }
}

fn audio_config(guard: &ControllerState) -> AudioEngineConfig {
    let settings = guard.engine.settings();
    let model_manager = guard.engine.model_manager();
    let frame_duration = match settings.opus_frame_duration {
        OpusFrameDurationMs::Ms10 => OpusFrameDuration::Ms10,
        OpusFrameDurationMs::Ms20 => OpusFrameDuration::Ms20,
        OpusFrameDurationMs::Ms40 => OpusFrameDuration::Ms40,
    };
    let frame_ms = frame_duration.ms() as u16;
    let (model_path, expected_sha256) = model_manager.resolve_model(&settings.dpdfnet_model);
    let denoiser_enabled =
        settings.noise_suppression_enabled && settings.denoiser_backend == DenoiserBackend::DpdfNet;
    AudioEngineConfig {
        initially_muted: guard.self_muted,
        initially_deafened: guard.self_deafened,
        mic_test_playback: guard.loopback_active.then_some(guard.loopback_playback),
        input_device_id: settings.input_device_id.clone(),
        output_device_id: settings.output_device_id.clone(),
        preferred_sample_rate_hz: settings.preferred_sample_rate_hz,
        audio_buffer_ms: settings.audio_buffer_ms,
        wasapi_exclusive_mode: settings.wasapi_exclusive_mode,
        opus_config: OpusConfig {
            frame_duration,
            bitrate_kbps: settings.opus_bitrate_kbps,
            vbr: settings.opus_vbr,
            inband_fec: settings.opus_inband_fec,
            expected_packet_loss_pct: settings.opus_expected_packet_loss_pct,
            dtx: settings.opus_dtx,
        },
        jitter_config: JitterBufferConfig {
            min_delay_ms: settings.jitter_min_ms,
            target_delay_ms: settings.jitter_target_ms,
            max_delay_ms: settings.jitter_max_ms,
            frame_ms,
        },
        denoiser: DenoiserEngineConfig {
            enabled: denoiser_enabled,
            model_id: settings.dpdfnet_model.clone(),
            model_path: Some(model_path),
            expected_sha256,
            attenuation_limit_db: settings.dpdfnet_attenuation_limit_db,
            wet_mix_pct: settings.dpdfnet_wet_mix_pct,
        },
        soft_limiter: settings.soft_limiter_enabled,
        normalizer: settings.normalizer_config(),
        input_gain_pct: settings.input_volume_pct,
        output_volume_pct: settings.output_volume_pct,
        ptt_mode: settings.voice_mode == VoiceActivationMode::PushToTalk,
        ptt_release_delay_ms: settings.ptt_release_delay_ms,
        vad_open_db: settings.vad_open_threshold_db,
        vad_close_db: settings.vad_close_threshold_db,
        vad_hold_ms: settings.vad_hold_ms,
        vad_release_ms: settings.vad_release_ms,
        high_pass_filter_hz: settings.high_pass_filter_hz,
    }
}

fn live_params_from_settings(settings: &ClientSettings) -> LiveAudioParams {
    LiveAudioParams {
        input_gain_pct: settings.input_volume_pct,
        output_volume_pct: settings.output_volume_pct,
        ptt_mode: settings.voice_mode == VoiceActivationMode::PushToTalk,
        ptt_release_delay_ms: settings.ptt_release_delay_ms,
        vad_open_db: settings.vad_open_threshold_db,
        vad_close_db: settings.vad_close_threshold_db,
        vad_hold_ms: settings.vad_hold_ms,
        vad_release_ms: settings.vad_release_ms,
        high_pass_filter_hz: settings.high_pass_filter_hz,
        soft_limiter: settings.soft_limiter_enabled,
        normalizer: settings.normalizer_config(),
        denoiser_attenuation_limit_db: settings.dpdfnet_attenuation_limit_db,
        denoiser_wet_mix_pct: settings.dpdfnet_wet_mix_pct,
    }
}

#[cfg(test)]
mod tests {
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
}
