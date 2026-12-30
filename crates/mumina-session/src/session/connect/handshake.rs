//! QUIC endpoint setup, TOFU pinning, and Ed25519 challenge-response authentication handshake.

use std::time::Instant;

use mumina_crypto::IdentityKeypair;
use mumina_net::{
    ClientTransportOptions, STREAM_PRIORITY_CONTROL, bind_client_endpoint_for,
    build_tofu_client_config_with_options, peer_cert_fingerprint, read_cbor_frame,
    write_cbor_frame, write_stream_kind,
};
use mumina_protocol::{
    ChannelInfo, ControlMessage, PROTOCOL_VERSION, PeerInfo, ScreenShareInfo, ServerCapabilities,
    SessionId, StreamKind, WatchPartyState,
};

use super::super::types::{AccountSnapshot, ConnectParams};
use crate::{ClientError, SessionOptions};

pub(super) struct HandshakeResult {
    pub(super) endpoint: mumina_net::quinn::Endpoint,
    pub(super) conn: mumina_net::quinn::Connection,
    pub(super) ctrl_send: mumina_net::quinn::SendStream,
    pub(super) ctrl_recv: mumina_net::quinn::RecvStream,
    pub(super) server_name: String,
    pub(super) server_cert_fingerprint: [u8; 32],
    pub(super) max_upload_bytes: u64,
    pub(super) max_datagram_bytes: u16,
    pub(super) auth_received_at: Instant,
    pub(super) session_id: SessionId,
    pub(super) account: AccountSnapshot,
    pub(super) capabilities: ServerCapabilities,
    pub(super) channels: Vec<ChannelInfo>,
    pub(super) initial_peers: Vec<PeerInfo>,
    pub(super) initial_shares: Vec<ScreenShareInfo>,
    pub(super) initial_parties: Vec<WatchPartyState>,
    pub(super) initial_voice_token: [u8; 16],
}

pub(super) async fn connect_and_authenticate(
    identity: &IdentityKeypair,
    options: &SessionOptions,
    params: ConnectParams,
) -> Result<HandshakeResult, ClientError> {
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
    match auth_reply {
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
        } => Ok(HandshakeResult {
            endpoint,
            conn,
            ctrl_send,
            ctrl_recv,
            server_name,
            server_cert_fingerprint,
            max_upload_bytes,
            max_datagram_bytes,
            auth_received_at,
            session_id,
            account: AccountSnapshot {
                account_id,
                username,
                display_name,
                role,
                superuser: peers
                    .iter()
                    .any(|p| p.session_id == session_id && p.is_superuser),
                device_pubkey: identity.public_key_bytes(),
            },
            capabilities,
            channels,
            initial_peers: peers,
            initial_shares: active_screen_shares,
            initial_parties: active_watch_parties,
            initial_voice_token: voice_token,
        }),
        ControlMessage::AuthErr { reason, code } => {
            conn.close(0u32.into(), b"auth rejected");
            Err(ClientError::Auth { code, reason })
        }
        other => Err(ClientError::UnexpectedProtocolMessage(format!(
            "expected AuthOk or AuthErr, got {other:?}"
        ))),
    }
}
