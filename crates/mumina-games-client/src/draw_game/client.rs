//! Draw & Guess rooms: watch the room list, play in one room over its own stream, keep the local
//! game mirror ([`LocalDrawGame`]) and surface game events to the UI as [`GameEvent::DrawGame`].

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use mumina_audio::SoundCue;
use mumina_client_core::{ClientError, ClientSession};
use mumina_draw::wire::{
    DrawChatKind, DrawGameEvent, DrawGameRequest, DrawRoomOpen, DrawRoomSummary,
    DrawWordListRequest, DrawWordListResponse,
};
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{SessionId, StreamKind};
use tokio::sync::{MutexGuard, mpsc};

use super::{DrawGameEnvelope, DrawGameView, LocalDrawGame};
use crate::rooms::{Room, RoomWatch};
use crate::{GameEvent, GamesClient, Inner, Task};

const TIMEOUT: Duration = Duration::from_secs(8);
/// Requests waiting for the network. The window sends drawing in batches, one after another.
const REQUEST_QUEUE: usize = 32;

const NOT_CONNECTED: &str = "You are not connected to a server.";
const NO_ANSWER: &str = "The server did not answer.";
const CLOSED: &str = "The room has closed.";

/// The rooms, and the one we play in.
#[derive(Default)]
pub(crate) struct DrawState {
    pub(crate) game: LocalDrawGame,
    pub(crate) rooms: Vec<DrawRoomSummary>,
    link: Option<Link>,
    links: u64,
}

/// The stream of our room. Dropping it leaves the room.
struct Link {
    number: u64,
    session: Weak<ClientSession>,
    requests: mpsc::Sender<DrawGameRequest>,
    _task: Task,
}

impl DrawState {
    /// Leave the room, if we are in one.
    fn leave(&mut self) -> bool {
        self.link = None;
        self.game.reset()
    }

    /// Give up what belongs to another session than the running one.
    fn follow(&mut self, active: Option<&Arc<ClientSession>>) {
        let ours = |link: &Link| {
            active.is_some_and(|session| std::ptr::eq(link.session.as_ptr(), Arc::as_ptr(session)))
        };
        if !self.link.as_ref().is_some_and(ours) {
            self.leave();
        }
        if active.is_none() {
            self.rooms.clear();
        }
    }
}

impl Room for DrawRoomSummary {
    type Request = DrawRoomOpen;
    type Event = DrawGameEvent;
    const KIND: StreamKind = StreamKind::DrawGame;
    const WATCH: DrawRoomOpen = DrawRoomOpen::Watch;

    fn list(event: DrawGameEvent) -> Option<Vec<Self>> {
        match event {
            DrawGameEvent::Rooms(rooms) => Some(rooms),
            _ => None,
        }
    }

    fn id(&self) -> u32 {
        self.room_id
    }

    fn host(&self) -> SessionId {
        self.host_session_id
    }
}

/// Keep `DrawState::rooms` current and announce new ones, until the session ends.
pub(crate) async fn watch_rooms(client: Weak<Inner>, session: Arc<ClientSession>) {
    let mut watch = RoomWatch::<DrawRoomSummary>::new(session);
    while let Some((rooms, opened)) = watch.next().await {
        let Some(inner) = client.upgrade() else {
            return;
        };
        if !opened.is_empty() {
            inner
                .controller
                .announce_cue(SoundCue::DrawGameStarted)
                .await;
        }
        inner.set_rooms(rooms).await;
    }
}

impl GamesClient {
    /// Browse and manage the connected server's saved Draw & Guess word lists.
    pub async fn draw_word_list_request(
        &self,
        request: DrawWordListRequest,
    ) -> Result<DrawWordListResponse, ClientError> {
        let (session, _) = self.inner.controller.active_session_and_pubkey().await?;
        tokio::time::timeout(TIMEOUT, async {
            let (mut send, mut recv) = session.open_stream(StreamKind::DrawWordLists).await?;
            write_cbor_frame(&mut send, &request).await?;
            let _ = send.finish();
            match read_cbor_frame(&mut recv).await? {
                Some(DrawWordListResponse::Error(message)) => {
                    Err(ClientError::DrawWordList(message))
                }
                Some(response) => Ok(response),
                None => Err(ClientError::DrawWordList(
                    "The word list stream closed before the server replied.".into(),
                )),
            }
        })
        .await
        .map_err(|_| ClientError::DrawWordList("The word list request timed out.".into()))?
    }

    /// Ask for the room list now. It also follows changes on its own.
    ///
    /// # Errors
    /// A sentence for the user.
    pub async fn refresh_draw_rooms(&self) -> Result<(), String> {
        let session = self.draw_session().await?;
        let (_, _, first) = open_room_stream(&session, &DrawRoomOpen::List).await?;
        match first {
            DrawGameEvent::Rooms(rooms) => {
                self.inner.set_rooms(rooms).await;
                Ok(())
            }
            DrawGameEvent::Error(text) => Err(text),
            _ => Err(NO_ANSWER.into()),
        }
    }

    /// Open a room and join it as its host. Any other room is left.
    ///
    /// # Errors
    /// A sentence for the user; we stay in the room we were in, if any.
    pub async fn create_draw_room(&self, name: String) -> Result<(), String> {
        self.enter_draw_room(DrawRoomOpen::Create { name }).await
    }

    /// Join a room. Any other room is left.
    ///
    /// # Errors
    /// See [`Self::create_draw_room`].
    pub async fn join_draw_room(&self, room_id: u32) -> Result<(), String> {
        self.enter_draw_room(DrawRoomOpen::Join { room_id }).await
    }

    async fn enter_draw_room(&self, opening: DrawRoomOpen) -> Result<(), String> {
        let session = self.draw_session().await?;
        let (send, recv, first) = open_room_stream(&session, &opening).await?;
        let at = Instant::now();
        if let DrawGameEvent::Error(text) = first {
            return Err(text);
        }
        let mut draw = self.inner.draw.lock().await;
        draw.leave();
        draw.links += 1;
        let number = draw.links;
        let (requests, queue) = mpsc::channel(REQUEST_QUEUE);
        let client = Arc::downgrade(&self.inner);
        draw.link = Some(Link {
            number,
            session: Arc::downgrade(&session),
            requests,
            _task: Task(tokio::spawn(play(
                client, number, send, recv, first, at, queue,
            ))),
        });
        Ok(())
    }

    async fn draw_session(&self) -> Result<Arc<ClientSession>, String> {
        let session = self.inner.controller.active_session().await;
        session.ok_or_else(|| NOT_CONNECTED.into())
    }

    /// Send a game request to our room. Our own drawing is applied to the local canvas
    /// immediately (the server echoes it to everyone else only).
    ///
    /// # Errors
    /// A sentence for the user when we are in no room.
    pub async fn draw_game_request(&self, request: DrawGameRequest) -> Result<(), String> {
        let requests = {
            let mut draw = self.inner.draw().await;
            let Some(link) = &draw.link else {
                return Err("You are not in a Draw & Guess room.".into());
            };
            let requests = link.requests.clone();
            if let DrawGameRequest::Draw { ops } = &request {
                draw.game.apply_own_ops(ops);
            }
            requests
        };
        // Waits while the network is slow, outside the lock.
        requests.send(request).await.map_err(|_| CLOSED.to_owned())
    }

    /// Leave our room, if any (game window closed).
    pub async fn leave_draw_game(&self) {
        let left = self.inner.draw.lock().await.leave();
        if left {
            self.inner.controller.publish_state().await;
        }
    }

    /// Our game, its canvas and recent game chat (for a game window that just opened).
    pub async fn draw_game_view(&self) -> DrawGameView {
        self.inner.draw().await.game.view(Instant::now())
    }
}

/// Open a room stream and wait for its first event.
async fn open_room_stream(
    session: &ClientSession,
    opening: &DrawRoomOpen,
) -> Result<(quinn::SendStream, quinn::RecvStream, DrawGameEvent), String> {
    let answer = tokio::time::timeout(TIMEOUT, async {
        let (mut send, mut recv) = session.open_stream(StreamKind::DrawGame).await?;
        write_cbor_frame(&mut send, opening).await?;
        let first = read_cbor_frame(&mut recv).await?;
        Ok::<_, ClientError>((send, recv, first))
    });
    match answer.await {
        Ok(Ok((send, recv, Some(first)))) => Ok((send, recv, first)),
        Ok(Err(err)) => Err(err.to_string()),
        Ok(Ok(_)) | Err(_) => Err(NO_ANSWER.into()),
    }
}

/// Run the stream of our room until it ends.
async fn play(
    client: Weak<Inner>,
    number: u64,
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    first: DrawGameEvent,
    at: Instant,
    mut queue: mpsc::Receiver<DrawGameRequest>,
) {
    let writer = async {
        while let Some(request) = queue.recv().await {
            if write_cbor_frame(&mut send, &request).await.is_err() {
                return;
            }
        }
    };
    let reader = async {
        let (mut event, mut at) = (first, at);
        loop {
            let over = matches!(event, DrawGameEvent::Error(_));
            let Some(inner) = client.upgrade() else {
                return;
            };
            inner.on_draw_game_event(number, event, at).await;
            drop(inner);
            if over {
                return;
            }
            event = match read_cbor_frame(&mut recv).await {
                Ok(Some(event)) => event,
                _ => DrawGameEvent::Error(CLOSED.into()),
            };
            at = Instant::now();
        }
    };
    // A failed write also ends the reading side, which has the last word.
    tokio::pin!(reader);
    tokio::select! {
        () = &mut reader => {}
        () = writer => reader.await,
    }
}

impl Inner {
    /// The game state, without a room whose session has just ended.
    pub(crate) async fn draw(&self) -> MutexGuard<'_, DrawState> {
        // Locked first: no new session's room can get in while we look.
        let mut draw = self.draw.lock().await;
        draw.follow(self.controller.active_session().await.as_ref());
        draw
    }

    async fn set_rooms(&self, rooms: Vec<DrawRoomSummary>) {
        self.draw.lock().await.rooms = rooms;
        self.controller.publish_state().await;
    }

    /// Apply a game event from room stream `number` and tell the UI.
    async fn on_draw_game_event(&self, number: u64, event: DrawGameEvent, at: Instant) {
        let deafened = self.controller.is_deafened().await;
        let mut draw = self.draw.lock().await;
        if draw.link.as_ref().is_none_or(|link| link.number != number) {
            return;
        }
        let cue = match &event {
            DrawGameEvent::State(state) => draw.game.cue_for(state),
            DrawGameEvent::Chat(entry) => match entry.kind {
                DrawChatKind::Correct => Some(SoundCue::DrawCorrect),
                DrawChatKind::Close => Some(SoundCue::DrawClose),
                _ => None,
            },
            _ => None,
        };
        if let Some(cue) = cue
            && !deafened
        {
            self.cues.play(cue);
        }
        let change = draw.game.apply(&event, at);
        let seq = draw.game.seq();
        let clock = draw.game.clock();
        let _ = self
            .events
            .send(GameEvent::DrawGame(DrawGameEnvelope { seq, event, clock }));
        drop(draw);
        if change.membership {
            self.controller.publish_state().await;
        }
    }
}
