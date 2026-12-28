//! Host controls: settings, starting, returning to the lobby and skipping a turn.

use std::time::Instant;

use mumina_protocol::SessionId;

use super::{DrawGame, Effects, GameEffect, Phase};
use crate::wire::{DrawGameSettings, DrawTurnEndReason};

impl DrawGame {
    /// # Errors
    /// Not the host, or a game is running.
    pub fn configure(
        &mut self,
        by: SessionId,
        settings: DrawGameSettings,
    ) -> Result<Effects, String> {
        self.require_host(by)?;
        if self.in_progress() {
            return Err("settings can only change between games".to_string());
        }
        self.settings = settings.sanitized();
        Ok(vec![GameEffect::State, GameEffect::Summary])
    }

    /// # Errors
    /// Not the host, already running, or fewer than two players.
    pub fn start(
        &mut self,
        by: SessionId,
        now: Instant,
        saved_words: Vec<String>,
    ) -> Result<Effects, String> {
        self.require_host(by)?;
        if self.in_progress() {
            return Err("the game is already running".to_string());
        }
        if self.players.len() < 2 {
            return Err("at least two players are needed to start".to_string());
        }
        if self.settings.word_list_id.is_some() && saved_words.is_empty() {
            return Err("The selected word list is unavailable. Choose a different list.".into());
        }
        self.saved_words = saved_words;
        self.unused_saved.clear();
        for p in &mut self.players {
            p.score = 0;
        }
        self.round = 1;
        self.drawn_this_round.clear();
        let mut fx = vec![self.system(format!(
            "The game starts: {} round{}, {} s per drawing.",
            self.settings.rounds,
            if self.settings.rounds == 1 { "" } else { "s" },
            self.settings.draw_time_secs
        ))];
        self.begin_next_turn(now, &mut fx);
        Ok(fx)
    }

    /// The saved word list to load before `by` can start (`None`: nothing to load, or `by`
    /// cannot start now).
    #[must_use]
    pub fn word_list_for_start(&self, by: SessionId) -> Option<u32> {
        if self.host == by && !self.in_progress() && self.players.len() >= 2 {
            self.settings.word_list_id
        } else {
            None
        }
    }

    /// # Errors
    /// Not the host, or the game is not over.
    pub fn return_to_lobby(&mut self, by: SessionId) -> Result<Effects, String> {
        self.require_host(by)?;
        if !matches!(self.phase, Phase::GameOver) {
            return Err("the game is not over yet".to_string());
        }
        self.phase = Phase::Lobby;
        self.round = 0;
        self.new_canvas();
        Ok(vec![GameEffect::State, GameEffect::Summary])
    }

    /// The drawer gives up the turn, or the host skips it.
    ///
    /// # Errors
    /// Nobody is drawing, or `by` is neither the drawer nor the host.
    pub fn skip_turn(&mut self, by: SessionId, now: Instant) -> Result<Effects, String> {
        let drawer = self
            .drawer()
            .ok_or_else(|| "nobody is drawing".to_string())?;
        if by != drawer && by != self.host {
            return Err("only the drawer or the host can skip a turn".to_string());
        }
        let mut fx = vec![self.system(format!("{} skipped the turn.", self.nickname(by)))];
        if matches!(self.phase, Phase::Choosing { .. }) {
            self.begin_next_turn(now, &mut fx);
        } else {
            self.end_turn(DrawTurnEndReason::Skipped, now, &mut fx);
        }
        Ok(fx)
    }
}
