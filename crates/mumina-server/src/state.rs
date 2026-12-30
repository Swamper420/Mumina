//! In-memory SFU session table, channel roster, and media-blind voice & video forwarding.

mod outbox;
mod shares;
pub use outbox::{ChatTarget, ControlTarget};
pub(crate) use outbox::{Typing, send_bulk};
pub use shares::{ScreenShareRequest, WatchChange, WatchSubscription};
pub(crate) use shares::{ShareStart, megabits};
use std::collections::HashMap;
use std::sync::Arc;

use bytes::Bytes;
use mumina_protocol::{
    AccountId, ChannelId, ChannelInfo, ChatFrame, ControlMessage, PeerInfo, PublicKeyBytes, Role,
    ScreenShareInfo, SessionId, VoiceDatagram,
};
use tokio::sync::{mpsc, watch};

use crate::accounts::AskedLists;
use crate::store::accounts::Login;
use crate::transport::PeerConn;
use crate::voice_router::{VoiceRouter, VoiceRoutingTable, VoiceSenderRoute};

use shares::ActiveShare;

/// One connection. An account can have several at a time, each with its own roster entry.
pub struct ActiveSession {
    pub peer: PeerInfo,
    /// The device key this connection proved.
    pub(crate) device: PublicKeyBytes,
    pub(crate) asked: AskedLists,
    pub conn: PeerConn,
    /// Random session-scoped secret for binding a dedicated audio-only QUIC connection.
    pub(crate) voice_token: [u8; 16],
    /// Optional dedicated audio-only QUIC connection (falls back to `self.conn` when `None`).
    pub(crate) voice_conn: Option<mumina_net::quinn::Connection>,
    pub control_tx: mpsc::Sender<ControlMessage>,
    pub chat_tx: Option<ChatTarget>,
}

impl ActiveSession {
    fn voice_target(&self) -> PeerConn {
        if let Some(voice_conn) = &self.voice_conn {
            PeerConn::Quic(voice_conn.clone())
        } else {
            self.conn.clone()
        }
    }
}

pub struct SessionRegistration {
    pub peer: PeerInfo,
    pub voice_token: [u8; 16],
    pub channels: Vec<ChannelInfo>,
    pub all_peers: Vec<PeerInfo>,
    pub active_screen_shares: Vec<ScreenShareInfo>,
    pub existing_txs: Vec<ControlTarget>,
    pub has_admin: bool,
}

pub struct SessionRemoval {
    pub control_targets: Vec<ControlTarget>,
    pub stopped_share: Option<(SessionId, ChannelId)>,
    pub updated_shares: Vec<ScreenShareInfo>,
}

pub struct ChannelRemoval {
    pub evicted: Vec<PeerInfo>,
    pub stopped_shares: Vec<(SessionId, ChannelId)>,
    pub control_targets: Vec<ControlTarget>,
}

pub struct JoinChannelUpdate {
    pub peer: PeerInfo,
    pub stopped_share: Option<(SessionId, ChannelId)>,
    pub control_targets: Vec<ControlTarget>,
}

/// Shared SFU server state guarded by an async `RwLock`.
pub struct ServerState {
    pub(crate) channels: Vec<ChannelInfo>,
    pub(crate) sessions: HashMap<SessionId, ActiveSession>,
    screen_shares: HashMap<SessionId, ActiveShare>,
    share_starts: watch::Sender<()>,
    /// The most a share may send, in kbit/s.
    pub(crate) max_share_kbps: Option<u32>,
    voice_router: Arc<VoiceRouter>,
    next_session_id: SessionId,
    max_users: u16,
    /// An enabled account is an admin (kept current by `ServerState::apply_accounts`).
    pub(crate) has_admin: bool,
}

impl ServerState {
    #[must_use]
    pub fn new(max_users: u16, has_admin: bool, channels: Vec<ChannelInfo>) -> Self {
        Self {
            channels,
            sessions: HashMap::new(),
            screen_shares: HashMap::new(),
            share_starts: watch::Sender::new(()),
            max_share_kbps: None,
            voice_router: Arc::new(VoiceRouter::new()),
            next_session_id: 1,
            max_users,
            has_admin,
        }
    }

    pub(crate) fn voice_router(&self) -> Arc<VoiceRouter> {
        Arc::clone(&self.voice_router)
    }

    /// Rebuild the lock-free SFU routing snapshot after any mutation affecting channel
    /// membership, mute/deafen status, or dedicated `VoiceBind` connections.
    pub(crate) fn sync_voice_routes(&self) {
        let mut by_channel: HashMap<ChannelId, Vec<(SessionId, PeerConn)>> = HashMap::new();
        for (&sid, session) in &self.sessions {
            if let Some(cid) = session.peer.channel_id
                && !session.peer.self_deafened
            {
                by_channel
                    .entry(cid)
                    .or_default()
                    .push((sid, session.voice_target()));
            }
        }
        let mut senders = HashMap::new();
        for (&sid, session) in &self.sessions {
            if session.peer.server_muted {
                continue;
            }
            let Some(cid) = session.peer.channel_id else {
                continue;
            };
            let targets: Arc<[PeerConn]> = by_channel
                .get(&cid)
                .map(|peers| {
                    peers
                        .iter()
                        .filter(|(peer_id, _)| *peer_id != sid)
                        .map(|(_, conn)| conn.clone())
                        .collect::<Vec<_>>()
                        .into()
                })
                .unwrap_or_else(|| Arc::from([]));
            senders.insert(
                sid,
                VoiceSenderRoute {
                    channel_id: cid,
                    targets,
                },
            );
        }
        self.voice_router.replace(VoiceRoutingTable { senders });
    }

    /// Rotate the session's `VoiceBind` token so the client can establish a fresh audio-only
    /// QUIC connection after a network change.
    pub(crate) fn rotate_voice_token(&mut self, session_id: SessionId) -> Option<[u8; 16]> {
        let session = self.sessions.get_mut(&session_id)?;
        let token = mumina_crypto::random_bytes::<16>();
        session.voice_token = token;
        Some(token)
    }

    /// Validate `(session_id, token)` in constant time and attach `conn` as the session's
    /// dedicated audio-only QUIC transport. Replaces any prior dedicated connection.
    pub(crate) fn bind_voice_connection(
        &mut self,
        session_id: SessionId,
        token: [u8; 16],
        conn: mumina_net::quinn::Connection,
    ) -> bool {
        let Some(session) = self.sessions.get_mut(&session_id) else {
            return false;
        };
        if !constant_time_eq_16(&session.voice_token, &token) {
            return false;
        }
        // Single-use token: rotate immediately so a leaked or replayed token cannot hijack later.
        session.voice_token = mumina_crypto::random_bytes::<16>();
        let old = session.voice_conn.replace(conn);
        self.sync_voice_routes();
        if let Some(prev) = old {
            prev.close(0u32.into(), b"voice connection replaced");
        }
        true
    }

    /// Detach `conn` when it closes (only if it is still the active dedicated voice connection).
    pub(crate) fn unbind_voice_connection(
        &mut self,
        session_id: SessionId,
        conn: &mumina_net::quinn::Connection,
    ) {
        if let Some(session) = self.sessions.get_mut(&session_id)
            && session
                .voice_conn
                .as_ref()
                .is_some_and(|active| active.stable_id() == conn.stable_id())
        {
            session.voice_conn = None;
            self.sync_voice_routes();
        }
    }

    #[must_use]
    pub(crate) fn session_channel_id(&self, session_id: SessionId) -> Option<ChannelId> {
        self.sessions.get(&session_id)?.peer.channel_id
    }

    #[must_use]
    pub(crate) fn channel_control_targets(&self, channel_id: ChannelId) -> Vec<ControlTarget> {
        self.sessions
            .values()
            .filter(|s| s.peer.channel_id == Some(channel_id))
            .map(ActiveSession::control_target)
            .collect()
    }

    /// Admins manage channels. While a server has no admin, everyone may.
    #[must_use]
    pub fn can_manage_channels(&self, session_id: SessionId) -> bool {
        self.sessions
            .get(&session_id)
            .is_some_and(|s| s.peer.is_admin || !self.has_admin)
    }

    #[must_use]
    pub fn is_admin(&self, session_id: SessionId) -> bool {
        self.sessions
            .get(&session_id)
            .is_some_and(|s| s.peer.is_admin)
    }

    pub(crate) fn set_max_users(&mut self, max_users: u16) {
        self.max_users = max_users;
    }

    /// `max_users` counts sessions, so somebody on two devices takes two places.
    #[must_use]
    pub fn is_full(&self) -> bool {
        self.max_users > 0 && self.sessions.len() >= usize::from(self.max_users)
    }

    pub fn add_channel(&mut self, channel: ChannelInfo) -> Vec<ControlTarget> {
        self.channels.push(channel);
        self.all_control_txs()
    }

    pub fn update_channel(&mut self, channel: ChannelInfo) -> Vec<ControlTarget> {
        if let Some(existing) = self.channels.iter_mut().find(|c| c.id == channel.id) {
            *existing = channel;
        }
        self.all_control_txs()
    }

    /// Remove a channel and move any peers currently inside it back to the lobby (`None`).
    /// Also stops any active screen shares belonging to the deleted channel.
    pub fn remove_channel(&mut self, channel_id: ChannelId) -> ChannelRemoval {
        self.channels.retain(|c| c.id != channel_id);
        let mut evicted = Vec::new();
        let mut stopped_shares = Vec::new();
        let sharers_in_channel: Vec<SessionId> = self
            .screen_shares
            .iter()
            .filter_map(|(&sid, sh)| (sh.info.channel_id == channel_id).then_some(sid))
            .collect();
        for sid in sharers_in_channel {
            self.end_share(sid);
            stopped_shares.push((sid, channel_id));
        }

        for session in self.sessions.values_mut() {
            if session.peer.channel_id == Some(channel_id) {
                session.peer.channel_id = None;
                session.peer.screen_sharing = false;
                self.voice_router.remove_reporter(session.peer.session_id);
                evicted.push(session.peer.clone());
            }
        }
        self.sync_voice_routes();
        ChannelRemoval {
            evicted,
            stopped_shares,
            control_targets: self.all_control_txs(),
        }
    }

    fn allocate_session_id(&mut self) -> Option<SessionId> {
        for _ in 0..u16::MAX {
            let candidate = self.next_session_id;
            self.next_session_id = self.next_session_id.wrapping_add(1);
            if self.next_session_id == 0 {
                self.next_session_id = 1;
            }
            if candidate != 0 && !self.sessions.contains_key(&candidate) {
                return Some(candidate);
            }
        }
        None
    }

    /// Register a newly authenticated session and return its initial state & broadcast targets.
    /// `None` when the server is full.
    pub(crate) fn register_session(
        &mut self,
        login: &Login,
        device: PublicKeyBytes,
        conn: PeerConn,
        control_tx: mpsc::Sender<ControlMessage>,
    ) -> Option<SessionRegistration> {
        if self.is_full() {
            return None;
        }
        let session_id = self.allocate_session_id()?;
        let account = &login.account;

        let peer = PeerInfo {
            session_id,
            account_id: account.id,
            username: account.username.clone(),
            display_name: account.display_name.clone(),
            device_label: login.device_label.clone(),
            channel_id: None,
            self_muted: false,
            self_deafened: false,
            server_muted: account.muted,
            is_admin: account.role == Role::Admin,
            screen_sharing: false,
            is_bot: account.role == Role::Bot,
            is_superuser: account.superuser,
        };

        let existing_txs: Vec<_> = self
            .sessions
            .values()
            .map(ActiveSession::control_target)
            .collect();

        let voice_token = mumina_crypto::random_bytes::<16>();
        self.sessions.insert(
            session_id,
            ActiveSession {
                peer: peer.clone(),
                device,
                asked: AskedLists::default(),
                conn,
                voice_token,
                voice_conn: None,
                control_tx,
                chat_tx: None,
            },
        );
        self.sync_voice_routes();

        let mut all_peers: Vec<_> = self.sessions.values().map(|s| s.peer.clone()).collect();
        all_peers.sort_by_key(|p| p.session_id);

        let mut active_screen_shares: Vec<_> =
            self.screen_shares.values().map(ActiveShare::info).collect();
        active_screen_shares.sort_by_key(|s| s.session_id);

        Some(SessionRegistration {
            peer,
            voice_token,
            channels: self.channels.clone(),
            all_peers,
            active_screen_shares,
            existing_txs,
            // The first admin counts at once. `apply_accounts` tells the others.
            has_admin: self.has_admin || account.role == Role::Admin,
        })
    }

    /// Move a peer to `channel_id` (or leave voice when `None`), returning updated peer,
    /// any automatically stopped screen share, and broadcast list.
    pub fn join_channel(
        &mut self,
        session_id: SessionId,
        channel_id: Option<ChannelId>,
    ) -> Option<JoinChannelUpdate> {
        if let Some(cid) = channel_id
            && !self.channels.iter().any(|c| c.id == cid)
        {
            return None;
        }
        let prev_channel = self.sessions.get(&session_id)?.peer.channel_id;
        let mut stopped_share = None;
        if prev_channel != channel_id {
            stopped_share = self.end_share(session_id).map(|from| (session_id, from));
        }

        let session = self.sessions.get_mut(&session_id)?;
        session.peer.channel_id = channel_id;
        if stopped_share.is_some() {
            session.peer.screen_sharing = false;
        }
        let peer = session.peer.clone();
        if prev_channel != channel_id {
            self.voice_router.remove_reporter(session_id);
        }
        self.sync_voice_routes();
        let control_targets = self.all_control_txs();
        Some(JoinChannelUpdate {
            peer,
            stopped_share,
            control_targets,
        })
    }

    /// Update a peer's self-mute / self-deafen state and return updated peer & broadcast list.
    pub fn update_voice_state(
        &mut self,
        session_id: SessionId,
        self_muted: bool,
        self_deafened: bool,
    ) -> Option<(PeerInfo, Vec<ControlTarget>)> {
        let session = self.sessions.get_mut(&session_id)?;
        session.peer.self_muted = self_muted;
        session.peer.self_deafened = self_deafened;
        let updated = session.peer.clone();
        self.sync_voice_routes();
        let targets = self.all_control_txs();
        Some((updated, targets))
    }

    /// Remove a disconnected session and clean up any owned or watched screen shares.
    pub fn remove_session(&mut self, session_id: SessionId) -> Option<SessionRemoval> {
        let removed = self.sessions.remove(&session_id)?;
        if let Some(voice_conn) = removed.voice_conn {
            voice_conn.close(0u32.into(), b"session ended");
        }
        self.voice_router.remove_reporter(session_id);
        self.sync_voice_routes();

        let stopped_share = self.end_share(session_id).map(|from| (session_id, from));
        let updated_shares = self.stop_watching_all(session_id);

        Some(SessionRemoval {
            control_targets: self.all_control_txs(),
            stopped_share,
            updated_shares,
        })
    }

    /// Validate sender channel & server-mute, stamp `SenderId`, encode once, and gather SFU targets.
    #[must_use]
    pub fn collect_voice_forward_targets(
        &self,
        sender_session_id: SessionId,
        mut datagram: VoiceDatagram,
    ) -> Option<(Bytes, Vec<PeerConn>)> {
        let sender = self.sessions.get(&sender_session_id)?;
        if sender.peer.server_muted {
            return None;
        }
        let active_channel = sender.peer.channel_id?;
        if datagram.channel_id != active_channel {
            return None;
        }

        // Security invariant: always overwrite SenderId from authenticated session.
        datagram.sender_id = sender_session_id;
        let encoded = datagram.encode();

        let targets = self
            .sessions
            .iter()
            .filter_map(|(&peer_id, other)| {
                if peer_id != sender_session_id
                    && other.peer.channel_id == Some(active_channel)
                    && !other.peer.self_deafened
                {
                    Some(other.voice_target())
                } else {
                    None
                }
            })
            .collect();

        Some((encoded, targets))
    }

    pub(crate) fn all_control_txs(&self) -> Vec<ControlTarget> {
        self.sessions
            .values()
            .map(ActiveSession::control_target)
            .collect()
    }

    #[must_use]
    pub fn has_channel(&self, channel_id: ChannelId) -> bool {
        self.channels.iter().any(|c| c.id == channel_id)
    }

    pub(crate) fn attach_chat_stream(
        &mut self,
        session_id: SessionId,
        chat_tx: mpsc::Sender<ChatFrame>,
        typing: Arc<Typing>,
    ) -> Option<PeerConn> {
        let session = self.sessions.get_mut(&session_id)?;
        if session.chat_tx.is_some() {
            return None;
        }
        session.chat_tx = Some(ChatTarget::new(session.conn.clone(), chat_tx, typing));
        Some(session.conn.clone())
    }

    pub fn detach_chat_stream(&mut self, session_id: SessionId) {
        if let Some(session) = self.sessions.get_mut(&session_id) {
            session.chat_tx = None;
        }
    }

    #[must_use]
    pub fn all_chat_txs(&self) -> Vec<ChatTarget> {
        self.sessions
            .values()
            .filter_map(|s| s.chat_tx.clone())
            .collect()
    }

    /// The chat streams of everybody else, not counting other devices of the same account.
    #[must_use]
    pub fn chat_txs_of_others(&self, account: AccountId) -> Vec<ChatTarget> {
        self.sessions
            .values()
            .filter(|s| s.peer.account_id != account)
            .filter_map(|s| s.chat_tx.clone())
            .collect()
    }

    #[must_use]
    pub fn chat_txs_of(&self, account: AccountId) -> Vec<ChatTarget> {
        self.sessions
            .values()
            .filter(|s| s.peer.account_id == account)
            .filter_map(|s| s.chat_tx.clone())
            .collect()
    }

    pub fn reorder_channels(&mut self, channels: Vec<ChannelInfo>) -> Vec<ControlTarget> {
        self.channels = channels;
        self.all_control_txs()
    }

    pub fn kick_target(
        &self,
        target_session_id: SessionId,
    ) -> Option<(PeerConn, mpsc::Sender<ControlMessage>)> {
        let session = self.sessions.get(&target_session_id)?;
        Some((session.conn.clone(), session.control_tx.clone()))
    }
}

fn constant_time_eq_16(a: &[u8; 16], b: &[u8; 16]) -> bool {
    let mut diff = 0u8;
    for i in 0..16 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}
