//! Session connection parameters, events, network stats, and video track sender.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mumina_net::{TofuPolicy, quinn, write_video_frame};
use mumina_protocol::{
    AccountEvent, AccountId, AuthCredential, ChannelId, ChannelInfo, ChatMessageDto, PeerInfo,
    PublicKeyBytes, Role, ScreenShareInfo, ServerCapabilities, SessionId, VideoFrame,
    WatchPartyState,
};
use serde::{Deserialize, Serialize};
use tokio::sync::oneshot;

use crate::ClientError;

/// Parameters required to establish a headless QUIC session to a Mumina server.
#[derive(Debug, Clone)]
pub struct ConnectParams {
    pub server_addr: SocketAddr,
    pub server_name: String,
    /// How this device proves which account it belongs to.
    pub credential: AuthCredential,
    pub tofu_policy: Arc<dyn TofuPolicy>,
}

/// The account this connection is signed in to, and the key of this device.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountSnapshot {
    pub account_id: AccountId,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    /// Runs the server. The role is `Admin` then.
    #[serde(default)]
    pub superuser: bool,
    pub device_pubkey: PublicKeyBytes,
}

impl AccountSnapshot {
    /// Follow a change the server announced for our own session.
    pub(super) fn follow(&mut self, own: &PeerInfo) {
        self.username.clone_from(&own.username);
        self.display_name.clone_from(&own.display_name);
        self.role = if own.is_bot {
            Role::Bot
        } else if own.is_admin {
            Role::Admin
        } else {
            Role::Member
        };
        self.superuser = own.is_superuser;
    }
}

/// Asynchronous control-plane, chat, and connection lifecycle events emitted by `ClientSession`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    PeerJoined(PeerInfo),
    PeerUpdated(PeerInfo),
    PeerLeft {
        session_id: SessionId,
    },
    ChannelCreated(ChannelInfo),
    ChannelUpdated(ChannelInfo),
    ChannelDeleted {
        channel_id: ChannelId,
    },
    ChannelsReordered(Vec<ChannelInfo>),
    Kicked {
        reason: String,
    },
    ControlError {
        message: String,
    },
    Pong {
        nonce: u64,
        rtt: Duration,
    },
    ChatMessage(ChatMessageDto),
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
    ChatMessageUpdated(ChatMessageDto),
    ChatMessageDeleted {
        channel_id: ChannelId,
        message_id: i64,
        deleted_at_unix_ms: i64,
    },
    ChatError {
        message: String,
    },
    ScreenShareStarted(ScreenShareInfo),
    ScreenShareUpdated(ScreenShareInfo),
    ScreenShareStopped {
        session_id: SessionId,
        channel_id: ChannelId,
    },
    RequestVideoKeyframe,
    /// See `ControlMessage::VideoUplinkReport`.
    VideoUplinkReport {
        generation: u32,
        queue_delay_ms: u32,
        delivered_bytes: u64,
        sample_ms: u32,
    },
    /// A watch party started or changed (already applied to `ClientSession::watch_party`).
    WatchPartyUpdated(WatchPartyState),
    WatchPartyEnded {
        channel_id: ChannelId,
    },
    /// Answer to an [`ClientSession::account_request`](super::ClientSession::account_request),
    /// or a list that changed.
    Account(AccountEvent),
    /// Server capabilities changed while connected (already applied to `ClientSession::capabilities`).
    CapabilitiesUpdated(ServerCapabilities),
    /// Server SFU aggregated channel loss advice for adaptive RED redundancy depth.
    ChannelVoiceAdvice {
        max_loss_pct_x10: u16,
        recommended_red_depth: u8,
    },
    Disconnected {
        reason: String,
    },
}

/// Raw paginated chat history returned from `ClientSession::fetch_chat_history`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChatHistoryPageRaw {
    pub channel_id: ChannelId,
    pub messages: Vec<ChatMessageDto>,
    pub has_more: bool,
}

pub(super) type PendingPosts = HashMap<u64, oneshot::Sender<Result<i64, ClientError>>>;
pub(super) type PendingHistoryMap =
    HashMap<u64, oneshot::Sender<Result<ChatHistoryPageRaw, ClientError>>>;
pub(super) type PendingEditHistoryMap =
    HashMap<u64, oneshot::Sender<Result<Vec<mumina_protocol::MessageEdit>, ClientError>>>;

/// Snapshot of live QUIC, voice-datagram, and video-track transport statistics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SessionNetworkStats {
    pub quic_rtt_ms: u32,
    pub quic_lost_packets: u64,
    pub quic_sent_packets: u64,
    pub oversized_voice: u64,
    pub failed_voice: u64,
    pub dropped_voice: u64,
    pub voice_tx_bytes: u64,
    pub voice_rx_bytes: u64,
    pub video_tx_bytes: u64,
    pub video_rx_bytes: u64,
    pub current_mtu: u16,
    /// `true` when voice datagrams flow over the dedicated audio-only QUIC connection;
    /// `false` while using the main QUIC connection as a fallback.
    pub voice_transport_dedicated: bool,
}

/// A voice datagram tagged with the monotonic `Instant` it was read from the QUIC socket.
#[derive(Debug, Clone)]
pub struct ReceivedVoiceDatagram {
    pub arrived_at: Instant,
    pub datagram: mumina_protocol::VoiceDatagram,
}

/// A video frame received from the server, tagged with the local id of the QUIC stream it
/// arrived on (a resync opens a new stream; frames from older streams must be ignored).
#[derive(Debug, Clone)]
pub struct ReceivedVideoFrame {
    pub stream_id: u64,
    pub arrived: Instant,
    pub frame: VideoFrame,
}

/// Publisher handle of a `StreamKind::VideoTrack` or `StreamKind::ShareAudio` stream.
pub struct VideoTrackSender {
    pub(super) send: quinn::SendStream,
    pub(super) tx_video_bytes: Arc<AtomicU64>,
}

impl VideoTrackSender {
    pub async fn send_frame(&mut self, frame: &VideoFrame) -> Result<(), ClientError> {
        write_video_frame(&mut self.send, frame).await?;
        self.tx_video_bytes
            .fetch_add(frame.wire_len() as u64, Ordering::Relaxed);
        Ok(())
    }

    /// Write part of an encoded frame. For senders that pace a large frame over time.
    pub async fn send_bytes(&mut self, part: &[u8]) -> Result<(), ClientError> {
        self.send
            .write_all(part)
            .await
            .map_err(mumina_net::NetError::from)?;
        self.tx_video_bytes
            .fetch_add(part.len() as u64, Ordering::Relaxed);
        Ok(())
    }

    pub fn finish(mut self) {
        let _ = self.send.finish();
    }

    /// Abandon this stream and discard any unsent buffered video (uplink congestion restart).
    /// The server keeps the share alive and waits for the replacement stream.
    pub fn reset_for_restart(mut self) {
        let _ = self.send.reset(quinn::VarInt::from_u32(
            mumina_protocol::VIDEO_STREAM_RESTART_CODE,
        ));
    }
}
