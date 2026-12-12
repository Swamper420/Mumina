//! Pure Draw & Guess state machine: no I/O, time (`now`) and randomness (seeded RNG) injected.
//!
//! Every mutating call returns [`GameEffect`]s that the server glue (`super`) turns into
//! personalised `DrawGameEvent`s for the right sessions.

use std::time::{Duration, Instant};

use mumina_protocol::{
    DRAW_LOW_TIME_MS, DrawCanvas, DrawChatEntry, DrawChatKind, DrawCustomWord, DrawGamePhase,
    DrawGameSettings, DrawGameState, DrawGameSummary, DrawOp, DrawPlayerInfo, DrawTurnEndReason,
    DrawTurnScore, MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, MAX_DRAW_OPS_PER_BATCH,
    MAX_SAVEABLE_WORDS, SessionId,
};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

use super::words::{
    GuessMatch, builtin_words, clean_custom_word, compact, hint_mask, hintable_positions,
    match_guess,
};

/// Time the drawer has to pick a word before one is picked for them.
pub const CHOOSE_TIME: Duration = Duration::from_secs(15);
/// How long the word and the turn's points stay on screen.
pub const REVEAL_TIME: Duration = Duration::from_secs(6);
/// Most players in one game.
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
}

type Effects = Vec<GameEffect>;

#[derive(Debug)]
struct Player {
    session_id: SessionId,
    nickname: String,
    score: u32,
    guessed: bool,
    turn_points: u32,
    /// The client decodes `DrawOp::Paste`.
    can_paste: bool,
    /// The client honours the masks of `DrawOp::Paste` (`transparent`, `lasso`).
    can_paste_mask: bool,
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

/// One channel's game.
pub struct DrawGame {
    game_id: u32,
    channel_id: u16,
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
        game_id: u32,
        channel_id: u16,
        host: SessionId,
        host_nickname: String,
        seed: u64,
    ) -> Self {
        Self {
            game_id,
            channel_id,
            host,
            settings: DrawGameSettings::default(),
            players: vec![Player {
                session_id: host,
                nickname: host_nickname,
                score: 0,
                guessed: false,
                turn_points: 0,
                can_paste: false,
                can_paste_mask: false,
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
    pub const fn game_id(&self) -> u32 {
        self.game_id
    }

    #[must_use]
    pub const fn channel_id(&self) -> u16 {
        self.channel_id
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
            return Err(format!("the game is full ({MAX_PLAYERS} players)"));
        }
        let joined = format!("{nickname} joined the game.");
        self.players.push(Player {
            session_id: id,
            nickname,
            score: 0,
            guessed: false,
            turn_points: 0,
            can_paste: false,
            can_paste_mask: false,
        });
        Ok(vec![
            self.system(joined),
            GameEffect::State,
            GameEffect::Summary,
            GameEffect::Canvas { to: id },
        ])
    }

    /// Record whether `id`'s client decodes `DrawOp::Paste` and honours its masks (call right
    /// after `add_player`).
    pub fn set_paste_support(&mut self, id: SessionId, paste: bool, mask: bool) {
        if let Some(p) = self.player_mut(id) {
            p.can_paste = paste;
            p.can_paste_mask = paste && mask;
        }
    }

    /// Every player can decode `DrawOp::Paste`.
    fn paste_enabled(&self) -> bool {
        self.players.iter().all(|p| p.can_paste)
    }

    /// Every player draws the masks of `DrawOp::Paste` the same way.
    fn paste_mask_enabled(&self) -> bool {
        self.players.iter().all(|p| p.can_paste_mask)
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

    // ---- host controls ----------------------------------------------------------------------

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

    pub(super) fn word_list_for_start(&self, by: SessionId) -> Option<u32> {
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

    // ---- turns ------------------------------------------------------------------------------

    fn new_canvas(&mut self) {
        self.canvas = DrawCanvas::new();
        self.turn_id = self.turn_id.wrapping_add(1).max(1);
    }

    fn begin_next_turn(&mut self, now: Instant, fx: &mut Effects) {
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
            let i = unused[self.rng.gen_range(0..unused.len())];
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

    fn start_drawing(&mut self, drawer: SessionId, pick: WordPick, now: Instant, fx: &mut Effects) {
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

    fn everyone_guessed(&self) -> bool {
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

    fn end_turn(&mut self, reason: DrawTurnEndReason, now: Instant, fx: &mut Effects) {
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

    // ---- drawing & guessing -----------------------------------------------------------------

    /// Apply the drawer's ops; anything invalid or from anyone else is dropped silently (late
    /// ops from a turn that just ended are expected).
    pub fn draw(&mut self, by: SessionId, ops: Vec<DrawOp>) -> Effects {
        if !matches!(&self.phase, Phase::Drawing { drawer, .. } if *drawer == by) {
            return Vec::new();
        }
        let paste_enabled = self.paste_enabled();
        let mask_enabled = self.paste_mask_enabled();
        let allowed = |op: &DrawOp| match op {
            DrawOp::Paste {
                transparent, lasso, ..
            } => paste_enabled && (mask_enabled || (!transparent && lasso.is_empty())),
            _ => true,
        };
        let mut accepted = Vec::new();
        for op in ops.into_iter().take(MAX_DRAW_OPS_PER_BATCH) {
            if let Some(op) = op.sanitized()
                && allowed(&op)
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
                let mut fx = vec![Self::chat_to(
                    everyone,
                    DrawChatKind::Correct,
                    Some((by, nickname.clone())),
                    format!("{nickname} guessed the word! (+{points})"),
                )];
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

    // ---- custom words -----------------------------------------------------------------------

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

    // ---- time -------------------------------------------------------------------------------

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
                    let pick = choices[self.rng.gen_range(0..choices.len())].clone();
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

    // ---- views ------------------------------------------------------------------------------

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
            game_id: self.game_id,
            channel_id: self.channel_id,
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
            paste_enabled: self.paste_enabled(),
            paste_mask_enabled: self.paste_mask_enabled(),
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

    #[must_use]
    pub fn summary(&self) -> DrawGameSummary {
        DrawGameSummary {
            game_id: self.game_id,
            channel_id: self.channel_id,
            host_nickname: self.nickname(self.host),
            player_count: u8::try_from(self.players.len()).unwrap_or(u8::MAX),
            in_progress: self.in_progress(),
            round: self.round,
            rounds: self.settings.rounds,
        }
    }
}

#[cfg(test)]
#[path = "engine_tests.rs"]
mod tests;
