//! The client side of the optional games (racing, pet chickens, Draw & Guess) on top of
//! `mumina-client-core`.
//!
//! [`GamesClient`] watches the controller's sessions and holds all game state, so a client
//! built without this crate (Android) runs nothing for the games and ignores their events.

pub mod coop;
pub mod draw_game;
pub mod racing;
mod rooms;

use std::sync::{Arc, OnceLock, Weak};

use mumina_client_core::{ClientController, ClientSession, Cues, SessionSignal, install_cue_synth};
use mumina_draw::wire::DrawRoomSummary;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::{Mutex, broadcast};
use tokio::task::{AbortHandle, JoinHandle};

pub use coop::{
    CLUCK_MAX, ChickenSfx, CluckRecording, Coop, CoopView, battle_event_sfx, battle_result_sfx,
    element_sfx,
};
pub use draw_game::{DrawClock, DrawGameEnvelope, DrawGameView, LocalDrawGame};
pub use mumina_chicken as chicken;

/// Something happened in a game.
#[derive(Debug, Clone)]
#[allow(clippy::large_enum_variant)] // Few and short-lived; a box would only move the copy.
pub enum GameEvent {
    /// A Draw & Guess event for the game window.
    DrawGame(DrawGameEnvelope),
    /// The race rooms on the server, sent when they change. `opened` are those somebody else
    /// just opened.
    RaceRooms {
        rooms: Vec<mumina_racing::wire::LobbySummary>,
        opened: Vec<mumina_racing::wire::LobbySummary>,
    },
}

/// The games' part of what a client shows. The controller sends
/// `ControllerEvent::StateChanged` whenever it changed.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GamesSnapshot {
    /// Open Draw & Guess rooms.
    pub draw_rooms: Vec<DrawRoomSummary>,
    /// The Draw & Guess room we are in.
    pub draw_room_id: Option<u32>,
}

/// The games on top of a [`ClientController`]. Clones share everything.
#[derive(Clone)]
pub struct GamesClient {
    inner: Arc<Inner>,
}

struct Inner {
    controller: Arc<ClientController>,
    cues: Cues,
    draw: Mutex<draw_game::DrawState>,
    audible: coop::Audible,
    events: broadcast::Sender<GameEvent>,
    follower: OnceLock<AbortHandle>,
}

impl Drop for Inner {
    fn drop(&mut self) {
        if let Some(follower) = self.follower.get() {
            follower.abort();
        }
    }
}

impl GamesClient {
    /// Follow `controller`'s sessions from now on. Call it inside a tokio runtime.
    #[must_use]
    pub fn new(controller: Arc<ClientController>) -> Self {
        install_cue_synth(coop::synth_cue);
        // Roomy: Draw & Guess strokes stream through here (a lagging UI resyncs its canvas).
        let (events, _) = broadcast::channel(1024);
        let signals = controller.session_signals();
        let cues = controller.cues();
        let inner = Arc::new(Inner {
            controller,
            cues,
            draw: Mutex::default(),
            audible: coop::Audible::default(),
            events,
            follower: OnceLock::new(),
        });
        // The task only holds a weak reference, so it ends with the last clone.
        let follower = tokio::spawn(follow_sessions(Arc::downgrade(&inner), signals));
        let _ = inner.follower.set(follower.abort_handle());
        Self { inner }
    }

    /// The controller underneath.
    #[must_use]
    pub fn controller(&self) -> &Arc<ClientController> {
        &self.inner.controller
    }

    #[must_use]
    pub fn subscribe(&self) -> broadcast::Receiver<GameEvent> {
        self.inner.events.subscribe()
    }

    pub async fn snapshot(&self) -> GamesSnapshot {
        let draw = self.inner.draw().await;
        GamesSnapshot {
            draw_rooms: draw.rooms.clone(),
            draw_room_id: draw.game.room_id(),
        }
    }
}

/// Aborts its task when dropped.
struct Task(JoinHandle<()>);

impl Drop for Task {
    fn drop(&mut self) {
        self.0.abort();
    }
}

/// Keep the game state in step with the session, and hear about rooms while one runs.
async fn follow_sessions(client: Weak<Inner>, mut signals: UnboundedReceiver<SessionSignal>) {
    // The controller may be connected already.
    let mut next = match client.upgrade() {
        Some(inner) => inner.controller.active_session().await,
        None => return,
    }
    .map(|session| SessionSignal::Connected {
        session,
        reconnected: false,
    });
    let mut current: Option<(Arc<ClientSession>, Vec<Task>)> = None;
    loop {
        let signal = match next.take() {
            Some(signal) => signal,
            None => match signals.recv().await {
                Some(signal) => signal,
                None => return,
            },
        };
        let Some(inner) = client.upgrade() else {
            return;
        };
        match signal {
            SessionSignal::Connected { session, .. } => {
                // The session that already ran may still have its own signal waiting.
                let known = current
                    .as_ref()
                    .is_some_and(|(running, _)| Arc::ptr_eq(running, &session));
                if known {
                    continue;
                }
                inner.draw().await.rooms.clear();
                let offered = session.capabilities();
                let mut watches = Vec::new();
                if offered.racing {
                    watches.push(Task(tokio::spawn(racing::rooms::watch_lobbies(
                        Arc::clone(&session),
                        Arc::clone(&inner.controller),
                        inner.events.clone(),
                    ))));
                }
                if offered.draw {
                    watches.push(Task(tokio::spawn(draw_game::watch_rooms(
                        Arc::downgrade(&inner),
                        Arc::clone(&session),
                    ))));
                }
                current = Some((session, watches));
            }
            SessionSignal::Ended => {
                current = None;
                // Looking is enough to give up what belonged to it.
                drop(inner.draw().await);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("mumina-games-{tag}-{}", std::process::id()))
    }

    #[tokio::test]
    async fn an_offline_client_has_no_games_and_lets_go_of_its_controller() {
        fn shared<T: Clone + Send + Sync>(_: &T) {}
        let dir = temp_dir("offline");
        let controller = Arc::new(ClientController::open_in_dir(&dir).unwrap());
        let games = GamesClient::new(Arc::clone(&controller));
        shared(&games);
        // Let the follower run.
        tokio::task::yield_now().await;
        assert_eq!(games.snapshot().await, GamesSnapshot::default());
        assert!(
            games
                .draw_game_request(mumina_draw::wire::DrawGameRequest::Start)
                .await
                .is_err()
        );
        assert!(games.join_draw_room(1).await.is_err());
        assert!(games.refresh_draw_rooms().await.is_err());
        drop(games.clone());
        assert!(Arc::strong_count(&controller) > 1);
        drop(games);
        tokio::task::yield_now().await;
        assert_eq!(Arc::strong_count(&controller), 1, "nothing keeps it alive");
        let _ = std::fs::remove_dir_all(dir);
    }
}
