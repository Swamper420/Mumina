//! Draw & Guess: one server-authoritative drawing/guessing game per channel.
//!
//! The pure state machine lives in [`engine`]; this module maps sessions to games, turns
//! [`GameEffect`]s into personalised `DrawGameEvent`s and runs the timer ticker.
//!
//! Rules (small trusted groups):
//! - anyone can open a game in any channel and anyone can join it (no voice channel needed);
//! - a session plays in at most one game; joining another leaves the first;
//! - a game closes when its last player leaves or its channel is deleted.

mod engine;
pub(crate) mod words;

use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_net::{quinn, read_cbor_frame, write_cbor_frame};
use mumina_protocol::{
    ChannelId, ControlMessage, DrawChatEntry, DrawChatKind, DrawGameEvent, DrawGameRequest,
    DrawGameSummary, DrawWordListResponse, PublicKeyBytes, SessionId,
};
use tokio::sync::{RwLock, mpsc};
use tokio::task::JoinHandle;
use tracing::{info, warn};

pub use engine::{CHOOSE_TIME, DrawGame, GameEffect, MAX_PLAYERS, REVEAL_TIME};

use crate::config::ServerError;
use crate::coop::Coop;
use crate::state::ServerState;
use crate::store::ServerStore;
use mumina_chicken::hats::hat_name;

/// How often running games are checked for expired timers and due hints.
const TICK_INTERVAL: Duration = Duration::from_millis(200);

/// A message for one session.
pub type Outbound = (mpsc::Sender<ControlMessage>, ControlMessage);
/// A human who guessed the word: identity (for a hat drop) and where to tell them.
pub type Solver = (PublicKeyBytes, mpsc::Sender<ControlMessage>);

fn event(e: DrawGameEvent) -> ControlMessage {
    ControlMessage::DrawGameEvent(e)
}

impl ServerState {
    pub(crate) fn rename_player(&mut self, id: SessionId, name: &str) -> Vec<Outbound> {
        let mut out = vec![];
        if let Some(channel) = self.draw_game_channel_of(id)
            && let Some(game) = self.draw_games.get_mut(&channel)
        {
            game.rename(id, name);
            self.resolve_effects(
                channel,
                vec![GameEffect::State, GameEffect::Summary],
                Instant::now(),
                &mut out,
            );
        }
        out
    }

    fn draw_game_channel_of(&self, session_id: SessionId) -> Option<ChannelId> {
        self.draw_games
            .values()
            .find(|g| g.has_player(session_id))
            .map(DrawGame::channel_id)
    }

    fn tx_of(&self, session_id: SessionId) -> Option<mpsc::Sender<ControlMessage>> {
        self.sessions.get(&session_id).map(|s| s.control_tx.clone())
    }

    fn to_everyone(&self, msg: &ControlMessage, out: &mut Vec<Outbound>) {
        out.extend(
            self.all_control_txs()
                .into_iter()
                .map(|tx| (tx, msg.clone())),
        );
    }

    /// Deliver the effects of one call on the game of `channel_id` (closing it when empty).
    fn resolve_effects(
        &mut self,
        channel_id: ChannelId,
        effects: Vec<GameEffect>,
        now: Instant,
        out: &mut Vec<Outbound>,
    ) {
        let Some(game) = self.draw_games.get(&channel_id) else {
            return;
        };
        if game.is_empty() {
            let game_id = game.game_id();
            self.draw_games.remove(&channel_id);
            info!(channel_id, game_id, "draw game closed");
            let closed = event(DrawGameEvent::Closed {
                channel_id,
                game_id,
            });
            self.to_everyone(&closed, out);
            return;
        }
        let (mut state, mut summary) = (false, false);
        let mut canvas_for = Vec::new();
        for effect in effects {
            match effect {
                GameEffect::State => state = true,
                GameEffect::Summary => summary = true,
                GameEffect::Canvas { to } => canvas_for.push(to),
                GameEffect::Solved { .. } => {}
                GameEffect::Chat { to, entry } => {
                    let msg = event(DrawGameEvent::Chat(entry));
                    out.extend(
                        to.iter()
                            .filter_map(|&id| Some((self.tx_of(id)?, msg.clone()))),
                    );
                }
                GameEffect::Draw { to, turn_id, ops } => {
                    if !ops.is_empty() {
                        let msg = event(DrawGameEvent::Draw { turn_id, ops });
                        out.extend(
                            to.iter()
                                .filter_map(|&id| Some((self.tx_of(id)?, msg.clone()))),
                        );
                    }
                }
            }
        }
        if state {
            for id in game.player_ids() {
                if let Some(tx) = self.tx_of(id) {
                    out.push((tx, event(DrawGameEvent::State(game.state_for(id, now)))));
                }
            }
        }
        if !canvas_for.is_empty() {
            let (turn_id, ops) = (game.turn_id(), game.canvas_ops());
            let msg = event(DrawGameEvent::Canvas { turn_id, ops });
            for id in canvas_for {
                if let Some(tx) = self.tx_of(id) {
                    out.push((tx, msg.clone()));
                }
            }
        }
        if summary {
            let listed = event(DrawGameEvent::Listed(game.summary()));
            self.to_everyone(&listed, out);
        }
    }

    fn join_draw_game(
        &mut self,
        session_id: SessionId,
        channel_id: ChannelId,
        create: bool,
        now: Instant,
        out: &mut Vec<Outbound>,
    ) -> Result<(), String> {
        if !self.has_channel(channel_id) {
            return Err("that channel does not exist".to_string());
        }
        if !create && !self.draw_games.contains_key(&channel_id) {
            return Err("there is no Draw & Guess game in this channel".to_string());
        }
        if let Some(current) = self.draw_game_channel_of(session_id)
            && current != channel_id
        {
            self.leave_draw_game_into(session_id, now, out);
        }
        let nickname = self
            .sessions
            .get(&session_id)
            .map(|s| s.peer.nickname.clone())
            .ok_or_else(|| "unknown session".to_string())?;
        let effects = match self.draw_games.get_mut(&channel_id) {
            Some(game) => game.add_player(session_id, nickname)?,
            None => {
                let game_id = rand::random::<u32>().max(1);
                let game = DrawGame::new(game_id, channel_id, session_id, nickname, rand::random());
                self.draw_games.insert(channel_id, game);
                info!(session_id, channel_id, game_id, "draw game opened");
                vec![
                    GameEffect::State,
                    GameEffect::Summary,
                    GameEffect::Canvas { to: session_id },
                ]
            }
        };
        self.resolve_effects(channel_id, effects, now, out);
        Ok(())
    }

    fn leave_draw_game_into(
        &mut self,
        session_id: SessionId,
        now: Instant,
        out: &mut Vec<Outbound>,
    ) {
        let Some(channel_id) = self.draw_game_channel_of(session_id) else {
            return;
        };
        let effects = self
            .draw_games
            .get_mut(&channel_id)
            .map(|g| g.remove_player(session_id, now))
            .unwrap_or_default();
        self.resolve_effects(channel_id, effects, now, out);
    }

    /// Remove `session_id` from its game (leaving, disconnecting).
    pub fn leave_draw_game(&mut self, session_id: SessionId, now: Instant) -> Vec<Outbound> {
        let mut out = Vec::new();
        self.leave_draw_game_into(session_id, now, &mut out);
        out
    }

    /// Handle one request from `session_id`; also returns the humans who guessed the word.
    ///
    /// # Errors
    /// A human-readable reason when the request is refused.
    pub fn draw_game_request(
        &mut self,
        session_id: SessionId,
        request: DrawGameRequest,
        now: Instant,
        start_words: Option<(u32, u32, Vec<String>)>,
    ) -> Result<(Vec<Outbound>, Vec<Solver>), String> {
        let (mut out, mut solved) = (Vec::new(), Vec::new());
        match request {
            DrawGameRequest::Create { channel_id } => {
                self.join_draw_game(session_id, channel_id, true, now, &mut out)?;
            }
            DrawGameRequest::Join { channel_id } => {
                self.join_draw_game(session_id, channel_id, false, now, &mut out)?;
            }
            DrawGameRequest::Leave => self.leave_draw_game_into(session_id, now, &mut out),
            other => {
                let channel_id = self
                    .draw_game_channel_of(session_id)
                    .ok_or_else(|| "you are not in a Draw & Guess game".to_string())?;
                let game = self
                    .draw_games
                    .get_mut(&channel_id)
                    .ok_or_else(|| "the game is gone".to_string())?;
                let effects = match other {
                    DrawGameRequest::Configure { settings } => {
                        game.configure(session_id, settings)?
                    }
                    DrawGameRequest::Start => {
                        let words = start_words
                            .filter(|(game_id, list_id, _)| {
                                *game_id == game.game_id()
                                    && Some(*list_id) == game.word_list_for_start(session_id)
                            })
                            .map_or_else(Vec::new, |(_, _, words)| words);
                        game.start(session_id, now, words)?
                    }
                    DrawGameRequest::ReturnToLobby => game.return_to_lobby(session_id)?,
                    DrawGameRequest::ChooseWord { index } => {
                        game.choose_word(session_id, index, now)?
                    }
                    DrawGameRequest::Draw { ops } => game.draw(session_id, ops),
                    DrawGameRequest::Guess { text } => game.guess(session_id, &text, now)?,
                    DrawGameRequest::SubmitWords { words } => {
                        game.submit_words(session_id, &words)?
                    }
                    DrawGameRequest::RemoveWord { word } => game.remove_word(session_id, &word)?,
                    DrawGameRequest::SkipTurn => game.skip_turn(session_id, now)?,
                    DrawGameRequest::Create { .. }
                    | DrawGameRequest::Join { .. }
                    | DrawGameRequest::Leave => Vec::new(),
                };
                for effect in &effects {
                    if let GameEffect::Solved { by } = effect
                        && let Some(s) = self.sessions.get(by).filter(|s| !s.peer.is_bot)
                    {
                        solved.push((s.peer.pubkey, s.control_tx.clone()));
                    }
                }
                self.resolve_effects(channel_id, effects, now, &mut out);
            }
        }
        Ok((out, solved))
    }

    /// Advance every game's timers.
    pub fn tick_draw_games(&mut self, now: Instant) -> Vec<Outbound> {
        let mut out = Vec::new();
        let channels: Vec<ChannelId> = self.draw_games.keys().copied().collect();
        for channel_id in channels {
            let effects = self
                .draw_games
                .get_mut(&channel_id)
                .map(|g| g.tick(now))
                .unwrap_or_default();
            if !effects.is_empty() {
                self.resolve_effects(channel_id, effects, now, &mut out);
            }
        }
        out
    }

    /// Close games whose channel was deleted.
    pub fn close_orphaned_draw_games(&mut self) -> Vec<Outbound> {
        let mut out = Vec::new();
        let orphaned: Vec<ChannelId> = self
            .draw_games
            .keys()
            .copied()
            .filter(|&cid| !self.has_channel(cid))
            .collect();
        for channel_id in orphaned {
            if let Some(game) = self.draw_games.remove(&channel_id) {
                let closed = event(DrawGameEvent::Closed {
                    channel_id,
                    game_id: game.game_id(),
                });
                self.to_everyone(&closed, &mut out);
            }
        }
        out
    }

    /// Every open game (sent in `AuthOk`).
    #[must_use]
    pub fn active_draw_games(&self) -> Vec<DrawGameSummary> {
        let mut out: Vec<_> = self.draw_games.values().map(DrawGame::summary).collect();
        out.sort_by_key(|g| g.channel_id);
        out
    }
}

/// Send queued messages (in order).
pub(crate) async fn deliver(out: Vec<Outbound>) {
    for (tx, msg) in out {
        let _ = tx.send(msg).await;
    }
}

/// Handle a `ControlMessage::DrawGame` from `session_id`; refusals go back as a game error.
pub(crate) async fn handle_draw_game_request(
    request: DrawGameRequest,
    session_id: SessionId,
    state: &Arc<RwLock<ServerState>>,
    reply_tx: &mpsc::Sender<ControlMessage>,
    store: &ServerStore,
    coop: &Coop,
) {
    let result = async {
        let mut start_words = None;
        if matches!(request, DrawGameRequest::Start) {
            let selected = {
                let state = state.read().await;
                state
                    .draw_game_channel_of(session_id)
                    .and_then(|channel| state.draw_games.get(&channel))
                    .and_then(|game| Some((game.game_id(), game.word_list_for_start(session_id)?)))
            };
            if let Some((game_id, list_id)) = selected {
                start_words = store
                    .draw_words_for_game(list_id)
                    .await
                    .map_err(word_list_error)?
                    .map(|words| (game_id, list_id, words));
            }
        }
        state
            .write()
            .await
            .draw_game_request(session_id, request, Instant::now(), start_words)
    }
    .await;
    match result {
        Ok((out, solved)) => {
            deliver(out).await;
            for (pubkey, tx) in solved {
                if let Some(hat) = coop.hat_drop(pubkey).await {
                    let text = format!("You found a {} for your chicken!", hat_name(hat));
                    let _ = tx
                        .send(event(DrawGameEvent::Chat(DrawChatEntry {
                            kind: DrawChatKind::System,
                            session_id: None,
                            nickname: String::new(),
                            text,
                        })))
                        .await;
                }
            }
        }
        Err(text) => {
            let _ = reply_tx
                .send(event(DrawGameEvent::Chat(DrawChatEntry {
                    kind: DrawChatKind::Error,
                    session_id: None,
                    nickname: String::new(),
                    text,
                })))
                .await;
        }
    }
}

pub(crate) async fn handle_word_lists_stream(
    mut send: quinn::SendStream,
    mut recv: quinn::RecvStream,
    store: ServerStore,
    pubkey: PublicKeyBytes,
    is_admin: bool,
) {
    let Ok(Some(request)) = read_cbor_frame(&mut recv).await else {
        return;
    };
    let response = store
        .draw_word_lists(request, pubkey, is_admin)
        .await
        .unwrap_or_else(|err| DrawWordListResponse::Error(word_list_error(err)));
    let _ = write_cbor_frame(&mut send, &response).await;
    let _ = send.finish();
}

fn word_list_error(err: ServerError) -> String {
    match err {
        ServerError::Store(message) => message,
        other => {
            warn!(error = %other, "Draw & Guess word list storage failed");
            "The server could not access its word lists.".into()
        }
    }
}

/// Run game timers until aborted.
pub(crate) fn spawn_draw_game_ticker(state: Arc<RwLock<ServerState>>) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(TICK_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        loop {
            interval.tick().await;
            if state.read().await.draw_games.is_empty() {
                continue;
            }
            let out = state.write().await.tick_draw_games(Instant::now());
            deliver(out).await;
        }
    })
}
