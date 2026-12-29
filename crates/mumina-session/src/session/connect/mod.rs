//! QUIC session startup and background control, chat, voice, and video stream tasks.

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};
use std::time::Instant;

use mumina_crypto::IdentityKeypair;
use mumina_net::{
    ClientTransportOptions, read_cbor_frame, read_stream_kind, read_video_frame,
    recv_voice_datagram, write_cbor_frame,
};
use mumina_protocol::{ControlMessage, StreamKind, VOICE_DATAGRAM_HEADER_LEN, VideoFrame};
use tokio::sync::{Mutex, RwLock, mpsc, oneshot};

mod chat_stream;
mod handshake;
mod voice_bind;

use super::ClientSession;
use super::types::{ConnectParams, ReceivedVideoFrame, ReceivedVoiceDatagram, SessionEvent};
use crate::watch_party::WatchPartyRegistry;
use crate::{ClientError, SessionOptions};
use chat_stream::open_chat_stream;
use handshake::connect_and_authenticate;
use voice_bind::{VoiceSupervisorParams, supervise_voice_connection};

impl ClientSession {
    /// Connect over QUIC with TOFU pinning and complete the challenge-response auth.
    pub async fn connect(
        identity: &IdentityKeypair,
        options: impl Into<SessionOptions>,
        params: ConnectParams,
    ) -> Result<Self, ClientError> {
        let options = options.into();
        let server_addr = params.server_addr;
        let connect_server_name = params.server_name.clone();
        let hs = connect_and_authenticate(identity, &options, params).await?;
        let (
            endpoint,
            conn,
            mut ctrl_send,
            mut ctrl_recv,
            server_name,
            server_cert_fingerprint,
            max_upload_bytes,
            max_datagram_bytes,
            auth_received_at,
            session_id,
            account,
            capabilities,
            channels,
            initial_peers,
            initial_shares,
            initial_parties,
            initial_voice_token,
        ) = (
            hs.endpoint,
            hs.conn,
            hs.ctrl_send,
            hs.ctrl_recv,
            hs.server_name,
            hs.server_cert_fingerprint,
            hs.max_upload_bytes,
            hs.max_datagram_bytes,
            hs.auth_received_at,
            hs.session_id,
            hs.account,
            hs.capabilities,
            hs.channels,
            hs.initial_peers,
            hs.initial_shares,
            hs.initial_parties,
            hs.initial_voice_token,
        );

        let watch_parties = WatchPartyRegistry::new();
        for party in initial_parties {
            watch_parties
                .apply(party, auth_received_at, conn.rtt())
                .await;
        }

        let peer_map: HashMap<_, _> = initial_peers
            .into_iter()
            .map(|p| (p.session_id, p))
            .collect();
        let share_map: HashMap<_, _> = initial_shares
            .into_iter()
            .map(|s| (s.session_id, s))
            .collect();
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

        let chat_stream = open_chat_stream(&conn, &event_tx).await?;
        let chat_tx = chat_stream.chat_tx;
        let pending_posts = chat_stream.pending_posts;
        let pending_history = chat_stream.pending_history;
        let pending_edit_history = chat_stream.pending_edit_history;
        let chat_ready_rx = chat_stream.ready_rx;
        let chat_writer_task = chat_stream.writer_task;
        let chat_reader_task = chat_stream.reader_task;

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
                server_addr,
                server_name: connect_server_name,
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
