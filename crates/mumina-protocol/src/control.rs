//! Control-stream messages, channel info, and peer roster types.

use serde::{Deserialize, Serialize};

use crate::{
    AccountEvent, AccountId, AccountRequest, AuthCredential, AuthErrorCode, ChannelId,
    PublicKeyBytes, Role, ScreenShareInfo, ServerCapabilities, SessionId, VideoCodec,
    WatchPartyAction, WatchPartyQueueRequest, WatchPartyState,
};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelInfo {
    pub id: ChannelId,
    pub name: String,
    pub description: String,
    pub is_default: bool,
    #[serde(default)]
    pub position: u16,
}

/// One connected device. An account with several devices online has several entries.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerInfo {
    pub session_id: SessionId,
    pub account_id: AccountId,
    /// Unique handle, for `@mentions`.
    pub username: String,
    pub display_name: String,
    /// E.g. "Linux PC".
    pub device_label: String,
    pub channel_id: Option<ChannelId>,
    pub self_muted: bool,
    pub self_deafened: bool,
    pub server_muted: bool,
    pub is_admin: bool,
    #[serde(default)]
    pub screen_sharing: bool,
    /// The account has the bot role (shown with a BOT badge).
    #[serde(default)]
    pub is_bot: bool,
    /// Runs the server itself, on top of being an admin (`is_admin` is set too).
    #[serde(default)]
    pub is_superuser: bool,
}

/// Control messages exchanged on `StreamKind::Control`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlMessage {
    ServerHello {
        protocol_version: u8,
        server_name: String,
        nonce: [u8; 32],
        max_upload_bytes: u64,
    },
    ClientAuth {
        device_pubkey: PublicKeyBytes,
        /// Over the server nonce and the server's certificate fingerprint.
        signature: Vec<u8>,
        credential: AuthCredential,
    },
    AuthOk {
        session_id: SessionId,
        account_id: AccountId,
        username: String,
        display_name: String,
        role: Role,
        channels: Vec<ChannelInfo>,
        peers: Vec<PeerInfo>,
        #[serde(default)]
        active_screen_shares: Vec<ScreenShareInfo>,
        #[serde(default)]
        active_watch_parties: Vec<WatchPartyState>,
        #[serde(default)]
        capabilities: ServerCapabilities,
        /// Random session-scoped token for binding a dedicated audio-only QUIC connection
        /// (`StreamKind::VoiceBind`) on the same UDP port. Never log this value.
        #[serde(default)]
        voice_token: [u8; 16],
    },
    AuthErr {
        reason: String,
        #[serde(default)]
        code: AuthErrorCode,
    },
    JoinChannel {
        channel_id: Option<ChannelId>,
    },
    CreateChannel {
        name: String,
        description: String,
    },
    UpdateChannel {
        channel_id: ChannelId,
        name: String,
        description: String,
    },
    DeleteChannel {
        channel_id: ChannelId,
    },
    ReorderChannels {
        channel_ids: Vec<ChannelId>,
    },
    ChannelCreated(ChannelInfo),
    ChannelUpdated(ChannelInfo),
    ChannelDeleted {
        channel_id: ChannelId,
    },
    ChannelsReordered {
        channels: Vec<ChannelInfo>,
    },
    /// Admin -> server: mute or unmute the account of a peer at the SFU. It stays that way when
    /// they reconnect.
    ServerMutePeer {
        session_id: SessionId,
        muted: bool,
    },
    /// Admin -> server: disconnect a peer with an optional reason.
    KickPeer {
        session_id: SessionId,
        reason: Option<String>,
    },
    /// Admin -> server: move a peer to another voice channel (or `None` for lobby).
    MovePeer {
        session_id: SessionId,
        channel_id: Option<ChannelId>,
    },
    /// Admin -> server: end the screen share of a peer.
    StopPeerScreenShare {
        session_id: SessionId,
    },
    /// Server -> kicked peer: sent right before closing the connection.
    Kicked {
        reason: String,
    },
    ControlError {
        message: String,
    },
    VoiceStateUpdate {
        self_muted: bool,
        self_deafened: bool,
    },
    /// Announce a share, or with the `generation` of the running one a change to it.
    StartScreenShare {
        generation: u32,
        format_rev: u16,
        width: u16,
        height: u16,
        fps: u8,
        codec: VideoCodec,
        source_name: String,
        #[serde(default)]
        encoder_name: String,
        #[serde(default)]
        bitrate_kbps: u32,
        #[serde(default)]
        has_audio: bool,
        #[serde(default)]
        codec_profile: Option<String>,
    },
    StopScreenShare,
    /// Subscribe to (`watch = true`) or unsubscribe from one presenter. A client may watch any
    /// number of presenters simultaneously; each gets its own server->client VideoTrack stream.
    WatchScreenShare {
        presenter_session_id: SessionId,
        watch: bool,
    },
    /// Watcher -> server: my decoder needs a fresh keyframe from this presenter.
    RequestScreenShareKeyframe {
        presenter_session_id: SessionId,
    },
    /// Watcher -> server: my downlink fell behind; discard queued video for this presenter,
    /// restart my VideoTrack stream at the next keyframe.
    ResyncScreenShare {
        presenter_session_id: SessionId,
    },
    /// Server -> presenter, every 250 ms in which anything of share `generation` arrived. So
    /// whatever is sent is covered by a report within 250 ms of its arrival, also the last frame
    /// before a still picture. Without new data there are no reports.
    /// Trouble of a watcher is never part of this.
    VideoUplinkReport {
        generation: u32,
        /// How much later than at best pictures arrive now, as the median of the sample but of no
        /// fewer than the last three. The best is the smallest delay of the last 15 to 30 seconds,
        /// so no common clock is needed. Sound stands in while no picture is sent.
        queue_delay_ms: u32,
        /// All bytes of this share that arrived since it began: pictures and sound with their
        /// frame headers, over all streams, counted as they come in and not once a frame is
        /// complete. The gain over the report before arrived in this sample.
        delivered_bytes: u64,
        /// Length of the sample by the server's clock. Idle time has no reports and is in none.
        sample_ms: u32,
    },
    ScreenShareStarted(ScreenShareInfo),
    ScreenShareUpdated(ScreenShareInfo),
    ScreenShareStopped {
        session_id: SessionId,
        channel_id: ChannelId,
    },
    RequestVideoKeyframe,
    /// Start (or replace) the watch party of the sender's current voice channel with a chat
    /// attachment. `duration_ms` is informational (the server never decodes media).
    StartWatchParty {
        media_id: String,
        #[serde(default)]
        duration_ms: Option<u64>,
    },
    /// Play / pause / seek the watch party of the sender's current voice channel.
    WatchPartyControl {
        entry_id: u32,
        action: WatchPartyAction,
    },
    /// End the watch party of the sender's current voice channel for everyone.
    StopWatchParty {
        entry_id: u32,
    },
    /// Edit the clip queue of the sender's channel party.
    WatchPartyQueue(WatchPartyQueueRequest),
    /// Server -> all: a party started or changed (position is valid at send time).
    WatchPartyUpdated(WatchPartyState),
    /// Server -> all: the party in `channel_id` ended.
    WatchPartyEnded {
        channel_id: ChannelId,
    },
    /// Client -> server: account, device and invite management.
    Account(AccountRequest),
    /// Server -> client: the answers, and later changes.
    AccountEvent(AccountEvent),
    /// Server -> all: server capabilities changed while connected (e.g. invites or games toggled).
    CapabilitiesUpdated(ServerCapabilities),
    PeerJoined(PeerInfo),
    PeerUpdated(PeerInfo),
    PeerLeft {
        session_id: SessionId,
    },
    Ping {
        nonce: u64,
    },
    Pong {
        nonce: u64,
    },
    /// Client -> server: request a fresh 128-bit token to re-bind a dropped audio-only QUIC
    /// connection without disconnecting the main session.
    RequestVoiceToken,
    /// Server -> client: freshly rotated token for `StreamKind::VoiceBind`. Never log.
    VoiceToken {
        token: [u8; 16],
    },
    /// Client -> server: periodic (~2 s) receiver quality summary for the current voice channel.
    VoiceQualityReport {
        /// Recent packet loss percentage multiplied by 10 (e.g. `25` = 2.5%).
        loss_pct_x10: u16,
        /// Late-dropped frames per minute observed across channel speakers.
        late_per_min: u16,
    },
    /// Server -> active channel speakers: aggregated numeric quality hint so senders can adapt
    /// RED redundancy depth (0, 1, or 2) without the server ever decoding audio.
    ChannelVoiceAdvice {
        max_loss_pct_x10: u16,
        recommended_red_depth: u8,
    },
}

impl std::fmt::Debug for ControlMessage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::ServerHello {
                protocol_version,
                server_name,
                nonce,
                max_upload_bytes,
            } => f
                .debug_struct("ServerHello")
                .field("protocol_version", protocol_version)
                .field("server_name", server_name)
                .field("nonce", nonce)
                .field("max_upload_bytes", max_upload_bytes)
                .finish(),
            Self::ClientAuth {
                device_pubkey,
                signature,
                credential,
            } => f
                .debug_struct("ClientAuth")
                .field("device_pubkey", device_pubkey)
                .field("signature", signature)
                .field("credential", credential)
                .finish(),
            Self::AuthOk {
                session_id,
                account_id,
                username,
                display_name,
                role,
                channels,
                peers,
                active_screen_shares,
                active_watch_parties,
                capabilities,
                voice_token: _,
            } => f
                .debug_struct("AuthOk")
                .field("session_id", session_id)
                .field("account_id", account_id)
                .field("username", username)
                .field("display_name", display_name)
                .field("role", role)
                .field("channels", channels)
                .field("peers", peers)
                .field("active_screen_shares", active_screen_shares)
                .field("active_watch_parties", active_watch_parties)
                .field("capabilities", capabilities)
                .field("voice_token", &format_args!("[redacted]"))
                .finish(),
            Self::AuthErr { reason, code } => f
                .debug_struct("AuthErr")
                .field("reason", reason)
                .field("code", code)
                .finish(),
            Self::JoinChannel { channel_id } => f
                .debug_struct("JoinChannel")
                .field("channel_id", channel_id)
                .finish(),
            Self::CreateChannel { name, description } => f
                .debug_struct("CreateChannel")
                .field("name", name)
                .field("description", description)
                .finish(),
            Self::UpdateChannel {
                channel_id,
                name,
                description,
            } => f
                .debug_struct("UpdateChannel")
                .field("channel_id", channel_id)
                .field("name", name)
                .field("description", description)
                .finish(),
            Self::DeleteChannel { channel_id } => f
                .debug_struct("DeleteChannel")
                .field("channel_id", channel_id)
                .finish(),
            Self::ReorderChannels { channel_ids } => f
                .debug_struct("ReorderChannels")
                .field("channel_ids", channel_ids)
                .finish(),
            Self::ChannelCreated(v) => f.debug_tuple("ChannelCreated").field(v).finish(),
            Self::ChannelUpdated(v) => f.debug_tuple("ChannelUpdated").field(v).finish(),
            Self::ChannelDeleted { channel_id } => f
                .debug_struct("ChannelDeleted")
                .field("channel_id", channel_id)
                .finish(),
            Self::ChannelsReordered { channels } => f
                .debug_struct("ChannelsReordered")
                .field("channels", channels)
                .finish(),
            Self::ServerMutePeer { session_id, muted } => f
                .debug_struct("ServerMutePeer")
                .field("session_id", session_id)
                .field("muted", muted)
                .finish(),
            Self::KickPeer { session_id, reason } => f
                .debug_struct("KickPeer")
                .field("session_id", session_id)
                .field("reason", reason)
                .finish(),
            Self::MovePeer {
                session_id,
                channel_id,
            } => f
                .debug_struct("MovePeer")
                .field("session_id", session_id)
                .field("channel_id", channel_id)
                .finish(),
            Self::StopPeerScreenShare { session_id } => f
                .debug_struct("StopPeerScreenShare")
                .field("session_id", session_id)
                .finish(),
            Self::Kicked { reason } => f.debug_struct("Kicked").field("reason", reason).finish(),
            Self::ControlError { message } => f
                .debug_struct("ControlError")
                .field("message", message)
                .finish(),
            Self::VoiceStateUpdate {
                self_muted,
                self_deafened,
            } => f
                .debug_struct("VoiceStateUpdate")
                .field("self_muted", self_muted)
                .field("self_deafened", self_deafened)
                .finish(),
            Self::StartScreenShare {
                generation,
                format_rev,
                width,
                height,
                fps,
                codec,
                source_name,
                encoder_name,
                bitrate_kbps,
                has_audio,
                codec_profile,
            } => f
                .debug_struct("StartScreenShare")
                .field("generation", generation)
                .field("format_rev", format_rev)
                .field("width", width)
                .field("height", height)
                .field("fps", fps)
                .field("codec", codec)
                .field("source_name", source_name)
                .field("encoder_name", encoder_name)
                .field("bitrate_kbps", bitrate_kbps)
                .field("has_audio", has_audio)
                .field("codec_profile", codec_profile)
                .finish(),
            Self::StopScreenShare => f.write_str("StopScreenShare"),
            Self::WatchScreenShare {
                presenter_session_id,
                watch,
            } => f
                .debug_struct("WatchScreenShare")
                .field("presenter_session_id", presenter_session_id)
                .field("watch", watch)
                .finish(),
            Self::RequestScreenShareKeyframe {
                presenter_session_id,
            } => f
                .debug_struct("RequestScreenShareKeyframe")
                .field("presenter_session_id", presenter_session_id)
                .finish(),
            Self::ResyncScreenShare {
                presenter_session_id,
            } => f
                .debug_struct("ResyncScreenShare")
                .field("presenter_session_id", presenter_session_id)
                .finish(),
            Self::VideoUplinkReport {
                generation,
                queue_delay_ms,
                delivered_bytes,
                sample_ms,
            } => f
                .debug_struct("VideoUplinkReport")
                .field("generation", generation)
                .field("queue_delay_ms", queue_delay_ms)
                .field("delivered_bytes", delivered_bytes)
                .field("sample_ms", sample_ms)
                .finish(),
            Self::ScreenShareStarted(v) => f.debug_tuple("ScreenShareStarted").field(v).finish(),
            Self::ScreenShareUpdated(v) => f.debug_tuple("ScreenShareUpdated").field(v).finish(),
            Self::ScreenShareStopped {
                session_id,
                channel_id,
            } => f
                .debug_struct("ScreenShareStopped")
                .field("session_id", session_id)
                .field("channel_id", channel_id)
                .finish(),
            Self::RequestVideoKeyframe => f.write_str("RequestVideoKeyframe"),
            Self::StartWatchParty {
                media_id,
                duration_ms,
            } => f
                .debug_struct("StartWatchParty")
                .field("media_id", media_id)
                .field("duration_ms", duration_ms)
                .finish(),
            Self::WatchPartyControl { entry_id, action } => f
                .debug_struct("WatchPartyControl")
                .field("entry_id", entry_id)
                .field("action", action)
                .finish(),
            Self::StopWatchParty { entry_id } => f
                .debug_struct("StopWatchParty")
                .field("entry_id", entry_id)
                .finish(),
            Self::WatchPartyQueue(v) => f.debug_tuple("WatchPartyQueue").field(v).finish(),
            Self::WatchPartyUpdated(v) => f.debug_tuple("WatchPartyUpdated").field(v).finish(),
            Self::WatchPartyEnded { channel_id } => f
                .debug_struct("WatchPartyEnded")
                .field("channel_id", channel_id)
                .finish(),
            Self::Account(v) => f.debug_tuple("Account").field(v).finish(),
            Self::AccountEvent(v) => f.debug_tuple("AccountEvent").field(v).finish(),
            Self::CapabilitiesUpdated(v) => f.debug_tuple("CapabilitiesUpdated").field(v).finish(),
            Self::PeerJoined(v) => f.debug_tuple("PeerJoined").field(v).finish(),
            Self::PeerUpdated(v) => f.debug_tuple("PeerUpdated").field(v).finish(),
            Self::PeerLeft { session_id } => f
                .debug_struct("PeerLeft")
                .field("session_id", session_id)
                .finish(),
            Self::Ping { nonce } => f.debug_struct("Ping").field("nonce", nonce).finish(),
            Self::Pong { nonce } => f.debug_struct("Pong").field("nonce", nonce).finish(),
            Self::RequestVoiceToken => f.write_str("RequestVoiceToken"),
            Self::VoiceToken { token: _ } => f
                .debug_struct("VoiceToken")
                .field("token", &format_args!("[redacted]"))
                .finish(),
            Self::VoiceQualityReport {
                loss_pct_x10,
                late_per_min,
            } => f
                .debug_struct("VoiceQualityReport")
                .field("loss_pct_x10", loss_pct_x10)
                .field("late_per_min", late_per_min)
                .finish(),
            Self::ChannelVoiceAdvice {
                max_loss_pct_x10,
                recommended_red_depth,
            } => f
                .debug_struct("ChannelVoiceAdvice")
                .field("max_loss_pct_x10", max_loss_pct_x10)
                .field("recommended_red_depth", recommended_red_depth)
                .finish(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn debug_redacts_voice_tokens() {
        let auth_ok = ControlMessage::AuthOk {
            session_id: 1,
            account_id: [2; 32],
            username: "alice".into(),
            display_name: "Alice".into(),
            role: Role::Member,
            channels: vec![],
            peers: vec![],
            active_screen_shares: vec![],
            active_watch_parties: vec![],
            capabilities: ServerCapabilities::default(),
            voice_token: [0xAB; 16],
        };
        let auth_dbg = format!("{auth_ok:?}");
        assert!(auth_dbg.contains("[redacted]"));
        assert!(!auth_dbg.contains("171")); // 0xAB in decimal

        let token = ControlMessage::VoiceToken { token: [0xCD; 16] };
        let token_dbg = format!("{token:?}");
        assert!(token_dbg.contains("[redacted]"));
        assert!(!token_dbg.contains("205")); // 0xCD in decimal
    }
}
