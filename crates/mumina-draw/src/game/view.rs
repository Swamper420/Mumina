//! What each player may see of the game.

use std::time::Instant;

use mumina_protocol::SessionId;

use super::{DrawGame, Phase, remaining_ms};
use crate::wire::{
    DrawCustomWord, DrawGamePhase, DrawGameState, DrawPlayerInfo, DrawRoomSummary,
    MAX_SAVEABLE_WORDS,
};
use crate::words::hint_mask;

impl DrawGame {
    /// The game as `viewer` may see it, timers valid at `now`.
    #[must_use]
    pub fn state_for(&self, viewer: SessionId, now: Instant) -> DrawGameState {
        let viewer_guessed = self
            .players
            .iter()
            .any(|p| p.session_id == viewer && p.guessed);
        let phase = match &self.phase {
            Phase::Lobby => DrawGamePhase::Lobby,
            Phase::Choosing {
                drawer,
                choices,
                deadline,
            } => DrawGamePhase::Choosing {
                drawer: *drawer,
                remaining_ms: remaining_ms(*deadline, now),
                choices: if *drawer == viewer {
                    choices.iter().map(|c| c.text.clone()).collect()
                } else {
                    Vec::new()
                },
            },
            Phase::Drawing {
                drawer,
                word,
                total,
                deadline,
                revealed,
                ..
            } => DrawGamePhase::Drawing {
                drawer: *drawer,
                remaining_ms: remaining_ms(*deadline, now),
                total_ms: u32::try_from(total.as_millis()).unwrap_or(u32::MAX),
                hint: hint_mask(word, revealed),
                word: (*drawer == viewer || viewer_guessed).then(|| word.clone()),
            },
            Phase::Reveal {
                drawer,
                word,
                deadline,
                reason,
                scores,
            } => DrawGamePhase::Reveal {
                drawer: *drawer,
                word: word.clone(),
                remaining_ms: remaining_ms(*deadline, now),
                reason: *reason,
                scores: scores.clone(),
            },
            Phase::GameOver => DrawGamePhase::GameOver,
        };
        let unused_by = |id: SessionId| {
            u16::try_from(self.custom.iter().filter(|w| w.by == id && !w.used).count())
                .unwrap_or(u16::MAX)
        };
        DrawGameState {
            room_id: self.room_id,
            room_name: self.room_name.clone(),
            host_session_id: self.host,
            settings: self.settings,
            players: self
                .players
                .iter()
                .map(|p| DrawPlayerInfo {
                    session_id: p.session_id,
                    nickname: p.nickname.clone(),
                    score: p.score,
                    guessed: p.guessed,
                    words_submitted: unused_by(p.session_id),
                })
                .collect(),
            phase,
            round: self.round,
            turn_id: self.turn_id,
            my_words: self
                .custom
                .iter()
                .filter(|w| w.by == viewer)
                .map(|w| DrawCustomWord {
                    text: w.text.clone(),
                    used: w.used,
                })
                .collect(),
            custom_words_left: u16::try_from(self.custom.iter().filter(|w| !w.used).count())
                .unwrap_or(u16::MAX),
            saveable_words: self.saveable_words(viewer),
        }
    }

    /// Words `viewer` may keep as a list: drawn ones (revealed) and their own. Only between
    /// games, so the word being drawn right now never leaks.
    fn saveable_words(&self, viewer: SessionId) -> Vec<String> {
        if !matches!(self.phase, Phase::Lobby | Phase::GameOver) {
            return Vec::new();
        }
        self.custom
            .iter()
            .filter(|w| w.used || w.by == viewer)
            .map(|w| w.text.clone())
            .take(MAX_SAVEABLE_WORDS)
            .collect()
    }

    /// How the room list shows this game.
    #[must_use]
    pub fn summary(&self) -> DrawRoomSummary {
        DrawRoomSummary {
            room_id: self.room_id,
            name: self.room_name.clone(),
            host_name: self.nickname(self.host),
            host_session_id: self.host,
            player_count: u8::try_from(self.players.len()).unwrap_or(u8::MAX),
            in_progress: self.in_progress(),
            round: self.round,
            rounds: self.settings.rounds,
        }
    }
}
