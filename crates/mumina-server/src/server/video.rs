//! VideoTrack stream ingestion and per-watcher fan-out writers.

use std::sync::Arc;
use std::sync::atomic::Ordering;

use mumina_net::{quinn, read_video_frame, write_stream_kind};
use mumina_protocol::{ControlMessage, SessionId, StreamKind};
use tokio::sync::{RwLock, mpsc};
use tracing::debug;

use crate::state::{ServerState, WatchSubscription};
use crate::video_relay::{VIDEO_STREAM_RESTART_CODE, fan_out};

use super::broadcast_control;

pub(super) async fn handle_video_track_stream(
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
pub(super) fn spawn_watcher_stream(sub: WatchSubscription) {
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
