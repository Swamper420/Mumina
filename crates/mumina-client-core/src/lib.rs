//! Headless client engine for Mumina.
//!
//! All client state, settings persistence, identity management, audio control, and QUIC
//! session orchestration live here so they can be integration-tested without a GUI.

pub mod bot_panel;
pub mod bot_song;
pub mod chat;
pub use mumina_crypto::new_message_id;
pub mod clipboard;
pub mod controller;
mod device_label;
pub mod diagnostics;
pub mod files;
pub mod hotkeys;
pub mod media_player;
pub mod media_transfer;
pub mod models;
pub mod session;
pub mod settings;
pub mod sound_pack;
pub mod vad_calibration;
pub mod video;
pub mod watch_party;

use std::path::{Path, PathBuf};

use directories::ProjectDirs;
use mumina_audio::list_audio_devices;
pub use mumina_audio::{
    AudioDeviceInfo, AudioDeviceInventory, DenoiserStatus, SOUND_GROUPS, SoundClip, SoundCue,
    SoundGroup, SoundOrigin,
};
use mumina_crypto::IdentityKeypair;
use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use bot_panel::{
    BotPanels, BotPanelsStatus, IncomingPanelRequest, LivePanel, PANEL_REQUEST_TIMEOUT,
    PANEL_SLOW_REQUEST_TIMEOUT,
};
pub use bot_song::{SONG_DOWNLOAD_CANCELLED, SavedBotSong, SongFileInfo};
pub use chat::{
    ChatHistoryPageView, ChatMessageDeletedEvent, ChatMessageView, DownloadedMedia,
    LocalFileInspection, MediaCompatibility, SavedMediaInfo, check_media_compatibility,
    decode_local_video_preview_rgba, decode_still_image_rgba, guess_mime_from_filename,
    inspect_local_file, sanitize_download_filename,
};
pub use clipboard::{
    ClipboardAttachment, MAX_CLIPBOARD_IMAGE_BYTES, attachment_from_offers, parse_file_uri_list,
    read_clipboard_attachment,
};
pub use controller::{
    BotPanelView, BotPanelsView, ClientController, ClientSnapshot, ConnectCredential,
    ConnectRequest, ConnectResult, ControllerEvent, Cues, EncoderProbe, InviteSecret, InviteUri,
    MicTake, ModelAutoInstallState, ModelInstallSource, PeerView, SOUND_MAX, SavedSounds,
    SessionSignal, ShareAudioOptions, ShareAudioRequest, SharedFileView, SharedFilesView,
    SoundRecording, SoundView, SoundsView, VideoCodecStatus, VoiceTelemetry, install_cue_synth,
    join_address, panel_request_timeout, parse_invite_uri, split_address,
};
pub use diagnostics::{DiagnosticBundle, DiagnosticBundleInfo};
pub use files::{SharedFiles, SharedFilesStatus};
pub use hotkeys::{HotkeyBackend, HotkeyBackendStatus, create_hotkey_backend, normalize_keybind};
pub use media_player::{
    MediaFramePull, MediaPlayerCommand, MediaPlayerHub, MediaPlayerInfo, MediaPlayerOptions,
    MediaPlayerStatus,
};
pub use media_transfer::{
    TransferControl, TransferObserver, TransferPhase, TransferProgress, UploadOutcome,
};
pub use models::{ModelInstallStatus, ModelManager};
pub use mumina_audio::ShareAudioMode;
pub use mumina_protocol::{
    AccountEvent, AccountId, AccountInfo, AccountRequest, AttachmentMetaDto, AuthCredential,
    AuthErrorCode, DeviceInfo, InviteInfo, InviteKind, Role, ScreenShareInfo, ServerCapabilities,
    SharedFileDto, VideoCodec, WatchPartyAction, WatchPartyState,
};
#[cfg(target_os = "android")]
pub use mumina_video::phone_camera;
pub use mumina_video::{
    CodecPreference, CodecRuntimeStatus, DecodedPixelFormat, EncoderInfo, EncoderPreference,
    ScreenCapturer, ScreenSource, ScreenSourceKind, SyntheticScreenCapturer, media_playback_status,
    set_ffmpeg_search_dirs,
};
pub use session::{
    AccountSnapshot, ChatHistoryPageRaw, ClientSession, ConnectParams, ReceivedVideoFrame,
    SessionEvent, VideoTrackSender,
};
pub use settings::{
    ClientSettings, DEFAULT_WATCH_PARTY_VOLUME_PCT, DenoiserBackend, LinuxHotkeyMode,
    MAX_OPUS_BITRATE_KBPS, MAX_PEER_VOLUME_PCT, MAX_SOUND_VOLUME_PCT,
    MAX_TRANSFER_SPEED_LIMIT_KIB_S, OpusFrameDurationMs, PeerPreference, SETTINGS_SCHEMA_VERSION,
    ServerBookmark, SoundPref, VideoRenderMode, VoiceActivationMode,
};
pub use sound_pack::{
    InstalledPack, MAX_PACK_TEXT, SOUND_PACK_EXTENSION, SoundPack, clean_pack_text,
};
pub use vad_calibration::{
    MIN_CALIBRATION_SAMPLES, VadCalibrationQuality, VadCalibrationResult, suggest_vad_thresholds,
};
pub use video::{VideoPull, VideoPullMode, VideoSinkHub, VideoStreamTelemetry};
pub use watch_party::{
    LiveWatchParty, WATCH_PARTY_DRIFT_TOLERANCE_MS, WatchPartyRegistry, WatchPartyView,
    plan_watch_party_sync,
};

/// Install `rustls`'s process-wide `ring` crypto provider once (safe to call multiple times).
/// Required before any `reqwest`/`rustls` HTTPS client (such as model downloads or the desktop
/// auto-updater) runs when `rustls-no-provider` is enabled.
pub fn install_tls_crypto_provider() {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();
}

#[derive(Debug, Error)]
pub enum ClientError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("TOML parse error: {0}")]
    TomlDecode(#[from] toml::de::Error),
    #[error("TOML serialize error: {0}")]
    TomlEncode(#[from] toml::ser::Error),
    #[error("crypto error: {0}")]
    Crypto(#[from] mumina_crypto::CryptoError),
    #[error("network error: {0}")]
    Net(#[from] mumina_net::NetError),
    #[error("protocol error: {0}")]
    Protocol(#[from] mumina_protocol::ProtocolError),
    /// The server refused to sign us in; `reason` is user-facing.
    #[error("sign-in refused: {reason}")]
    Auth {
        code: mumina_protocol::AuthErrorCode,
        reason: String,
    },
    /// The server speaks another wire protocol version (it, or this client, needs an update).
    #[error("{}", protocol_mismatch_text(.server, .client))]
    ProtocolMismatch { server: u8, client: u8 },
    #[error("unexpected protocol message: {0}")]
    UnexpectedProtocolMessage(String),
    #[error("session control channel closed")]
    ChannelClosed,
    #[error("could not resolve OS application config directory")]
    MissingConfigDir,
    #[error("invalid server address or invite URI: {0}")]
    InvalidAddress(String),
    #[error("audio error: {0}")]
    Audio(#[from] mumina_audio::AudioError),
    #[error("video error: {0}")]
    Video(#[from] mumina_video::VideoError),
    #[error("not connected to a server")]
    NotConnected,
    #[error("connection attempt cancelled")]
    Cancelled,
    #[error("invalid parameter: {0}")]
    InvalidInput(String),
    #[error("chat request failed: {0}")]
    ChatError(String),
    #[error("{0}")]
    DrawWordList(String),
    #[error("media transfer failed: {0}")]
    MediaError(String),
    /// A bot panel request failed (the bot refused it, timed out, or the server lacks panels).
    #[error("{0}")]
    BotPanel(String),
    /// A pet-chicken action failed (microphone, silent cluck, ...); the text is user-facing.
    #[error("{0}")]
    Coop(String),
    /// Recording, importing or packing sounds failed; the text is user-facing.
    #[error("{0}")]
    Sound(String),
}

impl ClientError {
    /// The server's protocol version when the server is **newer** than this client, i.e. when
    /// updating this client (not the server) fixes the connection.
    #[must_use]
    pub fn server_protocol_newer(&self) -> Option<u8> {
        match self {
            Self::ProtocolMismatch { server, client } if server > client => Some(*server),
            _ => None,
        }
    }
}

fn protocol_mismatch_text(server: &u8, client: &u8) -> String {
    if server > client {
        format!(
            "this server runs a newer version of Mumina (protocol {server}, this client speaks \
             {client}); update Mumina to connect"
        )
    } else {
        format!(
            "this server runs an older version of Mumina (protocol {server}, this client speaks \
             {client}); ask the server admin to update it"
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum ConnectionState {
    Disconnected,
    Connecting { server: String },
    Connected { server: String, rtt_ms: u32 },
}

/// Typed bootstrap payload returned to the thin UI layer on startup.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ClientBootstrapState {
    pub app_version: String,
    pub identity_fingerprint: String,
    pub connection: ConnectionState,
    pub denoiser_status: DenoiserStatus,
    pub settings: ClientSettings,
    pub devices: AudioDeviceInventory,
}

/// Headless Mumina client controller.
pub struct ClientEngine {
    config_dir: PathBuf,
    identity: IdentityKeypair,
    settings: ClientSettings,
    connection: ConnectionState,
}

impl ClientEngine {
    /// Initialize `ClientEngine` using the OS-standard per-user config directory.
    pub fn open_default() -> Result<Self, ClientError> {
        let dirs =
            ProjectDirs::from("org", "mumina", "Mumina").ok_or(ClientError::MissingConfigDir)?;
        Self::open_in_dir(dirs.config_dir())
    }

    /// Initialize `ClientEngine` rooted in an explicit directory (ideal for headless tests).
    pub fn open_in_dir(config_dir: &Path) -> Result<Self, ClientError> {
        let identity = IdentityKeypair::load_or_create(&config_dir.join("identity.key"))?;
        let settings = ClientSettings::load_or_default(&config_dir.join("settings.toml"))?;
        Ok(Self {
            config_dir: config_dir.to_path_buf(),
            identity,
            settings,
            connection: ConnectionState::Disconnected,
        })
    }

    #[must_use]
    pub fn config_dir(&self) -> &Path {
        &self.config_dir
    }

    #[must_use]
    pub fn log_dir(&self) -> PathBuf {
        self.config_dir.join("logs")
    }

    #[must_use]
    pub fn model_manager(&self) -> ModelManager {
        ModelManager::new(&self.config_dir)
    }

    #[must_use]
    pub fn identity_fingerprint(&self) -> String {
        self.identity.fingerprint()
    }

    #[must_use]
    pub fn export_identity_key(&self) -> String {
        self.identity.export_hex()
    }

    pub fn import_identity_key(&mut self, raw: &str) -> Result<String, ClientError> {
        let next = IdentityKeypair::import_hex(raw)?;
        next.save(&self.config_dir.join("identity.key"))?;
        let fp = next.fingerprint();
        self.identity = next;
        Ok(fp)
    }

    #[must_use]
    pub fn settings(&self) -> &ClientSettings {
        &self.settings
    }

    #[must_use]
    pub fn identity_secret_bytes(&self) -> [u8; 32] {
        self.identity.secret_bytes()
    }

    #[must_use]
    pub fn connection(&self) -> &ConnectionState {
        &self.connection
    }

    pub fn set_connection(&mut self, connection: ConnectionState) {
        self.connection = connection;
    }

    /// Sanitize, store, and persist updated settings.
    pub fn update_settings(
        &mut self,
        mut next: ClientSettings,
    ) -> Result<ClientSettings, ClientError> {
        next.sanitize();
        next.save(&self.config_dir.join("settings.toml"))?;
        self.settings = next.clone();
        Ok(next)
    }

    /// Connect a headless QUIC session using this engine's identity and settings.
    pub async fn connect(&self, params: ConnectParams) -> Result<ClientSession, ClientError> {
        ClientSession::connect(&self.identity, &self.settings, params).await
    }

    /// Explicitly report denoiser availability (never claim DPDFNet is active without loaded weights).
    #[must_use]
    pub fn denoiser_status(&self) -> DenoiserStatus {
        if !self.settings.noise_suppression_enabled
            || self.settings.denoiser_backend == DenoiserBackend::Bypass
        {
            return DenoiserStatus::Bypassed;
        }
        let (expected, _) = self
            .model_manager()
            .resolve_model(&self.settings.dpdfnet_model);
        if expected.is_file() {
            DenoiserStatus::DpdfNetActive {
                model: self.settings.dpdfnet_model.clone(),
            }
        } else {
            DenoiserStatus::ModelMissing {
                expected_path: expected.display().to_string(),
            }
        }
    }

    #[must_use]
    pub fn bootstrap_state(&self) -> ClientBootstrapState {
        ClientBootstrapState {
            app_version: env!("CARGO_PKG_VERSION").to_string(),
            identity_fingerprint: self.identity.fingerprint(),
            connection: self.connection.clone(),
            denoiser_status: self.denoiser_status(),
            settings: self.settings.clone(),
            devices: list_audio_devices(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn protocol_mismatch_says_who_must_update() {
        let newer = ClientError::ProtocolMismatch {
            server: 6,
            client: 5,
        };
        assert_eq!(newer.server_protocol_newer(), Some(6));
        assert!(newer.to_string().contains("update Mumina"), "{newer}");
        let older = ClientError::ProtocolMismatch {
            server: 4,
            client: 5,
        };
        assert_eq!(older.server_protocol_newer(), None);
        assert!(older.to_string().contains("server admin"), "{older}");
        assert_eq!(ClientError::NotConnected.server_protocol_newer(), None);
    }

    #[test]
    fn engine_persists_identity_and_sanitized_settings() {
        let dir =
            std::env::temp_dir().join(format!("mumina-client-core-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);

        let mut engine = ClientEngine::open_in_dir(&dir).expect("open engine");
        let fp1 = engine.identity_fingerprint();

        let mut updated = engine.settings().clone();
        updated.nickname = "  Alice  ".to_string();
        updated.advanced_mode = true;
        updated.opus_bitrate_kbps = 999; // should clamp to 128
        updated.vad_open_threshold_db = -40.0;
        updated.vad_close_threshold_db = -20.0; // should clamp <= open

        let saved = engine.update_settings(updated).expect("save settings");
        assert_eq!(saved.nickname, "Alice");
        assert!(saved.advanced_mode);
        assert_eq!(saved.opus_bitrate_kbps, 128);
        assert_eq!(saved.vad_close_threshold_db, -40.0);

        let reopened = ClientEngine::open_in_dir(&dir).expect("reopen engine");
        assert_eq!(reopened.identity_fingerprint(), fp1);
        assert_eq!(reopened.settings().nickname, "Alice");
        assert!(reopened.settings().advanced_mode);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
