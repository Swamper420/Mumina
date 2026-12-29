//! Writes a share to the server within its budget: pictures on a stream that is replaced when it
//! gets stuck, sound on one of its own.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use mumina_protocol::VideoFrame;
use tokio::sync::mpsc;
use tracing::{debug, warn};

use super::control::ShareControl;
use super::queue::Outgoing;
use crate::ClientError;
use crate::session::{ClientSession, VideoTrackSender};
use crate::share::pacer::Traffic;

/// A picture that cannot be out completely by then is of no use to anyone.
const PICTURE_DEADLINE: Duration = Duration::from_millis(250);
/// Keyframes are large, and everything after them waits for them.
const KEYFRAME_DEADLINE: Duration = Duration::from_millis(1_000);
/// Late sound is worse than a gap.
const SOUND_DEADLINE: Duration = Duration::from_millis(120);

enum Written {
    Done,
    /// The stream cannot be used any further.
    Broken,
}

pub(super) async fn write_video(
    mut sender: VideoTrackSender,
    control: &ShareControl,
    session: &ClientSession,
) {
    // Numbers what is sent, so that a gap always means that the server left something out.
    let mut seq = 0u32;
    loop {
        let next = tokio::select! {
            biased;
            () = control.restart_uplink.notified() => None,
            next = control.queue.next() => match next {
                Some(next) => Some(next),
                None => break,
            },
        };
        let written = match next {
            None => Written::Broken,
            Some(next) if too_late(&next, control) => {
                control.queue.clear();
                control.on_late_picture(1);
                // What follows refers to this picture.
                wait_for_keyframe(control).await;
                Written::Done
            }
            Some(mut next) => tokio::select! {
                written = write_picture(&mut sender, &mut next, &mut seq, control) => written,
                () = control.restart_uplink.notified() => Written::Broken,
            },
        };
        if control.stop.load(Ordering::Acquire) {
            break;
        }
        if matches!(written, Written::Broken) {
            let replacement = match session.open_video_track_sender().await {
                Ok(s) => s,
                Err(err) => {
                    warn!(error = %err, "could not reopen screen share uplink stream");
                    return;
                }
            };
            std::mem::replace(&mut sender, replacement).reset_for_restart();
            // Everything queued predates the restart: discard and start at a fresh IDR.
            control.queue.clear();
            control.force_keyframe.store(true, Ordering::Release);
            wait_for_keyframe(control).await;
        }
    }
    sender.finish();
}

/// Pictures from before the restart may still come out of the encoder.
async fn wait_for_keyframe(control: &ShareControl) {
    while let Some(next) = control.queue.next().await {
        if next.frame.is_keyframe() {
            control.queue.push_back_first(next);
            return;
        }
    }
}

/// Whether all of the picture could be with the transport in time.
fn too_late(next: &Outgoing, control: &ShareControl) -> bool {
    let now = Instant::now();
    let age = now.saturating_duration_since(next.captured_at);
    let bytes = next.frame.wire_len() as u64;
    let left = control.pacer().wait_for(Traffic::Video, bytes, now);
    let deadline = if next.frame.is_keyframe() {
        KEYFRAME_DEADLINE
    } else {
        PICTURE_DEADLINE
    };
    age + left > deadline
}

async fn write_picture(
    sender: &mut VideoTrackSender,
    next: &mut Outgoing,
    seq: &mut u32,
    control: &ShareControl,
) -> Written {
    let frame = &mut next.frame;
    frame.seq = *seq;
    let encoded = match frame.encode() {
        Ok(encoded) => encoded,
        Err(err) => {
            warn!(error = %err, "dropping a picture that cannot be sent");
            control.on_late_picture(1);
            return Written::Done;
        }
    };
    let mut rest = &encoded[..];
    while !rest.is_empty() {
        let part = rest.len().min(control.pacer().chunk());
        take_turn(control, Traffic::Video, part as u64).await;
        let (now, later) = rest.split_at(part);
        let begun = Instant::now();
        let sent = sender.send_bytes(now).await;
        control.was_blocked(begun.elapsed());
        if let Err(err) = sent {
            debug!(error = %err, "video track write failed");
            return Written::Broken;
        }
        control.wrote_video(part as u64);
        rest = later;
    }
    *seq = seq.wrapping_add(1);
    control.picture_left(next.captured_at, next.blocked_before);
    control.frames_sent.fetch_add(1, Ordering::Relaxed);
    Written::Done
}

/// Sleep until the budget has room for `bytes`, and book them.
async fn take_turn(control: &ShareControl, traffic: Traffic, bytes: u64) {
    loop {
        let wait = {
            let mut pacer = control.pacer();
            let now = Instant::now();
            let wait = pacer.wait_for(traffic, bytes, now);
            if wait.is_zero() {
                pacer.book(bytes, now);
                return;
            }
            wait
        };
        tokio::time::sleep(wait).await;
    }
}

/// Send the sound on its own stream. Trouble here never touches the picture.
pub(super) async fn write_sound(
    mut rx: mpsc::Receiver<VideoFrame>,
    control: Arc<ShareControl>,
    session: Arc<ClientSession>,
) {
    let mut sender: Option<VideoTrackSender> = None;
    while let Some(packet) = rx.recv().await {
        if control.paused.load(Ordering::Acquire) {
            continue;
        }
        match write_packet(&mut sender, &packet, &control, &session).await {
            Ok(true) => {
                control.audio_packets_sent.fetch_add(1, Ordering::Relaxed);
            }
            Ok(false) => {
                control
                    .audio_packets_dropped
                    .fetch_add(1, Ordering::Relaxed);
            }
            Err(err) => {
                debug!(error = %err, "share sound write failed");
                if session.is_closed() {
                    return;
                }
                sender = None;
            }
        }
    }
    if let Some(sender) = sender {
        sender.finish();
    }
}

async fn write_packet(
    sender: &mut Option<VideoTrackSender>,
    packet: &VideoFrame,
    control: &ShareControl,
    session: &ClientSession,
) -> Result<bool, ClientError> {
    let bytes = packet.wire_len() as u64;
    let turn = take_turn(control, Traffic::Sound, bytes);
    if tokio::time::timeout(SOUND_DEADLINE, turn).await.is_err() {
        return Ok(false);
    }
    let open = match sender {
        Some(open) => open,
        None => sender.insert(session.open_share_audio_sender().await?),
    };
    open.send_frame(packet).await?;
    Ok(true)
}
