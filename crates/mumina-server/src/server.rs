//! QUIC SFU server listener, device challenge-response auth, and control/voice forwarding.

use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use mumina_crypto::{cert_fingerprint_sha256, format_cert_fingerprint, verify_auth_challenge};
use mumina_net::{
    bind_server_endpoint, build_server_config, quinn, read_cbor_frame, read_stream_kind,
    recv_voice_datagram, write_cbor_frame,
};
use mumina_protocol::{
    AuthErrorCode, ControlMessage, PROTOCOL_VERSION, PublicKeyBytes, ServerCapabilities, SessionId,
    StreamKind,
};
use rand::RngCore;
use rand::rngs::OsRng;
use tokio::sync::{RwLock, mpsc, watch};
use tracing::{debug, info, warn};

use crate::accounts::{Accounts, Change};
use crate::bot_panels::{BotPanelHub, PanelPeer, handle_bot_panel_stream};
use crate::config::{ServerConfig, ServerError};
use crate::files::handle_files_stream;
use crate::games::{Games, StreamPeer, open_games, serve_game_stream};
use crate::state::ServerState;
use crate::store::ServerStore;
use crate::store::accounts::{AuthFailure, Login};
use crate::store::thumbnails::handle_thumbnail_stream;
use crate::watch_party::{Batch, WatchPartyHub};

/// Running QUIC SFU server handle.
pub struct MuminaServer {
    party_changes: mpsc::Receiver<Batch>,
    config: ServerConfig,
    endpoint: quinn::Endpoint,
    cert_fingerprint_sha256: [u8; 32],
    cert_fingerprint_display: String,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
    parties: Arc<WatchPartyHub>,
    panels: BotPanelHub,
    games: Arc<Games>,
    accounts: Arc<Accounts>,
}

/// What every connection needs.
#[derive(Clone)]
struct Shared {
    config: Arc<ServerConfig>,
    cert_sha256: [u8; 32],
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
    parties: Arc<WatchPartyHub>,
    panels: BotPanelHub,
    games: Arc<Games>,
    accounts: Arc<Accounts>,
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
        let store = ServerStore::open_with_v8_admins(
            &config.data_dir,
            config.max_upload_bytes,
            config.max_media_storage_bytes,
            &config.admin_pubkeys,
        )?;
        let games = Arc::new(open_games(&store, config.games)?);
        let initial_channels = store.load_channels_sync()?;
        let (accounts, has_admin) = store.account_overview_sync()?;
        if accounts == 0 {
            info!(
                "nobody has an account yet: use the invite `mumina-server init` printed, or make \
                 one with `mumina-server invite create --role admin`"
            );
        } else if !has_admin {
            warn!(
                "no account is an admin, so everyone may manage channels: make somebody one with \
                 `mumina-server account set-role <username> admin`"
            );
        }
        let state = Arc::new(RwLock::new(ServerState::new(
            config.max_users,
            has_admin,
            initial_channels,
        )));
        let (parties, party_changes) = WatchPartyHub::new();
        let accounts = Arc::new(Accounts::new(
            &config,
            store.clone(),
            Arc::clone(&state),
            Arc::clone(&parties),
            Arc::clone(&games),
        ));

        Ok(Self {
            config,
            endpoint,
            cert_fingerprint_sha256,
            cert_fingerprint_display,
            state,
            store,
            parties,
            party_changes,
            panels: BotPanelHub::default(),
            games,
            accounts,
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

        let shared = Shared {
            config: Arc::new(self.config),
            cert_sha256: self.cert_fingerprint_sha256,
            state: Arc::clone(&self.state),
            store: self.store,
            parties: Arc::clone(&self.parties),
            panels: self.panels,
            games: Arc::clone(&self.games),
            accounts: Arc::clone(&self.accounts),
        };
        let party_delivery = tokio::spawn(crate::watch_party::deliver(self.party_changes));
        let party_ticker = tokio::spawn(self.parties.tick(Arc::clone(&self.state)));
        let game_tickers = self.games.spawn_tickers();
        let account_ticker = tokio::spawn(self.accounts.follow_external_changes());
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
                    let shared = shared.clone();
                    tokio::spawn(async move {
                        if let Err(err) = handle_connection(incoming, shared).await
                        {
                            debug!(error = %err, "client connection ended");
                        }
                    });
                }
            }
        }

        party_ticker.abort();
        party_delivery.abort();
        account_ticker.abort();
        for ticker in game_tickers {
            ticker.abort();
        }
        self.endpoint.close(0u32.into(), b"server shutdown");
        self.endpoint.wait_idle().await;
        Ok(())
    }
}

async fn handle_connection(incoming: quinn::Incoming, shared: Shared) -> Result<(), ServerError> {
    let conn = incoming.await.map_err(mumina_net::NetError::from)?;

    let (mut ctrl_send, mut ctrl_recv) =
        conn.accept_bi().await.map_err(mumina_net::NetError::from)?;
    let kind = read_stream_kind(&mut ctrl_recv).await?;
    if kind != StreamKind::Control {
        return Err(ServerError::InvalidConfig(format!(
            "expected Control stream first, got {kind:?}"
        )));
    }

    let Some((device, login)) =
        authenticate(&conn, &mut ctrl_send, &mut ctrl_recv, &shared).await?
    else {
        return Ok(());
    };

    let (control_tx, control_rx) = mpsc::channel::<ControlMessage>(64);
    let registered = {
        let mut roster = shared.state.write().await;
        roster
            .register_session(&login, device, conn.clone(), control_tx.clone())
            .map(|reg| (reg, shared.parties.snapshot()))
    };
    let Some((reg, active_watch_parties)) = registered else {
        let full = AuthFailure::refused(AuthErrorCode::ServerFull);
        return reject_auth(&conn, &mut ctrl_send, full).await;
    };
    let session_id = reg.peer.session_id;
    let account_id = reg.peer.account_id;
    info!(
        session_id,
        username = %reg.peer.username,
        is_bot = reg.peer.is_bot,
        remote = %conn.remote_address(),
        "Peer authenticated"
    );

    let auth_ok = ControlMessage::AuthOk {
        session_id,
        account_id,
        username: reg.peer.username.clone(),
        display_name: reg.peer.display_name.clone(),
        role: login.account.role,
        channels: reg.channels,
        peers: reg.all_peers,
        active_screen_shares: reg.active_screen_shares,
        active_watch_parties,
        capabilities: ServerCapabilities {
            member_invites: shared.config.allow_member_invites,
            ..shared.games.offered()
        },
    };
    if let Err(err) = write_cbor_frame(&mut ctrl_send, &auth_ok).await {
        end_session(session_id, &shared).await;
        return Err(err.into());
    }
    // Only after the last early return: `disconnected` below must always follow.
    shared
        .games
        .connected(
            session_id,
            account_id,
            reg.peer.display_name.clone(),
            reg.peer.channel_id,
            reg.peer.is_bot,
        )
        .await;
    // An account change may have reached the roster since. The others must not get older news.
    let peer = {
        let state = shared.state.read().await;
        state.sessions.get(&session_id).map(|s| s.peer.clone())
    };
    let joined = ControlMessage::PeerJoined(peer.unwrap_or(reg.peer));
    broadcast_control(&reg.existing_txs, joined).await;

    let writer_task = tokio::spawn(write_control(ctrl_send, control_rx));
    let stream_accept_task = tokio::spawn(accept_streams(conn.clone(), session_id, shared.clone()));
    let uni_accept_task = tokio::spawn(accept_uni_streams(
        conn.clone(),
        session_id,
        Arc::clone(&shared.state),
    ));
    let dgram_task = tokio::spawn(forward_voice(
        conn.clone(),
        session_id,
        Arc::clone(&shared.state),
    ));

    // The account may have changed since it was looked up, even have been disabled.
    let change = if login.enrolled_now {
        Change::Enrolled(account_id)
    } else {
        Change::Presence(account_id)
    };
    shared.accounts.refresh(change).await;

    while let Ok(Some(msg)) = read_cbor_frame::<ControlMessage>(&mut ctrl_recv).await {
        if !control::handle_control_message(msg, session_id, &shared, &control_tx).await {
            break;
        }
    }

    stream_accept_task.abort();
    uni_accept_task.abort();
    dgram_task.abort();
    writer_task.abort();

    end_session(session_id, &shared).await;
    shared.games.disconnected(session_id, account_id).await;
    conn.close(0u32.into(), b"session ended");
    info!(session_id, "Peer disconnected");
    shared.accounts.disconnected(account_id, device).await;
    Ok(())
}

/// Challenge the client and find out which account its device belongs to. `None` when it was
/// refused, and told so.
async fn authenticate(
    conn: &quinn::Connection,
    ctrl_send: &mut quinn::SendStream,
    ctrl_recv: &mut quinn::RecvStream,
    shared: &Shared,
) -> Result<Option<(PublicKeyBytes, Login)>, ServerError> {
    let mut nonce = [0u8; 32];
    OsRng.fill_bytes(&mut nonce);
    let hello = ControlMessage::ServerHello {
        protocol_version: PROTOCOL_VERSION,
        server_name: shared.config.server_name.clone(),
        nonce,
        max_upload_bytes: shared.config.max_upload_bytes,
    };
    write_cbor_frame(ctrl_send, &hello).await?;

    let Some(auth_msg) = read_cbor_frame::<ControlMessage>(ctrl_recv).await? else {
        return Ok(None);
    };
    let other = |reason| AuthFailure::Refused {
        code: AuthErrorCode::Other,
        reason,
    };
    let ControlMessage::ClientAuth {
        device_pubkey,
        signature,
        credential,
    } = auth_msg
    else {
        reject_auth(conn, ctrl_send, other("expected ClientAuth frame")).await?;
        return Ok(None);
    };
    if verify_auth_challenge(&device_pubkey, &nonce, &shared.cert_sha256, &signature).is_err() {
        let failure = other("invalid Ed25519 challenge signature");
        reject_auth(conn, ctrl_send, failure).await?;
        return Ok(None);
    }
    let address = conn.remote_address().ip();
    match shared
        .accounts
        .authenticate(device_pubkey, credential, address)
        .await
    {
        Ok(login) => Ok(Some((device_pubkey, login))),
        Err(failure) => {
            reject_auth(conn, ctrl_send, failure).await?;
            Ok(None)
        }
    }
}

async fn write_control(mut send: quinn::SendStream, mut messages: mpsc::Receiver<ControlMessage>) {
    while let Some(msg) = messages.recv().await {
        if write_cbor_frame(&mut send, &msg).await.is_err() {
            break;
        }
    }
    let _ = send.finish();
}

async fn accept_streams(conn: quinn::Connection, session_id: SessionId, shared: Shared) {
    while let Ok((send, mut recv)) = conn.accept_bi().await {
        let shared = shared.clone();
        tokio::spawn(async move {
            if let Ok(kind) = read_stream_kind(&mut recv).await {
                serve_stream(kind, send, recv, session_id, shared).await;
            }
        });
    }
}

async fn serve_stream(
    kind: StreamKind,
    send: quinn::SendStream,
    recv: quinn::RecvStream,
    session_id: SessionId,
    shared: Shared,
) {
    let Shared {
        state,
        store,
        panels,
        games,
        ..
    } = shared;
    // As it is now: the name and role may have changed since the session began.
    let session = {
        let state = state.read().await;
        state.sessions.get(&session_id).map(|s| s.peer.clone())
    };
    let Some(peer) = session else {
        return;
    };
    let account_id = peer.account_id;
    match kind {
        StreamKind::Chat => {
            handle_chat_stream(send, recv, session_id, account_id, state, store).await;
        }
        StreamKind::MediaThumbnail => {
            handle_thumbnail_stream(send, recv, store).await;
        }
        StreamKind::MediaUploadChunked => {
            handle_media_upload_chunked_stream(send, recv, account_id, state, store).await;
        }
        StreamKind::MediaDownloadChunked => {
            handle_media_download_chunked_stream(send, recv, store).await;
        }
        StreamKind::Files => {
            handle_files_stream(send, recv, session_id, account_id, state, store).await;
        }
        StreamKind::DrawGame
        | StreamKind::DrawWordLists
        | StreamKind::Racing
        | StreamKind::TrackLibrary
        | StreamKind::Coop => {
            let peer = StreamPeer {
                session_id,
                account_id,
                display_name: peer.display_name,
                is_admin: peer.is_admin,
                is_bot: peer.is_bot,
            };
            serve_game_stream(&games, kind, send, recv, peer).await;
        }
        StreamKind::BotPanel => {
            let peer = PanelPeer {
                session_id,
                nickname: peer.display_name,
                is_bot: peer.is_bot,
            };
            handle_bot_panel_stream(send, recv, peer, panels, state).await;
        }
        other => {
            debug!(
                session_id,
                ?other,
                "ignoring unsupported client stream kind"
            );
        }
    }
}

async fn accept_uni_streams(
    conn: quinn::Connection,
    session_id: SessionId,
    state: Arc<RwLock<ServerState>>,
) {
    while let Ok(mut recv) = conn.accept_uni().await {
        let state = Arc::clone(&state);
        tokio::spawn(async move {
            let Ok(kind) = read_stream_kind(&mut recv).await else {
                return;
            };
            if kind == StreamKind::VideoTrack {
                handle_video_track_stream(recv, session_id, state).await;
            } else {
                debug!(
                    session_id,
                    ?kind,
                    "ignoring unsupported client unidirectional stream kind"
                );
            }
        });
    }
}

async fn forward_voice(
    conn: quinn::Connection,
    session_id: SessionId,
    state: Arc<RwLock<ServerState>>,
) {
    while let Ok(dgram) = recv_voice_datagram(&conn).await {
        let forward = {
            let guard = state.read().await;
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
}

/// Take a session off the roster and tell everyone.
async fn end_session(session_id: SessionId, shared: &Shared) {
    let Some(removal) = shared
        .parties
        .membership(&shared.state, |state| state.remove_session(session_id))
        .await
    else {
        return;
    };
    let targets = &removal.control_targets;
    if let Some((session_id, channel_id)) = removal.stopped_share {
        let stopped = ControlMessage::ScreenShareStopped {
            session_id,
            channel_id,
        };
        broadcast_control(targets, stopped).await;
    }
    for info in removal.updated_shares {
        broadcast_control(targets, ControlMessage::ScreenShareUpdated(info)).await;
    }
    broadcast_control(targets, ControlMessage::PeerLeft { session_id }).await;
}

/// Tell a client why its session ends, and close the connection once that has had a moment to
/// arrive.
pub(crate) fn disconnect(
    conn: quinn::Connection,
    control_tx: &mpsc::Sender<ControlMessage>,
    reason: &str,
) {
    let _ = control_tx.try_send(ControlMessage::Kicked {
        reason: reason.to_string(),
    });
    let reason = reason.to_string();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(120)).await;
        conn.close(0u32.into(), reason.as_bytes());
    });
}

async fn reject_auth(
    conn: &quinn::Connection,
    ctrl_send: &mut quinn::SendStream,
    failure: AuthFailure,
) -> Result<(), ServerError> {
    let (code, reason) = match failure {
        AuthFailure::Refused { code, reason } => (code, reason.to_string()),
        AuthFailure::Store(error) => {
            warn!(%error, "could not check a login");
            (
                AuthErrorCode::Other,
                "The server could not check the login.".to_string(),
            )
        }
    };
    write_cbor_frame(ctrl_send, &ControlMessage::AuthErr { reason, code }).await?;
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
