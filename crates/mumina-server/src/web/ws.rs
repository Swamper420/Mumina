//! Audio-blind WebSocket binary multiplexer (`GET /ws`) for Safari < 26.4 and fallback browsers.
//!
//! Binary frame format:
//! - `0x01 | <raw VoiceDatagram>`               : voice datagram (client <-> server)
//! - `0x02 | <u32 stream_id BE> | <u8 kind>`    : open logical stream (client -> server)
//! - `0x03 | <u32 stream_id BE> | <payload>`    : logical stream data (client <-> server)
//! - `0x04 | <u32 stream_id BE>`                : logical stream close/FIN (client <-> server)
//! - `0x05 | <raw VideoFrame>`                  : server -> client screen-share frame
//! - `0x06 | <UTF-8 media_token>`               : server -> client HTTP Range bearer token
//! - `0x07 | <32-byte server cert_sha256>`      : server -> client initial cert fingerprint

use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use axum::extract::ws::{Message, WebSocket, WebSocketUpgrade};
use axum::extract::{ConnectInfo, State};
use axum::response::IntoResponse;
use bytes::{BufMut, Bytes, BytesMut};
use futures_util::{SinkExt, StreamExt};
use mumina_protocol::{StreamKind, VoiceDatagram};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::sync::{Mutex, mpsc};
use tracing::debug;

use super::WebAppState;
use crate::server::{
    authenticate_and_register, finish_session, forward_voice_datagram, run_control_loop,
    serve_stream, write_control,
};
use crate::transport::{PeerConn, PeerRecv, PeerSend, WebPeerConn};

pub const TAG_VOICE: u8 = 0x01;
pub const TAG_STREAM_OPEN: u8 = 0x02;
pub const TAG_STREAM_DATA: u8 = 0x03;
pub const TAG_STREAM_CLOSE: u8 = 0x04;
pub const TAG_VIDEO_FRAME: u8 = 0x05;
pub const TAG_MEDIA_TOKEN: u8 = 0x06;
pub const TAG_CERT_FINGERPRINT: u8 = 0x07;

/// Outbound voice queue depth: 8 frames × 10 ms = 80 ms (160 ms of 20 ms frames) before dropping stale voice.
const MAX_VOICE_QUEUE_FRAMES: usize = 8;
const DUPLEX_BUF_BYTES: usize = 64 * 1024;
/// How long a peer has to take the close message and hang up itself.
const CLOSE_GRACE: Duration = Duration::from_secs(2);
const MAX_CONCURRENT_STREAMS: usize = 64;

pub(crate) async fn ws_upgrade(
    State(app): State<WebAppState>,
    ConnectInfo(remote): ConnectInfo<SocketAddr>,
    ws: WebSocketUpgrade,
) -> impl IntoResponse {
    ws.on_upgrade(move |socket| handle_ws_session(socket, remote, app))
}

async fn handle_ws_session(socket: WebSocket, remote: SocketAddr, app: WebAppState) {
    let (mut ws_sink, mut ws_stream) = socket.split();

    // Send server cert_sha256 immediately so the client can bind its Ed25519 challenge signature.
    let mut fp_msg = BytesMut::with_capacity(1 + 32);
    fp_msg.put_u8(TAG_CERT_FINGERPRINT);
    fp_msg.put_slice(&app.shared.cert_sha256);
    if ws_sink
        .send(Message::Binary(fp_msg.freeze()))
        .await
        .is_err()
    {
        return;
    }

    // Reliable outbound channel for streams, video, and control frames.
    let (ws_out_tx, mut ws_out_rx) = mpsc::channel::<Bytes>(256);
    // Bounded voice channel; `PeerConn::send_datagram` uses `try_send` to drop stale audio.
    let (voice_tx, mut voice_rx) = mpsc::channel::<Bytes>(MAX_VOICE_QUEUE_FRAMES);
    let (video_open_tx, mut video_open_rx) = mpsc::channel::<mpsc::Receiver<Bytes>>(8);
    let (close_tx, mut close_rx) = mpsc::channel::<String>(2);

    // Single writer task draining reliable frames, voice datagrams, and close signals onto WS.
    let mut writer_task = tokio::spawn(async move {
        let pump = async {
            loop {
                let message = tokio::select! {
                    biased;
                    voice = voice_rx.recv() => {
                        let Some(dgram) = voice else { break };
                        let mut buf = BytesMut::with_capacity(1 + dgram.len());
                        buf.put_u8(TAG_VOICE);
                        buf.put_slice(&dgram);
                        buf.freeze()
                    }
                    frame = ws_out_rx.recv() => {
                        let Some(bytes) = frame else { break };
                        bytes
                    }
                };
                if ws_sink.send(Message::Binary(message)).await.is_err() {
                    break;
                }
            }
        };
        // A close must also reach a writer that is stuck sending to a dead peer.
        let reason = tokio::select! {
            biased;
            reason = close_rx.recv() => reason,
            () = pump => return,
        };
        debug!(?reason, "closing web WS session");
        let goodbye = ws_sink.send(Message::Close(None));
        let _ = tokio::time::timeout(CLOSE_GRACE, goodbye).await;
    });

    // Bridge server->watcher video subscriptions onto `TAG_VIDEO_FRAME` WS frames.
    let video_out_tx = ws_out_tx.clone();
    let video_task = tokio::spawn(async move {
        while let Some(mut frame_rx) = video_open_rx.recv().await {
            let out = video_out_tx.clone();
            tokio::spawn(async move {
                while let Some(encoded) = frame_rx.recv().await {
                    let mut buf = BytesMut::with_capacity(1 + encoded.len());
                    buf.put_u8(TAG_VIDEO_FRAME);
                    buf.put_slice(&encoded);
                    if out.try_send(buf.freeze()).is_err() {
                        // Drop congested video frame rather than stalling control/voice.
                    }
                }
            });
        }
    });

    let peer_conn = PeerConn::Web(WebPeerConn::new(
        remote.ip(),
        format!("ws://{remote}"),
        voice_tx,
        video_open_tx,
        close_tx,
    ));

    // Active client-opened logical streams: stream_id -> write-half into the handler's duplex.
    let streams: Arc<Mutex<HashMap<u32, tokio::io::WriteHalf<tokio::io::DuplexStream>>>> =
        Arc::new(Mutex::new(HashMap::new()));

    // Wait for the client to open stream_id with `StreamKind::Control` first.
    let Some((ctrl_id, ctrl_send, ctrl_recv)) =
        wait_for_control_open(&mut ws_stream, ws_out_tx.clone(), Arc::clone(&streams)).await
    else {
        writer_task.abort();
        video_task.abort();
        return;
    };

    // Spawn the WS reader loop immediately so Control auth frames flow into `ctrl_recv`.
    let (session_tx, mut session_rx) = tokio::sync::watch::channel(None);
    let reader_shared = app.shared.clone();
    let reader_streams = Arc::clone(&streams);
    let reader_out = ws_out_tx.clone();
    let reader_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = ws_stream.next().await {
            let data = match msg {
                Message::Binary(b) => b,
                Message::Close(_) => break,
                _ => continue,
            };
            if data.is_empty() {
                continue;
            }
            match data[0] {
                TAG_VOICE => {
                    let sid = *session_rx.borrow();
                    if let Some(sid) = sid
                        && let Ok(dgram) = VoiceDatagram::decode(data.slice(1..))
                    {
                        forward_voice_datagram(sid, dgram, &reader_shared.state).await;
                    }
                }
                TAG_STREAM_OPEN if data.len() >= 6 => {
                    let stream_id = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
                    let Ok(kind) = StreamKind::try_from(data[5]) else {
                        continue;
                    };
                    let sid = *session_rx.borrow();
                    let Some(sid) = sid else {
                        continue;
                    };
                    if stream_id == ctrl_id || kind == StreamKind::Control {
                        continue;
                    }
                    let mut map = reader_streams.lock().await;
                    if map.len() >= MAX_CONCURRENT_STREAMS || map.contains_key(&stream_id) {
                        continue;
                    }
                    let (p_send, p_recv, client_w) =
                        make_duplex_stream(stream_id, reader_out.clone());
                    map.insert(stream_id, client_w);
                    drop(map);
                    let shared_clone = reader_shared.clone();
                    tokio::spawn(async move {
                        serve_stream(kind, p_send, p_recv, sid, shared_clone).await;
                    });
                }
                TAG_STREAM_DATA if data.len() >= 5 => {
                    let stream_id = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
                    let payload = &data[5..];
                    let mut map = reader_streams.lock().await;
                    if let Some(w) = map.get_mut(&stream_id)
                        && w.write_all(payload).await.is_err()
                    {
                        map.remove(&stream_id);
                    }
                }
                TAG_STREAM_CLOSE if data.len() >= 5 => {
                    let stream_id = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
                    let mut map = reader_streams.lock().await;
                    if let Some(mut w) = map.remove(&stream_id) {
                        let _ = w.shutdown().await;
                    }
                }
                _ => {}
            }
        }
        // Close all open streams on disconnect.
        let mut map = reader_streams.lock().await;
        map.clear();
        let _ = session_rx.changed().await;
    });

    let mut ctrl_send = ctrl_send;
    let mut ctrl_recv = ctrl_recv;
    let auth_res =
        authenticate_and_register(&peer_conn, &mut ctrl_send, &mut ctrl_recv, &app.shared).await;
    let Ok(Some(active)) = auth_res else {
        reader_task.abort();
        video_task.abort();
        writer_task.abort();
        return;
    };

    let session_id = active.session_id;
    let account_id = active.account_id;
    let device = active.device;
    let control_tx = active.control_tx;
    let _ = session_tx.send(Some(session_id));

    // Mint and send the per-session HTTP Range media token.
    let media_token = app.media_tokens.issue(session_id);
    let mut tok_msg = BytesMut::with_capacity(1 + media_token.len());
    tok_msg.put_u8(TAG_MEDIA_TOKEN);
    tok_msg.put_slice(media_token.as_bytes());
    let _ = ws_out_tx.send(tok_msg.freeze()).await;

    let ctrl_writer = tokio::spawn(write_control(
        ctrl_send,
        active.control_rx,
        peer_conn.clone(),
    ));
    let control = run_control_loop(ctrl_recv, session_id, &app.shared, &control_tx);
    tokio::pin!(control);
    tokio::select! {
        () = &mut control => {}
        _ = &mut writer_task => {
            // Without a writer the session is over. A peer that is gone never hangs up, so end
            // the control stream here.
            if tokio::time::timeout(CLOSE_GRACE, &mut control).await.is_err() {
                reader_task.abort();
                streams.lock().await.clear();
                control.await;
            }
        }
    }

    app.media_tokens.revoke(&media_token);
    ctrl_writer.abort();
    reader_task.abort();
    video_task.abort();
    writer_task.abort();

    finish_session(session_id, account_id, device, &peer_conn, &app.shared).await;
}

async fn wait_for_control_open(
    ws_stream: &mut futures_util::stream::SplitStream<WebSocket>,
    ws_out_tx: mpsc::Sender<Bytes>,
    streams: Arc<Mutex<HashMap<u32, tokio::io::WriteHalf<tokio::io::DuplexStream>>>>,
) -> Option<(u32, PeerSend, PeerRecv)> {
    while let Some(Ok(msg)) = ws_stream.next().await {
        let Message::Binary(data) = msg else {
            if matches!(msg, Message::Close(_)) {
                return None;
            }
            continue;
        };
        if data.len() >= 6 && data[0] == TAG_STREAM_OPEN {
            let stream_id = u32::from_be_bytes([data[1], data[2], data[3], data[4]]);
            if StreamKind::try_from(data[5]).ok() == Some(StreamKind::Control) {
                let (p_send, p_recv, client_w) = make_duplex_stream(stream_id, ws_out_tx);
                streams.lock().await.insert(stream_id, client_w);
                return Some((stream_id, p_send, p_recv));
            }
            return None;
        }
    }
    None
}

/// Create a pair of `tokio::io::duplex` streams for one multiplexed logical stream.
/// Server writes to `PeerSend` are framed as `TAG_STREAM_DATA` / `TAG_STREAM_CLOSE` on `ws_out_tx`.
fn make_duplex_stream(
    stream_id: u32,
    ws_out_tx: mpsc::Sender<Bytes>,
) -> (
    PeerSend,
    PeerRecv,
    tokio::io::WriteHalf<tokio::io::DuplexStream>,
) {
    let (client_to_server, server_read) = tokio::io::duplex(DUPLEX_BUF_BYTES);
    let (server_write, client_from_server) = tokio::io::duplex(DUPLEX_BUF_BYTES);

    let (_unused_r, client_w) = tokio::io::split(client_to_server);
    let (server_r, _unused_w) = tokio::io::split(server_read);
    let (_unused_r2, server_w) = tokio::io::split(server_write);
    let (mut client_r, _unused_w2) = tokio::io::split(client_from_server);

    tokio::spawn(async move {
        let mut buf = vec![0u8; 16 * 1024];
        loop {
            match client_r.read(&mut buf).await {
                Ok(0) | Err(_) => {
                    let mut close = BytesMut::with_capacity(5);
                    close.put_u8(TAG_STREAM_CLOSE);
                    close.put_u32(stream_id);
                    let _ = ws_out_tx.send(close.freeze()).await;
                    break;
                }
                Ok(n) => {
                    let mut msg = BytesMut::with_capacity(5 + n);
                    msg.put_u8(TAG_STREAM_DATA);
                    msg.put_u32(stream_id);
                    msg.put_slice(&buf[..n]);
                    if ws_out_tx.send(msg.freeze()).await.is_err() {
                        break;
                    }
                }
            }
        }
    });

    (
        PeerSend::Duplex(server_w),
        PeerRecv::Duplex(server_r),
        client_w,
    )
}
