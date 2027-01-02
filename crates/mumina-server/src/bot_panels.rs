//! `StreamKind::BotPanel`: relays bot panels and the requests people send to bots.
//!
//! Bots publish a panel (a music player ...); the hub keeps the latest one per bot session and
//! pushes it to every open BotPanel stream. Requests are forwarded to the bot's publishing stream
//! with the sender's authenticated session id and nickname, and the bot's answer goes back to that
//! session only. The server never looks inside panels, requests or responses.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use mumina_protocol::{BotPanel, BotPanelEntry, BotPanelFrame, BotPanelResponse, SessionId};
use tokio::sync::mpsc;
use tracing::debug;

/// Frames queued per stream before broadcasts to it start waiting.
const STREAM_QUEUE: usize = 64;
/// How long a broadcast waits for one stuck stream.
const SEND_TIMEOUT: Duration = Duration::from_secs(2);

/// Shared registry of open BotPanel streams and published panels.
#[derive(Clone, Default)]
pub struct BotPanelHub {
    inner: Arc<Mutex<Hub>>,
}

#[derive(Default)]
struct Hub {
    next_stream: u64,
    streams: HashMap<u64, StreamSlot>,
    panels: HashMap<SessionId, StoredPanel>,
}

struct StreamSlot {
    session_id: SessionId,
    tx: mpsc::Sender<BotPanelFrame>,
}

struct StoredPanel {
    panel: BotPanel,
    at: Instant,
    /// The stream that published it (requests to the bot go there).
    stream: u64,
}

impl StoredPanel {
    fn entry(&self, bot_session_id: SessionId) -> BotPanelEntry {
        BotPanelEntry {
            bot_session_id,
            age_ms: u32::try_from(self.at.elapsed().as_millis()).unwrap_or(u32::MAX),
            panel: self.panel.clone(),
        }
    }
}

type Targets = Vec<mpsc::Sender<BotPanelFrame>>;

impl BotPanelHub {
    fn lock(&self) -> MutexGuard<'_, Hub> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Add a stream and queue the current panels on it (under the lock, so no update can
    /// overtake the snapshot).
    fn register(&self, session_id: SessionId, tx: mpsc::Sender<BotPanelFrame>) -> u64 {
        let mut hub = self.lock();
        hub.next_stream += 1;
        let id = hub.next_stream;
        let panels = hub
            .panels
            .iter()
            .map(|(sid, stored)| stored.entry(*sid))
            .collect();
        // The queue is empty, so this cannot fail for lack of room.
        let _ = tx.try_send(BotPanelFrame::Snapshot { panels });
        hub.streams.insert(id, StreamSlot { session_id, tx });
        id
    }

    /// Remove a stream; returns the bot whose panel went with it, and who to tell.
    fn unregister(&self, stream: u64) -> Option<(SessionId, Targets)> {
        let mut hub = self.lock();
        let slot = hub.streams.remove(&stream)?;
        let owned = hub
            .panels
            .get(&slot.session_id)
            .is_some_and(|p| p.stream == stream);
        if !owned {
            return None;
        }
        hub.panels.remove(&slot.session_id);
        Some((slot.session_id, hub.all_targets(None)))
    }

    fn publish(
        &self,
        stream: u64,
        session_id: SessionId,
        panel: BotPanel,
    ) -> (BotPanelFrame, Targets) {
        let mut hub = self.lock();
        let stored = StoredPanel {
            panel,
            at: Instant::now(),
            stream,
        };
        let frame = BotPanelFrame::Updated(stored.entry(session_id));
        hub.panels.insert(session_id, stored);
        (frame, hub.all_targets(Some(stream)))
    }

    fn retract(&self, session_id: SessionId) -> Option<Targets> {
        let mut hub = self.lock();
        hub.panels.remove(&session_id)?;
        Some(hub.all_targets(None))
    }

    /// The stream that published `bot_session_id`'s panel.
    fn bot_stream(&self, bot_session_id: SessionId) -> Option<mpsc::Sender<BotPanelFrame>> {
        let hub = self.lock();
        let stored = hub.panels.get(&bot_session_id)?;
        hub.streams.get(&stored.stream).map(|s| s.tx.clone())
    }

    fn streams_of(&self, session_id: SessionId) -> Targets {
        self.lock()
            .streams
            .values()
            .filter(|s| s.session_id == session_id)
            .map(|s| s.tx.clone())
            .collect()
    }

    /// Number of published panels (for tests and diagnostics).
    #[must_use]
    pub fn panel_count(&self) -> usize {
        self.lock().panels.len()
    }
}

impl Hub {
    fn all_targets(&self, except: Option<u64>) -> Targets {
        self.streams
            .iter()
            .filter(|(id, _)| Some(**id) != except)
            .map(|(_, s)| s.tx.clone())
            .collect()
    }
}

async fn send_all(targets: Targets, frame: BotPanelFrame) {
    for tx in targets {
        let _ = tokio::time::timeout(SEND_TIMEOUT, tx.send(frame.clone())).await;
    }
}

/// The authenticated peer on the other end of a BotPanel stream.
pub struct PanelPeer {
    pub session_id: SessionId,
    pub nickname: String,
    pub is_bot: bool,
}

use crate::transport::{PeerRecv, PeerSend};

pub async fn handle_bot_panel_stream(
    mut send: PeerSend,
    mut recv: PeerRecv,
    mut peer: PanelPeer,
    hub: BotPanelHub,
    state: Arc<tokio::sync::RwLock<crate::state::ServerState>>,
) {
    let (tx, mut rx) = mpsc::channel::<BotPanelFrame>(STREAM_QUEUE);
    let stream = hub.register(peer.session_id, tx.clone());

    let writer = tokio::spawn(async move {
        while let Some(frame) = rx.recv().await {
            if send.write_cbor_frame(&frame).await.is_err() {
                break;
            }
        }
        send.finish().await;
    });

    while let Ok(Some(frame)) = recv.read_cbor_frame::<BotPanelFrame>().await {
        if matches!(
            frame,
            BotPanelFrame::Publish(_)
                | BotPanelFrame::Retract
                | BotPanelFrame::Request { .. }
                | BotPanelFrame::Respond { .. }
        ) {
            let guard = state.read().await;
            let Some(session) = guard.sessions.get(&peer.session_id) else {
                break;
            };
            peer.nickname.clone_from(&session.peer.display_name);
            peer.is_bot = session.peer.is_bot;
        }
        on_frame(frame, stream, &peer, &hub, &tx).await;
    }

    if let Some((bot_session_id, targets)) = hub.unregister(stream) {
        send_all(targets, BotPanelFrame::Removed { bot_session_id }).await;
    }
    drop(tx);
    // Let queued frames (an error reply ...) drain before the stream goes away.
    let _ = tokio::time::timeout(SEND_TIMEOUT, writer).await;
}

async fn on_frame(
    frame: BotPanelFrame,
    stream: u64,
    peer: &PanelPeer,
    hub: &BotPanelHub,
    own: &mpsc::Sender<BotPanelFrame>,
) {
    let refuse = |request_id: Option<u64>, message: &str| BotPanelFrame::Error {
        request_id,
        message: message.to_string(),
    };
    match frame {
        BotPanelFrame::Publish(panel) => {
            if !peer.is_bot {
                let _ = own.send(refuse(None, "only bots publish panels")).await;
                return;
            }
            let (update, targets) = hub.publish(stream, peer.session_id, panel);
            send_all(targets, update).await;
        }
        BotPanelFrame::Retract => {
            if let Some(targets) = hub.retract(peer.session_id) {
                send_all(
                    targets,
                    BotPanelFrame::Removed {
                        bot_session_id: peer.session_id,
                    },
                )
                .await;
            }
        }
        BotPanelFrame::Request {
            bot_session_id,
            request_id,
            request,
        } => match hub.bot_stream(bot_session_id) {
            Some(bot) => {
                let incoming = BotPanelFrame::Incoming {
                    from_session_id: peer.session_id,
                    from_nickname: peer.nickname.clone(),
                    request_id,
                    request,
                };
                if tokio::time::timeout(SEND_TIMEOUT, bot.send(incoming))
                    .await
                    .map_or(true, |r| r.is_err())
                {
                    let _ = own
                        .send(failed_reply(bot_session_id, request_id, "the bot is busy"))
                        .await;
                }
            }
            None => {
                let _ = own
                    .send(failed_reply(
                        bot_session_id,
                        request_id,
                        "that bot has no panel (it may have left)",
                    ))
                    .await;
            }
        },
        BotPanelFrame::Respond {
            to_session_id,
            request_id,
            response,
        } => {
            if !peer.is_bot {
                let _ = own
                    .send(refuse(Some(request_id), "only bots answer requests"))
                    .await;
                return;
            }
            let reply = BotPanelFrame::Reply {
                bot_session_id: peer.session_id,
                request_id,
                response,
            };
            send_all(hub.streams_of(to_session_id), reply).await;
        }
        other => {
            debug!(
                session_id = peer.session_id,
                ?other,
                "ignoring a server-only BotPanel frame"
            );
        }
    }
}

fn failed_reply(bot_session_id: SessionId, request_id: u64, message: &str) -> BotPanelFrame {
    BotPanelFrame::Reply {
        bot_session_id,
        request_id,
        response: BotPanelResponse::Failed {
            message: message.to_string(),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::MusicPanel;

    fn music() -> BotPanel {
        BotPanel::Music(MusicPanel::default())
    }

    #[tokio::test]
    async fn new_streams_get_a_snapshot_and_a_bot_stream_owns_its_panel() {
        let hub = BotPanelHub::default();
        let (bot_tx, mut bot_rx) = mpsc::channel(8);
        let bot_stream = hub.register(7, bot_tx);
        assert!(matches!(
            bot_rx.recv().await,
            Some(BotPanelFrame::Snapshot { panels }) if panels.is_empty()
        ));

        let (frame, targets) = hub.publish(bot_stream, 7, music());
        assert!(
            targets.is_empty(),
            "the publisher is not told about its own panel"
        );
        assert!(matches!(
            frame,
            BotPanelFrame::Updated(BotPanelEntry {
                bot_session_id: 7,
                ..
            })
        ));

        let (client_tx, mut client_rx) = mpsc::channel(8);
        let client_stream = hub.register(3, client_tx);
        match client_rx.recv().await {
            Some(BotPanelFrame::Snapshot { panels }) => {
                assert_eq!(panels.len(), 1);
                assert_eq!(panels[0].bot_session_id, 7);
            }
            other => panic!("expected a snapshot, got {other:?}"),
        }
        assert!(hub.bot_stream(7).is_some());
        assert_eq!(hub.streams_of(3).len(), 1);

        // A client stream closing takes no panel with it; the bot's does.
        assert!(hub.unregister(client_stream).is_none());
        let (gone, targets) = hub.unregister(bot_stream).expect("bot panel removed");
        assert_eq!(gone, 7);
        assert!(targets.is_empty());
        assert_eq!(hub.panel_count(), 0);
    }
}
