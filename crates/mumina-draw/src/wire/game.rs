//! The game inside a room: its rules, what each player sees of it, and the messages both ways.
//!
//! The server owns the game (players, turns, the secret word, timers, scores).

use mumina_protocol::SessionId;
use serde::{Deserialize, Serialize};

use super::{DrawOp, DrawRoomSummary};

/// Longest accepted word (characters).
pub const MAX_DRAW_WORD_CHARS: usize = 32;
/// Longest accepted guess / game chat line (characters).
pub const MAX_DRAW_GUESS_CHARS: usize = 120;
/// Most custom words one player may have in a game.
pub const MAX_CUSTOM_WORDS_PER_PLAYER: usize = 200;
/// The drawing countdown's low-time threshold.
pub const DRAW_LOW_TIME_MS: u32 = 10_000;
/// Most words in [`DrawGameState::saveable_words`].
pub const MAX_SAVEABLE_WORDS: usize = 1_000;

/// Host-adjustable game rules.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawGameSettings {
    /// Rounds; every player draws once per round.
    pub rounds: u8,
    /// Seconds the drawer has per turn.
    pub draw_time_secs: u16,
    /// Words offered to the drawer to choose from.
    pub word_choices: u8,
    /// Most letters revealed as hints during a turn.
    pub max_hints: u8,
    /// Offer only words submitted by players (falls back to the saved list, or the built-in
    /// words, when none are left).
    pub custom_words_only: bool,
    /// A saved list replaces the built-in words when selected. Words players submit are still
    /// offered first.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub word_list_id: Option<u32>,
}

impl Default for DrawGameSettings {
    fn default() -> Self {
        Self {
            rounds: 3,
            draw_time_secs: 80,
            word_choices: 3,
            max_hints: 3,
            custom_words_only: false,
            word_list_id: None,
        }
    }
}

impl DrawGameSettings {
    /// Clamp every field into its supported range.
    #[must_use]
    pub fn sanitized(self) -> Self {
        Self {
            rounds: self.rounds.clamp(1, 10),
            draw_time_secs: self.draw_time_secs.clamp(30, 300),
            word_choices: self.word_choices.clamp(1, 5),
            max_hints: self.max_hints.min(6),
            custom_words_only: self.custom_words_only,
            word_list_id: self.word_list_id,
        }
    }
}

/// A player as everyone sees them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawPlayerInfo {
    pub session_id: SessionId,
    pub nickname: String,
    pub score: u32,
    /// Guessed the current word.
    pub guessed: bool,
    /// Custom words this player submitted that are still unused.
    pub words_submitted: u16,
}

/// Points one player earned in the turn that just ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawTurnScore {
    pub session_id: SessionId,
    pub points: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawTurnEndReason {
    AllGuessed,
    TimeUp,
    DrawerLeft,
    Skipped,
}

/// Where the game is. Remaining times are valid when the server wrote the message.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "phase", rename_all = "snake_case")]
pub enum DrawGamePhase {
    Lobby,
    /// `drawer` picks a word; `choices` is only filled in for the drawer.
    Choosing {
        drawer: SessionId,
        remaining_ms: u32,
        choices: Vec<String>,
    },
    /// `hint` masks unrevealed letters as `_`; `word` is only sent to the drawer and to players
    /// who already guessed it.
    Drawing {
        drawer: SessionId,
        remaining_ms: u32,
        total_ms: u32,
        hint: String,
        word: Option<String>,
    },
    /// The turn ended: the word is revealed to everyone.
    Reveal {
        drawer: SessionId,
        word: String,
        remaining_ms: u32,
        reason: DrawTurnEndReason,
        scores: Vec<DrawTurnScore>,
    },
    GameOver,
}

/// A custom word as its submitter sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawCustomWord {
    pub text: String,
    pub used: bool,
}

/// The game as one player sees it (secret parts personalised by the server).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawGameState {
    pub room_id: u32,
    pub room_name: String,
    pub host_session_id: SessionId,
    pub settings: DrawGameSettings,
    pub players: Vec<DrawPlayerInfo>,
    pub phase: DrawGamePhase,
    /// 1-based current round (0 before the first start).
    pub round: u8,
    /// Increases every turn; `Draw`/`Canvas` events carry it so stale ops are ignored.
    pub turn_id: u32,
    /// Custom words the recipient submitted.
    pub my_words: Vec<DrawCustomWord>,
    /// Unused custom words from all players.
    pub custom_words_left: u16,
    /// Words of this game the recipient may save as a word list: the ones already drawn (so
    /// revealed) and the recipient's own. Never another player's unused secret words.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub saveable_words: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DrawChatKind {
    /// Lobby / between-turn chat.
    Chat,
    /// A wrong guess, visible to everyone.
    Guess,
    /// Private note to a guesser: the guess was close.
    Close,
    /// Someone guessed the word.
    Correct,
    /// Chat among the drawer and players who already guessed (hidden from the rest).
    Insider,
    /// Game announcement.
    System,
    /// A request of the recipient was refused.
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DrawChatEntry {
    pub kind: DrawChatKind,
    pub session_id: Option<SessionId>,
    pub nickname: String,
    pub text: String,
}

/// Client -> server, once in a room. Closing the stream leaves the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DrawGameRequest {
    /// Host only, in the lobby or after a game.
    Configure {
        settings: DrawGameSettings,
    },
    /// Host only: start (or restart) the game.
    Start,
    /// Host only, after a game: back to the lobby.
    ReturnToLobby,
    /// Drawer only: pick one of the offered words.
    ChooseWord {
        index: u8,
    },
    /// Drawer only, while drawing.
    Draw {
        ops: Vec<DrawOp>,
    },
    /// A guess while someone draws, otherwise game chat.
    Guess {
        text: String,
    },
    SubmitWords {
        words: Vec<String>,
    },
    RemoveWord {
        word: String,
    },
    /// The drawer gives up the turn, or the host skips it.
    SkipTurn,
}

/// Server -> client on `StreamKind::DrawGame`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DrawGameEvent {
    /// Every open room (answers `DrawRoomOpen::List` and `DrawRoomOpen::Watch`).
    Rooms(Vec<DrawRoomSummary>),
    /// The recipient's personalised game state.
    State(DrawGameState),
    /// Ops the drawer just drew (sent to the other players).
    Draw {
        turn_id: u32,
        ops: Vec<DrawOp>,
    },
    /// Full canvas of the current turn, for players who just joined or fell behind.
    Canvas {
        turn_id: u32,
        ops: Vec<DrawOp>,
    },
    Chat(DrawChatEntry),
    /// The room can't be entered, or not any longer. The server ends the stream after it;
    /// refusals within the game come as [`DrawChatKind::Error`].
    Error(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_are_clamped() {
        let s = DrawGameSettings {
            rounds: 0,
            draw_time_secs: 5,
            word_choices: 9,
            max_hints: 50,
            custom_words_only: true,
            word_list_id: None,
        }
        .sanitized();
        assert_eq!(
            (s.rounds, s.draw_time_secs, s.word_choices, s.max_hints),
            (1, 30, 5, 6)
        );
        let listed = DrawGameSettings {
            custom_words_only: true,
            word_list_id: Some(4),
            ..DrawGameSettings::default()
        };
        assert_eq!(
            listed.sanitized(),
            listed,
            "custom words also work with a saved list"
        );
    }
}
