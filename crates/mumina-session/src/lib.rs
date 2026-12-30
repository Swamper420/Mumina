//! Authenticated QUIC sessions and streams shared by native clients and bots.
//! No audio devices, decoders, display server, or application settings required.

pub mod bot_panel;
pub mod bot_song;
pub mod chat;
pub mod device_label;
pub mod files;
pub mod invite;
pub mod media_transfer;
pub mod server_admin;
pub mod session;
pub mod watch_party;

pub use bot_panel::{
    BotPanels, BotPanelsStatus, IncomingPanelRequest, LivePanel, PANEL_REQUEST_TIMEOUT,
    PANEL_SLOW_REQUEST_TIMEOUT,
};
pub use bot_song::{SONG_DOWNLOAD_CANCELLED, SavedBotSong, SongFileInfo};
pub use chat::{DownloadedMedia, guess_mime_from_filename};
pub use files::{SharedFiles, SharedFilesStatus};
pub use invite::*;
pub use media_transfer::{
    TransferControl, TransferObserver, TransferPhase, TransferProgress, UploadDest, UploadOutcome,
};
pub use mumina_crypto::new_message_id;
pub use mumina_protocol::{
    AccountEvent, AccountId, AccountInfo, AccountRequest, AttachmentMetaDto, AuthCredential,
    AuthErrorCode, DeviceInfo, InviteInfo, InviteKind, Role, ScreenShareInfo, ServerCapabilities,
    SharedFileDto, VideoCodec, WatchPartyAction, WatchPartyState,
};
pub use session::{
    AccountSnapshot, ChatHistoryPageRaw, ClientSession, ConnectParams, ReceivedVideoFrame,
    ReceivedVoiceDatagram, SessionEvent, VideoTrackSender,
};
use thiserror::Error;
pub use watch_party::{
    LiveWatchParty, WATCH_PARTY_DRIFT_TOLERANCE_MS, WatchPartyRegistry, WatchPartyView,
    plan_watch_party_sync,
};

/// Seekable input for optional attachment metadata extraction on a blocking worker.
pub trait MediaReader: std::io::Read + std::io::Seek + Send {}
impl<R: std::io::Read + std::io::Seek + Send> MediaReader for R {}

pub type MediaProbe = fn(Box<dyn MediaReader>, u64, &str) -> mumina_protocol::MediaDetails;

#[derive(Clone, Default)]
pub struct SessionOptions {
    pub transport: mumina_net::ClientTransportOptions,
    pub media_probe: Option<MediaProbe>,
}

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
    Audio(#[source] Box<dyn std::error::Error + Send + Sync>),
    #[error("video error: {0}")]
    Video(#[source] Box<dyn std::error::Error + Send + Sync>),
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
    /// A Shared Files request failed; the text is user-facing.
    #[error("{0}")]
    Files(String),
    /// A bot panel request failed (the bot refused it, timed out, or the server lacks panels).
    #[error("{0}")]
    BotPanel(String),
    /// The server refused something a SuperUser asked for; the text is user-facing.
    #[error("{0}")]
    Server(String),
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
