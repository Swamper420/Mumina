//! What players send during a game: canvas ops, guesses and custom words.

use std::time::Instant;

use mumina_protocol::SessionId;

use super::{CustomWord, DrawGame, Effects, GameEffect, MAX_CUSTOM_WORDS_TOTAL, Phase};
use crate::wire::{
    DrawChatKind, DrawOp, DrawTurnEndReason, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS,
    MAX_DRAW_OPS_PER_BATCH,
};
use crate::words::{GuessMatch, clean_custom_word, compact, match_guess};

impl DrawGame {
    /// Apply the drawer's ops; anything invalid or from anyone else is dropped silently (late
    /// ops from a turn that just ended are expected).
    pub fn draw(&mut self, by: SessionId, ops: Vec<DrawOp>) -> Effects {
        if !matches!(&self.phase, Phase::Drawing { drawer, .. } if *drawer == by) {
            return Vec::new();
        }
        let mut accepted = Vec::new();
        for op in ops.into_iter().take(MAX_DRAW_OPS_PER_BATCH) {
            if let Some(op) = op.sanitized()
                && self.canvas.apply(op.clone()).is_ok()
            {
                accepted.push(op);
            }
        }
        if accepted.is_empty() {
            return Vec::new();
        }
        let to = self
            .players
            .iter()
            .map(|p| p.session_id)
            .filter(|&id| id != by)
            .collect();
        vec![GameEffect::Draw {
            to,
            turn_id: self.turn_id,
            ops: accepted,
        }]
    }

    /// A guess while drawing, game chat otherwise.
    ///
    /// # Errors
    /// `by` is not a player.
    pub fn guess(&mut self, by: SessionId, text: &str, now: Instant) -> Result<Effects, String> {
        let text: String = text.trim().chars().take(MAX_DRAW_GUESS_CHARS).collect();
        let Some(player) = self.players.iter().find(|p| p.session_id == by) else {
            return Err("you are not in this game".to_string());
        };
        if text.is_empty() {
            return Ok(Vec::new());
        }
        let from = Some((by, player.nickname.clone()));
        let already_guessed = player.guessed;
        let Phase::Drawing {
            drawer,
            word,
            total,
            deadline,
            correct,
            ..
        } = &mut self.phase
        else {
            return Ok(vec![Self::chat_to(
                self.player_ids(),
                DrawChatKind::Chat,
                from,
                text,
            )]);
        };
        if now >= *deadline {
            return Ok(self.tick(now));
        }
        let drawer = *drawer;
        if by == drawer || already_guessed {
            let insiders = self
                .players
                .iter()
                .filter(|p| p.session_id == drawer || p.guessed)
                .map(|p| p.session_id)
                .collect();
            return Ok(vec![Self::chat_to(
                insiders,
                DrawChatKind::Insider,
                from,
                text,
            )]);
        }
        let everyone = self
            .players
            .iter()
            .map(|p| p.session_id)
            .collect::<Vec<_>>();
        match match_guess(&text, word) {
            GuessMatch::Correct => {
                let frac = deadline.saturating_duration_since(now).as_secs_f64()
                    / total.as_secs_f64().max(1.0);
                let speed = (350.0 * frac.clamp(0.0, 1.0)).round() as u32;
                let order_bonus = 100u32.saturating_sub(25 * *correct);
                *correct += 1;
                let points = 50 + speed + order_bonus;
                if let Some(p) = self.player_mut(by) {
                    p.guessed = true;
                    p.turn_points = points;
                }
                let nickname = self.nickname(by);
                let mut fx = vec![
                    Self::chat_to(
                        everyone,
                        DrawChatKind::Correct,
                        Some((by, nickname.clone())),
                        format!("{nickname} guessed the word! (+{points})"),
                    ),
                    GameEffect::Solved { by },
                ];
                if self.everyone_guessed() {
                    self.end_turn(DrawTurnEndReason::AllGuessed, now, &mut fx);
                } else {
                    fx.push(GameEffect::State);
                }
                Ok(fx)
            }
            GuessMatch::Close => Ok(vec![
                Self::chat_to(everyone, DrawChatKind::Guess, from, text.clone()),
                Self::chat_to(
                    vec![by],
                    DrawChatKind::Close,
                    None,
                    format!("\"{text}\" is close!"),
                ),
            ]),
            GuessMatch::Wrong => Ok(vec![Self::chat_to(
                everyone,
                DrawChatKind::Guess,
                from,
                text,
            )]),
        }
    }

    /// # Errors
    /// `by` is not a player.
    pub fn submit_words(&mut self, by: SessionId, words: &[String]) -> Result<Effects, String> {
        if !self.has_player(by) {
            return Err("you are not in this game".to_string());
        }
        let (mut added, mut duplicate, mut invalid, mut full) = (0u32, 0u32, 0u32, 0u32);
        for raw in words.iter().take(MAX_CUSTOM_WORDS_PER_PLAYER) {
            let Some(word) = clean_custom_word(raw) else {
                invalid += 1;
                continue;
            };
            let key = compact(&word);
            if self.custom.iter().any(|w| compact(&w.text) == key) {
                duplicate += 1;
                continue;
            }
            let mine = self.custom.iter().filter(|w| w.by == by && !w.used).count();
            if mine >= MAX_CUSTOM_WORDS_PER_PLAYER || self.custom.len() >= MAX_CUSTOM_WORDS_TOTAL {
                full += 1;
                continue;
            }
            self.custom.push(CustomWord {
                id: self.next_custom_id,
                text: word,
                by,
                used: false,
            });
            self.next_custom_id = self.next_custom_id.wrapping_add(1);
            added += 1;
        }
        let mut note = format!("Added {added} word{}.", if added == 1 { "" } else { "s" });
        for (n, what) in [
            (duplicate, "already in the pool"),
            (
                invalid,
                "invalid (use 2–32 characters with at least two letters or digits)",
            ),
            (full, "over the word limit"),
        ] {
            if n > 0 {
                note.push_str(&format!(" {n} {what}."));
            }
        }
        Ok(vec![
            Self::chat_to(vec![by], DrawChatKind::System, None, note),
            GameEffect::State,
        ])
    }

    /// # Errors
    /// The word is not one of `by`'s unused custom words.
    pub fn remove_word(&mut self, by: SessionId, word: &str) -> Result<Effects, String> {
        let key = compact(word);
        let index = self
            .custom
            .iter()
            .position(|w| w.by == by && !w.used && compact(&w.text) == key)
            .ok_or_else(|| "that word is not one of your unused words".to_string())?;
        self.custom.remove(index);
        Ok(vec![GameEffect::State])
    }
}
