//! In-memory SFU session table, channel roster, and media-blind voice & video forwarding.

mod outbox;
mod share_feed;
pub use outbox::{ChatTarget, ControlTarget};
pub(crate) use outbox::{Typing, send_bulk};
use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::Ordering;

use bytes::Bytes;
use mumina_protocol::{
    AccountId, ChannelId, ChannelInfo, ChatFrame, ControlMessage, MAX_SCREEN_SOURCE_NAME_CHARS,
    PeerInfo, PublicKeyBytes, Role, ScreenShareInfo, SessionId, VideoCodec, VideoFlags, VideoFrame,
    VoiceDatagram,
};
use tokio::sync::mpsc;

use crate::accounts::AskedLists;
use crate::store::accounts::Login;
use crate::transport::PeerConn;
use crate::video_relay::{
    ActiveScreenShare, ForwardTarget, KeyframeGate, VideoForward, WATCHER_QUEUE_FRAMES, WatcherSlot,
};
use crate::voice_router::{VoiceRouter, VoiceRoutingTable, VoiceSenderRoute};

/// Longest encoder label accepted from a presenter (informational only).
const MAX_ENCODER_NAME_CHARS: usize = 32;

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

/// A newly created watcher -> presenter forwarding stream that the caller must spawn a
/// writer task for (and ask the presenter for a keyframe via `gate`).
pub struct WatchSubscription {
    pub watcher_conn: PeerConn,
    pub frame_rx: mpsc::Receiver<Bytes>,
    pub gate: Arc<KeyframeGate>,
}

pub struct WatchChange {
    pub subscription: Option<WatchSubscription>,
    pub updated_shares: Vec<ScreenShareInfo>,
    pub control_targets: Vec<ControlTarget>,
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

/// Stream parameters a presenter announces with `StartScreenShare` (validated and clamped by
/// [`ServerState::start_screen_share`]).
pub struct ScreenShareRequest {
    pub generation: u32,
    pub format_rev: u16,
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    pub codec: VideoCodec,
    pub source_name: String,
    pub encoder_name: String,
    pub bitrate_kbps: u32,
    pub has_audio: bool,
    pub codec_profile: Option<String>,
}

/// Shared SFU server state guarded by an async `RwLock`.
pub struct ServerState {
    pub(crate) channels: Vec<ChannelInfo>,
    pub(crate) sessions: HashMap<SessionId, ActiveSession>,
    screen_shares: HashMap<SessionId, ActiveScreenShare>,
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
            self.screen_shares.remove(&sid);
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

        let mut active_screen_shares: Vec<_> = self
            .screen_shares
            .values()
            .map(|s| s.info.clone())
            .collect();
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

    /// Register or update an active screen share for `session_id` in their current voice channel.
    /// Re-registering (e.g. resolution or encoder change) keeps watchers and re-gates them on
    /// the next keyframe.
    pub fn start_screen_share(
        &mut self,
        session_id: SessionId,
        request: ScreenShareRequest,
    ) -> Result<(ScreenShareInfo, PeerInfo, Vec<ControlTarget>), String> {
        let (channel_id, presenter_tx) = self
            .sessions
            .get(&session_id)
            .and_then(|s| s.peer.channel_id.map(|c| (c, s.control_tx.clone())))
            .ok_or_else(|| "join a voice channel before starting screen sharing".to_string())?;

        let ScreenShareRequest {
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

        let clean_profile = codec_profile.and_then(|p| {
            let s: String = p
                .trim()
                .chars()
                .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-'))
                .take(MAX_ENCODER_NAME_CHARS)
                .collect();
            (!s.is_empty()).then_some(s)
        });

        let info = ScreenShareInfo {
            session_id,
            channel_id,
            codec,
            generation,
            format_rev,
            width: width.clamp(16, 7680),
            height: height.clamp(16, 4320),
            fps: fps.clamp(1, 240),
            source_name: final_name,
            watcher_count: 0,
            encoder_name: clean_encoder,
            bitrate_kbps: bitrate_kbps.min(500_000),
            has_audio,
            codec_profile: clean_profile,
        };

        let share = match self.screen_shares.remove(&session_id) {
            Some(mut prev) if prev.info.channel_id == channel_id => {
                prev.info = info;
                // It may come with a new video stream, and the one before ends any moment now.
                prev.feed = None;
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
    ) -> Option<(ChannelId, Option<PeerInfo>, Vec<ControlTarget>)> {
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
        let presenter_timestamp_ms = (frame.timestamp_us / 1_000) as u32;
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
            generation: share.info.generation,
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
        let removed = self.sessions.remove(&session_id)?;
        if let Some(voice_conn) = removed.voice_conn {
            voice_conn.close(0u32.into(), b"session ended");
        }
        self.voice_router.remove_reporter(session_id);
        self.sync_voice_routes();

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
