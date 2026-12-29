//! Headless Mumina bot SDK.
//!
//! A bot is an ordinary Mumina client whose account was made with a bot invite (everyone sees a BOT
//! badge). It can:
//! - **hear**: receive every voice packet of its channel decoded to 48 kHz mono PCM, per speaker
//!   ([`BotEvent::Voice`] / [`BotEvent::VoiceEnded`]);
//! - **speak**: queue 48 kHz mono PCM (or an audio file) that is Opus-encoded and sent in real
//!   time ([`Bot::speak`], [`Bot::play_audio_file`]);
//! - **chat**: read live messages and history, send messages and attachments;
//! - **host watch parties**: upload a video and start a synchronized party that plays for
//!   everyone in the channel at the same time ([`Bot::host_watch_party`]), then play / pause /
//!   seek / stop it.
//! - **bridge** to other languages: [`bridge`] serves a connected bot over line-delimited JSON
//!   (the `mumina-bot-bridge` binary), so e.g. Python bots can join Mumina.
//!
//! Opus decoding and encoding run on dedicated OS threads (never Tokio workers), as everywhere
//! else in Mumina. The bot has no audio devices; it never touches `cpal`.

pub mod audio_file;
mod bot;
pub mod bridge;
pub mod commands;
mod config;
pub mod music;
mod voice;
mod volume;

use mumina_session::{AuthErrorCode, ClientError};
use thiserror::Error;

pub use bot::{Bot, BotEvent, VoiceChunk};
pub use config::{BotAudioMode, BotConfig, INVITE_ENV, KnownServers, ServerTarget, invite_or_env};
pub use mumina_protocol::{
    AttachmentMetaDto, BotPanel, BotPanelRequest, BotPanelResponse, ChannelId, ChannelInfo,
    ChatMessageDto, PeerInfo, SessionId, WatchPartyAction, WatchPartyState,
};
pub use mumina_session::{IncomingPanelRequest, WatchPartyView};
pub use volume::volume_pct_to_gain;

/// Sample rate of all PCM the bot hears and speaks.
pub const BOT_SAMPLE_RATE_HZ: u32 = mumina_audio::INTERNAL_SAMPLE_RATE_HZ;

/// Process exit status of `mumina-bot` / `mumina-music-bot` when the server speaks a newer
/// protocol. `deploy/mumina-*bot.service` starts `mumina-update.service` on this status so the
/// bot bundle catches up with an auto-updated server.
pub const EXIT_SERVER_NEWER: u8 = 75;

impl BotError {
    /// The server's protocol version when it is newer than this bot.
    #[must_use]
    pub fn server_protocol_newer(&self) -> Option<u8> {
        match self {
            Self::Client(err) => err.server_protocol_newer(),
            _ => None,
        }
    }

    /// Whether connecting again can only fail the same way until someone changes the bot's
    /// configuration or its account.
    #[must_use]
    pub const fn is_fatal(&self) -> bool {
        match self {
            Self::UnknownFingerprint { .. }
            | Self::FingerprintMismatch { .. }
            | Self::Config(_)
            | Self::Crypto(_)
            | Self::NoAccount => true,
            Self::Client(ClientError::Auth { code, .. }) => !matches!(
                code,
                AuthErrorCode::TooManyAttempts | AuthErrorCode::ServerFull
            ),
            _ => false,
        }
    }
}

#[derive(Debug, Error)]
pub enum BotError {
    #[error(transparent)]
    Client(#[from] ClientError),
    #[error("crypto error: {0}")]
    Crypto(#[from] mumina_crypto::CryptoError),
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("audio error: {0}")]
    Audio(String),
    #[error("configuration error: {0}")]
    Config(String),
    #[error(
        "the server's certificate fingerprint is unknown ({observed}); pass it with --fingerprint \
         or an invite URI, or allow --trust-on-first-use"
    )]
    UnknownFingerprint { observed: String },
    #[error(
        "this bot has no account on the server: ask an admin for a bot invite link and pass it once \
         with --invite"
    )]
    NoAccount,
    #[error("server certificate mismatch: pinned {expected}, server presented {actual}")]
    FingerprintMismatch { expected: String, actual: String },
    #[error("the bot is not in a voice channel")]
    NotInChannel,
    #[error("background task failed: {0}")]
    Task(String),
    /// A request was refused (bad input, a name already taken ...); the text is user-facing.
    #[error("{0}")]
    Rejected(String),
}
