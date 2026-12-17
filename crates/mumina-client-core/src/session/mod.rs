//! Headless QUIC client session handling TOFU verification, auth, control events, and voice datagrams.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mumina_audio::EncodedVoiceFrame;
use mumina_net::{
    quinn, read_cbor_frame, send_voice_datagram, write_cbor_frame, write_stream_kind,
};
use mumina_protocol::{
    ChannelId, ChannelInfo, ChatFrame, ControlMessage, DrawGameRequest, DrawGameSummary,
    PROTOCOL_VERSION, PeerInfo, ScreenShareInfo, SessionId, StreamKind, VOICE_DATAGRAM_HEADER_LEN,
    VoiceDatagram, WatchPartyAction, WatchPartyQueueRequest,
};
use tokio::sync::{Mutex, RwLock, mpsc};
use tokio::task::JoinHandle;

use crate::ClientError;
use crate::watch_party::{LiveWatchParty, WatchPartyRegistry, WatchPartyView};

mod chat;
mod connect;
mod media;
mod types;

pub use types::{
    ChatHistoryPageRaw, ConnectParams, ReceivedVideoFrame, SessionEvent, SessionNetworkStats,
    VideoTrackSender,
};
use types::{PendingEditHistoryMap, PendingHistoryMap, PendingPosts};

/// Active authenticated QUIC session to a `MuminaServer`.
pub struct ClientSession {
    endpoint: quinn::Endpoint,
    conn: quinn::Connection,
    session_id: SessionId,
    is_admin: bool,
    server_name: String,
    server_cert_fingerprint: [u8; 32],
    max_upload_bytes: u64,
    max_datagram_bytes: u16,
    channels: Arc<RwLock<Vec<ChannelInfo>>>,
    peers: Arc<RwLock<HashMap<SessionId, PeerInfo>>>,
    screen_shares: Arc<RwLock<HashMap<SessionId, ScreenShareInfo>>>,
    watch_parties: WatchPartyRegistry,
    draw_games: Arc<RwLock<HashMap<ChannelId, DrawGameSummary>>>,
    current_channel: Arc<RwLock<Option<ChannelId>>>,
    control_tx: mpsc::Sender<ControlMessage>,
    chat_tx: mpsc::Sender<ChatFrame>,
    next_chat_req_id: AtomicU64,
    pending_posts: Arc<Mutex<PendingPosts>>,
    pending_history: Arc<Mutex<PendingHistoryMap>>,
    pending_edit_history: Arc<Mutex<PendingEditHistoryMap>>,
    pending_pings: Arc<Mutex<HashMap<u64, Instant>>>,
    voice_generation: AtomicU32,
    tx_voice_bytes: AtomicU64,
    rx_voice_bytes: Arc<AtomicU64>,
    tx_video_bytes: Arc<AtomicU64>,
    rx_video_bytes: Arc<AtomicU64>,
    event_rx: Mutex<mpsc::Receiver<SessionEvent>>,
    voice_rx: Mutex<mpsc::Receiver<VoiceDatagram>>,
    video_rx: Mutex<mpsc::Receiver<ReceivedVideoFrame>>,
    tasks: Vec<JoinHandle<()>>,
}

impl ClientSession {
    /// Send one authenticated request to the server's word list catalog.
    pub(crate) async fn draw_word_list_request(
        &self,
        request: mumina_protocol::DrawWordListRequest,
    ) -> Result<mumina_protocol::DrawWordListResponse, ClientError> {
        use mumina_protocol::DrawWordListResponse;

        tokio::time::timeout(Duration::from_secs(8), async {
            let (mut send, mut recv) = self
                .conn
                .open_bi()
                .await
                .map_err(mumina_net::NetError::from)?;
            write_stream_kind(&mut send, StreamKind::DrawWordLists).await?;
            write_cbor_frame(&mut send, &request).await?;
            let _ = send.finish();
            match read_cbor_frame(&mut recv).await? {
                Some(DrawWordListResponse::Error(message)) => {
                    Err(ClientError::DrawWordList(message))
                }
                Some(response) => Ok(response),
                None => Err(ClientError::DrawWordList(
                    "The word list stream closed before the server replied.".into(),
                )),
            }
        })
        .await
        .map_err(|_| ClientError::DrawWordList("The word list request timed out.".into()))?
    }

    #[must_use]
    pub const fn session_id(&self) -> SessionId {
        self.session_id
    }

    #[must_use]
    pub const fn is_admin(&self) -> bool {
        self.is_admin
    }

    #[must_use]
    pub fn server_name(&self) -> &str {
        &self.server_name
    }

    #[must_use]
    pub const fn server_cert_fingerprint(&self) -> [u8; 32] {
        self.server_cert_fingerprint
    }

    #[must_use]
    pub const fn max_upload_bytes(&self) -> u64 {
        self.max_upload_bytes
    }

    pub(crate) fn racing_connection(&self) -> &quinn::Connection {
        &self.conn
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

    /// Open Draw & Guess games, by channel.
    pub async fn draw_games(&self) -> Vec<DrawGameSummary> {
        let mut out: Vec<_> = self.draw_games.read().await.values().cloned().collect();
        out.sort_by_key(|g| g.channel_id);
        out
    }

    /// Send a Draw & Guess request (results arrive as `SessionEvent::DrawGame`).
    pub async fn draw_game_request(&self, request: DrawGameRequest) -> Result<(), ClientError> {
        self.send_control(ControlMessage::DrawGame(request)).await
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
                width: info.width,
                height: info.height,
                fps: info.fps,
                codec: info.codec,
                source_name: info.source_name.clone(),
                encoder_name: info.encoder_name.clone(),
                bitrate_kbps: info.bitrate_kbps,
                has_audio: info.has_audio,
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
    pub async fn open_video_track_sender(&self) -> Result<VideoTrackSender, ClientError> {
        let mut send = self
            .conn
            .open_uni()
            .await
            .map_err(mumina_net::NetError::from)?;
        // Video must never starve voice/control/chat streams on a congested uplink.
        let _ = send.set_priority(-1);
        write_stream_kind(&mut send, StreamKind::VideoTrack).await?;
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

    pub async fn set_nickname(&self, nickname: String) -> Result<(), ClientError> {
        self.send_control(ControlMessage::SetNickname { nickname })
            .await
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

    pub fn send_voice_in_generation(
        &self,
        channel_id: ChannelId,
        frame: EncodedVoiceFrame,
        generation: u32,
    ) -> Result<(), ClientError> {
        let total_bytes = VOICE_DATAGRAM_HEADER_LEN + frame.opus_payload.len();
        if total_bytes > usize::from(self.max_datagram_bytes) {
            return Err(ClientError::InvalidInput(format!(
                "voice datagram ({total_bytes} B) exceeds configured max_datagram_bytes ({} B)",
                self.max_datagram_bytes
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
        send_voice_datagram(&self.conn, &dgram)?;
        self.tx_voice_bytes
            .fetch_add(total_bytes as u64, Ordering::Relaxed);
        Ok(())
    }

    #[must_use]
    pub fn network_stats(&self) -> SessionNetworkStats {
        let stats = self.conn.stats();
        SessionNetworkStats {
            quic_rtt_ms: self.conn.rtt().as_millis() as u32,
            quic_lost_packets: stats.path.lost_packets,
            quic_sent_packets: stats.path.sent_packets,
            voice_tx_bytes: self.tx_voice_bytes.load(Ordering::Relaxed),
            voice_rx_bytes: self.rx_voice_bytes.load(Ordering::Relaxed),
            video_tx_bytes: self.tx_video_bytes.load(Ordering::Relaxed),
            video_rx_bytes: self.rx_video_bytes.load(Ordering::Relaxed),
            current_mtu: stats.path.current_mtu,
        }
    }

    pub async fn recv_voice_datagram(&self) -> Option<VoiceDatagram> {
        self.voice_rx.lock().await.recv().await
    }

    pub async fn recv_video_frame(&self) -> Option<ReceivedVideoFrame> {
        self.video_rx.lock().await.recv().await
    }

    pub async fn recv_event(&self) -> Option<SessionEvent> {
        self.event_rx.lock().await.recv().await
    }

    pub fn close(&self) {
        self.conn.close(0u32.into(), b"client disconnect");
    }

    /// Send QUIC `CONNECTION_CLOSE` and wait briefly so the datagram flushes before process exit.
    pub async fn close_gracefully(&self, timeout: Duration) {
        self.conn.close(0u32.into(), b"client disconnect");
        let _ = tokio::time::timeout(timeout, self.endpoint.wait_idle()).await;
    }

    pub async fn disconnect(mut self) {
        for task in self.tasks.drain(..) {
            task.abort();
        }
        self.conn.close(0u32.into(), b"client disconnect");
        self.endpoint.wait_idle().await;
    }
}

impl Drop for ClientSession {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
        self.conn.close(0u32.into(), b"session dropped");
    }
}
