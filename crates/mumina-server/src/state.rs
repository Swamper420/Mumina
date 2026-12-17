//! In-memory SFU session table, channel roster, and media-blind voice & video forwarding.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use bytes::Bytes;
use mumina_crypto::format_pubkey_fingerprint;
use mumina_net::quinn;
use mumina_protocol::{
    ChannelId, ChannelInfo, ChatFrame, ControlMessage, DrawGameSummary,
    MAX_SCREEN_SOURCE_NAME_CHARS, PeerInfo, PublicKeyBytes, ScreenShareInfo, SessionId, VideoCodec,
    VideoFlags, VideoFrame, VoiceDatagram, WatchPartyState,
};
use tokio::sync::mpsc;

use crate::draw_game::DrawGame;
use crate::video_relay::{
    ActiveScreenShare, ForwardTarget, KeyframeGate, VideoForward, WATCHER_QUEUE_FRAMES, WatcherSlot,
};
use crate::watch_party::ActiveWatchParty;

/// Longest encoder label accepted from a presenter (informational only).
const MAX_ENCODER_NAME_CHARS: usize = 32;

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
    pub active_screen_shares: Vec<ScreenShareInfo>,
    pub active_watch_parties: Vec<WatchPartyState>,
    pub active_draw_games: Vec<DrawGameSummary>,
    pub existing_txs: Vec<mpsc::Sender<ControlMessage>>,
}

/// A newly created watcher -> presenter forwarding stream that the caller must spawn a
/// writer task for (and ask the presenter for a keyframe via `gate`).
pub struct WatchSubscription {
    pub watcher_conn: quinn::Connection,
    pub frame_rx: mpsc::Receiver<Bytes>,
    pub gate: Arc<KeyframeGate>,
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
    /// Channels whose watch party ended because the channel emptied.
    pub ended_parties: Vec<ChannelId>,
}

pub struct ChannelRemoval {
    pub evicted: Vec<PeerInfo>,
    pub stopped_shares: Vec<(SessionId, ChannelId)>,
    pub ended_parties: Vec<ChannelId>,
    pub control_targets: Vec<mpsc::Sender<ControlMessage>>,
}

pub struct JoinChannelUpdate {
    pub peer: PeerInfo,
    pub stopped_share: Option<(SessionId, ChannelId)>,
    /// Channels whose watch party ended because the peer left them empty.
    pub ended_parties: Vec<ChannelId>,
    pub control_targets: Vec<mpsc::Sender<ControlMessage>>,
}

/// Stream parameters a presenter announces with `StartScreenShare` (validated and clamped by
/// [`ServerState::start_screen_share`]).
pub struct ScreenShareRequest {
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    pub codec: VideoCodec,
    pub source_name: String,
    pub encoder_name: String,
    pub bitrate_kbps: u32,
    pub has_audio: bool,
}

/// Shared SFU server state guarded by an async `RwLock`.
pub struct ServerState {
    pub(crate) channels: Vec<ChannelInfo>,
    pub(crate) sessions: HashMap<SessionId, ActiveSession>,
    known_peers: HashMap<PublicKeyBytes, String>,
    screen_shares: HashMap<SessionId, ActiveScreenShare>,
    /// Watch party per voice channel (see `crate::watch_party`).
    pub(crate) watch_parties: HashMap<ChannelId, ActiveWatchParty>,
    /// Server-wide monotonic watch-party revision counter.
    pub(crate) party_revision: u32,
    /// Draw & Guess game per channel (see `crate::draw_game`).
    pub(crate) draw_games: HashMap<ChannelId, DrawGame>,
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
            watch_parties: HashMap::new(),
            party_revision: 0,
            draw_games: HashMap::new(),
            next_session_id: 1,
            max_users,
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
            stopped_shares.push((sid, channel_id));
        }

        for session in self.sessions.values_mut() {
            if session.peer.channel_id == Some(channel_id) {
                session.peer.channel_id = None;
                session.peer.screen_sharing = false;
                evicted.push(session.peer.clone());
            }
        }
        let ended_parties = self.end_abandoned_watch_parties();
        ChannelRemoval {
            evicted,
            stopped_shares,
            ended_parties,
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
        is_bot: bool,
        conn: quinn::Connection,
        control_tx: mpsc::Sender<ControlMessage>,
    ) -> Result<SessionRegistration, String> {
        if self.max_users > 0 && self.sessions.len() >= usize::from(self.max_users) {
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
            is_bot,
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
            active_watch_parties: self.active_watch_parties(),
            active_draw_games: self.active_draw_games(),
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
            stopped_share = Some((session_id, share.info.channel_id));
        }

        let session = self.sessions.get_mut(&session_id)?;
        session.peer.channel_id = channel_id;
        if stopped_share.is_some() {
            session.peer.screen_sharing = false;
        }
        let peer = session.peer.clone();
        let ended_parties = self.end_abandoned_watch_parties();
        let control_targets = self.all_control_txs();
        Some(JoinChannelUpdate {
            peer,
            stopped_share,
            ended_parties,
            control_targets,
        })
    }

    /// Use the same nickname limits as registration.
    pub fn rename(&mut self, id: SessionId, nickname: String) -> Option<PeerInfo> {
        let session = self.sessions.get_mut(&id)?;
        let name: String = nickname
            .trim()
            .chars()
            .filter(|c| !c.is_control())
            .take(32)
            .collect();
        let name = if name.is_empty() {
            "Guest".into()
        } else {
            name
        };
        session.peer.nickname.clone_from(&name);
        self.known_peers.insert(session.peer.pubkey, name);
        Some(session.peer.clone())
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
    /// Re-registering (e.g. resolution or encoder change) keeps watchers and re-gates them on
    /// the next keyframe.
    pub fn start_screen_share(
        &mut self,
        session_id: SessionId,
        request: ScreenShareRequest,
    ) -> Result<(ScreenShareInfo, PeerInfo, Vec<mpsc::Sender<ControlMessage>>), String> {
        let (channel_id, presenter_tx) = self
            .sessions
            .get(&session_id)
            .and_then(|s| s.peer.channel_id.map(|c| (c, s.control_tx.clone())))
            .ok_or_else(|| "join a voice channel before starting screen sharing".to_string())?;

        let ScreenShareRequest {
            width,
            height,
            fps,
            codec,
            source_name,
            encoder_name,
            bitrate_kbps,
            has_audio,
        } = request;
        if codec.is_audio() {
            return Err("a screen share's video codec cannot be an audio codec".to_string());
        }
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
        let clean_encoder: String = encoder_name
            .trim()
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '-' | ':' | '.'))
            .take(MAX_ENCODER_NAME_CHARS)
            .collect();

        let info = ScreenShareInfo {
            session_id,
            channel_id,
            codec,
            width: width.clamp(16, 7680),
            height: height.clamp(16, 4320),
            fps: fps.clamp(1, 240),
            source_name: final_name,
            watcher_count: 0,
            encoder_name: clean_encoder,
            bitrate_kbps: bitrate_kbps.min(500_000),
            has_audio,
        };

        let share = match self.screen_shares.remove(&session_id) {
            Some(mut prev) if prev.info.channel_id == channel_id => {
                prev.info = info;
                for slot in prev.watchers.values() {
                    slot.needs_keyframe.store(true, Ordering::Release);
                }
                // Presenter timestamps restart with a new encoder session.
                if let Ok(mut uplink) = prev.uplink.lock() {
                    *uplink = crate::video_relay::UplinkDelayTracker::new();
                }
                prev
            }
            _ => ActiveScreenShare::new(info, presenter_tx),
        };
        let mut share = share;
        share.refresh_watcher_count();
        let info = share.info.clone();
        self.screen_shares.insert(session_id, share);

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
        let updated_peer = if let Some(session) = self.sessions.get_mut(&session_id) {
            session.peer.screen_sharing = false;
            Some(session.peer.clone())
        } else {
            None
        };
        let targets = self.all_control_txs();
        Some((removed.info.channel_id, updated_peer, targets))
    }

    /// Subscribe (`watch = true`) or unsubscribe `watcher_id` from one presenter. Watchers may
    /// follow any number of presenters at once. Re-subscribing replaces the stream (resync).
    pub fn set_watching_screen_share(
        &mut self,
        watcher_id: SessionId,
        presenter_id: SessionId,
        watch: bool,
    ) -> Result<WatchChange, String> {
        let watcher_conn = self
            .sessions
            .get(&watcher_id)
            .map(|s| s.conn.clone())
            .ok_or_else(|| "session not found".to_string())?;

        if presenter_id == watcher_id {
            return Err("cannot watch your own screen share".to_string());
        }

        let mut updated_shares = Vec::new();
        let subscription = if watch {
            let share = self
                .screen_shares
                .get_mut(&presenter_id)
                .ok_or_else(|| "peer is not currently sharing their screen".to_string())?;
            let (slot, frame_rx) = WatcherSlot::new(WATCHER_QUEUE_FRAMES);
            // Replacing an existing slot drops its sender, which ends (resets) the old stream.
            share.watchers.insert(watcher_id, slot);
            share.refresh_watcher_count();
            updated_shares.push(share.info.clone());
            Some(WatchSubscription {
                watcher_conn,
                frame_rx,
                gate: Arc::clone(&share.gate),
            })
        } else {
            if let Some(share) = self.screen_shares.get_mut(&presenter_id)
                && share.watchers.remove(&watcher_id).is_some()
            {
                share.refresh_watcher_count();
                updated_shares.push(share.info.clone());
            }
            None
        };

        Ok(WatchChange {
            subscription,
            updated_shares,
            control_targets: self.all_control_txs(),
        })
    }

    /// Restart a lagging watcher's stream for `presenter_id`: discard everything queued and
    /// resume at the next keyframe. Counts towards the presenter's congestion report.
    pub fn resync_watcher(
        &mut self,
        watcher_id: SessionId,
        presenter_id: SessionId,
    ) -> Option<WatchSubscription> {
        let watcher_conn = self.sessions.get(&watcher_id)?.conn.clone();
        let share = self.screen_shares.get_mut(&presenter_id)?;
        if !share.watchers.contains_key(&watcher_id) {
            return None;
        }
        let (slot, frame_rx) = WatcherSlot::new(WATCHER_QUEUE_FRAMES);
        share.watchers.insert(watcher_id, slot);
        share.watcher_resyncs.fetch_add(1, Ordering::Relaxed);
        Some(WatchSubscription {
            watcher_conn,
            frame_rx,
            gate: Arc::clone(&share.gate),
        })
    }

    /// Keyframe gate for `presenter_id`, only if `watcher_id` is actually subscribed to it.
    #[must_use]
    pub fn keyframe_gate_for_watcher(
        &self,
        watcher_id: SessionId,
        presenter_id: SessionId,
    ) -> Option<Arc<KeyframeGate>> {
        let share = self.screen_shares.get(&presenter_id)?;
        share
            .watchers
            .contains_key(&watcher_id)
            .then(|| Arc::clone(&share.gate))
    }

    /// Validate presenter session/channel, stamp authenticated `sender_id`, encode once,
    /// and collect subscribed watcher queues without decoding video.
    #[must_use]
    pub fn collect_video_forward_targets(
        &self,
        sender_session_id: SessionId,
        mut frame: VideoFrame,
    ) -> Option<VideoForward> {
        let share = self.screen_shares.get(&sender_session_id)?;
        if frame.channel_id != share.info.channel_id {
            return None;
        }
        // Security invariant: always overwrite sender_id from authenticated QUIC session.
        frame.sender_id = sender_session_id;
        let is_keyframe = frame.flags.contains(VideoFlags::KEYFRAME);
        let is_audio = frame.codec.is_audio();
        let presenter_timestamp_ms = frame.timestamp_ms;
        let encoded = frame.encode().ok()?;
        let targets = share
            .watchers
            .iter()
            .map(|(&watcher_id, slot)| ForwardTarget {
                watcher_id,
                tx: slot.tx.clone(),
                needs_keyframe: Arc::clone(&slot.needs_keyframe),
            })
            .collect();
        Some(VideoForward {
            encoded,
            is_keyframe,
            is_audio,
            targets,
            gate: Arc::clone(&share.gate),
            uplink: Arc::clone(&share.uplink),
            watcher_resyncs: Arc::clone(&share.watcher_resyncs),
            presenter_timestamp_ms,
        })
    }

    /// Remove a disconnected session and clean up any owned or watched screen shares.
    pub fn remove_session(&mut self, session_id: SessionId) -> Option<SessionRemoval> {
        self.sessions.remove(&session_id)?;

        let mut stopped_share = None;
        if let Some(share) = self.screen_shares.remove(&session_id) {
            stopped_share = Some((session_id, share.info.channel_id));
        }

        let mut updated_shares = Vec::new();
        for share in self.screen_shares.values_mut() {
            if share.watchers.remove(&session_id).is_some() {
                share.refresh_watcher_count();
                updated_shares.push(share.info.clone());
            }
        }

        let ended_parties = self.end_abandoned_watch_parties();
        Some(SessionRemoval {
            control_targets: self.all_control_txs(),
            stopped_share,
            updated_shares,
            ended_parties,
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

    pub(crate) fn all_control_txs(&self) -> Vec<mpsc::Sender<ControlMessage>> {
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

    #[must_use]
    pub fn other_chat_txs(&self, exclude_session_id: SessionId) -> Vec<mpsc::Sender<ChatFrame>> {
        self.sessions
            .iter()
            .filter(|(sid, _)| **sid != exclude_session_id)
            .filter_map(|(_, s)| s.chat_tx.clone())
            .collect()
    }

    #[must_use]
    pub fn chat_txs_for_pubkey(&self, pubkey: PublicKeyBytes) -> Vec<mpsc::Sender<ChatFrame>> {
        self.sessions
            .values()
            .filter(|s| s.peer.pubkey == pubkey)
            .filter_map(|s| s.chat_tx.clone())
            .collect()
    }

    pub fn reorder_channels(
        &mut self,
        channels: Vec<ChannelInfo>,
    ) -> Vec<mpsc::Sender<ControlMessage>> {
        self.channels = channels;
        self.all_control_txs()
    }

    pub fn set_server_muted(
        &mut self,
        target_session_id: SessionId,
        muted: bool,
    ) -> Option<(PeerInfo, Vec<mpsc::Sender<ControlMessage>>)> {
        let peer = {
            let session = self.sessions.get_mut(&target_session_id)?;
            session.peer.server_muted = muted;
            session.peer.clone()
        };
        Some((peer, self.all_control_txs()))
    }

    pub fn kick_target(
        &self,
        target_session_id: SessionId,
    ) -> Option<(quinn::Connection, mpsc::Sender<ControlMessage>)> {
        let session = self.sessions.get(&target_session_id)?;
        Some((session.conn.clone(), session.control_tx.clone()))
    }
}
