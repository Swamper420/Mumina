//! In-memory SFU session table, channel roster, and media-blind voice & video forwarding.

use std::collections::HashMap;

use bytes::Bytes;
use mumina_crypto::format_pubkey_fingerprint;
use mumina_net::quinn;
use mumina_protocol::{
    ChannelId, ChannelInfo, ChatFrame, ControlMessage, MAX_SCREEN_SOURCE_NAME_CHARS, PeerInfo,
    PublicKeyBytes, ScreenShareInfo, SessionId, VideoCodec, VideoFlags, VideoFrame, VoiceDatagram,
};
use tokio::sync::mpsc;

pub struct ActiveSession {
    pub peer: PeerInfo,
    pub conn: quinn::Connection,
    pub control_tx: mpsc::Sender<ControlMessage>,
    pub chat_tx: Option<mpsc::Sender<ChatFrame>>,
}

struct ActiveScreenShare {
    info: ScreenShareInfo,
    /// Opaque pre-encoded `VideoFrame` wire bytes of the latest keyframe (never decoded on server).
    latest_keyframe: Option<Bytes>,
    /// Bounded per-watcher queues so lagging watchers drop frames instead of stalling others.
    watchers: HashMap<SessionId, mpsc::Sender<Bytes>>,
}

pub struct SessionRegistration {
    pub peer: PeerInfo,
    pub channels: Vec<ChannelInfo>,
    pub all_peers: Vec<PeerInfo>,
    pub active_screen_shares: Vec<ScreenShareInfo>,
    pub existing_txs: Vec<mpsc::Sender<ControlMessage>>,
}

pub struct WatchSubscription {
    pub watcher_conn: quinn::Connection,
    pub initial_keyframe: Option<Bytes>,
    pub frame_rx: mpsc::Receiver<Bytes>,
    pub presenter_control_tx: mpsc::Sender<ControlMessage>,
}

pub struct WatchChange {
    pub subscription: Option<WatchSubscription>,
    pub updated_shares: Vec<ScreenShareInfo>,
    pub control_targets: Vec<mpsc::Sender<ControlMessage>>,
}

pub struct SessionRemoval {
    pub control_targets: Vec<mpsc::Sender<ControlMessage>>,
    pub stopped_share: Option<(SessionId, ChannelId)>,
    pub updated_shares: Vec<ScreenShareInfo>,
}

pub struct ChannelRemoval {
    pub evicted: Vec<PeerInfo>,
    pub stopped_shares: Vec<(SessionId, ChannelId)>,
    pub control_targets: Vec<mpsc::Sender<ControlMessage>>,
}

pub struct JoinChannelUpdate {
    pub peer: PeerInfo,
    pub stopped_share: Option<(SessionId, ChannelId)>,
    pub control_targets: Vec<mpsc::Sender<ControlMessage>>,
}

/// Shared SFU server state guarded by an async `RwLock`.
pub struct ServerState {
    channels: Vec<ChannelInfo>,
    sessions: HashMap<SessionId, ActiveSession>,
    known_peers: HashMap<PublicKeyBytes, String>,
    screen_shares: HashMap<SessionId, ActiveScreenShare>,
    watching: HashMap<SessionId, SessionId>,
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
            screen_shares: HashMap::new(),
            watching: HashMap::new(),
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
            self.screen_shares.remove(&sid);
            self.watching.retain(|_, &mut presenter| presenter != sid);
            stopped_shares.push((sid, channel_id));
        }

        for session in self.sessions.values_mut() {
            if session.peer.channel_id == Some(channel_id) {
                session.peer.channel_id = None;
                session.peer.screen_sharing = false;
                evicted.push(session.peer.clone());
            }
        }
        ChannelRemoval {
            evicted,
            stopped_shares,
            control_targets: self.all_control_txs(),
        }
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
            screen_sharing: false,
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

        let mut active_screen_shares: Vec<_> = self
            .screen_shares
            .values()
            .map(|s| s.info.clone())
            .collect();
        active_screen_shares.sort_by_key(|s| s.session_id);

        Ok(SessionRegistration {
            peer,
            channels: self.channels.clone(),
            all_peers,
            active_screen_shares,
            existing_txs,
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
        if prev_channel != channel_id
            && let Some(share) = self.screen_shares.remove(&session_id)
        {
            self.watching
                .retain(|_, &mut presenter| presenter != session_id);
            stopped_share = Some((session_id, share.info.channel_id));
        }

        let session = self.sessions.get_mut(&session_id)?;
        session.peer.channel_id = channel_id;
        if stopped_share.is_some() {
            session.peer.screen_sharing = false;
        }
        let peer = session.peer.clone();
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
    ) -> Option<(PeerInfo, Vec<mpsc::Sender<ControlMessage>>)> {
        let session = self.sessions.get_mut(&session_id)?;
        session.peer.self_muted = self_muted;
        session.peer.self_deafened = self_deafened;
        let updated = session.peer.clone();
        let targets = self.all_control_txs();
        Some((updated, targets))
    }

    /// Register or update an active screen share for `session_id` in their current voice channel.
    pub fn start_screen_share(
        &mut self,
        session_id: SessionId,
        width: u16,
        height: u16,
        fps: u8,
        codec: VideoCodec,
        source_name: String,
    ) -> Result<(ScreenShareInfo, PeerInfo, Vec<mpsc::Sender<ControlMessage>>), String> {
        let channel_id = self
            .sessions
            .get(&session_id)
            .and_then(|s| s.peer.channel_id)
            .ok_or_else(|| "join a voice channel before starting screen sharing".to_string())?;

        let clean_name: String = source_name
            .trim()
            .chars()
            .take(MAX_SCREEN_SOURCE_NAME_CHARS)
            .collect();
        let final_name = if clean_name.is_empty() {
            "Screen".to_string()
        } else {
            clean_name
        };

        let mut watchers = HashMap::new();
        if let Some(prev) = self.screen_shares.remove(&session_id) {
            watchers = prev.watchers;
        }
        let watcher_count = watchers.len() as u16;
        let info = ScreenShareInfo {
            session_id,
            channel_id,
            codec,
            width: width.clamp(16, 3840),
            height: height.clamp(16, 2160),
            fps: fps.clamp(1, 60),
            source_name: final_name,
            watcher_count,
        };
        self.screen_shares.insert(
            session_id,
            ActiveScreenShare {
                info: info.clone(),
                latest_keyframe: None,
                watchers,
            },
        );

        let session = self
            .sessions
            .get_mut(&session_id)
            .ok_or_else(|| "session not found".to_string())?;
        session.peer.screen_sharing = true;
        let updated_peer = session.peer.clone();
        let targets = self.all_control_txs();
        Ok((info, updated_peer, targets))
    }

    /// Stop an active screen share owned by `session_id` and drop all watcher streams.
    pub fn stop_screen_share(
        &mut self,
        session_id: SessionId,
    ) -> Option<(
        ChannelId,
        Option<PeerInfo>,
        Vec<mpsc::Sender<ControlMessage>>,
    )> {
        let removed = self.screen_shares.remove(&session_id)?;
        self.watching
            .retain(|_, &mut presenter| presenter != session_id);
        let updated_peer = if let Some(session) = self.sessions.get_mut(&session_id) {
            session.peer.screen_sharing = false;
            Some(session.peer.clone())
        } else {
            None
        };
        let targets = self.all_control_txs();
        Some((removed.info.channel_id, updated_peer, targets))
    }

    /// Subscribe (or unsubscribe when `None`) `watcher_id` to a presenter's screen share.
    pub fn set_watching_screen_share(
        &mut self,
        watcher_id: SessionId,
        presenter_id: Option<SessionId>,
    ) -> Result<WatchChange, String> {
        let watcher_conn = self
            .sessions
            .get(&watcher_id)
            .map(|s| s.conn.clone())
            .ok_or_else(|| "session not found".to_string())?;

        if presenter_id == Some(watcher_id) {
            return Err("cannot watch your own screen share".to_string());
        }

        let mut updated_shares = Vec::new();
        if let Some(prev_presenter) = self.watching.remove(&watcher_id)
            && let Some(prev_share) = self.screen_shares.get_mut(&prev_presenter)
        {
            prev_share.watchers.remove(&watcher_id);
            prev_share.info.watcher_count = prev_share.watchers.len() as u16;
            if presenter_id != Some(prev_presenter) {
                updated_shares.push(prev_share.info.clone());
            }
        }

        let subscription = if let Some(pid) = presenter_id {
            let presenter_control_tx = self
                .sessions
                .get(&pid)
                .map(|s| s.control_tx.clone())
                .ok_or_else(|| "presenter is not connected".to_string())?;
            let share = self
                .screen_shares
                .get_mut(&pid)
                .ok_or_else(|| "peer is not currently sharing their screen".to_string())?;

            // Bounded queue (4 frames) so lagging watchers drop frames cleanly instead of buffering.
            let (frame_tx, frame_rx) = mpsc::channel::<Bytes>(4);
            let initial_keyframe = share.latest_keyframe.clone();
            share.watchers.insert(watcher_id, frame_tx);
            share.info.watcher_count = share.watchers.len() as u16;
            self.watching.insert(watcher_id, pid);
            updated_shares.push(share.info.clone());

            Some(WatchSubscription {
                watcher_conn,
                initial_keyframe,
                frame_rx,
                presenter_control_tx,
            })
        } else {
            None
        };

        Ok(WatchChange {
            subscription,
            updated_shares,
            control_targets: self.all_control_txs(),
        })
    }

    /// Validate presenter session/channel, stamp authenticated `sender_id`, encode once,
    /// and collect subscribed watcher queues without decoding video.
    #[must_use]
    pub fn collect_video_forward_targets(
        &self,
        sender_session_id: SessionId,
        mut frame: VideoFrame,
    ) -> Option<(Bytes, Vec<mpsc::Sender<Bytes>>, bool)> {
        let share = self.screen_shares.get(&sender_session_id)?;
        if frame.channel_id != share.info.channel_id {
            return None;
        }
        // Security invariant: always overwrite sender_id from authenticated QUIC session.
        frame.sender_id = sender_session_id;
        let is_keyframe = frame.flags.contains(VideoFlags::KEYFRAME);
        let encoded = frame.encode().ok()?;
        let targets: Vec<_> = share.watchers.values().cloned().collect();
        Some((encoded, targets, is_keyframe))
    }

    /// Cache the latest opaque keyframe bytes for instant first-frame delivery to new watchers.
    pub fn cache_video_keyframe(&mut self, sender_session_id: SessionId, encoded: Bytes) {
        if let Some(share) = self.screen_shares.get_mut(&sender_session_id) {
            share.latest_keyframe = Some(encoded);
        }
    }

    /// Remove a disconnected session and clean up any owned or watched screen shares.
    pub fn remove_session(&mut self, session_id: SessionId) -> Option<SessionRemoval> {
        self.sessions.remove(&session_id)?;

        let mut stopped_share = None;
        if let Some(share) = self.screen_shares.remove(&session_id) {
            self.watching
                .retain(|_, &mut presenter| presenter != session_id);
            stopped_share = Some((session_id, share.info.channel_id));
        }

        let mut updated_shares = Vec::new();
        if let Some(watched_presenter) = self.watching.remove(&session_id)
            && let Some(share) = self.screen_shares.get_mut(&watched_presenter)
        {
            share.watchers.remove(&session_id);
            share.info.watcher_count = share.watchers.len() as u16;
            updated_shares.push(share.info.clone());
        }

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
