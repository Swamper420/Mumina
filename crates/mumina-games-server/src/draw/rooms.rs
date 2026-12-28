//! The open rooms and who sits in them. Nothing here waits: events go into each player's queue
//! with `try_send`.
use std::collections::HashMap;
use std::time::Instant;

use mumina_draw::wire::{
    DrawChatEntry, DrawChatKind, DrawGameEvent, DrawGameRequest, DrawRoomSummary, MAX_DRAW_ROOMS,
    clean_room_name,
};
use mumina_draw::{DrawGame, GameEffect};
use mumina_protocol::{AccountId, SessionId};
use tokio::sync::mpsc::Sender;
use tokio::sync::mpsc::error::TrySendError;
use tokio::sync::watch;
use tracing::info;

/// Which room to enter.
pub(super) enum Door {
    New { name: String },
    Room(u32),
}

/// The words a game starts with, loaded beforehand for this room and list.
pub(super) struct StartWords {
    pub(super) room_id: u32,
    pub(super) list_id: u32,
    pub(super) words: Vec<String>,
}

/// The session behind a room stream.
pub(super) struct Guest {
    pub(super) session_id: SessionId,
    pub(super) account_id: AccountId,
    pub(super) name: String,
    pub(super) is_bot: bool,
}

/// A human who guessed the word and may find a hat.
#[derive(Debug, PartialEq, Eq)]
pub(super) struct Solver {
    pub(super) session_id: SessionId,
    pub(super) account_id: AccountId,
}

/// A player's stream.
struct Seat {
    room_id: u32,
    /// Tells the stream from an earlier one of the same session.
    token: u64,
    account_id: AccountId,
    is_bot: bool,
    queue: Sender<DrawGameEvent>,
    /// The queue ran full. Nothing more goes in until the client has read it empty; then it
    /// gets the whole game as it is.
    behind: bool,
}

impl Seat {
    fn send(&mut self, event: DrawGameEvent) {
        if !self.behind && matches!(self.queue.try_send(event), Err(TrySendError::Full(_))) {
            self.behind = true;
        }
    }

    fn caught_up(&self) -> bool {
        self.behind && self.queue.capacity() == self.queue.max_capacity()
    }
}

fn notice(kind: DrawChatKind, text: String) -> DrawGameEvent {
    DrawGameEvent::Chat(DrawChatEntry {
        kind,
        session_id: None,
        nickname: String::new(),
        text,
    })
}

fn canvas(game: &DrawGame) -> DrawGameEvent {
    DrawGameEvent::Canvas {
        turn_id: game.turn_id(),
        ops: game.canvas_ops(),
    }
}

pub(super) struct Rooms {
    /// In the order they opened.
    games: Vec<DrawGame>,
    /// One seat per session.
    seats: HashMap<SessionId, Seat>,
    next_token: u64,
    list_changed: watch::Sender<()>,
}

impl Rooms {
    pub(super) fn new(list_changed: watch::Sender<()>) -> Self {
        Self {
            games: Vec::new(),
            seats: HashMap::new(),
            next_token: 0,
            list_changed,
        }
    }

    pub(super) fn summaries(&self) -> Vec<DrawRoomSummary> {
        self.games.iter().map(DrawGame::summary).collect()
    }

    fn game_mut(&mut self, room_id: u32) -> Option<&mut DrawGame> {
        self.games.iter_mut().find(|g| g.room_id() == room_id)
    }

    /// Seat `guest`; its events go into `queue`. A seat it already has is given up: the newest
    /// stream of a session counts. Returns the token of the seat.
    ///
    /// # Errors
    /// A sentence for the player when the room can't be entered.
    pub(super) fn enter(
        &mut self,
        guest: Guest,
        door: Door,
        queue: Sender<DrawGameEvent>,
        now: Instant,
    ) -> Result<u64, String> {
        let Guest {
            session_id,
            account_id,
            name: nickname,
            is_bot,
        } = guest;
        let (room_id, effects) = match door {
            Door::New { name } => {
                if self.games.len() >= MAX_DRAW_ROOMS {
                    return Err(format!(
                        "All {MAX_DRAW_ROOMS} Draw & Guess rooms are in use."
                    ));
                }
                let room_id = self.free_id();
                let name = clean_room_name(&name);
                let game = DrawGame::new(room_id, name, session_id, nickname, rand::random());
                self.games.push(game);
                info!(session_id, room_id, "draw room opened");
                let canvas = GameEffect::Canvas { to: session_id };
                (
                    room_id,
                    vec![GameEffect::State, GameEffect::Summary, canvas],
                )
            }
            Door::Room(room_id) => {
                let game = self.game_mut(room_id).ok_or("That room has closed.")?;
                (room_id, game.add_player(session_id, nickname)?)
            }
        };
        self.next_token += 1;
        let token = self.next_token;
        let seat = Seat {
            room_id,
            token,
            account_id,
            is_bot,
            queue,
            behind: false,
        };
        if let Some(mut old) = self.seats.insert(session_id, seat)
            && old.room_id != room_id
        {
            old.send(DrawGameEvent::Error("You went to another room.".into()));
            self.remove_player(old.room_id, session_id, now);
        }
        self.deliver(room_id, effects, now);
        Ok(token)
    }

    /// Random, so that an old invite never leads into somebody else's room, and positive as an
    /// `i32` for the clients' views.
    fn free_id(&self) -> u32 {
        loop {
            let id = rand::random::<u32>() >> 1;
            if id != 0 && !self.games.iter().any(|g| g.room_id() == id) {
                return id;
            }
        }
    }

    /// The stream `token` of a session closed (`None`: whichever it has).
    pub(super) fn leave(&mut self, id: SessionId, token: Option<u64>, now: Instant) {
        let Some(seat) = self.seats.get(&id) else {
            return;
        };
        if token.is_none_or(|t| t == seat.token) {
            let room_id = seat.room_id;
            self.seats.remove(&id);
            self.remove_player(room_id, id, now);
        }
    }

    /// Take a player out of a game; the room closes with its last one.
    fn remove_player(&mut self, room_id: u32, id: SessionId, now: Instant) {
        let Some(game) = self.game_mut(room_id) else {
            return;
        };
        let effects = game.remove_player(id, now);
        if game.is_empty() {
            self.games.retain(|g| g.room_id() != room_id);
            info!(room_id, "draw room closed");
            self.list_changed.send_replace(());
        } else {
            self.deliver(room_id, effects, now);
        }
    }

    pub(super) fn rename(&mut self, id: SessionId, name: &str, now: Instant) {
        let Some(room_id) = self.seats.get(&id).map(|s| s.room_id) else {
            return;
        };
        if let Some(game) = self.game_mut(room_id) {
            game.rename(id, name);
            self.deliver(room_id, vec![GameEffect::State, GameEffect::Summary], now);
        }
    }

    /// The room and the server word list it needs if `by` starts its game now.
    pub(super) fn list_for_start(&self, by: SessionId) -> Option<(u32, u32)> {
        let room_id = self.seats.get(&by)?.room_id;
        let game = self.games.iter().find(|g| g.room_id() == room_id)?;
        Some((room_id, game.word_list_for_start(by)?))
    }

    /// Handle a request from the stream `token` of `id`; a refusal goes back as game chat.
    /// Returns the humans who guessed the word with it.
    pub(super) fn request(
        &mut self,
        id: SessionId,
        token: u64,
        request: DrawGameRequest,
        start_words: Option<StartWords>,
        now: Instant,
    ) -> Vec<Solver> {
        let Some(room_id) = self
            .seats
            .get(&id)
            .filter(|s| s.token == token)
            .map(|s| s.room_id)
        else {
            return Vec::new();
        };
        let Some(game) = self.game_mut(room_id) else {
            return Vec::new();
        };
        match apply(game, id, request, start_words, now) {
            Ok(effects) => {
                let solvers = self.solvers(&effects);
                self.deliver(room_id, effects, now);
                solvers
            }
            Err(text) => {
                self.tell(id, DrawChatKind::Error, text);
                Vec::new()
            }
        }
    }

    fn solvers(&self, effects: &[GameEffect]) -> Vec<Solver> {
        effects
            .iter()
            .filter_map(|effect| match effect {
                GameEffect::Solved { by } => {
                    self.seats.get(by).filter(|s| !s.is_bot).map(|s| Solver {
                        session_id: *by,
                        account_id: s.account_id,
                    })
                }
                _ => None,
            })
            .collect()
    }

    /// Put a line into one player's game chat, if it still plays.
    pub(super) fn tell(&mut self, id: SessionId, kind: DrawChatKind, text: String) {
        if let Some(seat) = self.seats.get_mut(&id) {
            seat.send(notice(kind, text));
        }
    }

    /// Advance every game's timers, and bring players who fell behind up to date.
    pub(super) fn tick(&mut self, now: Instant) {
        let due: Vec<(u32, Vec<GameEffect>)> = self
            .games
            .iter_mut()
            .map(|g| (g.room_id(), g.tick(now)))
            .filter(|(_, effects)| !effects.is_empty())
            .collect();
        for (room_id, effects) in due {
            self.deliver(room_id, effects, now);
        }
        for (&id, seat) in &mut self.seats {
            if seat.caught_up()
                && let Some(game) = self.games.iter().find(|g| g.room_id() == seat.room_id)
            {
                seat.behind = false;
                seat.send(DrawGameEvent::State(game.state_for(id, now)));
                seat.send(canvas(game));
            }
        }
    }

    /// Queue what one call on a game caused for its players.
    fn deliver(&mut self, room_id: u32, effects: Vec<GameEffect>, now: Instant) {
        let Self {
            games,
            seats,
            list_changed,
            ..
        } = self;
        let Some(game) = games.iter().find(|g| g.room_id() == room_id) else {
            return;
        };
        let mut send = |id: SessionId, event: DrawGameEvent| {
            if let Some(seat) = seats.get_mut(&id).filter(|s| s.room_id == room_id) {
                seat.send(event);
            }
        };
        let (mut state, mut listed) = (false, false);
        let mut canvas_for = Vec::new();
        for effect in effects {
            match effect {
                GameEffect::State => state = true,
                GameEffect::Summary => listed = true,
                GameEffect::Canvas { to } => canvas_for.push(to),
                GameEffect::Solved { .. } => {}
                GameEffect::Chat { to, entry } => {
                    for id in to {
                        send(id, DrawGameEvent::Chat(entry.clone()));
                    }
                }
                GameEffect::Draw { to, turn_id, ops } => {
                    if !ops.is_empty() {
                        for id in to {
                            let ops = ops.clone();
                            send(id, DrawGameEvent::Draw { turn_id, ops });
                        }
                    }
                }
            }
        }
        if state {
            for id in game.player_ids() {
                send(id, DrawGameEvent::State(game.state_for(id, now)));
            }
        }
        for id in canvas_for {
            send(id, canvas(game));
        }
        if listed {
            list_changed.send_replace(());
        }
    }
}

fn apply(
    game: &mut DrawGame,
    by: SessionId,
    request: DrawGameRequest,
    start_words: Option<StartWords>,
    now: Instant,
) -> Result<Vec<GameEffect>, String> {
    match request {
        DrawGameRequest::Configure { settings } => game.configure(by, settings),
        DrawGameRequest::Start => {
            // The host may have picked another list while this one was loading.
            let words = start_words
                .filter(|w| {
                    w.room_id == game.room_id() && Some(w.list_id) == game.word_list_for_start(by)
                })
                .map_or_else(Vec::new, |w| w.words);
            game.start(by, now, words)
        }
        DrawGameRequest::ReturnToLobby => game.return_to_lobby(by),
        DrawGameRequest::ChooseWord { index } => game.choose_word(by, index, now),
        DrawGameRequest::Draw { ops } => Ok(game.draw(by, ops)),
        DrawGameRequest::Guess { text } => game.guess(by, &text, now),
        DrawGameRequest::SubmitWords { words } => game.submit_words(by, &words),
        DrawGameRequest::RemoveWord { word } => game.remove_word(by, &word),
        DrawGameRequest::SkipTurn => game.skip_turn(by, now),
    }
}
