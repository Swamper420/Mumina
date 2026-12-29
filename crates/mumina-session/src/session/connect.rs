//! QUIC connection setup, Ed25519 auth handshake, and background stream/datagram tasks.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mumina_crypto::IdentityKeypair;
use mumina_net::{
    ClientTransportOptions, PinnedFingerprintPolicy, STREAM_PRIORITY_CONTROL,
    bind_client_endpoint_for, build_tofu_client_config_with_options,
    build_voice_client_config_with_options, peer_cert_fingerprint, read_cbor_frame,
    read_stream_kind, read_video_frame, recv_voice_datagram, write_cbor_frame, write_stream_kind,
    write_voice_bind,
};
use mumina_protocol::{
    ChatFrame, ControlMessage, PROTOCOL_VERSION, SessionId, StreamKind, VOICE_BIND_OK,
    VOICE_DATAGRAM_HEADER_LEN, VideoFrame,
};
use tokio::sync::{Mutex, RwLock, mpsc, oneshot};

use super::ClientSession;
use super::types::{
    AccountSnapshot, ChatHistoryPageRaw, ConnectParams, PendingEditHistoryMap, PendingHistoryMap,
    PendingPosts, ReceivedVideoFrame, ReceivedVoiceDatagram, SessionEvent,
};
use crate::watch_party::WatchPartyRegistry;
use crate::{ClientError, SessionOptions};

impl ClientSession {
    /// Connect over QUIC with TOFU pinning and complete the challenge-response auth.
    pub async fn connect(
        identity: &IdentityKeypair,
        options: impl Into<SessionOptions>,
        params: ConnectParams,
    ) -> Result<Self, ClientError> {
        let options = options.into();
        let max_datagram_bytes = options.transport.max_datagram_bytes.clamp(512, 1450);
        let client_cfg = build_tofu_client_config_with_options(
            params.tofu_policy,
            ClientTransportOptions {
                keepalive_secs: options.transport.keepalive_secs,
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
        let _ = ctrl_send.set_priority(STREAM_PRIORITY_CONTROL);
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
            device_pubkey: identity.public_key_bytes(),
            signature: signature.to_vec(),
            credential: params.credential,
        };
        write_cbor_frame(&mut ctrl_send, &auth_msg).await?;

        let Some(auth_reply) = read_cbor_frame::<ControlMessage>(&mut ctrl_recv).await? else {
            return Err(ClientError::ChannelClosed);
        };
        let auth_received_at = Instant::now();
        let (
            session_id,
            account,
            capabilities,
            channels,
            initial_peers,
            initial_shares,
            initial_parties,
            initial_voice_token,
        ) = match auth_reply {
            ControlMessage::AuthOk {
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
                voice_token,
            } => (
                session_id,
                AccountSnapshot {
                    account_id,
                    username,
                    display_name,
                    role,
                    device_pubkey: identity.public_key_bytes(),
                },
                capabilities,
                channels,
                peers,
                active_screen_shares,
                active_watch_parties,
                voice_token,
            ),
            ControlMessage::AuthErr { reason, code } => {
                conn.close(0u32.into(), b"auth rejected");
                return Err(ClientError::Auth { code, reason });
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
        let account = Arc::new(std::sync::RwLock::new(account));
        let capabilities = Arc::new(std::sync::RwLock::new(capabilities));
        let current_channel = Arc::new(RwLock::new(None));
        let pending_pings: Arc<Mutex<HashMap<u64, Instant>>> = Arc::new(Mutex::new(HashMap::new()));

        let (control_tx, mut control_rx) = mpsc::channel::<ControlMessage>(64);
        let (event_tx, event_rx) = mpsc::channel::<SessionEvent>(128);
        let (voice_tx, voice_rx) = mpsc::channel::<ReceivedVoiceDatagram>(256);
        let voice_conn: Arc<std::sync::RwLock<Option<mumina_net::quinn::Connection>>> =
            Arc::new(std::sync::RwLock::new(None));
        let voice_token_waiter: Arc<Mutex<Option<oneshot::Sender<[u8; 16]>>>> =
            Arc::new(Mutex::new(None));
        let recommended_red_depth = Arc::new(AtomicU8::new(1));
        // Generous: the consumer only routes frames to per-presenter sinks, and any drop here
        // breaks an H.264 chain (detected via seq gaps and repaired with a keyframe request).
        let (video_tx, video_rx) = mpsc::channel::<ReceivedVideoFrame>(256);
        let (share_audio_tx, share_audio_rx) = mpsc::channel::<VideoFrame>(64);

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
        let reader_account = Arc::clone(&account);
        let reader_capabilities = Arc::clone(&capabilities);
        let reader_conn = conn.clone();
        let reader_events = event_tx.clone();
        let reader_voice_token_waiter = Arc::clone(&voice_token_waiter);
        let reader_red_depth = Arc::clone(&recommended_red_depth);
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
                            reader_account
                                .write()
                                .unwrap_or_else(std::sync::PoisonError::into_inner)
                                .follow(&peer);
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
                        generation,
                        queue_delay_ms,
                        delivered_bytes,
                        sample_ms,
                    })) => {
                        let _ = reader_events.try_send(SessionEvent::VideoUplinkReport {
                            generation,
                            queue_delay_ms,
                            delivered_bytes,
                            sample_ms,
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
                    Ok(Some(ControlMessage::AccountEvent(event))) => {
                        let _ = reader_events.send(SessionEvent::Account(event)).await;
                    }
                    Ok(Some(ControlMessage::CapabilitiesUpdated(caps))) => {
                        *reader_capabilities
                            .write()
                            .unwrap_or_else(std::sync::PoisonError::into_inner) = caps.clone();
                        let _ = reader_events
                            .send(SessionEvent::CapabilitiesUpdated(caps))
                            .await;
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
                    Ok(Some(ControlMessage::VoiceToken { token })) => {
                        if let Some(tx) = reader_voice_token_waiter.lock().await.take() {
                            let _ = tx.send(token);
                        }
                    }
                    Ok(Some(ControlMessage::ChannelVoiceAdvice {
                        max_loss_pct_x10,
                        recommended_red_depth,
                    })) => {
                        let depth = recommended_red_depth.clamp(1, 2);
                        reader_red_depth.store(depth, Ordering::Relaxed);
                        let _ = reader_events.try_send(SessionEvent::ChannelVoiceAdvice {
                            max_loss_pct_x10,
                            recommended_red_depth: depth,
                        });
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

        let writer_conn = conn.clone();
        let chat_writer_task = tokio::spawn(async move {
            while let Some(frame) = chat_rx.recv().await {
                if write_cbor_frame(&mut chat_send, &frame).await.is_err() {
                    writer_conn.close(0u32.into(), b"chat write failed");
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
        // The server attaches the chat stream before sending its initial burst
        // (avatars, emoji catalog, read state). Waiting for the first frame guarantees
        // the peer will receive live chat broadcasts as soon as `connect()` returns.
        let (chat_ready_tx, chat_ready_rx) = tokio::sync::oneshot::channel::<()>();
        let mut chat_ready_tx = Some(chat_ready_tx);
        let reader_conn = conn.clone();
        let chat_reader_task = tokio::spawn(async move {
            while let Ok(Some(frame)) = read_cbor_frame::<ChatFrame>(&mut chat_recv).await {
                if let Some(tx) = chat_ready_tx.take() {
                    let _ = tx.send(());
                }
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

            // Chat has no independent resume handshake. Trigger the normal
            // disconnect path instead of leaving a half-connected client.
            reader_conn.close(0u32.into(), b"chat stream ended");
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
        let dropped_voice = Arc::new(AtomicU64::new(0));
        let dropped = Arc::clone(&dropped_voice);
        let rx_counter = Arc::clone(&rx_voice_bytes);
        let main_voice_tx = voice_tx.clone();
        let dgram_task = tokio::spawn(async move {
            while let Ok(dgram) = recv_voice_datagram(&dgram_conn).await {
                let arrived_at = Instant::now();
                rx_counter.fetch_add(
                    (VOICE_DATAGRAM_HEADER_LEN + dgram.opus_payload.len()) as u64,
                    Ordering::Relaxed,
                );
                if main_voice_tx
                    .try_send(ReceivedVoiceDatagram {
                        arrived_at,
                        datagram: dgram,
                    })
                    .is_err()
                {
                    dropped.fetch_add(1, Ordering::Relaxed);
                }
            }
        });

        let voice_transport_task =
            tokio::spawn(supervise_voice_connection(VoiceSupervisorParams {
                endpoint: endpoint.clone(),
                main_conn: conn.clone(),
                server_addr: params.server_addr,
                server_name: params.server_name.clone(),
                server_cert_fingerprint,
                transport_options: ClientTransportOptions {
                    keepalive_secs: options.transport.keepalive_secs,
                    max_datagram_bytes,
                },
                session_id,
                initial_token: initial_voice_token,
                voice_conn: Arc::clone(&voice_conn),
                control_tx: control_tx.clone(),
                token_waiter: Arc::clone(&voice_token_waiter),
                voice_tx,
                rx_voice_bytes: Arc::clone(&rx_voice_bytes),
                dropped_voice: Arc::clone(&dropped_voice),
            }));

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
                let a_tx = share_audio_tx.clone();
                let v_counter = Arc::clone(&rx_video_counter);
                tokio::spawn(async move {
                    let Ok(kind) = read_stream_kind(&mut recv).await else {
                        return;
                    };
                    let sound = match kind {
                        StreamKind::VideoTrack => false,
                        StreamKind::ShareAudio => true,
                        _ => return,
                    };
                    while let Ok(Some(frame)) = read_video_frame(&mut recv).await {
                        v_counter.fetch_add(frame.wire_len() as u64, Ordering::Relaxed);
                        if frame.codec.is_audio() != sound {
                            return;
                        }
                        if sound {
                            // A full queue loses one packet, a short gap in the sound.
                            let _ = a_tx.try_send(frame);
                            continue;
                        }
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

        chat_ready_rx
            .await
            .map_err(|_| ClientError::ChannelClosed)?;

        Ok(Self {
            media_probe: options.media_probe,
            endpoint,
            conn,
            voice_conn,
            recommended_red_depth,
            session_id,
            account,
            capabilities,
            server_name,
            server_cert_fingerprint,
            max_upload_bytes,
            max_datagram_bytes,
            channels,
            peers,
            screen_shares,
            watch_parties,
            current_channel,
            control_tx,
            chat_tx,
            next_chat_req_id: AtomicU64::new(1),
            pending_posts,
            pending_history,
            pending_edit_history,
            pending_pings,
            voice_generation: AtomicU32::new(0),
            dropped_voice,
            oversized_voice: AtomicU64::new(0),
            failed_voice: AtomicU64::new(0),
            tx_voice_bytes: AtomicU64::new(0),
            rx_voice_bytes,
            tx_video_bytes,
            rx_video_bytes,
            event_rx: Mutex::new(event_rx),
            voice_rx: Mutex::new(voice_rx),
            video_rx: Mutex::new(video_rx),
            share_audio_rx: Mutex::new(share_audio_rx),
            tasks: vec![
                writer_task,
                reader_task,
                chat_writer_task,
                chat_reader_task,
                dgram_task,
                voice_transport_task,
                video_accept_task,
            ],
        })
    }
}

struct VoiceSupervisorParams {
    endpoint: mumina_net::quinn::Endpoint,
    main_conn: mumina_net::quinn::Connection,
    server_addr: SocketAddr,
    server_name: String,
    server_cert_fingerprint: [u8; 32],
    transport_options: ClientTransportOptions,
    session_id: SessionId,
    initial_token: [u8; 16],
    voice_conn: Arc<std::sync::RwLock<Option<mumina_net::quinn::Connection>>>,
    control_tx: mpsc::Sender<ControlMessage>,
    token_waiter: Arc<Mutex<Option<oneshot::Sender<[u8; 16]>>>>,
    voice_tx: mpsc::Sender<ReceivedVoiceDatagram>,
    rx_voice_bytes: Arc<AtomicU64>,
    dropped_voice: Arc<AtomicU64>,
}

/// Maintains a dedicated audio-only QUIC connection on the same server UDP port (`VoiceBind`).
/// If the audio-only connection ever fails or drops, voice falls back transparently to the main
/// QUIC connection while this supervisor re-establishes it in the background.
async fn supervise_voice_connection(params: VoiceSupervisorParams) {
    let Ok(voice_cfg) = build_voice_client_config_with_options(
        Arc::new(PinnedFingerprintPolicy {
            expected_sha256: params.server_cert_fingerprint,
        }),
        params.transport_options,
    ) else {
        return;
    };

    let mut next_token = Some(params.initial_token);
    let mut backoff = Duration::from_millis(250);

    loop {
        if params.main_conn.close_reason().is_some() {
            break;
        }
        let token = match next_token.take() {
            Some(tok) => tok,
            None => match request_fresh_voice_token(&params.control_tx, &params.token_waiter).await
            {
                Some(tok) => tok,
                None => break,
            },
        };

        let bound_conn = tokio::time::timeout(
            Duration::from_secs(4),
            connect_and_bind_voice(
                &params.endpoint,
                voice_cfg.clone(),
                params.server_addr,
                &params.server_name,
                params.session_id,
                &token,
            ),
        )
        .await
        .ok()
        .flatten();

        if let Some(vconn) = bound_conn {
            backoff = Duration::from_millis(250);
            *params
                .voice_conn
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner) = Some(vconn.clone());

            while let Ok(dgram) = recv_voice_datagram(&vconn).await {
                let arrived_at = Instant::now();
                params.rx_voice_bytes.fetch_add(
                    (VOICE_DATAGRAM_HEADER_LEN + dgram.opus_payload.len()) as u64,
                    Ordering::Relaxed,
                );
                if params
                    .voice_tx
                    .try_send(ReceivedVoiceDatagram {
                        arrived_at,
                        datagram: dgram,
                    })
                    .is_err()
                {
                    params.dropped_voice.fetch_add(1, Ordering::Relaxed);
                }
            }

            // Clear dedicated handle so TX falls back immediately to the main QUIC connection.
            let mut guard = params
                .voice_conn
                .write()
                .unwrap_or_else(std::sync::PoisonError::into_inner);
            if guard
                .as_ref()
                .is_some_and(|c| c.stable_id() == vconn.stable_id())
            {
                *guard = None;
            }
            drop(guard);
        }

        if params.main_conn.close_reason().is_some() {
            break;
        }
        tokio::select! {
            () = tokio::time::sleep(backoff) => {}
            _ = params.main_conn.closed() => break,
        }
        backoff = (backoff * 2).min(Duration::from_secs(10));
    }
}

async fn request_fresh_voice_token(
    control_tx: &mpsc::Sender<ControlMessage>,
    waiter: &Arc<Mutex<Option<oneshot::Sender<[u8; 16]>>>>,
) -> Option<[u8; 16]> {
    let (tx, rx) = oneshot::channel();
    *waiter.lock().await = Some(tx);
    if control_tx
        .send(ControlMessage::RequestVoiceToken)
        .await
        .is_err()
    {
        *waiter.lock().await = None;
        return None;
    }
    match tokio::time::timeout(Duration::from_secs(4), rx).await {
        Ok(Ok(token)) => Some(token),
        _ => {
            *waiter.lock().await = None;
            None
        }
    }
}

async fn connect_and_bind_voice(
    endpoint: &mumina_net::quinn::Endpoint,
    voice_cfg: mumina_net::quinn::ClientConfig,
    server_addr: SocketAddr,
    server_name: &str,
    session_id: SessionId,
    token: &[u8; 16],
) -> Option<mumina_net::quinn::Connection> {
    let vconn = endpoint
        .connect_with(voice_cfg, server_addr, server_name)
        .ok()?
        .await
        .ok()?;
    let (mut send, mut recv) = vconn.open_bi().await.ok()?;
    if write_voice_bind(&mut send, session_id, token)
        .await
        .is_err()
    {
        vconn.close(0u32.into(), b"voice bind write failed");
        return None;
    }
    let _ = send.finish();
    let mut ack = [0u8; 1];
    if recv.read_exact(&mut ack).await.is_err() || ack[0] != VOICE_BIND_OK {
        vconn.close(0u32.into(), b"voice bind rejected");
        return None;
    }
    Some(vconn)
}
