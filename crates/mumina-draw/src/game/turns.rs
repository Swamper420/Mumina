//! Turn flow: picking a drawer and word choices, drawing, revealing and finishing.

use std::time::{Duration, Instant};

use mumina_protocol::SessionId;
use rand::RngExt;
use rand::seq::SliceRandom;

use super::{
    CHOOSE_TIME, DrawGame, Effects, GameEffect, Phase, Player, REVEAL_TIME, WordPick, remaining_ms,
};
use crate::wire::{DRAW_LOW_TIME_MS, DrawCanvas, DrawChatKind, DrawTurnEndReason, DrawTurnScore};
use crate::words::{builtin_words, compact, hintable_positions};

impl DrawGame {
    pub(super) fn new_canvas(&mut self) {
        self.canvas = DrawCanvas::new();
        self.turn_id = self.turn_id.wrapping_add(1).max(1);
    }

    pub(super) fn begin_next_turn(&mut self, now: Instant, fx: &mut Effects) {
        for p in &mut self.players {
            p.guessed = false;
            p.turn_points = 0;
        }
        self.new_canvas();
        let next = self
            .players
            .iter()
            .map(|p| p.session_id)
            .find(|id| !self.drawn_this_round.contains(id));
        let drawer = if let Some(id) = next {
            id
        } else {
            self.round = self.round.saturating_add(1);
            self.drawn_this_round.clear();
            if self.round > self.settings.rounds {
                self.finish_game(fx);
                return;
            }
            fx.push(self.system(format!("Round {} of {}.", self.round, self.settings.rounds)));
            self.players[0].session_id
        };
        self.drawn_this_round.push(drawer);
        let choices = self.pick_choices(drawer, fx);
        self.phase = Phase::Choosing {
            drawer,
            choices,
            deadline: now + CHOOSE_TIME,
        };
        fx.push(GameEffect::State);
        fx.push(GameEffect::Summary);
    }

    fn finish_game(&mut self, fx: &mut Effects) {
        self.round = self.settings.rounds;
        self.phase = Phase::GameOver;
        let best = self.players.iter().map(|p| p.score).max().unwrap_or(0);
        let winners: Vec<&str> = self
            .players
            .iter()
            .filter(|p| p.score == best)
            .map(|p| p.nickname.as_str())
            .collect();
        fx.push(self.system(format!(
            "Game over! {} won with {best} points.",
            winners.join(" & ")
        )));
        fx.push(GameEffect::State);
        fx.push(GameEffect::Summary);
    }

    fn pick_choices(&mut self, drawer: SessionId, fx: &mut Effects) -> Vec<WordPick> {
        let wanted = usize::from(self.settings.word_choices.max(1));
        let mut pool: Vec<usize> = self
            .custom
            .iter()
            .enumerate()
            .filter(|(_, w)| !w.used && w.by != drawer)
            .map(|(i, _)| i)
            .collect();
        pool.shuffle(&mut self.rng);
        let mut seen: Vec<String> = Vec::new();
        let mut picks = Vec::new();
        for i in pool {
            if picks.len() == wanted {
                break;
            }
            let key = compact(&self.custom[i].text);
            if !seen.contains(&key) {
                seen.push(key);
                picks.push(WordPick {
                    text: self.custom[i].text.clone(),
                    custom_id: Some(self.custom[i].id),
                });
            }
        }
        if self.settings.custom_words_only {
            if !picks.is_empty() {
                return picks;
            }
            fx.push(Self::chat_to(
                vec![drawer],
                DrawChatKind::System,
                None,
                if self.saved_words.is_empty() {
                    "No custom words from other players are left: here are built-in words."
                } else {
                    "No custom words from other players are left: here are words from the list."
                }
                .to_string(),
            ));
        }
        if !self.saved_words.is_empty() {
            if self.unused_saved.is_empty() {
                self.unused_saved.extend(0..self.saved_words.len());
            }
            self.unused_saved.shuffle(&mut self.rng);
            for &i in &self.unused_saved {
                if picks.len() == wanted {
                    break;
                }
                let key = compact(&self.saved_words[i]);
                if !seen.contains(&key) {
                    seen.push(key);
                    picks.push(WordPick {
                        text: self.saved_words[i].clone(),
                        custom_id: None,
                    });
                }
            }
            return picks;
        }
        let builtin = builtin_words();
        let mut attempts = 0;
        while picks.len() < wanted && attempts < 64 {
            attempts += 1;
            if self.used_builtin.iter().all(|&u| u) {
                self.used_builtin.fill(false);
            }
            let unused: Vec<usize> = (0..builtin.len())
                .filter(|&i| !self.used_builtin[i])
                .collect();
            let i = unused[self.rng.random_range(0..unused.len())];
            self.used_builtin[i] = true;
            let key = compact(builtin[i]);
            if !seen.contains(&key) {
                seen.push(key);
                picks.push(WordPick {
                    text: builtin[i].to_string(),
                    custom_id: None,
                });
            }
        }
        picks
    }

    /// # Errors
    /// `by` is not the drawer choosing, or `index` is out of range.
    pub fn choose_word(
        &mut self,
        by: SessionId,
        index: u8,
        now: Instant,
    ) -> Result<Effects, String> {
        let Phase::Choosing {
            drawer, choices, ..
        } = &self.phase
        else {
            return Err("no word is being chosen".to_string());
        };
        if *drawer != by {
            return Err("only the drawer chooses the word".to_string());
        }
        let pick = choices
            .get(usize::from(index))
            .cloned()
            .ok_or_else(|| "no such word".to_string())?;
        let mut fx = Vec::new();
        self.start_drawing(by, pick, now, &mut fx);
        Ok(fx)
    }

    pub(super) fn start_drawing(
        &mut self,
        drawer: SessionId,
        pick: WordPick,
        now: Instant,
        fx: &mut Effects,
    ) {
        if let Some(pos) = self
            .unused_saved
            .iter()
            .position(|&i| self.saved_words[i] == pick.text)
        {
            self.unused_saved.swap_remove(pos);
        }
        if let Some(id) = pick.custom_id
            && let Some(w) = self.custom.iter_mut().find(|w| w.id == id)
        {
            w.used = true;
        }
        let mut positions = hintable_positions(&pick.text);
        let count = usize::from(self.settings.max_hints).min(positions.len().saturating_sub(1) / 2);
        positions.shuffle(&mut self.rng);
        let total = Duration::from_secs(u64::from(self.settings.draw_time_secs));
        let hints = positions
            .into_iter()
            .take(count)
            .enumerate()
            .map(|(k, pos)| {
                let frac = 0.3 + 0.6 * (k as f64 + 1.0) / (count as f64 + 1.0);
                (now + total.mul_f64(frac), pos)
            })
            .collect();
        self.phase = Phase::Drawing {
            drawer,
            word: pick.text,
            total,
            deadline: now + total,
            hints,
            revealed: Vec::new(),
            warned: false,
            correct: 0,
        };
        fx.push(self.system(format!("{} is drawing now!", self.nickname(drawer))));
        fx.push(GameEffect::State);
        fx.push(GameEffect::Summary);
    }

    pub(super) fn everyone_guessed(&self) -> bool {
        let Some(drawer) = self.drawer() else {
            return false;
        };
        matches!(self.phase, Phase::Drawing { .. })
            && self
                .players
                .iter()
                .filter(|p| p.session_id != drawer)
                .all(|p| p.guessed)
    }

    pub(super) fn end_turn(&mut self, reason: DrawTurnEndReason, now: Instant, fx: &mut Effects) {
        let Phase::Drawing { drawer, word, .. } = &self.phase else {
            return;
        };
        let (drawer, word) = (*drawer, word.clone());
        let guessers: Vec<&Player> = self
            .players
            .iter()
            .filter(|p| p.session_id != drawer)
            .collect();
        let eligible = u32::try_from(guessers.len().max(1)).unwrap_or(1);
        let earned: u32 = guessers.iter().map(|p| p.turn_points).sum();
        let solved = u32::try_from(guessers.iter().filter(|p| p.guessed).count()).unwrap_or(0);
        // Give the drawer 100 points for full participation, prorated by solves, plus
        // 30% of the average guess score. In a duel each player benefits more from
        // a fast guess they make than from one made by their opponent.
        let drawer_points = (100 * solved + 3 * earned / 10) / eligible;
        let mut scores = Vec::new();
        for p in &mut self.players {
            let points = if p.session_id == drawer {
                drawer_points
            } else {
                p.turn_points
            };
            p.score = p.score.saturating_add(points);
            scores.push(DrawTurnScore {
                session_id: p.session_id,
                points,
            });
        }
        scores.sort_by_key(|s| (s.session_id != drawer, std::cmp::Reverse(s.points)));
        let why = match reason {
            DrawTurnEndReason::AllGuessed => "Everyone guessed it!",
            DrawTurnEndReason::TimeUp => "Time's up!",
            DrawTurnEndReason::DrawerLeft => "The drawer left.",
            DrawTurnEndReason::Skipped => "The turn was skipped.",
        };
        fx.push(self.system(format!("{why} The word was \"{word}\".")));
        self.phase = Phase::Reveal {
            drawer,
            word,
            deadline: now + REVEAL_TIME,
            reason,
            scores,
        };
        fx.push(GameEffect::State);
    }

    /// Advance timers: auto-pick, hints, time-up and the next turn.
    pub fn tick(&mut self, now: Instant) -> Effects {
        let mut fx = Vec::new();
        match &mut self.phase {
            Phase::Choosing {
                drawer,
                choices,
                deadline,
            } if now >= *deadline => {
                let drawer = *drawer;
                if choices.is_empty() {
                    self.begin_next_turn(now, &mut fx);
                } else {
                    let pick = choices[self.rng.random_range(0..choices.len())].clone();
                    self.start_drawing(drawer, pick, now, &mut fx);
                }
            }
            Phase::Drawing { deadline, .. } if now >= *deadline => {
                self.end_turn(DrawTurnEndReason::TimeUp, now, &mut fx);
            }
            Phase::Drawing {
                hints,
                revealed,
                deadline,
                warned,
                ..
            } => {
                let due = hints.iter().take_while(|(at, _)| *at <= now).count();
                let low = !*warned && remaining_ms(*deadline, now) <= DRAW_LOW_TIME_MS;
                if due > 0 || low {
                    *warned |= low;
                    revealed.extend(hints.drain(..due).map(|(_, pos)| pos));
                    fx.push(GameEffect::State);
                }
            }
            Phase::Reveal { deadline, .. } if now >= *deadline => {
                self.begin_next_turn(now, &mut fx);
            }
            _ => {}
        }
        fx
    }
}
