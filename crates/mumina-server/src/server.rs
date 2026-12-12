//! QUIC SFU server listener, Mumble-style challenge-response auth, and control/voice forwarding.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::Duration;

use mumina_crypto::{
    MEDIA_CHUNK_PLAINTEXT_LEN, cert_fingerprint_sha256, format_cert_fingerprint,
    verify_auth_challenge, verify_password,
};
use mumina_net::{
    bind_server_endpoint, build_server_config, quinn, read_cbor_frame, read_stream_kind,
    read_video_frame, recv_voice_datagram, write_cbor_frame, write_stream_kind,
};
use mumina_protocol::{
    ChatFrame, ChunkUploadAck, ChunkUploadHeader, ChunkedDownloadRequest, ChunkedDownloadResponse,
    ChunkedUploadInit, ChunkedUploadInitResponse, ControlMessage, MediaDownloadRequest,
    MediaDownloadResponse, MediaUploadRequest, MediaUploadResponse, PROTOCOL_VERSION,
    PublicKeyBytes, SessionId, StreamKind,
};
use rand::RngCore;
use rand::rngs::OsRng;
use tokio::sync::{RwLock, mpsc, watch};
use tracing::{debug, info, warn};

use crate::bot_panels::{BotPanelHub, PanelPeer, handle_bot_panel_stream};
use crate::config::{ServerConfig, ServerError};
use crate::draw_game::{
    deliver, handle_draw_game_request, handle_word_lists_stream, spawn_draw_game_ticker,
};
use crate::files::handle_files_stream;
use crate::state::{ScreenShareRequest, ServerState, WatchSubscription};
use crate::store::thumbnails::handle_thumbnail_stream;
use crate::store::{OpenedMediaBlob, ServerStore};
use crate::video_relay::{VIDEO_STREAM_RESTART_CODE, fan_out};
use crate::watch_party::{broadcast_parties_ended, handle_watch_party_message};

/// Running QUIC SFU server handle.
pub struct MuminaServer {
    config: ServerConfig,
    endpoint: quinn::Endpoint,
    cert_fingerprint_sha256: [u8; 32],
    cert_fingerprint_display: String,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
    panels: BotPanelHub,
}

impl MuminaServer {
    /// Bind a QUIC server endpoint on `config.listen_addr` using the supplied DER cert & key.
    pub fn bind(
        config: ServerConfig,
        cert_der: Vec<u8>,
        key_pkcs8_der: Vec<u8>,
    ) -> Result<Self, ServerError> {
        let cert_fingerprint_sha256 = cert_fingerprint_sha256(&cert_der);
        let cert_fingerprint_display = format_cert_fingerprint(&cert_fingerprint_sha256);
        let quic_server_cfg = build_server_config(cert_der, key_pkcs8_der)?;
        let endpoint = bind_server_endpoint(config.listen_addr, quic_server_cfg)?;
        let store = ServerStore::open(
            &config.data_dir,
            config.max_upload_bytes,
            config.max_media_storage_bytes,
        )?;
        let initial_channels = store.load_channels_sync()?;
        let state = Arc::new(RwLock::new(ServerState::new(
            config.max_users,
            config.admin_pubkeys.clone(),
            initial_channels,
        )));

        Ok(Self {
            config,
            endpoint,
            cert_fingerprint_sha256,
            cert_fingerprint_display,
            state,
            store,
            panels: BotPanelHub::default(),
        })
    }

    pub fn local_addr(&self) -> Result<SocketAddr, ServerError> {
        Ok(self.endpoint.local_addr()?)
    }

    #[must_use]
    pub const fn cert_fingerprint_sha256(&self) -> [u8; 32] {
        self.cert_fingerprint_sha256
    }

    #[must_use]
    pub fn cert_fingerprint_display(&self) -> &str {
        &self.cert_fingerprint_display
    }

    /// Accept incoming QUIC connections until `shutdown_rx` signals `true`.
    pub async fn run(self, mut shutdown_rx: watch::Receiver<bool>) -> Result<(), ServerError> {
        let local = self.endpoint.local_addr()?;
        info!(
            server_name = %self.config.server_name,
            listen_addr = %local,
            fingerprint = %self.cert_fingerprint_display,
            "Mumina QUIC SFU server listening"
        );

        let shared_config = Arc::new(self.config);
        let draw_game_ticker = spawn_draw_game_ticker(Arc::clone(&self.state));
        loop {
            if *shutdown_rx.borrow() {
                break;
            }

            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
                incoming_opt = self.endpoint.accept() => {
                    let Some(incoming) = incoming_opt else {
                        break;
                    };
                    let cfg = Arc::clone(&shared_config);
                    let state = Arc::clone(&self.state);
                    let store = self.store.clone();
                    let panels = self.panels.clone();
                    let cert_fp = self.cert_fingerprint_sha256;
                    tokio::spawn(async move {
                        if let Err(err) =
                            handle_connection(incoming, cfg, cert_fp, state, store, panels).await
                        {
                            debug!(error = %err, "client connection ended");
                        }
                    });
                }
            }
        }

        draw_game_ticker.abort();
        self.endpoint.close(0u32.into(), b"server shutdown");
        self.endpoint.wait_idle().await;
        Ok(())
    }
}

async fn handle_connection(
    incoming: quinn::Incoming,
    config: Arc<ServerConfig>,
    cert_sha256: [u8; 32],
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
    panels: BotPanelHub,
) -> Result<(), ServerError> {
    let conn = incoming.await.map_err(mumina_net::NetError::from)?;
    let remote = conn.remote_address();

    let (mut ctrl_send, mut ctrl_recv) =
        conn.accept_bi().await.map_err(mumina_net::NetError::from)?;
    let kind = read_stream_kind(&mut ctrl_recv).await?;
    if kind != StreamKind::Control {
        return Err(ServerError::InvalidConfig(format!(
            "expected Control stream first, got {kind:?}"
        )));
    }

    let mut nonce = [0u8; 32];
    OsRng.fill_bytes(&mut nonce);

    let hello = ControlMessage::ServerHello {
        protocol_version: PROTOCOL_VERSION,
        server_name: config.server_name.clone(),
        nonce,
        max_upload_bytes: config.max_upload_bytes,
    };
    write_cbor_frame(&mut ctrl_send, &hello).await?;

    let Some(auth_msg) = read_cbor_frame::<ControlMessage>(&mut ctrl_recv).await? else {
        return Ok(());
    };
    let ControlMessage::ClientAuth {
        pubkey,
        nickname,
        password,
        signature,
        is_bot,
        features,
    } = auth_msg
    else {
        reject_auth(
            &conn,
            &mut ctrl_send,
            "expected ClientAuth frame".to_string(),
        )
        .await?;
        return Ok(());
    };

    if verify_auth_challenge(&pubkey, &nonce, &cert_sha256, &signature).is_err() {
        reject_auth(
            &conn,
            &mut ctrl_send,
            "invalid Ed25519 challenge signature".to_string(),
        )
        .await?;
        return Ok(());
    }

    if is_bot && !config.allow_bots {
        reject_auth(
            &conn,
            &mut ctrl_send,
            "this server does not accept bots".to_string(),
        )
        .await?;
        return Ok(());
    }

    let provided_pw = password.unwrap_or_default();
    let expected_hash = config.server_password_hash.clone();
    let pw_ok = tokio::task::spawn_blocking(move || verify_password(&provided_pw, &expected_hash))
        .await
        .map_err(|e| {
            ServerError::InvalidConfig(format!("password verification task failed: {e}"))
        })??;

    if !pw_ok {
        reject_auth(&conn, &mut ctrl_send, "invalid server password".to_string()).await?;
        return Ok(());
    }

    let (control_tx, mut control_rx) = mpsc::channel::<ControlMessage>(64);
    let reg = {
        let mut guard = state.write().await;
        guard.register_session(
            pubkey,
            nickname,
            is_bot,
            features,
            conn.clone(),
            control_tx.clone(),
        )
    };

    let reg = match reg {
        Ok(reg) => reg,
        Err(reason) => {
            reject_auth(&conn, &mut ctrl_send, reason).await?;
            return Ok(());
        }
    };

    let session_id = reg.peer.session_id;
    let peer_pubkey = reg.peer.pubkey;
    let peer_nickname = reg.peer.nickname.clone();
    let peer_is_admin = reg.peer.is_admin;
    if let Err(err) = store
        .upsert_known_peer(peer_pubkey, peer_nickname.clone(), is_bot)
        .await
    {
        warn!(session_id, error = %err, "failed to persist known_peer record");
    }
    info!(session_id, nickname = %peer_nickname, is_bot, %remote, "Peer authenticated");

    write_cbor_frame(
        &mut ctrl_send,
        &ControlMessage::AuthOk {
            session_id,
            is_admin: reg.peer.is_admin,
            channels: reg.channels,
            peers: reg.all_peers,
            active_screen_shares: reg.active_screen_shares,
            active_watch_parties: reg.active_watch_parties,
            active_draw_games: reg.active_draw_games,
        },
    )
    .await?;

    broadcast_control(&reg.existing_txs, ControlMessage::PeerJoined(reg.peer)).await;

    let writer_task = tokio::spawn(async move {
        while let Some(msg) = control_rx.recv().await {
            if write_cbor_frame(&mut ctrl_send, &msg).await.is_err() {
                break;
            }
        }
        let _ = ctrl_send.finish();
    });

    let stream_conn = conn.clone();
    let stream_state = Arc::clone(&state);
    let stream_store = store.clone();
    let stream_accept_task = tokio::spawn(async move {
        while let Ok((send, mut recv)) = stream_conn.accept_bi().await {
            let st = Arc::clone(&stream_state);
            let sr = stream_store.clone();
            let nick = peer_nickname.clone();
            let hub = panels.clone();
            tokio::spawn(async move {
                let Ok(kind) = read_stream_kind(&mut recv).await else {
                    return;
                };
                match kind {
                    StreamKind::Chat => {
                        handle_chat_stream(
                            send,
                            recv,
                            session_id,
                            peer_pubkey,
                            nick,
                            peer_is_admin,
                            st,
                            sr,
                        )
                        .await;
                    }
                    StreamKind::MediaUpload => {
                        handle_media_upload_stream(send, recv, peer_pubkey, st, sr).await;
                    }
                    StreamKind::MediaDownload => {
                        handle_media_download_stream(send, recv, sr).await;
                    }
                    StreamKind::MediaThumbnail => {
                        handle_thumbnail_stream(send, recv, sr).await;
                    }
                    StreamKind::MediaUploadChunked => {
                        handle_media_upload_chunked_stream(send, recv, peer_pubkey, st, sr).await;
                    }
                    StreamKind::MediaDownloadChunked => {
                        handle_media_download_chunked_stream(send, recv, sr).await;
                    }
                    StreamKind::Files => {
                        handle_files_stream(send, recv, peer_pubkey, peer_is_admin, sr).await;
                    }
                    StreamKind::DrawWordLists => {
                        handle_word_lists_stream(send, recv, sr, peer_pubkey, peer_is_admin).await;
                    }
                    StreamKind::BotPanel => {
                        let peer = PanelPeer {
                            session_id,
                            nickname: nick,
                            is_bot,
                        };
                        handle_bot_panel_stream(send, recv, peer, hub).await;
                    }
                    other => {
                        debug!(
                            session_id,
                            ?other,
                            "ignoring unsupported client stream kind"
                        );
                    }
                }
            });
        }
    });

    let uni_conn = conn.clone();
    let uni_state = Arc::clone(&state);
    let uni_accept_task = tokio::spawn(async move {
        while let Ok(mut recv) = uni_conn.accept_uni().await {
            let st = Arc::clone(&uni_state);
            tokio::spawn(async move {
                let Ok(kind) = read_stream_kind(&mut recv).await else {
                    return;
                };
                if kind == StreamKind::VideoTrack {
                    handle_video_track_stream(recv, session_id, st).await;
                } else {
                    debug!(
                        session_id,
                        ?kind,
                        "ignoring unsupported client unidirectional stream kind"
                    );
                }
            });
        }
    });

    let dgram_conn = conn.clone();
    let dgram_state = Arc::clone(&state);
    let dgram_task = tokio::spawn(async move {
        while let Ok(dgram) = recv_voice_datagram(&dgram_conn).await {
            let forward = {
                let guard = dgram_state.read().await;
                guard.collect_voice_forward_targets(session_id, dgram)
            };
            if let Some((encoded, targets)) = forward {
                for target in targets {
                    if let Err(err) = target.send_datagram(encoded.clone()) {
                        debug!(session_id, error = %err, "datagram forward skipped");
                    }
                }
            }
        }
    });

    while let Ok(Some(msg)) = read_cbor_frame::<ControlMessage>(&mut ctrl_recv).await {
        match msg {
            ControlMessage::JoinChannel { channel_id } => {
                let update = {
                    let mut guard = state.write().await;
                    guard.join_channel(session_id, channel_id)
                };
                if let Some(upd) = update {
                    if let Some((sid, cid)) = upd.stopped_share {
                        broadcast_control(
                            &upd.control_targets,
                            ControlMessage::ScreenShareStopped {
                                session_id: sid,
                                channel_id: cid,
                            },
                        )
                        .await;
                    }
                    broadcast_control(&upd.control_targets, ControlMessage::PeerUpdated(upd.peer))
                        .await;
                    broadcast_parties_ended(&upd.control_targets, &upd.ended_parties).await;
                }
            }
            ControlMessage::CreateChannel { name, description } => {
                let allowed = state.read().await.can_manage_channels(session_id);
                if !allowed {
                    let _ = control_tx
                        .send(ControlMessage::ControlError {
                            message: "Only server admins can create channels".to_string(),
                        })
                        .await;
                    continue;
                }
                match store.create_channel(name, description).await {
                    Ok(channel) => {
                        let targets = state.write().await.add_channel(channel.clone());
                        broadcast_control(&targets, ControlMessage::ChannelCreated(channel)).await;
                    }
                    Err(err) => {
                        let _ = control_tx
                            .send(ControlMessage::ControlError {
                                message: err.to_string(),
                            })
                            .await;
                    }
                }
            }
            ControlMessage::UpdateChannel {
                channel_id,
                name,
                description,
            } => {
                let allowed = state.read().await.can_manage_channels(session_id);
                if !allowed {
                    let _ = control_tx
                        .send(ControlMessage::ControlError {
                            message: "Only server admins can edit channels".to_string(),
                        })
                        .await;
                    continue;
                }
                match store.update_channel(channel_id, name, description).await {
                    Ok(channel) => {
                        let targets = state.write().await.update_channel(channel.clone());
                        broadcast_control(&targets, ControlMessage::ChannelUpdated(channel)).await;
                    }
                    Err(err) => {
                        let _ = control_tx
                            .send(ControlMessage::ControlError {
                                message: err.to_string(),
                            })
                            .await;
                    }
                }
            }
            ControlMessage::DeleteChannel { channel_id } => {
                let allowed = state.read().await.can_manage_channels(session_id);
                if !allowed {
                    let _ = control_tx
                        .send(ControlMessage::ControlError {
                            message: "Only server admins can delete channels".to_string(),
                        })
                        .await;
                    continue;
                }
                match store.delete_channel(channel_id).await {
                    Ok(deleted_id) => {
                        let removed = state.write().await.remove_channel(deleted_id);
                        for (sid, cid) in removed.stopped_shares {
                            broadcast_control(
                                &removed.control_targets,
                                ControlMessage::ScreenShareStopped {
                                    session_id: sid,
                                    channel_id: cid,
                                },
                            )
                            .await;
                        }
                        broadcast_parties_ended(&removed.control_targets, &removed.ended_parties)
                            .await;
                        for peer in removed.evicted {
                            broadcast_control(
                                &removed.control_targets,
                                ControlMessage::PeerUpdated(peer),
                            )
                            .await;
                        }
                        broadcast_control(
                            &removed.control_targets,
                            ControlMessage::ChannelDeleted {
                                channel_id: deleted_id,
                            },
                        )
                        .await;
                        let orphaned = state.write().await.close_orphaned_draw_games();
                        deliver(orphaned).await;
                    }
                    Err(err) => {
                        let _ = control_tx
                            .send(ControlMessage::ControlError {
                                message: err.to_string(),
                            })
                            .await;
                    }
                }
            }
            ControlMessage::VoiceStateUpdate {
                self_muted,
                self_deafened,
            } => {
                let update = {
                    let mut guard = state.write().await;
                    guard.update_voice_state(session_id, self_muted, self_deafened)
                };
                if let Some((updated_peer, targets)) = update {
                    broadcast_control(&targets, ControlMessage::PeerUpdated(updated_peer)).await;
                }
            }
            ControlMessage::StartScreenShare {
                width,
                height,
                fps,
                codec,
                source_name,
                encoder_name,
                bitrate_kbps,
                has_audio,
            } => {
                let res = {
                    let mut guard = state.write().await;
                    guard.start_screen_share(
                        session_id,
                        ScreenShareRequest {
                            width,
                            height,
                            fps,
                            codec,
                            source_name,
                            encoder_name,
                            bitrate_kbps,
                            has_audio,
                        },
                    )
                };
                match res {
                    Ok((info, updated_peer, targets)) => {
                        broadcast_control(&targets, ControlMessage::PeerUpdated(updated_peer))
                            .await;
                        broadcast_control(&targets, ControlMessage::ScreenShareStarted(info)).await;
                    }
                    Err(message) => {
                        let _ = control_tx
                            .send(ControlMessage::ControlError { message })
                            .await;
                    }
                }
            }
            ControlMessage::StopScreenShare => {
                let stopped = {
                    let mut guard = state.write().await;
                    guard.stop_screen_share(session_id)
                };
                if let Some((channel_id, updated_peer, targets)) = stopped {
                    if let Some(peer) = updated_peer {
                        broadcast_control(&targets, ControlMessage::PeerUpdated(peer)).await;
                    }
                    broadcast_control(
                        &targets,
                        ControlMessage::ScreenShareStopped {
                            session_id,
                            channel_id,
                        },
                    )
                    .await;
                }
            }
            ControlMessage::WatchScreenShare {
                presenter_session_id,
                watch,
            } => {
                let res = {
                    let mut guard = state.write().await;
                    guard.set_watching_screen_share(session_id, presenter_session_id, watch)
                };
                match res {
                    Ok(change) => {
                        if let Some(sub) = change.subscription {
                            spawn_watcher_stream(sub);
                        }
                        for info in change.updated_shares {
                            broadcast_control(
                                &change.control_targets,
                                ControlMessage::ScreenShareUpdated(info),
                            )
                            .await;
                        }
                    }
                    Err(message) => {
                        let _ = control_tx
                            .send(ControlMessage::ControlError { message })
                            .await;
                    }
                }
            }
            ControlMessage::RequestScreenShareKeyframe {
                presenter_session_id,
            } => {
                let gate = state
                    .read()
                    .await
                    .keyframe_gate_for_watcher(session_id, presenter_session_id);
                if let Some(gate) = gate {
                    gate.request();
                }
            }
            ControlMessage::ResyncScreenShare {
                presenter_session_id,
            } => {
                let sub = state
                    .write()
                    .await
                    .resync_watcher(session_id, presenter_session_id);
                if let Some(sub) = sub {
                    debug!(
                        session_id,
                        presenter_session_id, "watcher video stream resynced"
                    );
                    spawn_watcher_stream(sub);
                }
            }
            ControlMessage::StartWatchParty { .. }
            | ControlMessage::WatchPartyControl { .. }
            | ControlMessage::WatchPartyQueue(_)
            | ControlMessage::StopWatchParty => {
                handle_watch_party_message(&msg, session_id, &state, &store, &control_tx).await;
            }
            ControlMessage::DrawGame(request) => {
                handle_draw_game_request(request, session_id, &state, &control_tx, &store).await;
            }
            ControlMessage::Ping { nonce } => {
                if control_tx
                    .send(ControlMessage::Pong { nonce })
                    .await
                    .is_err()
                {
                    break;
                }
            }
            other => {
                warn!(
                    session_id,
                    ?other,
                    "ignoring unexpected control message from client"
                );
            }
        }
    }

    stream_accept_task.abort();
    uni_accept_task.abort();
    dgram_task.abort();
    writer_task.abort();

    let removal = {
        let mut guard = state.write().await;
        guard.remove_session(session_id)
    };
    if let Some(removal) = removal {
        if let Some((sid, cid)) = removal.stopped_share {
            broadcast_control(
                &removal.control_targets,
                ControlMessage::ScreenShareStopped {
                    session_id: sid,
                    channel_id: cid,
                },
            )
            .await;
        }
        for info in removal.updated_shares {
            broadcast_control(
                &removal.control_targets,
                ControlMessage::ScreenShareUpdated(info),
            )
            .await;
        }
        broadcast_control(
            &removal.control_targets,
            ControlMessage::PeerLeft { session_id },
        )
        .await;
        broadcast_parties_ended(&removal.control_targets, &removal.ended_parties).await;
    }
    let left_game = state
        .write()
        .await
        .leave_draw_game(session_id, std::time::Instant::now());
    deliver(left_game).await;
    conn.close(0u32.into(), b"session ended");
    info!(session_id, "Peer disconnected");
    Ok(())
}

async fn reject_auth(
    conn: &quinn::Connection,
    ctrl_send: &mut quinn::SendStream,
    reason: String,
) -> Result<(), ServerError> {
    write_cbor_frame(ctrl_send, &ControlMessage::AuthErr { reason }).await?;
    let _ = ctrl_send.finish();
    let _ = tokio::time::timeout(Duration::from_secs(2), conn.closed()).await;
    Ok(())
}

pub(crate) async fn broadcast_control(
    targets: &[mpsc::Sender<ControlMessage>],
    msg: ControlMessage,
) {
    for tx in targets {
        let _ = tx.send(msg.clone()).await;
    }
}

async fn broadcast_chat(targets: &[mpsc::Sender<ChatFrame>], msg: ChatFrame) {
    for tx in targets {
        let _ = tx.send(msg.clone()).await;
    }
}

async fn handle_video_track_stream(
    mut recv: quinn::RecvStream,
    session_id: SessionId,
    state: Arc<RwLock<ServerState>>,
) {
    let restarted = loop {
        let frame = match read_video_frame(&mut recv).await {
            Ok(Some(frame)) => frame,
            Ok(None) => break false,
            Err(err) => break is_video_restart(&err),
        };
        let forward = {
            let guard = state.read().await;
            guard.collect_video_forward_targets(session_id, frame)
        };
        let Some(forward) = forward else {
            continue;
        };
        if fan_out(&forward) {
            // Level-triggered + rate-limited: keep asking while any watcher is waiting.
            forward.gate.request();
        }
        let report = forward
            .uplink
            .lock()
            .ok()
            .and_then(|mut t| t.on_frame(forward.presenter_timestamp_ms));
        if let Some(queue_delay_ms) = report {
            let watcher_resyncs = forward.watcher_resyncs.swap(0, Ordering::Relaxed);
            forward.gate.send_report(queue_delay_ms, watcher_resyncs);
        }
    };

    if restarted {
        // Presenter dropped a congested uplink stream and is opening a fresh one.
        debug!(session_id, "presenter restarted its video track stream");
        return;
    }

    // If the presenter's video track closed without an explicit StopScreenShare, clean up.
    let stopped = {
        let mut guard = state.write().await;
        guard.stop_screen_share(session_id)
    };
    if let Some((channel_id, updated_peer, targets)) = stopped {
        if let Some(peer) = updated_peer {
            broadcast_control(&targets, ControlMessage::PeerUpdated(peer)).await;
        }
        broadcast_control(
            &targets,
            ControlMessage::ScreenShareStopped {
                session_id,
                channel_id,
            },
        )
        .await;
    }
}

fn is_video_restart(err: &mumina_net::NetError) -> bool {
    matches!(
        err,
        mumina_net::NetError::ReadExact(quinn::ReadExactError::ReadError(
            quinn::ReadError::Reset(code)
        )) if code.into_inner() == u64::from(VIDEO_STREAM_RESTART_CODE)
    )
}

/// Open a fresh server->watcher VideoTrack stream for a (re)subscription and kick the
/// presenter for a keyframe so the watcher can start decoding immediately.
fn spawn_watcher_stream(sub: WatchSubscription) {
    sub.gate.request_now();
    tokio::spawn(run_watcher_video_writer(sub.watcher_conn, sub.frame_rx));
}

async fn run_watcher_video_writer(
    conn: quinn::Connection,
    mut frame_rx: mpsc::Receiver<bytes::Bytes>,
) {
    let Ok(mut send) = conn.open_uni().await else {
        return;
    };
    // Video must never starve voice/control/chat streams on a congested link.
    let _ = send.set_priority(-1);
    if write_stream_kind(&mut send, StreamKind::VideoTrack)
        .await
        .is_err()
    {
        return;
    }
    while let Some(encoded_frame) = frame_rx.recv().await {
        if send.write_all(&encoded_frame).await.is_err() {
            return;
        }
    }
    // Unsubscribed, resynced, or share ended: discard anything still buffered for this watcher.
    let _ = send.reset(quinn::VarInt::from_u32(VIDEO_STREAM_RESTART_CODE));
}

#[allow(clippy::too_many_arguments)]
async fn handle_chat_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    session_id: SessionId,
    pubkey: PublicKeyBytes,
    nickname: String,
    is_admin: bool,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
) {
    let (chat_tx, mut chat_rx) = mpsc::channel::<ChatFrame>(128);
    {
        let mut guard = state.write().await;
        if !guard.attach_chat_stream(session_id, chat_tx.clone()) {
            return;
        }
    }

    let writer_task = tokio::spawn(async move {
        while let Some(frame) = chat_rx.recv().await {
            if write_cbor_frame(&mut send, &frame).await.is_err() {
                break;
            }
        }
        let _ = send.finish();
    });

    while let Ok(Some(frame)) = read_cbor_frame::<ChatFrame>(&mut recv).await {
        match frame {
            ChatFrame::SendMessage {
                channel_id,
                body,
                attachment_id,
            } => {
                if !state.read().await.has_channel(channel_id) {
                    let _ = chat_tx
                        .send(ChatFrame::Error {
                            request_id: None,
                            message: format!("unknown channel_id {channel_id}"),
                        })
                        .await;
                    continue;
                }
                match store
                    .insert_message(channel_id, pubkey, nickname.clone(), body, attachment_id)
                    .await
                {
                    Ok(dto) => {
                        let targets = state.read().await.all_chat_txs();
                        broadcast_chat(&targets, ChatFrame::MessageBroadcast(dto)).await;
                    }
                    Err(err) => {
                        let _ = chat_tx
                            .send(ChatFrame::Error {
                                request_id: None,
                                message: err.to_string(),
                            })
                            .await;
                    }
                }
            }
            ChatFrame::EditMessage { message_id, body } => {
                match store.edit_message(message_id, pubkey, body).await {
                    Ok(dto) => {
                        let targets = state.read().await.all_chat_txs();
                        broadcast_chat(&targets, ChatFrame::MessageUpdated(dto)).await;
                    }
                    Err(err) => {
                        let _ = chat_tx
                            .send(ChatFrame::Error {
                                request_id: None,
                                message: err.to_string(),
                            })
                            .await;
                    }
                }
            }
            ChatFrame::DeleteMessage { message_id } => {
                match store.delete_message(message_id, pubkey, is_admin).await {
                    Ok((channel_id, msg_id, deleted_at_unix_ms)) => {
                        let targets = state.read().await.all_chat_txs();
                        broadcast_chat(
                            &targets,
                            ChatFrame::MessageDeleted {
                                channel_id,
                                message_id: msg_id,
                                deleted_at_unix_ms,
                            },
                        )
                        .await;
                    }
                    Err(err) => {
                        let _ = chat_tx
                            .send(ChatFrame::Error {
                                request_id: None,
                                message: err.to_string(),
                            })
                            .await;
                    }
                }
            }
            ChatFrame::FetchHistory {
                request_id,
                channel_id,
                before_id,
                limit,
            } => {
                if !state.read().await.has_channel(channel_id) {
                    let _ = chat_tx
                        .send(ChatFrame::Error {
                            request_id: Some(request_id),
                            message: format!("unknown channel_id {channel_id}"),
                        })
                        .await;
                    continue;
                }
                match store.fetch_history(channel_id, before_id, limit).await {
                    Ok((messages, has_more)) => {
                        let _ = chat_tx
                            .send(ChatFrame::HistoryPage {
                                request_id,
                                channel_id,
                                messages,
                                has_more,
                            })
                            .await;
                    }
                    Err(err) => {
                        let _ = chat_tx
                            .send(ChatFrame::Error {
                                request_id: Some(request_id),
                                message: err.to_string(),
                            })
                            .await;
                    }
                }
            }
            other => {
                debug!(
                    session_id,
                    ?other,
                    "ignoring unexpected chat frame from client"
                );
            }
        }
    }

    state.write().await.detach_chat_stream(session_id);
    writer_task.abort();
}

async fn handle_media_upload_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    pubkey: PublicKeyBytes,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
) {
    let req = match read_cbor_frame::<MediaUploadRequest>(&mut recv).await {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(err) => {
            let _ = write_cbor_frame(
                &mut send,
                &MediaUploadResponse::Err {
                    reason: format!("invalid upload request: {err}"),
                },
            )
            .await;
            let _ = send.finish();
            return;
        }
    };

    if !state.read().await.has_channel(req.channel_id) {
        let _ = write_cbor_frame(
            &mut send,
            &MediaUploadResponse::Err {
                reason: format!("unknown channel_id {}", req.channel_id),
            },
        )
        .await;
        let _ = send.finish();
        let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
        return;
    }

    if let Err(err) = store
        .check_media_quota_for_sha(req.byte_len, req.content_sha256)
        .await
    {
        let _ = write_cbor_frame(
            &mut send,
            &MediaUploadResponse::Err {
                reason: err.to_string(),
            },
        )
        .await;
        let _ = send.finish();
        let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
        return;
    }

    let (chunk_tx, chunk_rx) = mpsc::channel::<Vec<u8>>(4);
    let store_clone = store.clone();
    let filename = req.filename;
    let mime_type = req.mime_type;
    let channel_id = req.channel_id;
    let expected_len = req.byte_len;
    let expected_sha = req.content_sha256;

    let store_task = tokio::spawn(async move {
        store_clone
            .store_media_stream(
                channel_id,
                pubkey,
                filename,
                mime_type,
                expected_len,
                expected_sha,
                chunk_rx,
            )
            .await
    });

    let mut remaining = expected_len;
    let mut stream_err: Option<String> = None;

    while remaining > 0 {
        let to_read = usize::try_from(remaining.min(MEDIA_CHUNK_PLAINTEXT_LEN as u64))
            .unwrap_or(MEDIA_CHUNK_PLAINTEXT_LEN);
        match read_exact_chunk(&mut recv, to_read).await {
            Ok(Some(chunk)) => {
                remaining -= chunk.len() as u64;
                if chunk_tx.send(chunk).await.is_err() {
                    break;
                }
            }
            Ok(None) => {
                stream_err = Some("upload stream truncated before declared byte_len".into());
                break;
            }
            Err(err) => {
                stream_err = Some(format!("upload stream read error: {err}"));
                break;
            }
        }
    }

    if stream_err.is_none() {
        let mut extra = [0u8; 1];
        match recv.read(&mut extra).await {
            Ok(Some(_)) => {
                stream_err = Some("upload stream contained trailing bytes past byte_len".into());
            }
            Ok(None) => {}
            Err(err) => {
                stream_err = Some(format!("upload stream trailing read error: {err}"));
            }
        }
    }

    drop(chunk_tx);
    let store_result = store_task
        .await
        .map_err(|e| ServerError::Store(format!("media store task failed: {e}")))
        .and_then(|res| res);

    let reply = if let Some(reason) = stream_err {
        MediaUploadResponse::Err { reason }
    } else {
        match store_result {
            Ok(meta) => MediaUploadResponse::Ok(meta),
            Err(err) => MediaUploadResponse::Err {
                reason: err.to_string(),
            },
        }
    };

    let _ = write_cbor_frame(&mut send, &reply).await;
    let _ = send.finish();
    let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
}

async fn handle_media_download_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    store: ServerStore,
) {
    let req = match read_cbor_frame::<MediaDownloadRequest>(&mut recv).await {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(err) => {
            let _ = write_cbor_frame(
                &mut send,
                &MediaDownloadResponse::Err {
                    reason: format!("invalid download request: {err}"),
                },
            )
            .await;
            let _ = send.finish();
            return;
        }
    };

    let (meta, content_sha256, mut chunk_rx) = match store.open_media_download(req.media_id).await {
        Ok(opened) => opened,
        Err(err) => {
            let _ = write_cbor_frame(
                &mut send,
                &MediaDownloadResponse::Err {
                    reason: err.to_string(),
                },
            )
            .await;
            let _ = send.finish();
            let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
            return;
        }
    };

    if write_cbor_frame(
        &mut send,
        &MediaDownloadResponse::Ok {
            meta,
            content_sha256,
        },
    )
    .await
    .is_err()
    {
        return;
    }

    while let Some(chunk_res) = chunk_rx.recv().await {
        match chunk_res {
            Ok(chunk) => {
                if send.write_all(&chunk).await.is_err() {
                    return;
                }
            }
            Err(err) => {
                warn!(error = %err, "aborting media download stream due to decrypt/read error");
                let _ = send.reset(1u32.into());
                return;
            }
        }
    }

    let _ = send.finish();
    let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
}

async fn handle_media_upload_chunked_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    pubkey: PublicKeyBytes,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
) {
    let req = match read_cbor_frame::<ChunkedUploadInit>(&mut recv).await {
        Ok(Some(r)) => r,
        Ok(None) => return,
        Err(err) => {
            let _ = write_cbor_frame(
                &mut send,
                &ChunkedUploadInitResponse::Err {
                    reason: format!("invalid chunked upload init: {err}"),
                },
            )
            .await;
            let _ = send.finish();
            return;
        }
    };

    if !state.read().await.has_channel(req.channel_id) {
        let _ = write_cbor_frame(
            &mut send,
            &ChunkedUploadInitResponse::Err {
                reason: format!("unknown channel_id {}", req.channel_id),
            },
        )
        .await;
        let _ = send.finish();
        let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
        return;
    }

    let init_resp = match store.init_chunked_upload(pubkey, req).await {
        Ok(resp) => resp,
        Err(err) => ChunkedUploadInitResponse::Err {
            reason: err.to_string(),
        },
    };

    if write_cbor_frame(&mut send, &init_resp).await.is_err() {
        if let ChunkedUploadInitResponse::Ready { upload_id, .. } = init_resp {
            store.release_chunked_upload(upload_id, false).await;
        }
        return;
    }

    let (upload_id, chunk_size) = match init_resp {
        ChunkedUploadInitResponse::Ready {
            upload_id,
            chunk_size,
            ..
        } => (upload_id, chunk_size),
        ChunkedUploadInitResponse::Deduplicated(_) | ChunkedUploadInitResponse::Err { .. } => {
            let _ = send.finish();
            let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
            return;
        }
    };

    let mut finished = false;
    let mut discard_on_exit = false;

    loop {
        let header = match read_cbor_frame::<ChunkUploadHeader>(&mut recv).await {
            Ok(Some(h)) => h,
            Ok(None) | Err(_) => break,
        };
        if header.len == 0 || header.len > chunk_size {
            let _ = write_cbor_frame(
                &mut send,
                &ChunkUploadAck::Err {
                    reason: format!("invalid chunk length {} (max {chunk_size})", header.len),
                },
            )
            .await;
            discard_on_exit = true;
            break;
        }
        let payload = match read_exact_chunk(&mut recv, header.len as usize).await {
            Ok(Some(buf)) => buf,
            Ok(None) | Err(_) => break,
        };
        let ack = match store
            .append_upload_chunk(
                upload_id.clone(),
                header.offset,
                header.chunk_sha256,
                payload,
            )
            .await
        {
            Ok(ack) => ack,
            Err(err) => ChunkUploadAck::Err {
                reason: err.to_string(),
            },
        };
        let done = matches!(
            ack,
            ChunkUploadAck::Complete(_) | ChunkUploadAck::Err { .. }
        );
        if matches!(ack, ChunkUploadAck::Complete(_)) {
            finished = true;
        } else if matches!(ack, ChunkUploadAck::Err { .. }) {
            discard_on_exit = true;
        }
        if write_cbor_frame(&mut send, &ack).await.is_err() || done {
            break;
        }
    }

    if !finished {
        store
            .release_chunked_upload(upload_id, discard_on_exit)
            .await;
    }
    let _ = send.finish();
    let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
}

async fn handle_media_download_chunked_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    store: ServerStore,
) {
    let mut cached: Option<(String, OpenedMediaBlob)> = None;

    while let Ok(Some(req)) = read_cbor_frame::<ChunkedDownloadRequest>(&mut recv).await {
        let blob_ref = match &cached {
            Some((id, blob)) if id == &req.media_id => Ok(blob),
            _ => match store.open_media_blob(req.media_id.clone()).await {
                Ok(opened) => {
                    cached = Some((req.media_id.clone(), opened));
                    Ok(&cached.as_ref().expect("just inserted").1)
                }
                Err(err) => Err(err),
            },
        };

        let blob = match blob_ref {
            Ok(b) => b,
            Err(err) => {
                if write_cbor_frame(
                    &mut send,
                    &ChunkedDownloadResponse::Err {
                        reason: err.to_string(),
                    },
                )
                .await
                .is_err()
                {
                    return;
                }
                continue;
            }
        };

        let (length, chunk_size, mut rx) =
            match blob.stream_range(req.offset, req.max_len, req.chunk_size) {
                Ok(v) => v,
                Err(err) => {
                    if write_cbor_frame(
                        &mut send,
                        &ChunkedDownloadResponse::Err {
                            reason: err.to_string(),
                        },
                    )
                    .await
                    .is_err()
                    {
                        return;
                    }
                    continue;
                }
            };

        if write_cbor_frame(
            &mut send,
            &ChunkedDownloadResponse::Ok {
                meta: blob.meta.clone(),
                content_sha256: blob.content_sha256,
                offset: req.offset,
                length,
                chunk_size,
            },
        )
        .await
        .is_err()
        {
            return;
        }

        while let Some(chunk_res) = rx.recv().await {
            match chunk_res {
                Ok((header, bytes)) => {
                    if write_cbor_frame(&mut send, &header).await.is_err()
                        || send.write_all(&bytes).await.is_err()
                    {
                        return;
                    }
                }
                Err(err) => {
                    warn!(error = %err, "aborting chunked download stream due to decrypt/read error");
                    let _ = send.reset(1u32.into());
                    return;
                }
            }
        }
    }

    let _ = send.finish();
    let _ = tokio::time::timeout(Duration::from_secs(2), send.stopped()).await;
}

async fn read_exact_chunk(
    recv: &mut quinn::RecvStream,
    target_len: usize,
) -> Result<Option<Vec<u8>>, quinn::ReadError> {
    let mut buf = vec![0u8; target_len];
    let mut filled = 0;
    while filled < target_len {
        match recv.read(&mut buf[filled..]).await? {
            Some(n) => filled += n,
            None => return Ok(None),
        }
    }
    Ok(Some(buf))
}
