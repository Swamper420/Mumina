//! Adds, switches and removes the games of the arcade.

use std::sync::Arc;
use std::time::Duration;

use mumina_protocol::{AdminReply, SessionId};
use tracing::info;

use super::requests::done;
use super::{Owner, blocking};
use crate::config::ServerError;
use crate::transport::PeerRecv;

/// Largest game file. The arcade checks it too, but only once the file is here.
const MAX_GAME_BYTES: u64 = 64 * 1024 * 1024;
/// How long the file may take to arrive.
const UPLOAD_TIMEOUT: Duration = Duration::from_secs(600);

fn failed(message: impl Into<String>) -> ServerError {
    ServerError::Store(message.into())
}

impl Owner {
    pub(super) async fn arcade_games(&self) -> Result<AdminReply, ServerError> {
        let arcade = self.arcade.clone();
        let games = blocking(move || Ok(arcade.list())).await?;
        Ok(AdminReply::Arcade(games))
    }

    pub(super) async fn install_game(
        self: &Arc<Self>,
        bytes: u64,
        recv: &mut PeerRecv,
        session_id: SessionId,
    ) -> Result<AdminReply, ServerError> {
        if bytes > MAX_GAME_BYTES {
            return Err(failed("That file is too large for a game."));
        }
        let size = usize::try_from(bytes).unwrap_or(usize::MAX);
        let file = tokio::time::timeout(UPLOAD_TIMEOUT, recv.read_exact_chunk(size)).await;
        let Ok(Ok(Some(file))) = file else {
            return Err(failed("The file did not arrive."));
        };
        let who = self.accounts.require_superuser(session_id).await?;
        let arcade = self.arcade.clone();
        let game = blocking(move || arcade.install(&file).map_err(failed)).await?;
        info!(%who, %game, "game added");
        self.store
            .log_change(who, vec![format!("Game added: {game}")])
            .await;
        done(format!("{game} is in the arcade."))
    }

    pub(super) async fn switch_game(
        &self,
        id: String,
        on: bool,
        who: String,
    ) -> Result<AdminReply, ServerError> {
        let (arcade, game) = (self.arcade.clone(), id.clone());
        let there = blocking(move || Ok(arcade.switch_game(&game, on)?)).await?;
        self.game_changed(
            there,
            format!("Game {id}: {}", if on { "on" } else { "off" }),
            who,
        )
        .await?;
        done(if on {
            "Players can see the game again."
        } else {
            "The game is off."
        })
    }

    pub(super) async fn remove_game(
        &self,
        id: String,
        who: String,
    ) -> Result<AdminReply, ServerError> {
        let (arcade, game) = (self.arcade.clone(), id.clone());
        let there = blocking(move || Ok(arcade.remove(&game)?)).await?;
        self.game_changed(there, format!("Game removed: {id}"), who)
            .await?;
        done("The game is gone. What it saved is kept in case you add it again.")
    }

    async fn game_changed(
        &self,
        there: bool,
        what: String,
        who: String,
    ) -> Result<(), ServerError> {
        if !there {
            return Err(failed("That game is not in the arcade any more."));
        }
        info!(%who, what, "arcade changed");
        self.store.log_change(who, vec![what]).await;
        Ok(())
    }
}
