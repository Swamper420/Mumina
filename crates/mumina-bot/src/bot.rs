//! The `Bot` handle: connect, events, chat, voice and watch parties.

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU16, Ordering};
use std::time::Duration;

use mumina_crypto::{IdentityKeypair, format_cert_fingerprint};
use mumina_net::TofuProbePolicy;
use mumina_protocol::{
    AttachmentMetaDto, BotPanel, BotPanelResponse, ChannelId, ChannelInfo, ChatMessageDto,
    PeerInfo, SessionId, WatchPartyAction, WatchPartyState, is_watch_party_mime, suggest_username,
};
use mumina_session::{
    AccountEvent, AccountId, AccountRequest, AuthCredential, AuthErrorCode, BotPanels,
    BotPanelsStatus, ChatHistoryPageRaw, ClientError, ClientSession, ConnectParams,
    IncomingPanelRequest, Role, SessionEvent, SessionOptions, WatchPartyView,
    guess_mime_from_filename,
};
use tokio::sync::{Mutex, mpsc};
use tokio::task::JoinHandle;
use tracing::{info, warn};

use crate::audio_file;
use crate::config::{BotAudioMode, BotConfig, KnownServers, ServerTarget};
use crate::voice::{ListenerMsg, VoiceListener, VoiceSpeaker};
use crate::{BOT_SAMPLE_RATE_HZ, BotError};

mod connect;
mod playback;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
/// How long a watch-party start waits for the server to confirm it.
const PARTY_CONFIRM_TIMEOUT: Duration = Duration::from_secs(5);

/// One decoded voice packet from one speaker (48 kHz mono `f32`).
#[derive(Debug, Clone, PartialEq)]
pub struct VoiceChunk {
    pub session_id: SessionId,
    pub channel_id: ChannelId,
    pub seq: u32,
    pub samples: Vec<f32>,
}

/// Everything a bot can react to.
#[derive(Debug, Clone, PartialEq)]
pub enum BotEvent {
    /// A new chat message in any channel (including the bot's own).
    Chat(ChatMessageDto),
    ChatEdited(ChatMessageDto),
    ChatDeleted {
        channel_id: ChannelId,
        message_id: i64,
    },
    PeerJoined(PeerInfo),
    /// A peer changed (channel, mute, ...). Also fires for the bot itself after joining.
    PeerUpdated(PeerInfo),
    PeerLeft {
        session_id: SessionId,
    },
    ChannelsChanged,
    /// Decoded speech (only when `BotConfig::receive_voice`).
    Voice(VoiceChunk),
    /// A speaker finished a talkspurt.
    VoiceEnded {
        session_id: SessionId,
    },
    WatchPartyUpdated(WatchPartyState),
    WatchPartyEnded {
        channel_id: ChannelId,
    },
    /// A streaming audio track started with [`Bot::start_track`] finished playing naturally.
    TrackFinished {
        track_id: u64,
    },
    /// A streaming audio track started with [`Bot::start_track`] failed to open or decode.
    TrackError {
        track_id: u64,
        message: String,
    },
    /// Someone sent a request to the bot's published panel (see [`Bot::publish_panel`]); answer
    /// it with [`Bot::respond_panel`].
    PanelRequest(IncomingPanelRequest),
    /// The server refused something the bot asked for.
    Error(String),
    /// The connection is gone; no further events follow.
    Disconnected {
        reason: String,
    },
}

/// A connected bot. All methods take `&self`; share it with `Arc<Bot>`.
pub struct Bot {
    session: Arc<ClientSession>,
    identity_fingerprint: String,
    nickname: String,
    audio_mode: BotAudioMode,
    channel: Arc<AtomicU16>,
    speaker: VoiceSpeaker,
    events: Mutex<mpsc::Receiver<BotEvent>>,
    /// Lets the panel stream add `PanelRequest` events without keeping the queue open.
    events_tx: mpsc::WeakSender<BotEvent>,
    /// The bot panel stream, opened by the first publish.
    panels: Mutex<Option<Arc<BotPanels>>>,
    panel_task: std::sync::Mutex<Option<JoinHandle<()>>>,
    tasks: Vec<JoinHandle<()>>,
}

impl Bot {
    #[must_use]
    pub fn session_id(&self) -> SessionId {
        self.session.session_id()
    }

    #[must_use]
    pub fn nickname(&self) -> &str {
        &self.nickname
    }

    /// The bot's account (compare with `ChatMessageDto::sender_pubkey`).
    #[must_use]
    pub fn account_id(&self) -> AccountId {
        self.session.account_id()
    }

    /// Short fingerprint of the bot's Ed25519 identity, the key of this device.
    #[must_use]
    pub fn identity_fingerprint(&self) -> &str {
        &self.identity_fingerprint
    }

    #[must_use]
    pub fn server_name(&self) -> &str {
        self.session.server_name()
    }

    /// The underlying session, for anything this API does not cover.
    #[must_use]
    pub fn session(&self) -> &Arc<ClientSession> {
        &self.session
    }

    pub async fn channels(&self) -> Vec<ChannelInfo> {
        self.session.channels().await
    }

    pub async fn peers(&self) -> Vec<PeerInfo> {
        self.session.peers().await
    }

    pub async fn current_channel(&self) -> Option<ChannelId> {
        self.session.current_channel().await
    }

    /// Wait for the next event (`None` once the bot is disconnected and drained).
    pub async fn next_event(&self) -> Option<BotEvent> {
        self.events.lock().await.recv().await
    }

    // ---- channels ---------------------------------------------------------------------------

    /// Join a voice channel (`None` leaves voice) and wait until the server confirms it.
    pub async fn join_channel(&self, channel_id: Option<ChannelId>) -> Result<(), BotError> {
        self.session.join_channel(channel_id).await?;
        let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
        while self.session.current_channel().await != channel_id {
            if tokio::time::Instant::now() >= deadline {
                return Err(BotError::Config(format!(
                    "server did not move the bot to channel {channel_id:?}"
                )));
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
        self.channel
            .store(channel_id.unwrap_or(0), Ordering::Release);
        Ok(())
    }

    /// Find a channel by id (`"2"`) or case-insensitive name.
    pub async fn find_channel(&self, name_or_id: &str) -> Option<ChannelInfo> {
        let wanted = name_or_id.trim();
        let channels = self.channels().await;
        if let Ok(id) = wanted.parse::<ChannelId>()
            && let Some(c) = channels.iter().find(|c| c.id == id)
        {
            return Some(c.clone());
        }
        channels
            .into_iter()
            .find(|c| c.name.eq_ignore_ascii_case(wanted))
    }

    async fn require_channel(&self) -> Result<ChannelId, BotError> {
        self.current_channel().await.ok_or(BotError::NotInChannel)
    }

    // ---- chat -------------------------------------------------------------------------------

    /// Send a message to the bot's current channel.
    pub async fn send_message(&self, body: impl Into<String>) -> Result<(), BotError> {
        let channel_id = self.require_channel().await?;
        self.send_message_to(channel_id, body).await
    }

    pub async fn send_message_to(
        &self,
        channel_id: ChannelId,
        body: impl Into<String>,
    ) -> Result<(), BotError> {
        self.send_message_with_attachment(channel_id, body, None)
            .await
    }

    /// Send a chat message to `channel_id`, optionally attaching an already-uploaded `media_id`.
    pub async fn send_message_with_attachment(
        &self,
        channel_id: ChannelId,
        body: impl Into<String>,
        attachment_id: Option<String>,
    ) -> Result<(), BotError> {
        self.session
            .send_chat_message(channel_id, body.into(), attachment_id)
            .await?;
        Ok(())
    }

    /// Upload a file and post it to `channel_id` with an optional caption.
    pub async fn send_file(
        &self,
        channel_id: ChannelId,
        path: &Path,
        caption: impl Into<String>,
    ) -> Result<AttachmentMetaDto, BotError> {
        let meta = self
            .session
            .upload_media_file(channel_id, path, None)
            .await?;
        self.session
            .send_chat_message(channel_id, caption.into(), Some(meta.media_id.clone()))
            .await?;
        Ok(meta)
    }

    pub async fn edit_message(&self, message_id: i64, body: String) -> Result<(), BotError> {
        Ok(self.session.edit_chat_message(message_id, body).await?)
    }

    pub async fn delete_message(&self, message_id: i64) -> Result<(), BotError> {
        Ok(self.session.delete_chat_message(message_id).await?)
    }

    /// One page of history, newest first (`before_id` pages further back).
    pub async fn history(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        limit: u16,
    ) -> Result<ChatHistoryPageRaw, BotError> {
        Ok(self
            .session
            .fetch_chat_history(channel_id, before_id, limit)
            .await?)
    }

    /// Download and verify an attachment into memory.
    pub async fn download(&self, media_id: &str) -> Result<Vec<u8>, BotError> {
        Ok(self.session.download_media_bytes(media_id).await?.bytes)
    }

    // ---- lifecycle --------------------------------------------------------------------------

    /// Close the connection and stop all background work.
    pub async fn disconnect(self) {
        self.speaker.stop();
        for task in &self.tasks {
            task.abort();
        }
        self.session.close();
    }
}

impl Drop for Bot {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
        if let Some(task) = self
            .panel_task
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            task.abort();
        }
    }
}

async fn pump_session_events(
    session: Arc<ClientSession>,
    channel: Arc<AtomicU16>,
    listener: Option<Arc<VoiceListener>>,
    events: mpsc::Sender<BotEvent>,
) {
    let own_id = session.session_id();
    while let Some(evt) = session.recv_event().await {
        let out = match evt {
            SessionEvent::PeerJoined(peer) => BotEvent::PeerJoined(peer),
            SessionEvent::PeerUpdated(peer) => {
                if peer.session_id == own_id {
                    channel.store(peer.channel_id.unwrap_or(0), Ordering::Release);
                }
                BotEvent::PeerUpdated(peer)
            }
            SessionEvent::PeerLeft { session_id } => {
                if let Some(listener) = &listener {
                    listener.push(ListenerMsg::Forget(session_id));
                }
                BotEvent::PeerLeft { session_id }
            }
            SessionEvent::ChannelCreated(_)
            | SessionEvent::ChannelUpdated(_)
            | SessionEvent::ChannelDeleted { .. }
            | SessionEvent::ChannelsReordered(_) => BotEvent::ChannelsChanged,
            SessionEvent::ControlError { message } | SessionEvent::ChatError { message } => {
                BotEvent::Error(message)
            }
            SessionEvent::ChatMessage(msg) => BotEvent::Chat(msg),
            SessionEvent::ChatMessageUpdated(msg) => BotEvent::ChatEdited(msg),
            SessionEvent::ChatMessageDeleted {
                channel_id,
                message_id,
                ..
            } => BotEvent::ChatDeleted {
                channel_id,
                message_id,
            },
            SessionEvent::WatchPartyUpdated(state) => BotEvent::WatchPartyUpdated(state),
            SessionEvent::WatchPartyEnded { channel_id } => {
                BotEvent::WatchPartyEnded { channel_id }
            }
            SessionEvent::Disconnected { reason } => {
                channel.store(0, Ordering::Release);
                let _ = events.send(BotEvent::Disconnected { reason }).await;
                return;
            }
            SessionEvent::Account(AccountEvent::Error { message }) => BotEvent::Error(message),
            // Bots do not present screen shares, manage accounts or care about RTT pongs.
            SessionEvent::Social(_)
            | SessionEvent::PinChanged { .. }
            | SessionEvent::AvatarChanged { .. }
            | SessionEvent::Pong { .. }
            | SessionEvent::ScreenShareStarted(_)
            | SessionEvent::ScreenShareUpdated(_)
            | SessionEvent::ScreenShareStopped { .. }
            | SessionEvent::RequestVideoKeyframe
            | SessionEvent::VideoUplinkReport { .. }
            | SessionEvent::Kicked { .. }
            | SessionEvent::Account(_)
            | SessionEvent::CapabilitiesUpdated(_)
            | SessionEvent::ChannelVoiceAdvice { .. } => continue,
        };
        if events.send(out).await.is_err() {
            return;
        }
    }
    let _ = events
        .send(BotEvent::Disconnected {
            reason: "session closed".into(),
        })
        .await;
}
