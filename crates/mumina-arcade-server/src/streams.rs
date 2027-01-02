//! Serves the streams of apps.

use std::future::pending;
use std::sync::Arc;
use std::time::Duration;

use bytes::Bytes;
use mumina_arcade::MAX_MESSAGE_BYTES;
use mumina_arcade::wire::{
    DOWNLOAD_CHUNK_BYTES, DownloadReply, Open, PlayEvent, PlayRequest, WatchEvent,
};
use mumina_net::{STREAM_PRIORITY_BULK, quinn, read_cbor_frame, write_cbor_frame};
use serde_bytes::{ByteBuf, Bytes as CborBytes};
use tokio::sync::Semaphore;

use crate::StreamPeer;
use crate::hub::{Hub, Seat, describe};
use crate::instance::{Input, frame};
use crate::outbox::Next;

/// How long an app may take to say what it wants.
const OPEN_TIMEOUT: Duration = Duration::from_secs(10);
/// Pause between two updates for watchers, so that a busy game doesn't flood them.
const WATCH_PAUSE: Duration = Duration::from_millis(150);
/// Messages of one player that may wait for the game.
const WAITING_MESSAGES: usize = 256;

struct LeaveGuard<'a> {
    hub: &'a Hub,
    seat: Seat,
}

impl Drop for LeaveGuard<'_> {
    fn drop(&mut self) {
        self.hub.leave(&self.seat);
    }
}

pub(crate) async fn serve(
    hub: &Arc<Hub>,
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    peer: StreamPeer,
) {
    let open = tokio::time::timeout(OPEN_TIMEOUT, read_cbor_frame::<Open>(&mut recv)).await;
    let Ok(Ok(Some(open))) = open else { return };
    // Every error here means that the app is gone.
    let _ = match open {
        Open::Watch => watch(hub, &mut send, &mut recv, &peer).await,
        Open::Download { game, digest } => download(hub, &mut send, &game, digest).await,
        Open::Play { game, digest, room } => match hub.join(&peer, &game, digest, room) {
            Ok(seat) => {
                let guard = LeaveGuard { hub, seat };
                play(&mut send, recv, &guard.seat).await
            }
            Err(reason) => write_cbor_frame(&mut send, &PlayEvent::Refused(reason)).await,
        },
    };
    let _ = send.finish();
}

type Done = Result<(), mumina_net::NetError>;

/// Send `new` if it isn't what was sent last.
async fn update<T: PartialEq>(
    send: &mut quinn::SendStream,
    sent: &mut Option<T>,
    new: T,
    event: impl FnOnce(&T) -> WatchEvent,
) -> Done {
    if sent.as_ref() != Some(&new) {
        write_cbor_frame(send, &event(&new)).await?;
        *sent = Some(new);
    }
    Ok(())
}

async fn watch(
    hub: &Hub,
    send: &mut quinn::SendStream,
    recv: &mut quinn::RecvStream,
    peer: &StreamPeer,
) -> Done {
    let mut changes = hub.changes();
    let (mut games, mut activities, mut waiting) = (None, None, None);
    let mut gone = std::pin::pin!(async move {
        let _ = recv.read_to_end(16).await;
    });
    loop {
        changes.borrow_and_update();
        let offered = hub.games();
        let list: Vec<_> = offered.iter().map(|g| describe(g)).collect();
        if games.as_ref() != Some(&list) {
            update(send, &mut games, list, |g| WatchEvent::Games(g.clone())).await?;
            for game in offered.iter().filter(|g| !g.icon.is_empty()) {
                let icon = WatchEvent::Icon {
                    game: game.manifest.id.clone(),
                    png: ByteBuf::from(game.icon.clone()),
                };
                write_cbor_frame(send, &icon).await?;
            }
        }
        update(send, &mut activities, hub.activities(), |a| {
            WatchEvent::Activities(a.clone())
        })
        .await?;
        update(send, &mut waiting, hub.waiting(peer.account_id), |w| {
            WatchEvent::Waiting(w.clone())
        })
        .await?;
        tokio::select! {
            () = &mut gone => return Ok(()),
            changed = changes.changed() => if changed.is_err() { return Ok(()) },
        }
        tokio::time::sleep(WATCH_PAUSE).await;
    }
}

async fn download(hub: &Hub, send: &mut quinn::SendStream, game: &str, digest: [u8; 32]) -> Done {
    let _ = send.set_priority(STREAM_PRIORITY_BULK);
    let Some(game) = hub.game(game).filter(|g| g.digest == digest) else {
        let reason = "The server doesn't have this version of the game any more.".into();
        return write_cbor_frame(send, &DownloadReply::Refused(reason)).await;
    };
    let bytes = game.download.len() as u64;
    write_cbor_frame(send, &DownloadReply::Sending { bytes }).await?;
    for chunk in game.download.chunks(DOWNLOAD_CHUNK_BYTES) {
        write_cbor_frame(send, &CborBytes::new(chunk)).await?;
    }
    Ok(())
}

async fn write(send: &mut quinn::SendStream, frame: &Bytes) -> bool {
    send.write_all(frame).await.is_ok()
}

async fn play(send: &mut quinn::SendStream, mut recv: quinn::RecvStream, seat: &Seat) -> Done {
    let joined = PlayEvent::Joined {
        player: seat.player.clone(),
        room: seat.room_name.clone().map(|name| (seat.room, name)),
    };
    write_cbor_frame(send, &joined).await?;
    let writer = async {
        loop {
            match seat.outbox.next().await {
                Next::Frame(frame) => {
                    if !write(send, &frame).await {
                        return;
                    }
                }
                Next::End(reason) => {
                    if let Some(frame) = frame(&PlayEvent::Ended(reason)) {
                        write(send, &frame).await;
                    }
                    return;
                }
            }
        }
    };
    let turns = Arc::new(Semaphore::new(WAITING_MESSAGES));
    let reader = async {
        loop {
            // A player who sends faster than the game can handle waits here, not the game.
            let Ok(turn) = Arc::clone(&turns).acquire_owned().await else {
                return;
            };
            let Ok(Some(PlayRequest::Message(data))) = read_cbor_frame(&mut recv).await else {
                return;
            };
            if data.len() > MAX_MESSAGE_BYTES {
                return;
            }
            let message = Input::Message(seat.player.id, data.into_vec(), turn);
            match seat.inputs.try_send(message) {
                Ok(()) => {}
                Err(std::sync::mpsc::TrySendError::Full(_)) => {
                    // Drop excess messages rather than blocking a Tokio worker thread.
                }
                Err(std::sync::mpsc::TrySendError::Disconnected(_)) => {
                    // The game is over, and the writer still has to say why.
                    pending::<()>().await;
                }
            }
        }
    };
    tokio::select! {
        () = writer => {}
        () = reader => {}
    }
    Ok(())
}
