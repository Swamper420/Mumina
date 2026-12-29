//! Audio-blind HTTP/3 WebTransport endpoint (`wtransport`) on UDP `web.listen_addr`.
//!
//! Maps 1:1 to Mumina's QUIC architecture:
//! - First bidirectional stream (`StreamKind::Control`) -> auth + control loop
//! - Subsequent bidirectional streams -> `Chat`, `Files`, `BotPanel`, media streams
//! - Unreliable RFC 9221 datagrams -> raw 18+ byte `VoiceDatagram`s
//! - Server-initiated unidirectional streams -> `StreamKind::VideoTrack` + initial `0x06` media token

use std::net::SocketAddr;
use std::time::Duration;

use bytes::Bytes;
use mumina_protocol::{StreamKind, VoiceDatagram};
use tokio::io::AsyncWriteExt;
use tokio::sync::{mpsc, watch};
use tracing::{debug, info, warn};
use wtransport::{Endpoint, ServerConfig as WtServerConfig};

use super::WebAppState;
use super::ca::WebTlsMaterial;
use crate::config::ServerError;
use crate::server::{
    authenticate_and_register, finish_session, forward_voice_datagram, run_control_loop,
    serve_stream, write_control,
};
use crate::transport::{PeerConn, PeerRecv, PeerSend, WebPeerConn};

/// Unidirectional server->client tag carrying the short-lived HTTP Range media bearer token.
const WT_UNI_TAG_MEDIA_TOKEN: u8 = 0xFE;
const DUPLEX_BUF_BYTES: usize = 64 * 1024;
const MAX_VOICE_QUEUE_FRAMES: usize = 8;

pub fn bind_webtransport(
    listen_addr: SocketAddr,
    tls: &WebTlsMaterial,
) -> Result<Endpoint<wtransport::endpoint::endpoint_side::Server>, ServerError> {
    let identity = tls.build_wtransport_identity()?;
    let cfg = WtServerConfig::builder()
        .with_bind_address(listen_addr)
        .with_identity(identity)
        .keep_alive_interval(Some(Duration::from_secs(3)))
        .max_idle_timeout(Some(Duration::from_secs(12)))
        .map_err(|e| ServerError::InvalidConfig(format!("webtransport config error: {e}")))?
        .build();
    Endpoint::server(cfg)
        .map_err(|e| ServerError::InvalidConfig(format!("webtransport bind error: {e}")))
}

pub(crate) async fn run_webtransport(
    endpoint: Endpoint<wtransport::endpoint::endpoint_side::Server>,
    app: WebAppState,
    mut shutdown_rx: watch::Receiver<bool>,
) {
    if let Ok(addr) = endpoint.local_addr() {
        info!(listen_addr = %addr, "Mumina WebTransport (HTTP/3) gateway listening");
    }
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
            incoming = endpoint.accept() => {
                let app = app.clone();
                tokio::spawn(async move {
                    if let Err(err) = handle_wt_incoming(incoming, app).await {
                        debug!(error = %err, "webtransport session ended");
                    }
                });
            }
        }
    }
    endpoint.close(0u32.into(), b"server shutdown");
}

async fn handle_wt_incoming(
    incoming: wtransport::endpoint::IncomingSession,
    app: WebAppState,
) -> Result<(), String> {
    let req = incoming.await.map_err(|e| e.to_string())?;
    if !req.path().starts_with("/wt") {
        req.forbidden().await;
        return Ok(());
    }
    let conn = req.accept().await.map_err(|e| e.to_string())?;
    let remote = conn.remote_address();

    let (wt_send, mut wt_recv) = conn.accept_bi().await.map_err(|e| e.to_string())?;
    let mut kind_byte = [0u8; 1];
    wt_recv
        .read_exact(&mut kind_byte)
        .await
        .map_err(|e| e.to_string())?;
    if StreamKind::try_from(kind_byte[0]).ok() != Some(StreamKind::Control) {
        return Err("expected Control stream first on WebTransport".into());
    }

    let (voice_tx, mut voice_rx) = mpsc::channel::<Bytes>(MAX_VOICE_QUEUE_FRAMES);
    let (video_open_tx, mut video_open_rx) = mpsc::channel::<mpsc::Receiver<Bytes>>(8);
    let (close_tx, mut close_rx) = mpsc::channel::<String>(2);

    let peer_conn = PeerConn::Web(WebPeerConn::new(
        remote.ip(),
        format!("wt://{remote}"),
        voice_tx,
        video_open_tx,
        close_tx,
    ));

    let (mut ctrl_send, mut ctrl_recv) = bridge_wt_bi(wt_send, wt_recv);
    let auth_res =
        authenticate_and_register(&peer_conn, &mut ctrl_send, &mut ctrl_recv, &app.shared)
            .await
            .map_err(|e| e.to_string())?;
    let Some(active) = auth_res else {
        return Ok(());
    };

    let session_id = active.session_id;
    let account_id = active.account_id;
    let device = active.device;
    let control_tx = active.control_tx;

    // Issue and send the short-lived media bearer token over a server uni stream.
    let media_token = app.media_tokens.issue(session_id);
    if let Ok(opening) = conn.open_uni().await
        && let Ok(mut uni) = opening.await
    {
        let _ = uni.write_all(&[WT_UNI_TAG_MEDIA_TOKEN]).await;
        let _ = uni.write_all(media_token.as_bytes()).await;
        let _ = uni.finish().await;
    }

    let ctrl_writer = tokio::spawn(write_control(
        ctrl_send,
        active.control_rx,
        peer_conn.clone(),
    ));

    // Close watcher.
    let close_conn = conn.clone();
    let close_task = tokio::spawn(async move {
        if let Some(reason) = close_rx.recv().await {
            close_conn.close(0u32.into(), reason.as_bytes());
        }
    });

    // Outbound unreliable voice datagrams.
    let dgram_out_conn = conn.clone();
    let voice_out_task = tokio::spawn(async move {
        while let Some(dgram) = voice_rx.recv().await {
            let _ = dgram_out_conn.send_datagram(dgram);
        }
    });

    // Inbound unreliable voice datagrams.
    let dgram_in_conn = conn.clone();
    let voice_in_state = app.shared.state.clone();
    let voice_in_task = tokio::spawn(async move {
        while let Ok(dgram) = dgram_in_conn.receive_datagram().await {
            if let Ok(decoded) = VoiceDatagram::decode(Bytes::copy_from_slice(&dgram)) {
                forward_voice_datagram(session_id, decoded, &voice_in_state).await;
            }
        }
    });

    // Server -> watcher video track unidirectional streams.
    let video_conn = conn.clone();
    let video_task = tokio::spawn(async move {
        while let Some(mut frame_rx) = video_open_rx.recv().await {
            let c = video_conn.clone();
            tokio::spawn(async move {
                let Ok(opening) = c.open_uni().await else {
                    return;
                };
                let Ok(mut uni) = opening.await else {
                    return;
                };
                if uni
                    .write_all(&[StreamKind::VideoTrack.as_u8()])
                    .await
                    .is_err()
                {
                    return;
                }
                while let Some(encoded) = frame_rx.recv().await {
                    if uni.write_all(&encoded).await.is_err() {
                        break;
                    }
                }
                let _ = uni.finish().await;
            });
        }
    });

    // Additional client-initiated bidirectional streams (`Chat`, `Files`, `BotPanel`, media).
    let bi_conn = conn.clone();
    let bi_shared = app.shared.clone();
    let bi_task = tokio::spawn(async move {
        while let Ok((send, mut recv)) = bi_conn.accept_bi().await {
            let shared = bi_shared.clone();
            tokio::spawn(async move {
                let mut tag = [0u8; 1];
                if recv.read_exact(&mut tag).await.is_err() {
                    return;
                }
                let Ok(kind) = StreamKind::try_from(tag[0]) else {
                    return;
                };
                let (p_send, p_recv) = bridge_wt_bi(send, recv);
                serve_stream(kind, p_send, p_recv, session_id, shared).await;
            });
        }
    });

    run_control_loop(ctrl_recv, session_id, &app.shared, &control_tx).await;

    app.media_tokens.revoke(&media_token);
    bi_task.abort();
    video_task.abort();
    voice_in_task.abort();
    voice_out_task.abort();
    close_task.abort();
    ctrl_writer.abort();

    finish_session(session_id, account_id, device, &peer_conn, &app.shared).await;
    conn.close(0u32.into(), b"session ended");
    warn!(session_id, "WebTransport peer disconnected");
    Ok(())
}

/// Bridge a `wtransport` bidirectional stream onto `PeerSend::Duplex` / `PeerRecv::Duplex`.
fn bridge_wt_bi(
    mut wt_send: wtransport::SendStream,
    mut wt_recv: wtransport::RecvStream,
) -> (PeerSend, PeerRecv) {
    let (in_w, in_r) = tokio::io::duplex(DUPLEX_BUF_BYTES);
    let (out_w, out_r) = tokio::io::duplex(DUPLEX_BUF_BYTES);

    let (_u1, mut in_writer) = tokio::io::split(in_w);
    let (server_r, _u2) = tokio::io::split(in_r);
    let (_u3, server_w) = tokio::io::split(out_w);
    let (mut out_reader, _u4) = tokio::io::split(out_r);

    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut wt_recv, &mut in_writer).await;
        let _ = in_writer.shutdown().await;
    });
    tokio::spawn(async move {
        let _ = tokio::io::copy(&mut out_reader, &mut wt_send).await;
        let _ = wt_send.finish().await;
    });

    (PeerSend::Duplex(server_w), PeerRecv::Duplex(server_r))
}
