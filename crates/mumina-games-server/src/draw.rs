//! Draw & Guess rooms on `StreamKind::DrawGame`.
//!
//! The pure state machine is [`mumina_draw::DrawGame`]; [`Rooms`] maps sessions to games and
//! queues what each player gets to see; this module runs the streams and the timers.
//!
//! The rooms' lock is synchronous and never held across an `.await`: word lists load before it
//! is taken, and a guesser's hat is rolled after it is released, in the task that
//! [`DrawRoomHub::reward_solvers`] feeds.
//!
//! Rules (small trusted groups):
//! - anyone can open a room and anyone can join it, whatever channel they are in;
//! - a session plays in at most one room; entering another leaves the first;
//! - a room closes when its last player leaves.

use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use mumina_chicken::hats::hat_name;
use mumina_draw::wire::{DrawChatKind, DrawGameEvent, DrawGameRequest, DrawRoomOpen};
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::SessionId;
use tokio::sync::mpsc;

use crate::StreamPeer;
use crate::coop::Coop;
use crate::room_list::RoomList;
use crate::store::GameStore;

mod rooms;
#[cfg(test)]
mod tests;
pub(crate) mod word_lists;

use rooms::{Door, Guest, Rooms, Solver, StartWords};

/// How often running games are checked for expired timers and due hints.
const TICK_INTERVAL: Duration = Duration::from_millis(200);
const OPEN_TIMEOUT: Duration = Duration::from_secs(5);
/// Events waiting for one player. Whoever falls further behind gets the whole game again.
const QUEUE: usize = 256;

/// The Draw & Guess rooms of one server.
pub(crate) struct DrawRoomHub {
    rooms: Mutex<Rooms>,
    list: RoomList,
    /// Where correct guesses go, once somebody hands out hats for them.
    solvers: OnceLock<mpsc::UnboundedSender<Solver>>,
}

impl DrawRoomHub {
    pub(crate) fn new() -> Arc<Self> {
        let list = RoomList::new();
        Arc::new(Self {
            rooms: Mutex::new(Rooms::new(list.sender())),
            list,
            solvers: OnceLock::new(),
        })
    }

    fn rooms(&self) -> MutexGuard<'_, Rooms> {
        self.rooms.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Serve one `StreamKind::DrawGame` stream until it closes.
    pub(crate) async fn serve(
        &self,
        mut send: quinn::SendStream,
        mut recv: quinn::RecvStream,
        peer: StreamPeer,
        store: &GameStore,
    ) {
        let opening = tokio::time::timeout(OPEN_TIMEOUT, read_cbor_frame(&mut recv)).await;
        let Ok(Ok(Some(opening))) = opening else {
            return;
        };
        let door = match opening {
            DrawRoomOpen::List => {
                let rooms = DrawGameEvent::Rooms(self.rooms().summaries());
                let _ = write_cbor_frame(&mut send, &rooms).await;
                let _ = send.finish();
                return;
            }
            DrawRoomOpen::Watch => {
                let rooms = move || async move { DrawGameEvent::Rooms(self.rooms().summaries()) };
                self.list.serve(send, peer.session_id, rooms).await;
                return;
            }
            DrawRoomOpen::Create { name } => Door::New { name },
            DrawRoomOpen::Join { room_id } => Door::Room(room_id),
        };
        let id = peer.session_id;
        let guest = Guest {
            session_id: id,
            account_id: peer.account_id,
            name: peer.display_name,
            is_bot: peer.is_bot,
        };
        let (queue, mut events) = mpsc::channel(QUEUE);
        let entered = self.rooms().enter(guest, door, queue, Instant::now());
        let token = match entered {
            Ok(token) => token,
            Err(text) => {
                let _ = write_cbor_frame(&mut send, &DrawGameEvent::Error(text)).await;
                let _ = send.finish();
                return;
            }
        };
        let reader = async {
            while let Ok(Some(request)) = read_cbor_frame(&mut recv).await {
                self.request(id, token, request, store).await;
            }
        };
        // Also ends when the session's next stream takes the seat, which drops the queue.
        let writer = async {
            while let Some(event) = events.recv().await {
                if write_cbor_frame(&mut send, &event).await.is_err() {
                    return;
                }
            }
            let _ = send.finish();
        };
        tokio::select! { () = reader => {}, () = writer => {} }
        self.rooms().leave(id, Some(token), Instant::now());
    }

    async fn request(
        &self,
        id: SessionId,
        token: u64,
        request: DrawGameRequest,
        store: &GameStore,
    ) {
        let mut start_words = None;
        let list = match request {
            DrawGameRequest::Start => self.rooms().list_for_start(id),
            _ => None,
        };
        if let Some((room_id, list_id)) = list {
            match store.draw_words_for_game(list_id).await {
                Ok(words) => {
                    start_words = words.map(|words| StartWords {
                        room_id,
                        list_id,
                        words,
                    });
                }
                Err(err) => {
                    let text = word_lists::explain(err);
                    self.rooms().tell(id, DrawChatKind::Error, text);
                    return;
                }
            }
        }
        let solved = self
            .rooms()
            .request(id, token, request, start_words, Instant::now());
        if let Some(solvers) = self.solvers.get() {
            for solver in solved {
                let _ = solvers.send(solver);
            }
        }
    }

    /// `id` disconnected.
    pub(crate) fn disconnected(&self, id: SessionId) {
        self.rooms().leave(id, None, Instant::now());
    }

    pub(crate) fn rename(&self, id: SessionId, name: &str) {
        self.rooms().rename(id, name, Instant::now());
    }

    /// Run game timers until aborted.
    pub(crate) async fn run_timers(self: Arc<Self>) {
        let mut interval = tokio::time::interval(TICK_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            self.rooms().tick(Instant::now());
        }
    }

    /// Let everybody who guesses a word from now on maybe find a hat for their chicken, until
    /// aborted.
    pub(crate) async fn reward_solvers(self: Arc<Self>, coop: Arc<Coop>) {
        let (solvers, mut solved) = mpsc::unbounded_channel();
        if self.solvers.set(solvers).is_err() {
            return;
        }
        while let Some(solver) = solved.recv().await {
            if let Some(hat) = coop.hat_drop(solver.account_id).await {
                let text = format!("You found a {} for your chicken!", hat_name(hat));
                self.rooms()
                    .tell(solver.session_id, DrawChatKind::System, text);
            }
        }
    }
}
