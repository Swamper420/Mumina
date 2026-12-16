//! Headless QUIC client session handling TOFU verification, auth, control events, and voice datagrams.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mumina_audio::EncodedVoiceFrame;
use mumina_crypto::IdentityKeypair;
use mumina_net::{
    ClientTransportOptions, TofuPolicy, bind_client_endpoint_for,
    build_tofu_client_config_with_options, peer_cert_fingerprint, quinn, read_cbor_frame,
    read_stream_kind, read_video_frame, recv_voice_datagram, send_voice_datagram, write_cbor_frame,
    write_stream_kind, write_video_frame,
};
use mumina_protocol::{
    AttachmentMetaDto, ChannelId, ChannelInfo, ChatFrame, ChatMessageDto, ControlMessage,
    DrawGameEvent, DrawGameRequest, DrawGameSummary, MAX_MEDIA_THUMBNAIL_BYTES,
    MediaDownloadRequest, MediaThumbnailResponse, PROTOCOL_VERSION, PeerInfo, ScreenShareInfo,
    SessionId, StreamKind, VIDEO_FRAME_HEADER_LEN, VOICE_DATAGRAM_HEADER_LEN, VideoFrame,
    VoiceDatagram, WatchPartyAction, WatchPartyQueueRequest, WatchPartyState,
};
use tokio::sync::{Mutex, RwLock, mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::chat::{DownloadedMedia, guess_mime_from_filename};
use crate::watch_party::{LiveWatchParty, WatchPartyRegistry, WatchPartyView};
use crate::{ClientError, ClientSettings};

/// Parameters required to establish a headless QUIC session to a Mumina server.
#[derive(Debug, Clone)]
pub struct ConnectParams {
    pub server_addr: SocketAddr,
    pub server_name: String,
    pub password: Option<String>,
    pub tofu_policy: Arc<dyn TofuPolicy>,
    /// Announce this connection as an automated bot (shown with a BOT badge to everyone).
    pub is_bot: bool,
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
    VideoUplinkReport {
        queue_delay_ms: u32,
        watcher_resyncs: u16,
    },
    /// A watch party started or changed (already applied to `ClientSession::watch_party`).
    WatchPartyUpdated(WatchPartyState),
    WatchPartyEnded {
        channel_id: ChannelId,
    },
    /// A Draw & Guess event (listings are already applied to `ClientSession::draw_games`).
    DrawGame(DrawGameEvent),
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

type PendingPosts = HashMap<u64, oneshot::Sender<Result<i64, ClientError>>>;
type PendingHistoryMap = HashMap<u64, oneshot::Sender<Result<ChatHistoryPageRaw, ClientError>>>;
type PendingEditHistoryMap =
    HashMap<u64, oneshot::Sender<Result<Vec<mumina_protocol::MessageEdit>, ClientError>>>;

/// Snapshot of live QUIC, voice-datagram, and video-track transport statistics.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SessionNetworkStats {
    pub quic_rtt_ms: u32,
    pub quic_lost_packets: u64,
    pub quic_sent_packets: u64,
    pub voice_tx_bytes: u64,
    pub voice_rx_bytes: u64,
    pub video_tx_bytes: u64,
    pub video_rx_bytes: u64,
    pub current_mtu: u16,
}

/// A video frame received from the server, tagged with the local id of the QUIC stream it
/// arrived on (a resync opens a new stream; frames from older streams must be ignored).
#[derive(Debug, Clone)]
pub struct ReceivedVideoFrame {
    pub stream_id: u64,
    pub arrived: Instant,
    pub frame: VideoFrame,
}

/// Unidirectional QUIC `StreamKind::VideoTrack` publisher handle.
pub struct VideoTrackSender {
    send: quinn::SendStream,
    tx_video_bytes: Arc<AtomicU64>,
}

impl VideoTrackSender {
    pub async fn send_frame(&mut self, frame: &VideoFrame) -> Result<(), ClientError> {
        let total_bytes = (VIDEO_FRAME_HEADER_LEN + frame.payload.len()) as u64;
        write_video_frame(&mut self.send, frame).await?;
        self.tx_video_bytes
            .fetch_add(total_bytes, Ordering::Relaxed);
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

    /// Connect over QUIC with TOFU pinning and complete Mumble-style challenge-response auth.
    pub async fn connect(
        identity: &IdentityKeypair,
        settings: &ClientSettings,
        params: ConnectParams,
    ) -> Result<Self, ClientError> {
        let max_datagram_bytes = settings.max_datagram_bytes.clamp(512, 1450);
        let client_cfg = build_tofu_client_config_with_options(
            params.tofu_policy,
            ClientTransportOptions {
                keepalive_secs: settings.quic_keepalive_secs,
                max_datagram_bytes,
            },
        )?;
        let endpoint = bind_client_endpoint_for(params.server_addr, client_cfg)?;

        let conn = endpoint
            .connect(params.server_addr, &params.server_name)
            .map_err(mumina_net::NetError::from)?
            .await
            .map_err(mumina_net::NetError::from)?;

        let server_cert_fingerprint = peer_cert_fingerprint(&conn)?;

        let (mut ctrl_send, mut ctrl_recv) =
            conn.open_bi().await.map_err(mumina_net::NetError::from)?;
        write_stream_kind(&mut ctrl_send, StreamKind::Control).await?;

        let Some(hello_msg) = read_cbor_frame::<ControlMessage>(&mut ctrl_recv).await? else {
            return Err(ClientError::ChannelClosed);
        };
        let ControlMessage::ServerHello {
            protocol_version,
            server_name,
            nonce,
            max_upload_bytes,
        } = hello_msg
        else {
            return Err(ClientError::UnexpectedProtocolMessage(format!(
                "expected ServerHello, got {hello_msg:?}"
            )));
        };

        // `ServerHello` is the first message and keeps its shape across protocol versions, so
        // a version mismatch is always reported here rather than as a decode error.
        if protocol_version != PROTOCOL_VERSION {
            return Err(ClientError::ProtocolMismatch {
                server: protocol_version,
                client: PROTOCOL_VERSION,
            });
        }

        let signature = identity.sign_auth_challenge(&nonce, &server_cert_fingerprint);
        let auth_msg = ControlMessage::ClientAuth {
            pubkey: identity.public_key_bytes(),
            nickname: settings.nickname.clone(),
            password: params.password,
            signature: signature.to_vec(),
            is_bot: params.is_bot,
        };
        write_cbor_frame(&mut ctrl_send, &auth_msg).await?;

        let Some(auth_reply) = read_cbor_frame::<ControlMessage>(&mut ctrl_recv).await? else {
            return Err(ClientError::ChannelClosed);
        };
        let auth_received_at = Instant::now();
        let (session_id, is_admin, channels, initial_peers, initial_shares, initial_parties, games) =
            match auth_reply {
                ControlMessage::AuthOk {
                    session_id,
                    is_admin,
                    channels,
                    peers,
                    active_screen_shares,
                    active_watch_parties,
                    active_draw_games,
                } => (
                    session_id,
                    is_admin,
                    channels,
                    peers,
                    active_screen_shares,
                    active_watch_parties,
                    active_draw_games,
                ),
                ControlMessage::AuthErr { reason } => {
                    conn.close(0u32.into(), b"auth rejected");
                    return Err(ClientError::AuthRejected(reason));
                }
                other => {
                    return Err(ClientError::UnexpectedProtocolMessage(format!(
                        "expected AuthOk or AuthErr, got {other:?}"
                    )));
                }
            };
        let watch_parties = WatchPartyRegistry::new();
        for party in initial_parties {
            watch_parties
                .apply(party, auth_received_at, conn.rtt())
                .await;
        }

        let draw_games = Arc::new(RwLock::new(
            games
                .into_iter()
                .map(|g| (g.channel_id, g))
                .collect::<HashMap<_, _>>(),
        ));

        let mut peer_map = HashMap::new();
        for peer in initial_peers {
            peer_map.insert(peer.session_id, peer);
        }
        let mut share_map = HashMap::new();
        for share in initial_shares {
            share_map.insert(share.session_id, share);
        }
        let peers = Arc::new(RwLock::new(peer_map));
        let screen_shares = Arc::new(RwLock::new(share_map));
        let channels = Arc::new(RwLock::new(channels));
        let current_channel = Arc::new(RwLock::new(None));
        let pending_pings: Arc<Mutex<HashMap<u64, Instant>>> = Arc::new(Mutex::new(HashMap::new()));

        let (control_tx, mut control_rx) = mpsc::channel::<ControlMessage>(64);
        let (event_tx, event_rx) = mpsc::channel::<SessionEvent>(128);
        let (voice_tx, voice_rx) = mpsc::channel::<VoiceDatagram>(256);
        // Generous: the consumer only routes frames to per-presenter sinks, and any drop here
        // breaks an H.264 chain (detected via seq gaps and repaired with a keyframe request).
        let (video_tx, video_rx) = mpsc::channel::<ReceivedVideoFrame>(256);

        let writer_task = tokio::spawn(async move {
            while let Some(msg) = control_rx.recv().await {
                if write_cbor_frame(&mut ctrl_send, &msg).await.is_err() {
                    break;
                }
            }
            let _ = ctrl_send.finish();
        });

        let reader_peers = Arc::clone(&peers);
        let reader_shares = Arc::clone(&screen_shares);
        let reader_channels = Arc::clone(&channels);
        let reader_channel = Arc::clone(&current_channel);
        let reader_pings = Arc::clone(&pending_pings);
        let reader_parties = watch_parties.clone();
        let reader_games = Arc::clone(&draw_games);
        let reader_conn = conn.clone();
        let reader_events = event_tx.clone();
        let reader_task = tokio::spawn(async move {
            let reason = loop {
                match read_cbor_frame::<ControlMessage>(&mut ctrl_recv).await {
                    Ok(Some(ControlMessage::PeerJoined(peer))) => {
                        reader_peers
                            .write()
                            .await
                            .insert(peer.session_id, peer.clone());
                        let _ = reader_events.send(SessionEvent::PeerJoined(peer)).await;
                    }
                    Ok(Some(ControlMessage::PeerUpdated(peer))) => {
                        if peer.session_id == session_id {
                            *reader_channel.write().await = peer.channel_id;
                        }
                        reader_peers
                            .write()
                            .await
                            .insert(peer.session_id, peer.clone());
                        let _ = reader_events.send(SessionEvent::PeerUpdated(peer)).await;
                    }
                    Ok(Some(ControlMessage::PeerLeft {
                        session_id: left_id,
                    })) => {
                        reader_peers.write().await.remove(&left_id);
                        reader_shares.write().await.remove(&left_id);
                        let _ = reader_events
                            .send(SessionEvent::PeerLeft {
                                session_id: left_id,
                            })
                            .await;
                    }
                    Ok(Some(ControlMessage::ScreenShareStarted(info))) => {
                        reader_shares
                            .write()
                            .await
                            .insert(info.session_id, info.clone());
                        let _ = reader_events
                            .send(SessionEvent::ScreenShareStarted(info))
                            .await;
                    }
                    Ok(Some(ControlMessage::ScreenShareUpdated(info))) => {
                        reader_shares
                            .write()
                            .await
                            .insert(info.session_id, info.clone());
                        let _ = reader_events
                            .send(SessionEvent::ScreenShareUpdated(info))
                            .await;
                    }
                    Ok(Some(ControlMessage::ScreenShareStopped {
                        session_id: sid,
                        channel_id,
                    })) => {
                        reader_shares.write().await.remove(&sid);
                        let _ = reader_events
                            .send(SessionEvent::ScreenShareStopped {
                                session_id: sid,
                                channel_id,
                            })
                            .await;
                    }
                    Ok(Some(ControlMessage::RequestVideoKeyframe)) => {
                        let _ = reader_events.send(SessionEvent::RequestVideoKeyframe).await;
                    }
                    Ok(Some(ControlMessage::VideoUplinkReport {
                        queue_delay_ms,
                        watcher_resyncs,
                    })) => {
                        let _ = reader_events.try_send(SessionEvent::VideoUplinkReport {
                            queue_delay_ms,
                            watcher_resyncs,
                        });
                    }
                    Ok(Some(ControlMessage::WatchPartyUpdated(party))) => {
                        let applied = reader_parties
                            .apply(party.clone(), Instant::now(), reader_conn.rtt())
                            .await;
                        if applied {
                            let _ = reader_events
                                .send(SessionEvent::WatchPartyUpdated(party))
                                .await;
                        }
                    }
                    Ok(Some(ControlMessage::WatchPartyEnded { channel_id })) => {
                        reader_parties.remove(channel_id).await;
                        let _ = reader_events
                            .send(SessionEvent::WatchPartyEnded { channel_id })
                            .await;
                    }
                    Ok(Some(ControlMessage::DrawGameEvent(event))) => {
                        match &event {
                            DrawGameEvent::Listed(summary) => {
                                reader_games
                                    .write()
                                    .await
                                    .insert(summary.channel_id, summary.clone());
                            }
                            DrawGameEvent::Closed {
                                channel_id,
                                game_id,
                            } => {
                                let mut games = reader_games.write().await;
                                if games.get(channel_id).is_some_and(|g| g.game_id == *game_id) {
                                    games.remove(channel_id);
                                }
                            }
                            _ => {}
                        }
                        let _ = reader_events.send(SessionEvent::DrawGame(event)).await;
                    }
                    Ok(Some(ControlMessage::ChannelCreated(channel))) => {
                        {
                            let mut guard = reader_channels.write().await;
                            if !guard.iter().any(|c| c.id == channel.id) {
                                guard.push(channel.clone());
                            }
                        }
                        let _ = reader_events
                            .send(SessionEvent::ChannelCreated(channel))
                            .await;
                    }
                    Ok(Some(ControlMessage::ChannelUpdated(channel))) => {
                        {
                            let mut guard = reader_channels.write().await;
                            if let Some(existing) = guard.iter_mut().find(|c| c.id == channel.id) {
                                *existing = channel.clone();
                            } else {
                                guard.push(channel.clone());
                            }
                        }
                        let _ = reader_events
                            .send(SessionEvent::ChannelUpdated(channel))
                            .await;
                    }
                    Ok(Some(ControlMessage::ChannelDeleted { channel_id })) => {
                        reader_channels.write().await.retain(|c| c.id != channel_id);
                        let _ = reader_events
                            .send(SessionEvent::ChannelDeleted { channel_id })
                            .await;
                    }
                    Ok(Some(ControlMessage::ChannelsReordered { channels })) => {
                        *reader_channels.write().await = channels.clone();
                        let _ = reader_events
                            .send(SessionEvent::ChannelsReordered(channels))
                            .await;
                    }
                    Ok(Some(ControlMessage::Kicked { reason })) => {
                        let _ = reader_events
                            .send(SessionEvent::Kicked {
                                reason: reason.clone(),
                            })
                            .await;
                        break format!("kicked: {reason}");
                    }
                    Ok(Some(ControlMessage::ControlError { message })) => {
                        let _ = reader_events
                            .send(SessionEvent::ControlError { message })
                            .await;
                    }
                    Ok(Some(ControlMessage::Pong { nonce })) => {
                        let rtt = reader_pings
                            .lock()
                            .await
                            .remove(&nonce)
                            .map(|sent| sent.elapsed())
                            .unwrap_or_default();
                        let _ = reader_events.send(SessionEvent::Pong { nonce, rtt }).await;
                    }
                    Ok(Some(_)) => {}
                    Ok(None) => break "server closed control stream".to_string(),
                    Err(err) => break err.to_string(),
                }
            };
            let _ = reader_events
                .send(SessionEvent::Disconnected { reason })
                .await;
        });

        let (mut chat_send, mut chat_recv) =
            conn.open_bi().await.map_err(mumina_net::NetError::from)?;
        write_stream_kind(&mut chat_send, StreamKind::Chat).await?;

        let (chat_tx, mut chat_rx) = mpsc::channel::<ChatFrame>(128);
        let pending_history: Arc<Mutex<PendingHistoryMap>> = Arc::new(Mutex::new(HashMap::new()));
        let pending_edit_history: Arc<Mutex<PendingEditHistoryMap>> =
            Arc::new(Mutex::new(HashMap::new()));

        let chat_writer_task = tokio::spawn(async move {
            while let Some(frame) = chat_rx.recv().await {
                if write_cbor_frame(&mut chat_send, &frame).await.is_err() {
                    break;
                }
            }
            let _ = chat_send.finish();
        });

        let pending_posts = Arc::new(Mutex::new(PendingPosts::new()));
        let receipts = pending_posts.clone();
        let chat_events = event_tx.clone();
        let chat_pending = Arc::clone(&pending_history);
        let edit_history_pending = Arc::clone(&pending_edit_history);
        let chat_reader_task = tokio::spawn(async move {
            while let Ok(Some(frame)) = read_cbor_frame::<ChatFrame>(&mut chat_recv).await {
                match frame {
                    ChatFrame::Social(event) => {
                        let _ = chat_events.send(SessionEvent::Social(event)).await;
                    }
                    ChatFrame::Committed {
                        request_id,
                        message_id,
                    } => {
                        if let Some(tx) = receipts.lock().await.remove(&request_id) {
                            let _ = tx.send(Ok(message_id));
                        }
                    }
                    ChatFrame::PinChanged {
                        channel_id,
                        message_id,
                        pinned,
                    } => {
                        let _ = chat_events
                            .send(SessionEvent::PinChanged {
                                channel_id,
                                message_id,
                                pinned,
                            })
                            .await;
                    }
                    ChatFrame::AvatarChanged { pubkey, rgba } => {
                        let _ = chat_events
                            .send(SessionEvent::AvatarChanged {
                                fingerprint: mumina_crypto::format_pubkey_fingerprint(&pubkey),
                                rgba,
                            })
                            .await;
                    }
                    ChatFrame::MessageBroadcast(msg) => {
                        let _ = chat_events.send(SessionEvent::ChatMessage(msg)).await;
                    }
                    ChatFrame::MessageUpdated(msg) => {
                        let _ = chat_events
                            .send(SessionEvent::ChatMessageUpdated(msg))
                            .await;
                    }
                    ChatFrame::MessageDeleted {
                        channel_id,
                        message_id,
                        deleted_at_unix_ms,
                    } => {
                        let _ = chat_events
                            .send(SessionEvent::ChatMessageDeleted {
                                channel_id,
                                message_id,
                                deleted_at_unix_ms,
                            })
                            .await;
                    }
                    ChatFrame::HistoryPage {
                        request_id,
                        channel_id,
                        messages,
                        has_more,
                    } => {
                        if let Some(waiter) = chat_pending.lock().await.remove(&request_id) {
                            let _ = waiter.send(Ok(ChatHistoryPageRaw {
                                channel_id,
                                messages,
                                has_more,
                            }));
                        }
                    }
                    ChatFrame::EditHistory {
                        request_id, edits, ..
                    } => {
                        if let Some(waiter) = edit_history_pending.lock().await.remove(&request_id)
                        {
                            let _ = waiter.send(Ok(edits));
                        }
                    }
                    ChatFrame::Error {
                        request_id: Some(req_id),
                        message,
                    } => {
                        if let Some(tx) = receipts.lock().await.remove(&req_id) {
                            let _ = tx.send(Err(ClientError::ChatError(message)));
                        } else if let Some(waiter) = chat_pending.lock().await.remove(&req_id) {
                            let _ = waiter.send(Err(ClientError::ChatError(message)));
                        } else if let Some(waiter) =
                            edit_history_pending.lock().await.remove(&req_id)
                        {
                            let _ = waiter.send(Err(ClientError::ChatError(message)));
                        }
                    }
                    ChatFrame::Error {
                        request_id: None,
                        message,
                    } => {
                        let _ = chat_events.send(SessionEvent::ChatError { message }).await;
                    }
                    _ => {}
                }
            }

            receipts.lock().await.clear();
            let mut pending = chat_pending.lock().await;
            for (_, waiter) in pending.drain() {
                let _ = waiter.send(Err(ClientError::ChannelClosed));
            }
            let mut edit_pending = edit_history_pending.lock().await;
            for (_, waiter) in edit_pending.drain() {
                let _ = waiter.send(Err(ClientError::ChannelClosed));
            }
        });

        let dgram_conn = conn.clone();
        let rx_voice_bytes = Arc::new(AtomicU64::new(0));
        let rx_counter = Arc::clone(&rx_voice_bytes);
        let dgram_task = tokio::spawn(async move {
            while let Ok(dgram) = recv_voice_datagram(&dgram_conn).await {
                rx_counter.fetch_add(
                    (VOICE_DATAGRAM_HEADER_LEN + dgram.opus_payload.len()) as u64,
                    Ordering::Relaxed,
                );
                if voice_tx.try_send(dgram).is_err() {
                    // Drop excess voice frames if consumer lags rather than blocking QUIC RX.
                }
            }
        });

        let video_conn = conn.clone();
        let tx_video_bytes = Arc::new(AtomicU64::new(0));
        let rx_video_bytes = Arc::new(AtomicU64::new(0));
        let rx_video_counter = Arc::clone(&rx_video_bytes);
        let video_accept_task = tokio::spawn(async move {
            let mut next_stream_id: u64 = 0;
            while let Ok(mut recv) = video_conn.accept_uni().await {
                next_stream_id += 1;
                let stream_id = next_stream_id;
                let v_tx = video_tx.clone();
                let v_counter = Arc::clone(&rx_video_counter);
                tokio::spawn(async move {
                    let Ok(kind) = read_stream_kind(&mut recv).await else {
                        return;
                    };
                    if kind != StreamKind::VideoTrack {
                        return;
                    }
                    while let Ok(Some(frame)) = read_video_frame(&mut recv).await {
                        v_counter.fetch_add(
                            (VIDEO_FRAME_HEADER_LEN + frame.payload.len()) as u64,
                            Ordering::Relaxed,
                        );
                        let received = ReceivedVideoFrame {
                            stream_id,
                            arrived: Instant::now(),
                            frame,
                        };
                        if v_tx.try_send(received).is_err() {
                            // Router saturated: the sink sees a seq gap and requests a keyframe.
                        }
                    }
                });
            }
        });

        Ok(Self {
            endpoint,
            conn,
            session_id,
            is_admin,
            server_name,
            server_cert_fingerprint,
            max_upload_bytes,
            max_datagram_bytes,
            channels,
            peers,
            screen_shares,
            watch_parties,
            draw_games,
            current_channel,
            control_tx,
            chat_tx,
            next_chat_req_id: AtomicU64::new(1),
            pending_posts,
            pending_history,
            pending_edit_history,
            pending_pings,
            voice_generation: AtomicU32::new(0),
            tx_voice_bytes: AtomicU64::new(0),
            rx_voice_bytes,
            tx_video_bytes,
            rx_video_bytes,
            event_rx: Mutex::new(event_rx),
            voice_rx: Mutex::new(voice_rx),
            video_rx: Mutex::new(video_rx),
            tasks: vec![
                writer_task,
                reader_task,
                chat_writer_task,
                chat_reader_task,
                dgram_task,
                video_accept_task,
            ],
        })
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

    async fn current_entry(&self) -> Result<u32, ClientError> {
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

    async fn send_control(&self, msg: ControlMessage) -> Result<(), ClientError> {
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

    pub async fn send_chat_message(
        &self,
        channel_id: ChannelId,
        body: String,
        attachment_id: Option<String>,
    ) -> Result<(), ClientError> {
        self.send_chat_reply(channel_id, body, attachment_id, None)
            .await
    }

    pub async fn set_avatar(&self, rgba: Vec<u8>) -> Result<(), ClientError> {
        if !rgba.is_empty() && rgba.len() != mumina_protocol::AVATAR_BYTES {
            return Err(ClientError::InvalidInput("Invalid avatar size".into()));
        }
        self.chat_tx
            .send(ChatFrame::SetAvatar { rgba })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn set_chat_pin(
        &self,
        channel_id: ChannelId,
        message_id: i64,
        pinned: bool,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::SetPin {
                channel_id,
                message_id,
                pinned,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn send_chat_reply(
        &self,
        channel_id: ChannelId,
        body: String,
        attachment_id: Option<String>,
        reply_to: Option<i64>,
    ) -> Result<(), ClientError> {
        self.send_post(mumina_protocol::ChatPost {
            client_id: crate::new_message_id(),
            reply_to,
            channel_id,
            body,
            attachment_ids: attachment_id.into_iter().collect(),
            mentions: vec![],
        })
        .await
        .map(|_| ())
    }

    pub async fn set_server_emoji(
        &self,
        name: String,
        frame_delay_ms: u16,
        frames: Vec<Vec<u8>>,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::SetEmoji {
                name,
                frame_delay_ms,
                frames,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn create_video_emoji(
        &self,
        name: String,
        media_id: String,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::CreateVideoEmoji { name, media_id })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn fetch_emojis(&self, names: Vec<String>) -> Result<(), ClientError> {
        if names.is_empty() {
            return Ok(());
        }
        self.chat_tx
            .send(ChatFrame::FetchEmojis { names })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn reorder_channels(&self, channel_ids: Vec<ChannelId>) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::ReorderChannels { channel_ids })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn server_mute_peer(
        &self,
        session_id: SessionId,
        muted: bool,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::ServerMutePeer { session_id, muted })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn move_peer(
        &self,
        session_id: SessionId,
        channel_id: Option<ChannelId>,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::MovePeer {
                session_id,
                channel_id,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn kick_peer(
        &self,
        session_id: SessionId,
        reason: Option<String>,
    ) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::KickPeer { session_id, reason })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn set_typing(&self, channel_id: ChannelId, typing: bool) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::SetTyping { channel_id, typing })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn mark_channel_read(
        &self,
        channel_id: ChannelId,
        last_read_message_id: i64,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::MarkRead {
                channel_id,
                last_read_message_id,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn fetch_edit_history(
        &self,
        message_id: i64,
    ) -> Result<Vec<mumina_protocol::MessageEdit>, ClientError> {
        let request_id = self.next_chat_req_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending_edit_history
            .lock()
            .await
            .insert(request_id, tx);
        if self
            .chat_tx
            .send(ChatFrame::FetchEditHistory {
                request_id,
                message_id,
            })
            .await
            .is_err()
        {
            self.pending_edit_history.lock().await.remove(&request_id);
            return Err(ClientError::ChannelClosed);
        }
        match tokio::time::timeout(Duration::from_secs(10), rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(ClientError::ChannelClosed),
            Err(_) => {
                self.pending_edit_history.lock().await.remove(&request_id);
                Err(ClientError::ChatError(
                    "Edit history request timed out".into(),
                ))
            }
        }
    }

    pub async fn set_reaction(
        &self,
        channel_id: ChannelId,
        message_id: i64,
        emoji: String,
        selected: bool,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::SetReaction {
                channel_id,
                message_id,
                emoji,
                selected,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    /// Wait for SQLite commit. Reusing the post after an uncertain delivery is safe.
    pub async fn send_post(&self, post: mumina_protocol::ChatPost) -> Result<i64, ClientError> {
        let request_id = self.next_chat_req_id.fetch_add(1, Ordering::Relaxed);
        let (tx, mut rx) = oneshot::channel();
        self.pending_posts.lock().await.insert(request_id, tx);
        let frame = ChatFrame::SendMessage { request_id, post };
        let result = async {
            for _ in 0..2 {
                tokio::time::timeout(Duration::from_secs(5), self.chat_tx.send(frame.clone()))
                    .await
                    .map_err(|_| ClientError::ChatError("Chat queue timed out".into()))?
                    .map_err(|_| ClientError::ChannelClosed)?;
                if let Ok(ack) = tokio::time::timeout(Duration::from_secs(5), &mut rx).await {
                    return ack.map_err(|_| ClientError::ChannelClosed)?;
                }
            }
            Err(ClientError::ChatError("Delivery unconfirmed".into()))
        }
        .await;
        self.pending_posts.lock().await.remove(&request_id);
        result
    }

    pub async fn edit_chat_message(
        &self,
        message_id: i64,
        body: String,
    ) -> Result<(), ClientError> {
        self.edit_with_mentions(message_id, body, vec![]).await
    }

    pub async fn edit_with_mentions(
        &self,
        message_id: i64,
        body: String,
        mentions: Vec<mumina_protocol::Mention>,
    ) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::EditMessage {
                message_id,
                body,
                mentions,
            })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn delete_chat_message(&self, message_id: i64) -> Result<(), ClientError> {
        self.chat_tx
            .send(ChatFrame::DeleteMessage { message_id })
            .await
            .map_err(|_| ClientError::ChannelClosed)
    }

    pub async fn fetch_chat_history(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        limit: u16,
    ) -> Result<ChatHistoryPageRaw, ClientError> {
        self.query_chat_history(
            channel_id,
            mumina_protocol::HistoryQuery::Before(before_id),
            limit,
        )
        .await
    }
    pub async fn query_chat_history(
        &self,
        channel_id: ChannelId,
        query: mumina_protocol::HistoryQuery,
        limit: u16,
    ) -> Result<ChatHistoryPageRaw, ClientError> {
        let request_id = self.next_chat_req_id.fetch_add(1, Ordering::Relaxed);
        let (tx, rx) = oneshot::channel();
        self.pending_history.lock().await.insert(request_id, tx);

        if self
            .chat_tx
            .send(ChatFrame::FetchHistory {
                request_id,
                channel_id,
                query,
                limit,
            })
            .await
            .is_err()
        {
            self.pending_history.lock().await.remove(&request_id);
            return Err(ClientError::ChannelClosed);
        }

        match tokio::time::timeout(Duration::from_secs(10), rx).await {
            Ok(Ok(res)) => res,
            Ok(Err(_)) => Err(ClientError::ChannelClosed),
            Err(_) => {
                self.pending_history.lock().await.remove(&request_id);
                Err(ClientError::ChatError(
                    "timed out waiting for chat history page".into(),
                ))
            }
        }
    }

    pub async fn upload_media_bytes(
        &self,
        channel_id: ChannelId,
        filename: String,
        mime_type: String,
        data: Vec<u8>,
    ) -> Result<AttachmentMetaDto, ClientError> {
        self.upload_bytes_to(channel_id, filename, mime_type, data, false)
            .await
    }
    pub(crate) async fn upload_bytes_to(
        &self,
        channel_id: ChannelId,
        filename: String,
        mime_type: String,
        data: Vec<u8>,
        library: bool,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let outcome = crate::media_transfer::upload_bytes_chunked(
            &self.conn,
            self.max_upload_bytes,
            channel_id,
            filename,
            mime_type,
            data,
            library,
        )
        .await?;
        Ok(outcome.meta)
    }

    pub async fn upload_media_file(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
    ) -> Result<AttachmentMetaDto, ClientError> {
        let outcome = self
            .upload_media_file_with_progress(
                channel_id,
                path,
                mime_type,
                &crate::media_transfer::TransferObserver::default(),
            )
            .await?;
        Ok(outcome.meta)
    }

    pub async fn upload_media_file_with_progress(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
        observer: &crate::media_transfer::TransferObserver,
    ) -> Result<crate::media_transfer::UploadOutcome, ClientError> {
        self.upload_file_to(channel_id, path, mime_type, observer, false)
            .await
    }
    pub(crate) async fn upload_file_to(
        &self,
        channel_id: ChannelId,
        path: &Path,
        mime_type: Option<String>,
        observer: &crate::TransferObserver,
        library: bool,
    ) -> Result<crate::media_transfer::UploadOutcome, ClientError> {
        let filename = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("attachment.bin")
            .to_string();
        let resolved_mime = mime_type.unwrap_or_else(|| guess_mime_from_filename(&filename));
        crate::media_transfer::upload_file_chunked(
            &self.conn,
            self.max_upload_bytes,
            channel_id,
            path,
            filename,
            resolved_mime,
            observer,
            library,
        )
        .await
    }

    pub(crate) async fn download_video_thumbnail(
        &self,
        media_id: &str,
    ) -> Result<Option<Vec<u8>>, ClientError> {
        tokio::time::timeout(Duration::from_secs(35), async {
            let (mut send, mut recv) = self
                .conn
                .open_bi()
                .await
                .map_err(mumina_net::NetError::from)?;
            write_stream_kind(&mut send, StreamKind::MediaThumbnail).await?;
            write_cbor_frame(
                &mut send,
                &MediaDownloadRequest {
                    media_id: media_id.to_owned(),
                },
            )
            .await?;
            let _ = send.finish();
            match read_cbor_frame(&mut recv).await? {
                Some(MediaThumbnailResponse::Jpeg) => recv
                    .read_to_end(MAX_MEDIA_THUMBNAIL_BYTES)
                    .await
                    .map(Some)
                    .map_err(|err| {
                        ClientError::MediaError(format!("video thumbnail read failed: {err}"))
                    }),
                Some(MediaThumbnailResponse::Unavailable) => Ok(None),
                None => Err(ClientError::ChannelClosed),
            }
        })
        .await
        .map_err(|_| ClientError::MediaError("video thumbnail request timed out".into()))?
    }

    pub async fn download_media_bytes(
        &self,
        media_id: &str,
    ) -> Result<DownloadedMedia, ClientError> {
        crate::media_transfer::download_bytes_chunked(
            &self.conn,
            media_id,
            self.max_upload_bytes.max(64 * 1024 * 1024),
        )
        .await
    }

    pub async fn download_media_to_path(
        &self,
        media_id: &str,
        dest_path: &Path,
    ) -> Result<AttachmentMetaDto, ClientError> {
        self.download_media_to_path_with_progress(
            media_id,
            dest_path,
            &crate::media_transfer::TransferObserver::default(),
        )
        .await
    }

    pub async fn download_media_to_path_with_progress(
        &self,
        media_id: &str,
        dest_path: &Path,
        observer: &crate::media_transfer::TransferObserver,
    ) -> Result<AttachmentMetaDto, ClientError> {
        crate::media_transfer::download_to_path_chunked(&self.conn, media_id, dest_path, observer)
            .await
    }

    pub(crate) async fn open_remote_media_reader(
        &self,
        media_id: &str,
    ) -> Result<crate::media_transfer::RemoteReaderInit, ClientError> {
        crate::media_transfer::RemoteMediaReader::open(self.conn.clone(), media_id.to_string())
            .await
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
