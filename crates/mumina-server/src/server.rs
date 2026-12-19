//! QUIC SFU server listener, Mumble-style challenge-response auth, and control/voice forwarding.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use mumina_crypto::{
    cert_fingerprint_sha256, format_cert_fingerprint, verify_auth_challenge, verify_password,
};
use mumina_net::{
    bind_server_endpoint, build_server_config, quinn, read_cbor_frame, read_stream_kind,
    recv_voice_datagram, write_cbor_frame,
};
use mumina_protocol::{ControlMessage, PROTOCOL_VERSION, PublicKeyBytes, SessionId, StreamKind};
use rand::RngCore;
use rand::rngs::OsRng;
use tokio::sync::{RwLock, mpsc, watch};
use tracing::{debug, info, warn};

use crate::bot_panels::{BotPanelHub, PanelPeer, handle_bot_panel_stream};
use crate::config::{ServerConfig, ServerError};
use crate::coop::Coop;
use crate::draw_game::{deliver, handle_word_lists_stream, spawn_draw_game_ticker};
use crate::files::handle_files_stream;
use crate::state::ServerState;
use crate::store::ServerStore;
use crate::store::thumbnails::handle_thumbnail_stream;
use crate::watch_party::broadcast_parties_ended;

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
        let racing = Arc::new(crate::racing::Lobby::new());
        let race_ticker = tokio::spawn(racing.clone().run());
        let party_ticker = tokio::spawn(crate::watch_party::tick_parties(Arc::clone(&self.state)));
        let draw_game_ticker = spawn_draw_game_ticker(Arc::clone(&self.state));
        let coop = Coop::new(self.store.clone());
        let coop_ticker = coop.spawn_ticker();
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
                    let racing = racing.clone();
                    let coop = Arc::clone(&coop);
                    let cert_fp = self.cert_fingerprint_sha256;
                    tokio::spawn(async move {
                        if let Err(err) =
                            handle_connection(incoming, cfg, cert_fp, state, store, panels, racing, coop).await
                        {
                            debug!(error = %err, "client connection ended");
                        }
                    });
                }
            }
        }

        party_ticker.abort();
        coop_ticker.abort();
        draw_game_ticker.abort();
        race_ticker.abort();
        self.endpoint.close(0u32.into(), b"server shutdown");
        self.endpoint.wait_idle().await;
        Ok(())
    }
}

// One argument per shared server service; a bundle struct would only rename them.
#[allow(clippy::too_many_arguments)]
async fn handle_connection(
    incoming: quinn::Incoming,
    config: Arc<ServerConfig>,
    cert_sha256: [u8; 32],
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
    panels: BotPanelHub,
    racing: Arc<crate::racing::Lobby>,
    coop: Arc<Coop>,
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
        guard.register_session(pubkey, nickname, is_bot, conn.clone(), control_tx.clone())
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
    // Only after the last early return: `disconnect` below must always follow.
    coop.connect(
        session_id,
        peer_pubkey,
        peer_nickname.clone(),
        reg.peer.channel_id,
        is_bot,
    )
    .await;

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
    let stream_coop = Arc::clone(&coop);
    let stream_accept_task = tokio::spawn(async move {
        while let Ok((send, mut recv)) = stream_conn.accept_bi().await {
            let st = Arc::clone(&stream_state);
            let sr = stream_store.clone();
            let nick = peer_nickname.clone();
            let hub = panels.clone();
            let racing = racing.clone();
            let coop = Arc::clone(&stream_coop);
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
                            peer_is_admin,
                            st,
                            sr,
                        )
                        .await;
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
                    StreamKind::Racing => racing.serve(send, recv, session_id, nick).await,
                    StreamKind::Coop => {
                        coop.serve(send, recv, session_id, peer_pubkey, is_bot)
                            .await;
                    }
                    StreamKind::TrackLibrary => {
                        crate::racing::library(send, recv, sr, peer_pubkey).await
                    }
                    StreamKind::BotPanel => {
                        let peer = PanelPeer {
                            session_id,
                            nickname: nick,
                            is_bot,
                        };
                        handle_bot_panel_stream(send, recv, peer, hub, st).await;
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
        if !control::handle_control_message(msg, session_id, &state, &store, &coop, &control_tx)
            .await
        {
            break;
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
    coop.disconnect(session_id, peer_pubkey).await;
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

mod chat;
use chat::handle_chat_stream;

mod control;
mod media_streams;
mod video;
use media_streams::{handle_media_download_chunked_stream, handle_media_upload_chunked_stream};
use video::handle_video_track_stream;
