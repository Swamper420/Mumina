//! Draw & Guess: forward game requests, keep the local game mirror (`LocalDrawGame`) and
//! surface game events to the UI as `ControllerEvent::DrawGame`.

use std::sync::Arc;
use std::time::Instant;

use mumina_protocol::{
    DrawChatKind, DrawGameEvent, DrawGameRequest, DrawWordListRequest, DrawWordListResponse,
};
use tokio::sync::{RwLock, broadcast};

use super::{ClientController, ControllerEvent, ControllerState};
use crate::ClientError;
use crate::draw_game::{DrawGameEnvelope, DrawGameView};

impl ClientController {
    /// Browse and manage the connected server's saved Draw & Guess word lists.
    pub async fn draw_word_list_request(
        &self,
        request: DrawWordListRequest,
    ) -> Result<DrawWordListResponse, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session.draw_word_list_request(request).await
    }

    /// Send a game request. Our own drawing is applied to the local canvas immediately (the
    /// server echoes it to everyone else only).
    pub async fn draw_game_request(&self, request: DrawGameRequest) -> Result<(), ClientError> {
        let session = {
            let mut guard = self.state.write().await;
            let session = guard.session.clone().ok_or(ClientError::NotConnected)?;
            match &request {
                DrawGameRequest::Draw { ops } => guard.draw_game.apply_own_ops(ops),
                DrawGameRequest::Leave if guard.draw_game.reset() => {
                    let snap = guard.build_snapshot().await;
                    let _ = self
                        .events_tx
                        .send(ControllerEvent::StateChanged(Box::new(snap)));
                }
                _ => {}
            }
            session
        };
        session.draw_game_request(request).await
    }

    /// Leave our game, if any (game window closed).
    pub async fn leave_draw_game(&self) {
        let in_game = self.state.read().await.draw_game.channel_id().is_some();
        if in_game {
            let _ = self.draw_game_request(DrawGameRequest::Leave).await;
        }
    }

    /// Our game, its canvas and recent game chat (for a game window that just opened).
    pub async fn draw_game_view(&self) -> DrawGameView {
        self.state.read().await.draw_game.view(Instant::now())
    }
}

/// Apply a game event from the session and tell the UI.
pub(super) async fn on_draw_game_event(
    state: &Arc<RwLock<ControllerState>>,
    events_tx: &broadcast::Sender<ControllerEvent>,
    event: DrawGameEvent,
    at: Instant,
) {
    let mut guard = state.write().await;
    match &event {
        DrawGameEvent::Listed(summary) => {
            if guard.known_draw_games.insert(summary.game_id) && !guard.self_deafened {
                guard.play_cue(mumina_audio::SoundCue::DrawGameStarted);
            }
        }
        DrawGameEvent::State(draw) => {
            guard.known_draw_games.insert(draw.game_id);
            if let Some(cue) = guard.draw_game.cue_for(draw)
                && !guard.self_deafened
            {
                guard.play_cue(cue);
            }
        }
        DrawGameEvent::Chat(entry) => {
            if !guard.self_deafened {
                match entry.kind {
                    DrawChatKind::Correct => guard.play_cue(mumina_audio::SoundCue::DrawCorrect),
                    DrawChatKind::Close => guard.play_cue(mumina_audio::SoundCue::DrawClose),
                    _ => {}
                }
            }
        }
        DrawGameEvent::Closed { game_id, .. } => {
            guard.known_draw_games.remove(game_id);
        }
        _ => {}
    }
    let change = guard.draw_game.apply(&event, at);
    let listing = matches!(
        event,
        DrawGameEvent::Listed(_) | DrawGameEvent::Closed { .. }
    );
    let seq = guard.draw_game.seq();
    let clock = guard.draw_game.clock();
    let _ = events_tx.send(ControllerEvent::DrawGame(DrawGameEnvelope {
        seq,
        event,
        clock,
    }));
    if change.membership || listing {
        let snap = guard.build_snapshot().await;
        drop(guard);
        let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
    }
}
