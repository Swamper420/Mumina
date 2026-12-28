//! Pure Draw & Guess state machine: no I/O, time (`now`) and randomness (seeded RNG) injected.
//!
//! Every mutating call returns [`GameEffect`]s that the server glue turns into
//! personalised `DrawGameEvent`s for the right sessions.

use std::time::{Duration, Instant};

use mumina_protocol::SessionId;
use rand::SeedableRng;
use rand::rngs::StdRng;

use crate::wire::{
    DrawCanvas, DrawChatEntry, DrawChatKind, DrawGameSettings, DrawOp, DrawTurnEndReason,
    DrawTurnScore,
};
use crate::words::builtin_words;

mod host;
mod play;
mod turns;
mod view;

/// Time the drawer has to pick a word before one is picked for them.
pub const CHOOSE_TIME: Duration = Duration::from_secs(15);
/// How long the word and the turn's points stay on screen.
pub const REVEAL_TIME: Duration = Duration::from_secs(6);
/// Most players in one room.
pub const MAX_PLAYERS: usize = 16;
/// Most custom words in one game.
const MAX_CUSTOM_WORDS_TOTAL: usize = 2_000;

/// Something the glue must deliver after a game call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameEffect {
    /// Every player needs a fresh personalised state.
    State,
    /// The public listing changed.
    Summary,
    Chat {
        to: Vec<SessionId>,
        entry: DrawChatEntry,
    },
    Draw {
        to: Vec<SessionId>,
        turn_id: u32,
        ops: Vec<DrawOp>,
    },
    /// Send the current canvas to one player.
    Canvas { to: SessionId },
    /// `by` guessed the word (may find a hat for their chicken).
    Solved { by: SessionId },
}

type Effects = Vec<GameEffect>;

#[derive(Debug)]
struct Player {
    session_id: SessionId,
    nickname: String,
    score: u32,
    guessed: bool,
    turn_points: u32,
}

#[derive(Debug)]
struct CustomWord {
    id: u32,
    text: String,
    by: SessionId,
    used: bool,
}

#[derive(Debug, Clone)]
struct WordPick {
    text: String,
    custom_id: Option<u32>,
}

#[derive(Debug)]
enum Phase {
    Lobby,
    Choosing {
        drawer: SessionId,
        choices: Vec<WordPick>,
        deadline: Instant,
    },
    Drawing {
        drawer: SessionId,
        word: String,
        total: Duration,
        deadline: Instant,
        /// Pending hint reveals: (when, char index), soonest first.
        hints: Vec<(Instant, usize)>,
        revealed: Vec<usize>,
        warned: bool,
        correct: u32,
    },
    Reveal {
        drawer: SessionId,
        word: String,
        deadline: Instant,
        reason: DrawTurnEndReason,
        scores: Vec<DrawTurnScore>,
    },
    GameOver,
}

fn remaining_ms(deadline: Instant, now: Instant) -> u32 {
    u32::try_from(deadline.saturating_duration_since(now).as_millis()).unwrap_or(u32::MAX)
}

/// One room's game.
pub struct DrawGame {
    room_id: u32,
    room_name: String,
    host: SessionId,
    settings: DrawGameSettings,
    players: Vec<Player>,
    phase: Phase,
    round: u8,
    turn_id: u32,
    drawn_this_round: Vec<SessionId>,
    custom: Vec<CustomWord>,
    next_custom_id: u32,
    used_builtin: Vec<bool>,
    /// Snapshot of the selected list for this match, with a deck of unused prompts.
    saved_words: Vec<String>,
    unused_saved: Vec<usize>,
    canvas: DrawCanvas,
    rng: StdRng,
}

impl DrawGame {
    #[must_use]
    pub fn new(
        room_id: u32,
        room_name: String,
        host: SessionId,
        host_nickname: String,
        seed: u64,
    ) -> Self {
        Self {
            room_id,
            room_name,
            host,
            settings: DrawGameSettings::default(),
            players: vec![Player {
                session_id: host,
                nickname: host_nickname,
                score: 0,
                guessed: false,
                turn_points: 0,
            }],
            phase: Phase::Lobby,
            round: 0,
            turn_id: 1,
            drawn_this_round: Vec::new(),
            custom: Vec::new(),
            next_custom_id: 1,
            used_builtin: vec![false; builtin_words().len()],
            saved_words: Vec::new(),
            unused_saved: Vec::new(),
            canvas: DrawCanvas::new(),
            rng: StdRng::seed_from_u64(seed),
        }
    }

    #[must_use]
    pub const fn room_id(&self) -> u32 {
        self.room_id
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.players.is_empty()
    }

    #[must_use]
    pub fn has_player(&self, id: SessionId) -> bool {
        self.players.iter().any(|p| p.session_id == id)
    }

    #[must_use]
    pub fn player_ids(&self) -> Vec<SessionId> {
        self.players.iter().map(|p| p.session_id).collect()
    }

    #[must_use]
    pub const fn turn_id(&self) -> u32 {
        self.turn_id
    }

    /// Ops that rebuild the current turn's canvas.
    #[must_use]
    pub fn canvas_ops(&self) -> Vec<DrawOp> {
        self.canvas.replay_ops()
    }

    fn player_mut(&mut self, id: SessionId) -> Option<&mut Player> {
        self.players.iter_mut().find(|p| p.session_id == id)
    }

    /// Follow a nickname change.
    pub fn rename(&mut self, id: SessionId, name: &str) {
        if let Some(player) = self.player_mut(id) {
            player.nickname = name.to_owned();
        }
    }

    fn nickname(&self, id: SessionId) -> String {
        self.players
            .iter()
            .find(|p| p.session_id == id)
            .map(|p| p.nickname.clone())
            .unwrap_or_default()
    }

    const fn drawer(&self) -> Option<SessionId> {
        match &self.phase {
            Phase::Choosing { drawer, .. } | Phase::Drawing { drawer, .. } => Some(*drawer),
            _ => None,
        }
    }

    const fn in_progress(&self) -> bool {
        matches!(
            self.phase,
            Phase::Choosing { .. } | Phase::Drawing { .. } | Phase::Reveal { .. }
        )
    }

    fn chat_to(
        to: Vec<SessionId>,
        kind: DrawChatKind,
        from: Option<(SessionId, String)>,
        text: String,
    ) -> GameEffect {
        let (session_id, nickname) = from.map_or((None, String::new()), |(id, n)| (Some(id), n));
        GameEffect::Chat {
            to,
            entry: DrawChatEntry {
                kind,
                session_id,
                nickname,
                text,
            },
        }
    }

    fn system(&self, text: String) -> GameEffect {
        Self::chat_to(self.player_ids(), DrawChatKind::System, None, text)
    }

    fn require_host(&self, by: SessionId) -> Result<(), String> {
        if by == self.host {
            Ok(())
        } else {
            Err("only the host can do that".to_string())
        }
    }

    // ---- membership -------------------------------------------------------------------------

    /// Add a player (re-sends state and canvas when already in).
    ///
    /// # Errors
    /// When the game is full.
    pub fn add_player(&mut self, id: SessionId, nickname: String) -> Result<Effects, String> {
        if self.has_player(id) {
            return Ok(vec![GameEffect::State, GameEffect::Canvas { to: id }]);
        }
        if self.players.len() >= MAX_PLAYERS {
            return Err(format!("That room is full ({MAX_PLAYERS} players)."));
        }
        let joined = format!("{nickname} joined the game.");
        self.players.push(Player {
            session_id: id,
            nickname,
            score: 0,
            guessed: false,
            turn_points: 0,
        });
        Ok(vec![
            self.system(joined),
            GameEffect::State,
            GameEffect::Summary,
            GameEffect::Canvas { to: id },
        ])
    }

    /// Remove a player; an emptied game must be closed by the caller.
    pub fn remove_player(&mut self, id: SessionId, now: Instant) -> Effects {
        let Some(index) = self.players.iter().position(|p| p.session_id == id) else {
            return Vec::new();
        };
        let was_drawer = self.drawer() == Some(id);
        let player = self.players.remove(index);
        self.drawn_this_round.retain(|&s| s != id);
        if self.players.is_empty() {
            return Vec::new();
        }
        let mut fx = vec![self.system(format!("{} left the game.", player.nickname))];
        if self.host == id {
            self.host = self.players[0].session_id;
            fx.push(self.system(format!("{} is now the host.", self.players[0].nickname)));
        }
        if self.in_progress() && self.players.len() < 2 {
            self.phase = Phase::Lobby;
            self.round = 0;
            self.new_canvas();
            fx.push(self.system("Not enough players left: back to the lobby.".to_string()));
        } else if was_drawer {
            match self.phase {
                Phase::Choosing { .. } => self.begin_next_turn(now, &mut fx),
                Phase::Drawing { .. } => self.end_turn(DrawTurnEndReason::DrawerLeft, now, &mut fx),
                _ => {}
            }
        } else if self.everyone_guessed() {
            self.end_turn(DrawTurnEndReason::AllGuessed, now, &mut fx);
        }
        fx.push(GameEffect::State);
        fx.push(GameEffect::Summary);
        fx
    }
}

#[cfg(test)]
mod tests;
