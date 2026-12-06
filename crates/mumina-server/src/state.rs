//! In-memory SFU session table, channel roster, and audio-blind voice forwarding.

use std::collections::HashMap;

use bytes::Bytes;
use mumina_crypto::format_pubkey_fingerprint;
use mumina_net::quinn;
use mumina_protocol::{
    ChannelId, ChannelInfo, ChatFrame, ControlMessage, PeerInfo, PublicKeyBytes, SessionId,
    VoiceDatagram,
};
use tokio::sync::mpsc;

pub struct ActiveSession {
    pub peer: PeerInfo,
    pub conn: quinn::Connection,
    pub control_tx: mpsc::Sender<ControlMessage>,
    pub chat_tx: Option<mpsc::Sender<ChatFrame>>,
}

pub struct SessionRegistration {
    pub peer: PeerInfo,
    pub channels: Vec<ChannelInfo>,
    pub all_peers: Vec<PeerInfo>,
    pub existing_txs: Vec<mpsc::Sender<ControlMessage>>,
}

/// Shared SFU server state guarded by an async `RwLock`.
pub struct ServerState {
    channels: Vec<ChannelInfo>,
    sessions: HashMap<SessionId, ActiveSession>,
    known_peers: HashMap<PublicKeyBytes, String>,
    next_session_id: SessionId,
    max_users: u16,
    admin_pubkeys: Vec<String>,
}

impl ServerState {
    #[must_use]
    pub fn new(max_users: u16, admin_pubkeys: Vec<String>, channels: Vec<ChannelInfo>) -> Self {
        Self {
            channels,
            sessions: HashMap::new(),
            known_peers: HashMap::new(),
            next_session_id: 1,
            max_users: max_users.max(1),
            admin_pubkeys,
        }
    }

    /// Allow channel management for configured admins, or any authenticated peer when
    /// `admin_pubkeys` is empty (default small-group setup).
    #[must_use]
    pub fn can_manage_channels(&self, session_id: SessionId) -> bool {
        if self.admin_pubkeys.is_empty() {
            return self.sessions.contains_key(&session_id);
        }
        self.sessions
            .get(&session_id)
            .is_some_and(|s| s.peer.is_admin)
    }

    pub fn add_channel(&mut self, channel: ChannelInfo) -> Vec<mpsc::Sender<ControlMessage>> {
        self.channels.push(channel);
        self.all_control_txs()
    }

    pub fn update_channel(&mut self, channel: ChannelInfo) -> Vec<mpsc::Sender<ControlMessage>> {
        if let Some(existing) = self.channels.iter_mut().find(|c| c.id == channel.id) {
            *existing = channel;
        }
        self.all_control_txs()
    }

    /// Remove a channel and move any peers currently inside it back to the lobby (`None`).
    pub fn remove_channel(
        &mut self,
        channel_id: ChannelId,
    ) -> (Vec<PeerInfo>, Vec<mpsc::Sender<ControlMessage>>) {
        self.channels.retain(|c| c.id != channel_id);
        let mut evicted = Vec::new();
        for session in self.sessions.values_mut() {
            if session.peer.channel_id == Some(channel_id) {
                session.peer.channel_id = None;
                evicted.push(session.peer.clone());
            }
        }
        (evicted, self.all_control_txs())
    }

    #[must_use]
    pub fn is_admin_pubkey(&self, pubkey: &PublicKeyBytes) -> bool {
        let fp = format_pubkey_fingerprint(pubkey);
        self.admin_pubkeys.iter().any(|entry| entry.trim() == fp)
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

    /// Register a newly authenticated peer and return its initial state & broadcast targets.
    pub fn register_session(
        &mut self,
        pubkey: PublicKeyBytes,
        nickname: String,
        conn: quinn::Connection,
        control_tx: mpsc::Sender<ControlMessage>,
    ) -> Result<SessionRegistration, String> {
        if self.sessions.len() >= usize::from(self.max_users) {
            return Err("server user limit reached".to_string());
        }
        let session_id = self
            .allocate_session_id()
            .ok_or_else(|| "no free session IDs available".to_string())?;

        let clean_nick: String = nickname.trim().chars().take(32).collect();
        let final_nick = if clean_nick.is_empty() {
            "Guest".to_string()
        } else {
            clean_nick
        };

        let is_admin = self.is_admin_pubkey(&pubkey);
        self.known_peers.insert(pubkey, final_nick.clone());

        let peer = PeerInfo {
            session_id,
            pubkey,
            nickname: final_nick,
            channel_id: None,
            self_muted: false,
            self_deafened: false,
            server_muted: false,
            is_admin,
        };

        let existing_txs: Vec<_> = self
            .sessions
            .values()
            .map(|s| s.control_tx.clone())
            .collect();

        self.sessions.insert(
            session_id,
            ActiveSession {
                peer: peer.clone(),
                conn,
                control_tx,
                chat_tx: None,
            },
        );

        let mut all_peers: Vec<_> = self.sessions.values().map(|s| s.peer.clone()).collect();
        all_peers.sort_by_key(|p| p.session_id);

        Ok(SessionRegistration {
            peer,
            channels: self.channels.clone(),
            all_peers,
            existing_txs,
        })
    }

    /// Move a peer to `channel_id` (or leave voice when `None`), returning updated peer & broadcast list.
    pub fn join_channel(
        &mut self,
        session_id: SessionId,
        channel_id: Option<ChannelId>,
    ) -> Option<(PeerInfo, Vec<mpsc::Sender<ControlMessage>>)> {
        if let Some(cid) = channel_id
            && !self.channels.iter().any(|c| c.id == cid)
        {
            return None;
        }
        let session = self.sessions.get_mut(&session_id)?;
        session.peer.channel_id = channel_id;
        let updated = session.peer.clone();
        let targets = self.all_control_txs();
        Some((updated, targets))
    }

    /// Update a peer's self-mute / self-deafen state and return updated peer & broadcast list.
    pub fn update_voice_state(
        &mut self,
        session_id: SessionId,
        self_muted: bool,
        self_deafened: bool,
    ) -> Option<(PeerInfo, Vec<mpsc::Sender<ControlMessage>>)> {
        let session = self.sessions.get_mut(&session_id)?;
        session.peer.self_muted = self_muted;
        session.peer.self_deafened = self_deafened;
        let updated = session.peer.clone();
        let targets = self.all_control_txs();
        Some((updated, targets))
    }

    /// Remove a disconnected session and return remaining control senders for `PeerLeft` broadcast.
    pub fn remove_session(
        &mut self,
        session_id: SessionId,
    ) -> Option<Vec<mpsc::Sender<ControlMessage>>> {
        self.sessions.remove(&session_id)?;
        Some(self.all_control_txs())
    }

    /// Validate sender channel & server-mute, stamp `SenderId`, encode once, and gather SFU targets.
    #[must_use]
    pub fn collect_voice_forward_targets(
        &self,
        sender_session_id: SessionId,
        mut datagram: VoiceDatagram,
    ) -> Option<(Bytes, Vec<quinn::Connection>)> {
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
                    Some(other.conn.clone())
                } else {
                    None
                }
            })
            .collect();

        Some((encoded, targets))
    }

    fn all_control_txs(&self) -> Vec<mpsc::Sender<ControlMessage>> {
        self.sessions
            .values()
            .map(|s| s.control_tx.clone())
            .collect()
    }

    #[must_use]
    pub fn has_channel(&self, channel_id: ChannelId) -> bool {
        self.channels.iter().any(|c| c.id == channel_id)
    }

    pub fn attach_chat_stream(
        &mut self,
        session_id: SessionId,
        chat_tx: mpsc::Sender<ChatFrame>,
    ) -> bool {
        let Some(session) = self.sessions.get_mut(&session_id) else {
            return false;
        };
        session.chat_tx = Some(chat_tx);
        true
    }

    pub fn detach_chat_stream(&mut self, session_id: SessionId) {
        if let Some(session) = self.sessions.get_mut(&session_id) {
            session.chat_tx = None;
        }
    }

    #[must_use]
    pub fn all_chat_txs(&self) -> Vec<mpsc::Sender<ChatFrame>> {
        self.sessions
            .values()
            .filter_map(|s| s.chat_tx.clone())
            .collect()
    }
}
