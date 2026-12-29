//! Headless QUIC client session handling TOFU verification, auth, control events, and voice datagrams.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mumina_net::{
    STREAM_PRIORITY_SHARE_AUDIO, STREAM_PRIORITY_VIDEO, quinn, send_voice_datagram,
    write_stream_kind,
};
use mumina_protocol::EncodedVoiceFrame;
use mumina_protocol::{
    AccountId, AccountRequest, ChannelId, ChannelInfo, ChatFrame, ControlMessage, PROTOCOL_VERSION,
    PeerInfo, Role, ScreenShareInfo, ServerCapabilities, SessionId, StreamKind,
    VOICE_DATAGRAM_HEADER_LEN, VideoFrame, VoiceDatagram, WatchPartyAction, WatchPartyQueueRequest,
};
use tokio::sync::{Mutex, RwLock, mpsc};
use tokio::task::JoinHandle;

use crate::ClientError;
use crate::watch_party::{LiveWatchParty, WatchPartyRegistry, WatchPartyView};

mod chat;
mod connect;
mod media;
mod probe;
mod types;

pub use types::{
    AccountSnapshot, ChatHistoryPageRaw, ConnectParams, ReceivedVideoFrame, ReceivedVoiceDatagram,
    SessionEvent, SessionNetworkStats, VideoTrackSender,
};
use types::{PendingEditHistoryMap, PendingHistoryMap, PendingPosts};

/// Active authenticated QUIC session to a `MuminaServer`.
pub struct ClientSession {
    endpoint: quinn::Endpoint,
    pub(crate) media_probe: Option<crate::MediaProbe>,
    pub(crate) conn: quinn::Connection,
    voice_conn: Arc<std::sync::RwLock<Option<quinn::Connection>>>,
    recommended_red_depth: Arc<AtomicU8>,
    session_id: SessionId,
    account: Arc<std::sync::RwLock<AccountSnapshot>>,
    capabilities: Arc<std::sync::RwLock<ServerCapabilities>>,
    server_name: String,
    server_cert_fingerprint: [u8; 32],
    max_upload_bytes: u64,
    max_datagram_bytes: u16,
    channels: Arc<RwLock<Vec<ChannelInfo>>>,
    peers: Arc<RwLock<HashMap<SessionId, PeerInfo>>>,
    screen_shares: Arc<RwLock<HashMap<SessionId, ScreenShareInfo>>>,
    watch_parties: WatchPartyRegistry,
    current_channel: Arc<RwLock<Option<ChannelId>>>,
    control_tx: mpsc::Sender<ControlMessage>,
    chat_tx: mpsc::Sender<ChatFrame>,
    next_chat_req_id: AtomicU64,
    pending_posts: Arc<Mutex<PendingPosts>>,
    pending_history: Arc<Mutex<PendingHistoryMap>>,
    pending_edit_history: Arc<Mutex<PendingEditHistoryMap>>,
    pending_pings: Arc<Mutex<HashMap<u64, Instant>>>,
    voice_generation: AtomicU32,
    oversized_voice: AtomicU64,
    failed_voice: AtomicU64,
    dropped_voice: Arc<AtomicU64>,
    tx_voice_bytes: AtomicU64,
    rx_voice_bytes: Arc<AtomicU64>,
    tx_video_bytes: Arc<AtomicU64>,
    rx_video_bytes: Arc<AtomicU64>,
    event_rx: Mutex<mpsc::Receiver<SessionEvent>>,
    voice_rx: Mutex<mpsc::Receiver<ReceivedVoiceDatagram>>,
    video_rx: Mutex<mpsc::Receiver<ReceivedVideoFrame>>,
    share_audio_rx: Mutex<mpsc::Receiver<VideoFrame>>,
    tasks: Vec<JoinHandle<()>>,
}

impl ClientSession {
    #[must_use]
    pub const fn session_id(&self) -> SessionId {
        self.session_id
    }

    /// Our account as the server last described it.
    #[must_use]
    pub fn account(&self) -> AccountSnapshot {
        self.read_account().clone()
    }

    fn read_account(&self) -> std::sync::RwLockReadGuard<'_, AccountSnapshot> {
        self.account
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// Our account id: what messages, reactions, reads and files are compared with.
    #[must_use]
    pub fn account_id(&self) -> AccountId {
        self.read_account().account_id
    }

    #[must_use]
    pub fn is_admin(&self) -> bool {
        self.read_account().role == Role::Admin
    }

    /// What this server offers (updated live on `CapabilitiesUpdated`).
    #[must_use]
    pub fn capabilities(&self) -> ServerCapabilities {
        self.capabilities
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone()
    }

    #[must_use]
    pub fn server_name(&self) -> &str {
        &self.server_name
    }

    #[must_use]
    pub fn remote_address(&self) -> std::net::SocketAddr {
        self.conn.remote_address()
    }

    /// The connection ended, for whatever reason.
    #[must_use]
    pub fn is_closed(&self) -> bool {
        self.conn.close_reason().is_some()
    }

    #[must_use]
    pub const fn server_cert_fingerprint(&self) -> [u8; 32] {
        self.server_cert_fingerprint
    }

    #[must_use]
    pub const fn max_upload_bytes(&self) -> u64 {
        self.max_upload_bytes
    }

    /// Open a bidirectional stream of `kind`, for an optional feature with a stream of its own.
    /// A server without the feature closes it.
    pub async fn open_stream(
        &self,
        kind: StreamKind,
    ) -> Result<(quinn::SendStream, quinn::RecvStream), ClientError> {
        let (mut send, recv) = self
            .conn
            .open_bi()
            .await
            .map_err(mumina_net::NetError::from)?;
        write_stream_kind(&mut send, kind).await?;
        Ok((send, recv))
    }

    /// Open the bot panel stream (see `crate::bot_panel`).
    pub async fn open_bot_panels(&self) -> Result<crate::bot_panel::BotPanels, ClientError> {
        crate::bot_panel::BotPanels::open(&self.conn).await
    }

    /// Open the Shared Files library stream (see `crate::files`).
    pub async fn open_shared_files(&self) -> Result<crate::files::SharedFiles, ClientError> {
        crate::files::SharedFiles::open(&self.conn).await
    }

    pub async fn channels(&self) -> Vec<ChannelInfo> {
        self.channels.read().await.clone()
    }

    pub async fn peers(&self) -> Vec<PeerInfo> {
        let mut out: Vec<_> = self.peers.read().await.values().cloned().collect();
        out.sort_by_key(|p| p.session_id);
        out
    }

    pub async fn peer(&self, session_id: SessionId) -> Option<PeerInfo> {
        self.peers.read().await.get(&session_id).cloned()
    }

    pub async fn screen_shares(&self) -> Vec<ScreenShareInfo> {
        let mut out: Vec<_> = self.screen_shares.read().await.values().cloned().collect();
        out.sort_by_key(|s| s.session_id);
        out
    }

    pub async fn current_channel(&self) -> Option<ChannelId> {
        *self.current_channel.read().await
    }

    /// The running watch party of `channel_id`, anchored to the local clock.
    pub async fn watch_party(&self, channel_id: ChannelId) -> Option<LiveWatchParty> {
        self.watch_parties.get(channel_id).await
    }

    /// All running watch parties (positions valid now).
    pub async fn watch_parties(&self) -> Vec<WatchPartyView> {
        self.watch_parties.views().await
    }

    /// Start (or replace) the watch party of our current voice channel with an uploaded
    /// audio/video attachment. `duration_ms` lets the server clamp positions when known.
    pub async fn start_watch_party(
        &self,
        media_id: String,
        duration_ms: Option<u64>,
    ) -> Result<(), ClientError> {
        self.send_control(ControlMessage::StartWatchParty {
            media_id,
            duration_ms,
        })
        .await
    }

    pub(super) async fn current_entry(&self) -> Result<u32, ClientError> {
        let channel = self
            .current_channel()
            .await
            .ok_or_else(|| ClientError::InvalidInput("Join a channel first".into()))?;
        self.watch_party(channel)
            .await
            .map(|p| p.state.entry_id)
            .ok_or_else(|| ClientError::InvalidInput("No active watch party".into()))
    }
    /// Play / pause / seek the watch party of our current voice channel (for everyone).
    pub async fn control_watch_party(&self, action: WatchPartyAction) -> Result<(), ClientError> {
        self.send_control(ControlMessage::WatchPartyControl {
            entry_id: self.current_entry().await?,
            action,
        })
        .await
    }

    /// End the watch party of our current voice channel for everyone.
    pub async fn stop_watch_party(&self) -> Result<(), ClientError> {
        self.send_control(ControlMessage::StopWatchParty {
            entry_id: self.current_entry().await?,
        })
        .await
    }

    /// Edit the clip queue of our current voice channel's party.
    pub async fn watch_party_queue(
        &self,
        request: WatchPartyQueueRequest,
    ) -> Result<(), ClientError> {
        self.send_control(ControlMessage::WatchPartyQueue(request))
            .await
    }

    /// Manage our account, devices and invites. Answers arrive as `SessionEvent::Account`.
    ///
    /// # Errors
    /// The connection is closed, or the server is too old to know the request.
    pub async fn account_request(&self, request: AccountRequest) -> Result<(), ClientError> {
        if matches!(
            request,
            AccountRequest::SetMuted { .. }
                | AccountRequest::RenameAccount { .. }
                | AccountRequest::SignOutAccount { .. }
        ) {
            self.require_moderation()?;
        }
        self.send_control(ControlMessage::Account(request)).await
    }

    /// A server that does not know a request drops the connection instead of refusing.
    fn require_moderation(&self) -> Result<(), ClientError> {
        if self.capabilities().moderation {
            Ok(())
        } else {
            Err(ClientError::ServerTooOld)
        }
    }

    pub(super) async fn send_control(&self, msg: ControlMessage) -> Result<(), ClientError> {
        self.control_tx
            .send(msg)
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    /// Announce (or re-announce, e.g. after a codec fallback) our screen share. Only the
    /// stream parameters of `info` are sent; the server fills in session, channel and watchers.
    pub async fn start_screen_share(&self, info: &ScreenShareInfo) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::StartScreenShare {
                generation: info.generation,
                format_rev: info.format_rev,
                width: info.width,
                height: info.height,
                fps: info.fps,
                codec: info.codec,
                source_name: info.source_name.clone(),
                encoder_name: info.encoder_name.clone(),
                bitrate_kbps: info.bitrate_kbps,
                has_audio: info.has_audio,
                codec_profile: info.codec_profile.clone(),
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn stop_screen_share(&self) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::StopScreenShare)
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn watch_screen_share(
        &self,
        presenter_session_id: SessionId,
        watch: bool,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::WatchScreenShare {
                presenter_session_id,
                watch,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    /// Ask the server to get a fresh keyframe from `presenter_session_id` (non-blocking).
    pub fn request_screen_share_keyframe(&self, presenter_session_id: SessionId) {
        let _ = self
            .control_tx
            .try_send(ControlMessage::RequestScreenShareKeyframe {
                presenter_session_id,
            });
    }

    /// Ask the server to restart our lagging stream for `presenter_session_id` (non-blocking).
    pub fn resync_screen_share(&self, presenter_session_id: SessionId) {
        let _ = self.control_tx.try_send(ControlMessage::ResyncScreenShare {
            presenter_session_id,
        });
    }

    /// Open a client->server unidirectional `StreamKind::VideoTrack` stream for publishing frames.
    /// Video must never starve voice/control/chat streams on a congested uplink.
    pub async fn open_video_track_sender(&self) -> Result<VideoTrackSender, ClientError> {
        self.open_share_stream(StreamKind::VideoTrack, STREAM_PRIORITY_VIDEO)
            .await
    }

    /// Open the `StreamKind::ShareAudio` stream for the sound of our screen share.
    pub async fn open_share_audio_sender(&self) -> Result<VideoTrackSender, ClientError> {
        self.open_share_stream(StreamKind::ShareAudio, STREAM_PRIORITY_SHARE_AUDIO)
            .await
    }

    async fn open_share_stream(
        &self,
        kind: StreamKind,
        priority: i32,
    ) -> Result<VideoTrackSender, ClientError> {
        let mut send = self
            .conn
            .open_uni()
            .await
            .map_err(mumina_net::NetError::from)?;
        let _ = send.set_priority(priority);
        write_stream_kind(&mut send, kind).await?;
        Ok(VideoTrackSender {
            send,
            tx_video_bytes: Arc::clone(&self.tx_video_bytes),
        })
    }

    pub async fn join_channel(&self, channel_id: Option<ChannelId>) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::JoinChannel { channel_id })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn create_channel(
        &self,
        name: String,
        description: String,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::CreateChannel { name, description })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn update_channel(
        &self,
        channel_id: ChannelId,
        name: String,
        description: String,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::UpdateChannel {
                channel_id,
                name,
                description,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn delete_channel(&self, channel_id: ChannelId) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::DeleteChannel { channel_id })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn set_voice_state(
        &self,
        self_muted: bool,
        self_deafened: bool,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::VoiceStateUpdate {
                self_muted,
                self_deafened,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn ping(&self, nonce: u64) -> Result<(), ClientError> {
        self.pending_pings
            .lock()
            .await
            .insert(nonce, Instant::now());
        self.control_tx
            .send(ControlMessage::Ping { nonce })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    /// Report recent receiver voice loss/late rate to the server SFU for channel-wide RED advice.
    pub fn send_voice_quality_report(&self, loss_pct_x10: u16, late_per_min: u16) {
        let _ = self
            .control_tx
            .try_send(ControlMessage::VoiceQualityReport {
                loss_pct_x10,
                late_per_min,
            });
    }

    /// Latest SFU-recommended RED redundancy depth (`1` or `2`) for our current voice channel.
    #[must_use]
    pub fn recommended_red_depth(&self) -> u8 {
        self.recommended_red_depth.load(Ordering::Relaxed)
    }

    /// Whether voice datagrams are currently routed over the dedicated audio-only QUIC connection.
    #[must_use]
    pub fn voice_transport_dedicated(&self) -> bool {
        self.voice_conn
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .is_some()
    }

    /// Drop the active dedicated audio-only QUIC connection so voice immediately falls back to the
    /// main QUIC connection while the supervisor rotates the token and re-binds a fresh one.
    pub fn reset_voice_transport(&self) {
        self.close_voice_conn(b"voice transport reset");
    }

    fn active_voice_conn(&self) -> quinn::Connection {
        self.voice_conn
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .as_ref()
            .cloned()
            .unwrap_or_else(|| self.conn.clone())
    }

    /// Wrap an `EncodedVoiceFrame` in a `VoiceDatagram` and transmit over QUIC unreliable datagrams.
    pub fn send_voice_frame(
        &self,
        channel_id: ChannelId,
        frame: EncodedVoiceFrame,
    ) -> Result<(), ClientError> {
        self.send_voice_in_generation(
            channel_id,
            frame,
            self.voice_generation.load(Ordering::Relaxed),
        )
    }

    /// Allocate once per new encoder, before spawning its transmitter.
    pub fn restart_voice_stream(&self) -> u32 {
        self.voice_generation
            .fetch_add(1, Ordering::Relaxed)
            .wrapping_add(1)
    }

    pub fn max_datagram_bytes(&self) -> u16 {
        self.max_datagram_bytes
    }

    pub fn send_voice_in_generation(
        &self,
        channel_id: ChannelId,
        frame: EncodedVoiceFrame,
        generation: u32,
    ) -> Result<(), ClientError> {
        let conn = self.active_voice_conn();
        let total_bytes = VOICE_DATAGRAM_HEADER_LEN + frame.opus_payload.len();
        if total_bytes > usize::from(self.max_datagram_bytes)
            || conn
                .max_datagram_size()
                .is_some_and(|max| total_bytes > max)
        {
            self.oversized_voice.fetch_add(1, Ordering::Relaxed);
            return Err(ClientError::InvalidInput(format!(
                "voice datagram ({total_bytes} B) exceeds the datagram limit ({} B)",
                conn.max_datagram_size()
                    .unwrap_or(usize::MAX)
                    .min(usize::from(self.max_datagram_bytes))
            )));
        }
        let dgram = VoiceDatagram {
            generation,
            version: PROTOCOL_VERSION,
            flags: frame.flags,
            channel_id,
            sender_id: self.session_id,
            seq: frame.seq,
            timestamp: frame.timestamp,
            opus_payload: frame.opus_payload,
        };
        send_voice_datagram(&conn, &dgram).inspect_err(|_| {
            // Frames still queued when the connection ends are no fault worth a warning.
            if self.conn.close_reason().is_none() {
                self.failed_voice.fetch_add(1, Ordering::Relaxed);
            }
        })?;
        self.tx_voice_bytes
            .fetch_add(total_bytes as u64, Ordering::Relaxed);
        Ok(())
    }

    #[must_use]
    pub fn network_stats(&self) -> SessionNetworkStats {
        let stats = self.conn.stats();
        let voice_guard = self
            .voice_conn
            .read()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let voice_transport_dedicated = voice_guard.is_some();
        let rtt_ms = voice_guard
            .as_ref()
            .map_or_else(|| self.conn.rtt(), quinn::Connection::rtt)
            .as_millis() as u32;
        drop(voice_guard);
        SessionNetworkStats {
            quic_rtt_ms: rtt_ms,
            quic_lost_packets: stats.path.lost_packets,
            quic_sent_packets: stats.path.sent_packets,
            oversized_voice: self.oversized_voice.load(Ordering::Relaxed),
            failed_voice: self.failed_voice.load(Ordering::Relaxed),
            dropped_voice: self.dropped_voice.load(Ordering::Relaxed),
            voice_tx_bytes: self.tx_voice_bytes.load(Ordering::Relaxed),
            voice_rx_bytes: self.rx_voice_bytes.load(Ordering::Relaxed),
            video_tx_bytes: self.tx_video_bytes.load(Ordering::Relaxed),
            video_rx_bytes: self.rx_video_bytes.load(Ordering::Relaxed),
            current_mtu: stats.path.current_mtu,
            voice_transport_dedicated,
        }
    }

    pub async fn recv_voice_datagram(&self) -> Option<VoiceDatagram> {
        self.voice_rx.lock().await.recv().await.map(|r| r.datagram)
    }

    pub async fn recv_voice_datagram_timed(&self) -> Option<ReceivedVoiceDatagram> {
        self.voice_rx.lock().await.recv().await
    }

    pub async fn recv_video_frame(&self) -> Option<ReceivedVideoFrame> {
        self.video_rx.lock().await.recv().await
    }

    /// Next packet of screen-share sound from any watched presenter.
    pub async fn recv_share_audio(&self) -> Option<VideoFrame> {
        self.share_audio_rx.lock().await.recv().await
    }

    pub async fn recv_event(&self) -> Option<SessionEvent> {
        self.event_rx.lock().await.recv().await
    }

    fn close_voice_conn(&self, reason: &[u8]) {
        if let Some(vconn) = self
            .voice_conn
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .take()
        {
            vconn.close(0u32.into(), reason);
        }
    }

    pub fn close(&self) {
        self.close_voice_conn(b"client disconnect");
        self.conn.close(0u32.into(), b"client disconnect");
    }

    /// Send QUIC `CONNECTION_CLOSE` and wait briefly so the datagram flushes before process exit.
    pub async fn close_gracefully(&self, timeout: Duration) {
        self.close_voice_conn(b"client disconnect");
        self.conn.close(0u32.into(), b"client disconnect");
        let _ = tokio::time::timeout(timeout, self.endpoint.wait_idle()).await;
    }

    pub async fn disconnect(mut self) {
        for task in self.tasks.drain(..) {
            task.abort();
        }
        self.close_voice_conn(b"client disconnect");
        self.conn.close(0u32.into(), b"client disconnect");
        self.endpoint.wait_idle().await;
    }
}

impl Drop for ClientSession {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
        self.close_voice_conn(b"session dropped");
        self.conn.close(0u32.into(), b"session dropped");
    }
}
