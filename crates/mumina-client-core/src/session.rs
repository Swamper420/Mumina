//! Headless QUIC client session handling TOFU verification, auth, control events, and voice datagrams.

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_audio::EncodedVoiceFrame;
use mumina_crypto::IdentityKeypair;
use mumina_net::{
    TofuPolicy, bind_client_endpoint_for, build_tofu_client_config, peer_cert_fingerprint, quinn,
    read_cbor_frame, recv_voice_datagram, send_voice_datagram, write_cbor_frame, write_stream_kind,
};
use mumina_protocol::{
    ChannelId, ChannelInfo, ControlMessage, PROTOCOL_VERSION, PeerInfo, SessionId, StreamKind,
    VoiceDatagram,
};
use tokio::sync::{Mutex, RwLock, mpsc};
use tokio::task::JoinHandle;

use crate::{ClientError, ClientSettings};

/// Parameters required to establish a headless QUIC session to a Mumina server.
#[derive(Debug, Clone)]
pub struct ConnectParams {
    pub server_addr: SocketAddr,
    pub server_name: String,
    pub password: Option<String>,
    pub tofu_policy: Arc<dyn TofuPolicy>,
}

/// Asynchronous control-plane and connection lifecycle events emitted by `ClientSession`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionEvent {
    PeerJoined(PeerInfo),
    PeerUpdated(PeerInfo),
    PeerLeft { session_id: SessionId },
    Pong { nonce: u64, rtt: Duration },
    Disconnected { reason: String },
}

/// Active authenticated QUIC session to a `MuminaServer`.
pub struct ClientSession {
    endpoint: quinn::Endpoint,
    conn: quinn::Connection,
    session_id: SessionId,
    is_admin: bool,
    server_name: String,
    server_cert_fingerprint: [u8; 32],
    channels: Vec<ChannelInfo>,
    peers: Arc<RwLock<HashMap<SessionId, PeerInfo>>>,
    current_channel: Arc<RwLock<Option<ChannelId>>>,
    control_tx: mpsc::Sender<ControlMessage>,
    pending_pings: Arc<Mutex<HashMap<u64, Instant>>>,
    event_rx: Mutex<mpsc::Receiver<SessionEvent>>,
    voice_rx: Mutex<mpsc::Receiver<VoiceDatagram>>,
    tasks: Vec<JoinHandle<()>>,
}

impl ClientSession {
    /// Connect over QUIC with TOFU pinning and complete Mumble-style challenge-response auth.
    pub async fn connect(
        identity: &IdentityKeypair,
        settings: &ClientSettings,
        params: ConnectParams,
    ) -> Result<Self, ClientError> {
        let client_cfg = build_tofu_client_config(params.tofu_policy)?;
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
            max_upload_bytes: _,
        } = hello_msg
        else {
            return Err(ClientError::UnexpectedProtocolMessage(format!(
                "expected ServerHello, got {hello_msg:?}"
            )));
        };

        if protocol_version != PROTOCOL_VERSION {
            return Err(ClientError::Protocol(
                mumina_protocol::ProtocolError::UnsupportedVersion(protocol_version),
            ));
        }

        let signature = identity.sign_auth_challenge(&nonce, &server_cert_fingerprint);
        let auth_msg = ControlMessage::ClientAuth {
            pubkey: identity.public_key_bytes(),
            nickname: settings.nickname.clone(),
            password: params.password,
            signature: signature.to_vec(),
        };
        write_cbor_frame(&mut ctrl_send, &auth_msg).await?;

        let Some(auth_reply) = read_cbor_frame::<ControlMessage>(&mut ctrl_recv).await? else {
            return Err(ClientError::ChannelClosed);
        };
        let (session_id, is_admin, channels, initial_peers) = match auth_reply {
            ControlMessage::AuthOk {
                session_id,
                is_admin,
                channels,
                peers,
            } => (session_id, is_admin, channels, peers),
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

        let mut peer_map = HashMap::new();
        for peer in initial_peers {
            peer_map.insert(peer.session_id, peer);
        }
        let peers = Arc::new(RwLock::new(peer_map));
        let current_channel = Arc::new(RwLock::new(None));
        let pending_pings: Arc<Mutex<HashMap<u64, Instant>>> = Arc::new(Mutex::new(HashMap::new()));

        let (control_tx, mut control_rx) = mpsc::channel::<ControlMessage>(64);
        let (event_tx, event_rx) = mpsc::channel::<SessionEvent>(128);
        let (voice_tx, voice_rx) = mpsc::channel::<VoiceDatagram>(256);

        let writer_task = tokio::spawn(async move {
            while let Some(msg) = control_rx.recv().await {
                if write_cbor_frame(&mut ctrl_send, &msg).await.is_err() {
                    break;
                }
            }
            let _ = ctrl_send.finish();
        });

        let reader_peers = Arc::clone(&peers);
        let reader_channel = Arc::clone(&current_channel);
        let reader_pings = Arc::clone(&pending_pings);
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
                        let _ = reader_events
                            .send(SessionEvent::PeerLeft {
                                session_id: left_id,
                            })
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

        let dgram_conn = conn.clone();
        let dgram_task = tokio::spawn(async move {
            while let Ok(dgram) = recv_voice_datagram(&dgram_conn).await {
                if voice_tx.try_send(dgram).is_err() {
                    // Drop excess voice frames if consumer lags rather than blocking QUIC RX.
                }
            }
        });

        Ok(Self {
            endpoint,
            conn,
            session_id,
            is_admin,
            server_name,
            server_cert_fingerprint,
            channels,
            peers,
            current_channel,
            control_tx,
            pending_pings,
            event_rx: Mutex::new(event_rx),
            voice_rx: Mutex::new(voice_rx),
            tasks: vec![writer_task, reader_task, dgram_task],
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
    pub fn channels(&self) -> &[ChannelInfo] {
        &self.channels
    }

    pub async fn peers(&self) -> Vec<PeerInfo> {
        let mut out: Vec<_> = self.peers.read().await.values().cloned().collect();
        out.sort_by_key(|p| p.session_id);
        out
    }

    pub async fn current_channel(&self) -> Option<ChannelId> {
        *self.current_channel.read().await
    }

    pub async fn join_channel(&self, channel_id: Option<ChannelId>) -> Result<(), ClientError> {
        self.control_tx
            .send(ControlMessage::JoinChannel { channel_id })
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

    /// Wrap an `EncodedVoiceFrame` in a `VoiceDatagram` and transmit over QUIC unreliable datagrams.
    pub fn send_voice_frame(
        &self,
        channel_id: ChannelId,
        frame: EncodedVoiceFrame,
    ) -> Result<(), ClientError> {
        let dgram = VoiceDatagram {
            version: PROTOCOL_VERSION,
            flags: frame.flags,
            channel_id,
            sender_id: self.session_id,
            seq: frame.seq,
            timestamp: frame.timestamp,
            opus_payload: frame.opus_payload,
        };
        send_voice_datagram(&self.conn, &dgram)?;
        Ok(())
    }

    pub async fn recv_voice_datagram(&self) -> Option<VoiceDatagram> {
        self.voice_rx.lock().await.recv().await
    }

    pub async fn recv_event(&self) -> Option<SessionEvent> {
        self.event_rx.lock().await.recv().await
    }

    pub fn close(&self) {
        self.conn.close(0u32.into(), b"client disconnect");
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
