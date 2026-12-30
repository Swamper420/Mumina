//! QUIC SFU server listener, device challenge-response auth, and control/voice forwarding.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use mumina_crypto::{
    cert_fingerprint_sha256, format_cert_fingerprint, random_bytes, verify_auth_challenge,
};
use mumina_net::{
    STREAM_PRIORITY_BULK, STREAM_PRIORITY_CONTROL, bind_server_endpoint, build_server_config,
    quinn, read_stream_kind, read_voice_bind,
};
use mumina_protocol::{
    AuthErrorCode, ControlMessage, PROTOCOL_VERSION, PublicKeyBytes, SessionId, StreamKind,
    VOICE_BIND_ERR, VOICE_BIND_OK,
};
use tokio::sync::{RwLock, mpsc, watch};
use tracing::{debug, info, warn};

use crate::accounts::{Accounts, Change};
use crate::bot_panels::{BotPanelHub, PanelPeer, handle_bot_panel_stream};
use crate::config::{ServerConfig, ServerError};
use crate::files::handle_files_stream;
use crate::games::{Games, StreamPeer, open_games, serve_game_stream};
use crate::owner::settings::LiveConfig;
use crate::owner::{Owner, Stopped, handle_admin_stream};
use crate::state::ServerState;
use crate::store::ServerStore;
use crate::store::accounts::{AuthFailure, Login};
use crate::store::thumbnails::handle_thumbnail_stream;
use crate::transport::{PeerConn, PeerRecv, PeerSend};
use crate::voice_router::VoiceRouter;
use crate::watch_party::{Batch, WatchPartyHub};

/// Running QUIC SFU server handle.
pub struct MuminaServer {
    party_changes: mpsc::Receiver<Batch>,
    config: Arc<LiveConfig>,
    endpoint: quinn::Endpoint,
    cert_fingerprint_sha256: [u8; 32],
    cert_fingerprint_display: String,
    state: Arc<RwLock<ServerState>>,
    store: ServerStore,
    parties: Arc<WatchPartyHub>,
    panels: BotPanelHub,
    games: Arc<Games>,
    accounts: Arc<Accounts>,
    owner: Arc<Owner>,
}

/// What every connection needs.
#[derive(Clone)]
pub(crate) struct Shared {
    pub(crate) config: Arc<LiveConfig>,
    pub(crate) cert_sha256: [u8; 32],
    pub(crate) state: Arc<RwLock<ServerState>>,
    pub(crate) voice_router: Arc<VoiceRouter>,
    pub(crate) store: ServerStore,
    pub(crate) parties: Arc<WatchPartyHub>,
    pub(crate) panels: BotPanelHub,
    pub(crate) games: Arc<Games>,
    pub(crate) accounts: Arc<Accounts>,
    pub(crate) owner: Arc<Owner>,
    pub(crate) probes: Arc<ProbeSlots>,
}

impl MuminaServer {
    /// Bind a QUIC server endpoint on `config.listen_addr` using the supplied DER cert & key.
    pub fn bind(
        config: ServerConfig,
        cert_der: Vec<u8>,
        key_pkcs8_der: Vec<u8>,
    ) -> Result<Self, ServerError> {
        Self::bind_with_file(config, None, cert_der, key_pkcs8_der)
    }

    /// Like [`Self::bind`]. SuperUsers can change the settings when `config_path`, the file
    /// `config` was read from, is known.
    pub fn bind_with_file(
        config: ServerConfig,
        config_path: Option<PathBuf>,
        cert_der: Vec<u8>,
        key_pkcs8_der: Vec<u8>,
    ) -> Result<Self, ServerError> {
        config.validate()?;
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
        store.set_limits_sync(
            (config.max_upload_bytes, config.max_media_storage_bytes),
            &config.memory,
        )?;
        let games = Arc::new(open_games(&store, config.games)?);
        let initial_channels = store.load_channels_sync()?;
        let (accounts, has_admin, has_superuser) = store.account_overview_sync()?;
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
        } else if !has_superuser {
            info!(
                "no account is a SuperUser, so the server can only be managed from here: make \
                 yourself one with `mumina-server account set-superuser <username>`"
            );
        }
        let mut state = ServerState::new(config.max_users, has_admin, initial_channels);
        state.max_share_kbps = config.max_screen_share_bitrate_kbps;
        let state = Arc::new(RwLock::new(state));
        let (parties, party_changes) = WatchPartyHub::new();
        let config = Arc::new(LiveConfig::new(config, config_path));
        let accounts = Arc::new(Accounts::new(
            Arc::clone(&config),
            store.clone(),
            Arc::clone(&state),
            Arc::clone(&parties),
            Arc::clone(&games),
        ));
        let owner = Arc::new(Owner::new(
            Arc::clone(&config),
            Arc::clone(&state),
            store.clone(),
            Arc::clone(&accounts),
            Arc::clone(&parties),
            cert_fingerprint_display.clone(),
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
            owner,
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

    /// Accept incoming QUIC connections until `shutdown_rx` signals `true`, or a SuperUser restarts
    /// the server.
    pub async fn run(self, shutdown_rx: watch::Receiver<bool>) -> Result<(), ServerError> {
        self.run_until_stopped(shutdown_rx).await.map(|_| ())
    }

    /// Like [`Self::run`], and says why it stopped.
    pub async fn run_until_stopped(
        self,
        mut shutdown_rx: watch::Receiver<bool>,
    ) -> Result<Stopped, ServerError> {
        let local = self.endpoint.local_addr()?;
        info!(
            server_name = %self.config.get().server_name,
            listen_addr = %local,
            fingerprint = %self.cert_fingerprint_display,
            "Mumina QUIC SFU server listening"
        );

        let voice_router = self.state.read().await.voice_router();
        let shared = Shared {
            config: self.config,
            cert_sha256: self.cert_fingerprint_sha256,
            state: Arc::clone(&self.state),
            voice_router,
            store: self.store,
            parties: Arc::clone(&self.parties),
            panels: self.panels,
            games: Arc::clone(&self.games),
            accounts: Arc::clone(&self.accounts),
            owner: Arc::clone(&self.owner),
            probes: Arc::default(),
        };
        let party_delivery = tokio::spawn(crate::watch_party::deliver(self.party_changes));
        let party_ticker = tokio::spawn(self.parties.tick(Arc::clone(&self.state)));
        let game_tickers = self.games.spawn_tickers();
        let account_ticker = tokio::spawn(self.accounts.follow_external_changes());
        let chores = tokio::spawn(Arc::clone(&self.owner).do_chores());
        let mut restart_rx = self.owner.restart_wanted();

        #[cfg(feature = "web")]
        let (stop_web, web_stopped) = watch::channel(false);
        #[cfg(feature = "web")]
        let web_task = if shared.config.get().web.enabled {
            match crate::web::WebGateway::bind(shared.clone()).await {
                Ok(gateway) => Some(tokio::spawn(gateway.run(web_stopped))),
                // Switching it on from a client must not be able to keep the server from starting.
                Err(error) => {
                    tracing::error!(%error, "the web client could not be started");
                    None
                }
            }
        } else {
            None
        };
        #[cfg(not(feature = "web"))]
        if shared.config.get().web.enabled {
            warn!(
                "[web].enabled is true in config, but this mumina-server binary was built without \
                 `--features web`"
            );
        }

        let stopped = loop {
            if *shutdown_rx.borrow() {
                break Stopped::Shutdown;
            }

            tokio::select! {
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break Stopped::Shutdown;
                    }
                }
                _ = restart_rx.wait_for(|wanted| *wanted) => break Stopped::Restart,
                incoming_opt = self.endpoint.accept() => {
                    let Some(incoming) = incoming_opt else {
                        break Stopped::Shutdown;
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
        };

        #[cfg(feature = "web")]
        {
            stop_web.send_replace(true);
            if let Some(task) = web_task {
                let _ = tokio::time::timeout(CLOSE_TIMEOUT, task).await;
            }
        }
        chores.abort();
        self.owner.save_usage().await;
        party_ticker.abort();
        party_delivery.abort();
        account_ticker.abort();
        for ticker in game_tickers {
            ticker.abort();
        }
        self.endpoint.close(0u32.into(), b"server shutdown");
        // A client that vanished must not hold up a restart.
        let _ = tokio::time::timeout(CLOSE_TIMEOUT, self.endpoint.wait_idle()).await;
        Ok(stopped)
    }
}

/// How long to wait for clients to notice that the server stops.
const CLOSE_TIMEOUT: Duration = Duration::from_secs(3);

/// Deadline for an unauthenticated connection to open its initial stream and complete
/// `ClientAuth`, even if the peer sends transport keepalives.
pub(crate) const AUTH_HANDSHAKE_TIMEOUT: Duration = Duration::from_secs(10);

/// Deadline for a dedicated audio-only QUIC connection to complete `StreamKind::VoiceBind`.
const VOICE_BIND_TIMEOUT: Duration = Duration::from_secs(2);

async fn handle_connection(incoming: quinn::Incoming, shared: Shared) -> Result<(), ServerError> {
    let Ok(incoming_res) = tokio::time::timeout(AUTH_HANDSHAKE_TIMEOUT, incoming).await else {
        return Ok(());
    };
    let conn = incoming_res.map_err(mumina_net::NetError::from)?;

    let open_first = async {
        let (send, mut recv) = conn.accept_bi().await.map_err(mumina_net::NetError::from)?;
        let kind = read_stream_kind(&mut recv).await?;
        Ok::<_, ServerError>((send, recv, kind))
    };
    let Ok(first_res) = tokio::time::timeout(AUTH_HANDSHAKE_TIMEOUT, open_first).await else {
        conn.close(0u32.into(), b"handshake timed out");
        return Ok(());
    };
    let (first_send, first_recv, kind) = first_res?;
    match kind {
        StreamKind::Control => {}
        StreamKind::VoiceBind => {
            return handle_voice_bind_connection(conn, first_send, first_recv, shared).await;
        }
        other => {
            conn.close(0u32.into(), b"expected Control or VoiceBind stream first");
            return Err(ServerError::InvalidConfig(format!(
                "expected Control or VoiceBind stream first, got {other:?}"
            )));
        }
    }

    let _ = first_send.set_priority(STREAM_PRIORITY_CONTROL);
    let peer_conn = PeerConn::Quic(conn.clone());
    let mut ctrl_send = PeerSend::Quic(first_send);
    let mut ctrl_recv = PeerRecv::Quic(first_recv);

    let Some(active) =
        authenticate_and_register(&peer_conn, &mut ctrl_send, &mut ctrl_recv, &shared).await?
    else {
        return Ok(());
    };
    let session_id = active.session_id;
    let account_id = active.account_id;
    let device = active.device;
    let control_tx = active.control_tx;

    let writer_task = tokio::spawn(write_control(
        ctrl_send,
        active.control_rx,
        peer_conn.clone(),
    ));
    let stream_accept_task = tokio::spawn(accept_streams(conn.clone(), session_id, shared.clone()));
    let uni_accept_task = tokio::spawn(accept_uni_streams(
        conn.clone(),
        session_id,
        Arc::clone(&shared.state),
    ));
    let dgram_task = tokio::spawn(forward_voice(
        conn.clone(),
        session_id,
        Arc::clone(&shared.voice_router),
    ));

    run_control_loop(ctrl_recv, session_id, &shared, &control_tx).await;

    stream_accept_task.abort();
    uni_accept_task.abort();
    dgram_task.abort();
    writer_task.abort();

    finish_session(session_id, account_id, device, &peer_conn, &shared).await;
    Ok(())
}

/// Handle a dedicated audio-only QUIC connection (`StreamKind::VoiceBind`) on the same UDP port.
async fn handle_voice_bind_connection(
    conn: quinn::Connection,
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    shared: Shared,
) -> Result<(), ServerError> {
    let Ok(bind_res) = tokio::time::timeout(VOICE_BIND_TIMEOUT, read_voice_bind(&mut recv)).await
    else {
        conn.close(0u32.into(), b"voice bind timed out");
        return Ok(());
    };
    let (session_id, token) = bind_res?;
    let bound = shared
        .state
        .write()
        .await
        .bind_voice_connection(session_id, token, conn.clone());
    let reply = if bound { VOICE_BIND_OK } else { VOICE_BIND_ERR };
    let _ = tokio::time::timeout(VOICE_BIND_TIMEOUT, send.write_all(&[reply])).await;
    let _ = send.finish();
    if !bound {
        debug!(session_id, "rejected invalid VoiceBind token");
        conn.close(0u32.into(), b"invalid voice bind token");
        return Ok(());
    }
    debug!(
        session_id,
        remote = %conn.remote_address(),
        "bound dedicated audio-only QUIC connection"
    );
    forward_voice(conn.clone(), session_id, Arc::clone(&shared.voice_router)).await;
    shared
        .state
        .write()
        .await
        .unbind_voice_connection(session_id, &conn);
    Ok(())
}

/// Registered session handles returned by [`authenticate_and_register`].
pub(crate) struct RegisteredPeer {
    pub(crate) session_id: SessionId,
    pub(crate) account_id: mumina_protocol::AccountId,
    pub(crate) device: PublicKeyBytes,
    pub(crate) control_tx: mpsc::Sender<ControlMessage>,
    pub(crate) control_rx: mpsc::Receiver<ControlMessage>,
}

/// Authenticate a peer on its initial `Control` stream, register it in `ServerState`,
/// send `AuthOk`, and announce `PeerJoined`. Returns `None` if authentication was refused.
pub(crate) async fn authenticate_and_register(
    conn: &PeerConn,
    ctrl_send: &mut PeerSend,
    ctrl_recv: &mut PeerRecv,
    shared: &Shared,
) -> Result<Option<RegisteredPeer>, ServerError> {
    let Some((device, login)) = authenticate(conn, ctrl_send, ctrl_recv, shared).await? else {
        return Ok(None);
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
        reject_auth(conn, ctrl_send, full).await?;
        return Ok(None);
    };
    let session_id = reg.peer.session_id;
    let account_id = reg.peer.account_id;
    info!(
        session_id,
        username = %reg.peer.username,
        is_bot = reg.peer.is_bot,
        remote = %conn.remote_addr_display(),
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
        capabilities: shared.accounts.capabilities(reg.has_admin),
        voice_token: reg.voice_token,
    };
    if let Err(err) = ctrl_send.write_cbor_frame(&auth_ok).await {
        end_session(session_id, shared).await;
        return Err(ServerError::Store(err));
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

    // The account may have changed since it was looked up, even have been disabled.
    let change = if login.enrolled_now {
        Change::Enrolled(account_id)
    } else {
        Change::Presence(account_id)
    };
    shared.accounts.refresh(change).await;

    Ok(Some(RegisteredPeer {
        session_id,
        account_id,
        device,
        control_tx,
        control_rx,
    }))
}

pub(crate) async fn run_control_loop(
    mut ctrl_recv: PeerRecv,
    session_id: SessionId,
    shared: &Shared,
    control_tx: &mpsc::Sender<ControlMessage>,
) {
    while let Ok(Some(msg)) = ctrl_recv.read_cbor_frame::<ControlMessage>().await {
        if !control::handle_control_message(msg, session_id, shared, control_tx).await {
            break;
        }
    }
}

pub(crate) async fn finish_session(
    session_id: SessionId,
    account_id: mumina_protocol::AccountId,
    device: PublicKeyBytes,
    conn: &PeerConn,
    shared: &Shared,
) {
    end_session(session_id, shared).await;
    shared.games.disconnected(session_id, account_id).await;
    conn.close(b"session ended");
    info!(session_id, "Peer disconnected");
    shared.accounts.disconnected(account_id, device).await;
}

/// Challenge the client and find out which account its device belongs to. `None` when it was
/// refused, and told so.
async fn authenticate(
    conn: &PeerConn,
    ctrl_send: &mut PeerSend,
    ctrl_recv: &mut PeerRecv,
    shared: &Shared,
) -> Result<Option<(PublicKeyBytes, Login)>, ServerError> {
    let nonce = random_bytes();
    let config = shared.config.get();
    let hello = ControlMessage::ServerHello {
        protocol_version: PROTOCOL_VERSION,
        server_name: config.server_name.clone(),
        nonce,
        max_upload_bytes: config.max_upload_bytes,
    };
    let exchange = async {
        ctrl_send
            .write_cbor_frame(&hello)
            .await
            .map_err(ServerError::Store)?;
        ctrl_recv
            .read_cbor_frame::<ControlMessage>()
            .await
            .map_err(|e| ServerError::Store(e.to_string()))
    };
    let Ok(auth_res) = tokio::time::timeout(AUTH_HANDSHAKE_TIMEOUT, exchange).await else {
        conn.close(b"authentication timed out");
        return Ok(None);
    };
    let Some(auth_msg) = auth_res? else {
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
    let address = conn.remote_ip();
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

pub(crate) async fn write_control(
    mut send: PeerSend,
    mut messages: mpsc::Receiver<ControlMessage>,
    conn: PeerConn,
) {
    while let Some(msg) = messages.recv().await {
        if send.write_frame_or_stall(&msg).await.is_err() {
            conn.close(b"control write failed, reconnect to resync");
            return;
        }
    }
    send.finish().await;
}

async fn accept_streams(conn: quinn::Connection, session_id: SessionId, shared: Shared) {
    while let Ok((send, mut recv)) = conn.accept_bi().await {
        let shared = shared.clone();
        tokio::spawn(async move {
            if let Ok(kind) = read_stream_kind(&mut recv).await {
                serve_stream(
                    kind,
                    PeerSend::Quic(send),
                    PeerRecv::Quic(recv),
                    session_id,
                    shared,
                )
                .await;
            }
        });
    }
}

pub(crate) async fn serve_stream(
    kind: StreamKind,
    send: PeerSend,
    recv: PeerRecv,
    session_id: SessionId,
    shared: Shared,
) {
    let Shared {
        state,
        store,
        panels,
        games,
        owner,
        probes,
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
            send.set_priority(STREAM_PRIORITY_BULK);
            handle_thumbnail_stream(send, recv, store).await;
        }
        StreamKind::MediaUploadChunked => {
            send.set_priority(STREAM_PRIORITY_BULK);
            handle_media_upload_chunked_stream(send, recv, account_id, state, store).await;
        }
        StreamKind::MediaDownloadChunked => {
            send.set_priority(STREAM_PRIORITY_BULK);
            handle_media_download_chunked_stream(send, recv, store).await;
        }
        StreamKind::Files => {
            send.set_priority(STREAM_PRIORITY_BULK);
            handle_files_stream(send, recv, session_id, account_id, state, store).await;
        }
        StreamKind::DrawGame
        | StreamKind::DrawWordLists
        | StreamKind::Racing
        | StreamKind::TrackLibrary
        | StreamKind::Coop => {
            // Arcade streams are desktop QUIC only (web/iOS PWA has zero games).
            let (Some(send), Some(recv)) = (send.into_quic(), recv.into_quic()) else {
                debug!(session_id, ?kind, "ignoring game stream on non-QUIC peer");
                return;
            };
            let peer = StreamPeer {
                session_id,
                account_id,
                display_name: peer.display_name,
                is_admin: peer.is_admin,
                is_bot: peer.is_bot,
            };
            serve_game_stream(&games, kind, send, recv, peer).await;
        }
        StreamKind::VideoProbe => {
            // Only native clients present, so only they test their upload.
            if let (Some(send), Some(recv)) = (send.into_quic(), recv.into_quic()) {
                probe::handle_probe_stream(send, recv, account_id, probes).await;
            }
        }
        StreamKind::ServerAdmin => {
            if let (Some(send), Some(recv)) = (send.into_quic(), recv.into_quic()) {
                let (send, recv) = (PeerSend::Quic(send), PeerRecv::Quic(recv));
                handle_admin_stream(send, recv, session_id, owner).await;
            }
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
            match kind {
                StreamKind::VideoTrack => {
                    handle_share_stream(recv, false, session_id, state).await;
                }
                StreamKind::ShareAudio => {
                    handle_share_stream(recv, true, session_id, state).await;
                }
                _ => debug!(
                    session_id,
                    ?kind,
                    "ignoring unsupported client unidirectional stream kind"
                ),
            }
        });
    }
}

async fn forward_voice(
    conn: quinn::Connection,
    session_id: SessionId,
    voice_router: Arc<VoiceRouter>,
) {
    while let Ok(raw) = conn.read_datagram().await {
        voice_router.forward_raw(session_id, raw);
    }
}

/// Audio-blind SFU forwarding of one raw wire `VoiceDatagram` to all other non-deafened peers
/// in the sender's channel (QUIC and Web peers alike) via the lock-free `VoiceRouter`.
#[cfg_attr(not(feature = "web"), allow(dead_code))]
pub(crate) fn forward_voice_raw(
    session_id: SessionId,
    raw: bytes::Bytes,
    voice_router: &VoiceRouter,
) {
    voice_router.forward_raw(session_id, raw);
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
pub(crate) fn disconnect(conn: PeerConn, control_tx: &mpsc::Sender<ControlMessage>, reason: &str) {
    let _ = control_tx.try_send(ControlMessage::Kicked {
        reason: reason.to_string(),
    });
    let reason = reason.to_string();
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_millis(120)).await;
        conn.close(reason.as_bytes());
    });
}

async fn reject_auth(
    conn: &PeerConn,
    ctrl_send: &mut PeerSend,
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
    ctrl_send
        .write_cbor_frame(&ControlMessage::AuthErr { reason, code })
        .await
        .map_err(ServerError::Store)?;
    ctrl_send.finish().await;
    conn.wait_closed(Duration::from_secs(2)).await;
    Ok(())
}

pub(crate) async fn broadcast_control(
    targets: &[crate::state::ControlTarget],
    msg: ControlMessage,
) {
    for tx in targets {
        tx.send(msg.clone());
    }
}

pub(crate) mod chat;
use chat::handle_chat_stream;

mod control;
mod media_streams;
mod moderation;
mod probe;
mod search;
mod video;
use media_streams::{handle_media_download_chunked_stream, handle_media_upload_chunked_stream};
use probe::ProbeSlots;
use video::handle_share_stream;
