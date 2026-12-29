//! The tasks that move frames: from the presenter's streams into the share's relay, and from each
//! watcher's queues onto the watcher's streams.

use std::sync::Arc;
use std::time::Duration;

use mumina_net::{NetError, quinn, read_video_header, read_video_payload, skip_video_payload};
use mumina_protocol::{
    ChannelId, ControlMessage, PeerInfo, SessionId, StreamKind, VIDEO_FRAME_HEADER_LEN,
};
use tokio::sync::RwLock;
use tokio::time::{Instant, MissedTickBehavior};
use tracing::{debug, info};

use crate::state::{ControlTarget, ServerState, WatchSubscription, megabits};
use crate::transport::PeerConn;
use crate::video_relay::{Next, PictureQueue, ShareRelay, SoundQueue, VIDEO_STREAM_RESTART_CODE};

use super::broadcast_control;

/// How often the presenter hears how its uplink does.
const REPORT_INTERVAL: Duration = Duration::from_millis(250);

/// How long frames wait for the message that starts their share.
const START_PATIENCE: Duration = Duration::from_secs(1);

/// The presenter's current share, looked up again only when the one at hand is over.
struct Destination {
    presenter: SessionId,
    state: Arc<RwLock<ServerState>>,
    relay: Option<Arc<ShareRelay>>,
    /// Never announced, or over.
    given_up: Option<u32>,
}

impl Destination {
    /// The share that frames of `generation` belong to. They may overtake the message that starts
    /// it, so the first of a new generation waits a moment. That holds up only its own stream.
    async fn of(&mut self, generation: u32) -> Option<&Arc<ShareRelay>> {
        let current =
            |relay: &Arc<ShareRelay>| relay.generation() == generation && !relay.is_closed();
        if !self.relay.as_ref().is_some_and(current) {
            // Whatever was running here has ended, so more of the same is a leftover.
            let over = self.given_up == Some(generation)
                || self
                    .relay
                    .as_ref()
                    .is_some_and(|r| r.generation() == generation);
            let deadline = Instant::now() + START_PATIENCE;
            self.relay = loop {
                let (found, mut starts) = {
                    let state = self.state.read().await;
                    (state.share_relay(self.presenter), state.share_starts())
                };
                if found.as_ref().is_some_and(current) {
                    break found;
                }
                let start = tokio::time::timeout_at(deadline, starts.changed());
                if over || !matches!(start.await, Ok(Ok(()))) {
                    self.given_up = Some(generation);
                    break None;
                }
            };
        }
        self.relay.as_ref()
    }
}

/// Receive a `VideoTrack` stream, or a `ShareAudio` stream if `sound`.
pub(super) async fn handle_share_stream(
    mut recv: quinn::RecvStream,
    sound: bool,
    session_id: SessionId,
    state: Arc<RwLock<ServerState>>,
) {
    let stream = u64::from(recv.id());
    let mut destination = Destination {
        presenter: session_id,
        state,
        relay: None,
        given_up: None,
    };
    let end = receive(&mut recv, stream, sound, &mut destination).await;
    // The end of the sound, and of a stream that another has replaced, means nothing.
    let Some(relay) = destination
        .relay
        .filter(|relay| !sound && relay.is_fed_by(stream))
    else {
        return;
    };
    relay.broke_off(stream);
    if let Err(error) = end {
        if is_restart(&error) {
            debug!(session_id, "presenter restarted its video stream");
            return;
        }
        debug!(session_id, %error, "video stream of a presenter broke off");
    }
    stop_share(&destination.state, &relay).await;
}

async fn receive(
    recv: &mut quinn::RecvStream,
    stream: u64,
    sound: bool,
    destination: &mut Destination,
) -> Result<(), NetError> {
    while let Some(mut header) = read_video_header(recv).await? {
        let Some(relay) = destination.of(header.generation).await else {
            skip_video_payload(recv, &header, |_| {}).await?;
            continue;
        };
        relay.arrived(VIDEO_FRAME_HEADER_LEN);
        let admitted = if sound {
            relay.admit_sound(&header, stream)
        } else {
            relay.admit_picture(&header, stream)
        };
        if !admitted {
            skip_video_payload(recv, &header, |bytes| relay.arrived(bytes)).await?;
            continue;
        }
        // Security invariant: never pass on who a client claims to be.
        header.sender_id = relay.presenter();
        let frame = read_video_payload(recv, &header, |bytes| relay.arrived(bytes)).await?;
        if sound {
            relay.forward_sound(&header, &frame);
        } else {
            relay.forward_picture(&header, stream, &frame);
        }
    }
    Ok(())
}

fn is_restart(error: &NetError) -> bool {
    matches!(
        error,
        NetError::ReadExact(quinn::ReadExactError::ReadError(
            quinn::ReadError::Reset(code)
        )) if code.into_inner() == u64::from(VIDEO_STREAM_RESTART_CODE)
    )
}

/// Stop the share of `relay` and tell everyone, unless it is over or another has taken its place.
async fn stop_share(state: &RwLock<ServerState>, relay: &Arc<ShareRelay>) {
    let presenter = relay.presenter();
    let stopped = {
        let mut state = state.write().await;
        let running = state.share_relay(presenter);
        if !running.is_some_and(|running| Arc::ptr_eq(&running, relay)) {
            return;
        }
        state.stop_screen_share(presenter)
    };
    if let Some((channel_id, peer, targets)) = stopped {
        announce_stop(presenter, channel_id, peer, &targets).await;
    }
}

pub(super) async fn announce_stop(
    session_id: SessionId,
    channel_id: ChannelId,
    peer: Option<PeerInfo>,
    targets: &[ControlTarget],
) {
    if let Some(peer) = peer {
        broadcast_control(targets, ControlMessage::PeerUpdated(peer)).await;
    }
    let stopped = ControlMessage::ScreenShareStopped {
        session_id,
        channel_id,
    };
    broadcast_control(targets, stopped).await;
}

/// Report to the presenter while the share runs, and stop it if it keeps ignoring the limit of
/// this server.
pub(super) async fn supervise(relay: Arc<ShareRelay>, state: Arc<RwLock<ServerState>>) {
    let mut ticks = tokio::time::interval_at(Instant::now() + REPORT_INTERVAL, REPORT_INTERVAL);
    ticks.set_missed_tick_behavior(MissedTickBehavior::Delay);
    loop {
        ticks.tick().await;
        if relay.is_closed() {
            return;
        }
        if relay.report() {
            break;
        }
    }
    let presenter = relay.presenter();
    let (limit, presenter_tx) = {
        let state = state.read().await;
        let session = state.sessions.get(&presenter);
        (
            state.max_share_kbps.unwrap_or_default(),
            session.map(|session| session.control_target()),
        )
    };
    info!(presenter, "stopping a screen share over the server's limit");
    // First, so that the presenter knows why its share ends.
    if let Some(tx) = presenter_tx {
        tx.send(ControlMessage::ControlError {
            message: format!(
                "Your screen share was stopped because it kept sending too much. This server \
                 allows {}.",
                megabits(limit)
            ),
        });
    }
    stop_share(&state, &relay).await;
}

/// Send what the queues of a new or restarted subscription hold, each on its own stream.
pub(super) fn spawn_watcher_streams(subscription: WatchSubscription) {
    let WatchSubscription {
        watcher_conn,
        relay,
        pictures,
        sound,
    } = subscription;
    if let Some(sound) = sound {
        tokio::spawn(write_sound(watcher_conn.clone(), sound));
    }
    tokio::spawn(write_pictures(watcher_conn, relay, pictures));
}

async fn write_pictures(conn: PeerConn, relay: Arc<ShareRelay>, queue: Arc<PictureQueue>) {
    let Some(mut sink) = conn.open_media_sink(StreamKind::VideoTrack).await else {
        return;
    };
    while let Some(next) = queue.next().await {
        match next {
            Next::WantKeyframe => relay.request_keyframe_for(&queue),
            Next::Frame(frame) => {
                // Whoever starts over does not wait for the rest of a frame.
                let sent = tokio::select! {
                    sent = sink.send_frame(frame) => sent,
                    () = queue.closed() => break,
                };
                if !sent {
                    return;
                }
            }
        }
    }
    // Not watching any more, starting over, or the share ended: what is still under way is stale.
    sink.abandon();
}

async fn write_sound(conn: PeerConn, queue: Arc<SoundQueue>) {
    // Most shares are silent, so the stream opens with the first packet.
    let Some(mut packet) = queue.next().await else {
        return;
    };
    let Some(mut sink) = conn.open_media_sink(StreamKind::ShareAudio).await else {
        return;
    };
    loop {
        let sent = tokio::select! {
            sent = sink.send_frame(packet) => sent,
            () = queue.closed() => break,
        };
        if !sent {
            return;
        }
        match queue.next().await {
            Some(next) => packet = next,
            None => break,
        }
    }
    sink.abandon();
}
