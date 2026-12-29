//! Dedicated audio-only QUIC connection supervisor (`VoiceBind`) with automatic fallback and rebind.

use std::net::SocketAddr;
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use mumina_net::{
    ClientTransportOptions, PinnedFingerprintPolicy, build_voice_client_config_with_options,
    recv_voice_datagram, write_voice_bind,
};
use mumina_protocol::{ControlMessage, SessionId, VOICE_BIND_OK, VOICE_DATAGRAM_HEADER_LEN};
use tokio::sync::{Mutex, mpsc, oneshot};

use super::super::types::ReceivedVoiceDatagram;

pub(super) struct VoiceSupervisorParams {
    pub(super) endpoint: mumina_net::quinn::Endpoint,
    pub(super) main_conn: mumina_net::quinn::Connection,
    pub(super) server_addr: SocketAddr,
    pub(super) server_name: String,
    pub(super) server_cert_fingerprint: [u8; 32],
    pub(super) transport_options: ClientTransportOptions,
    pub(super) session_id: SessionId,
    pub(super) initial_token: [u8; 16],
    pub(super) voice_conn: Arc<std::sync::RwLock<Option<mumina_net::quinn::Connection>>>,
    pub(super) control_tx: mpsc::Sender<ControlMessage>,
    pub(super) token_waiter: Arc<Mutex<Option<oneshot::Sender<[u8; 16]>>>>,
    pub(super) voice_tx: mpsc::Sender<ReceivedVoiceDatagram>,
    pub(super) rx_voice_bytes: Arc<AtomicU64>,
    pub(super) dropped_voice: Arc<AtomicU64>,
}

/// Maintains a dedicated audio-only QUIC connection on the same server UDP port (`VoiceBind`).
/// If the audio-only connection ever fails or drops, voice falls back transparently to the main
/// QUIC connection while this supervisor re-establishes it in the background.
pub(super) async fn supervise_voice_connection(params: VoiceSupervisorParams) {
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
