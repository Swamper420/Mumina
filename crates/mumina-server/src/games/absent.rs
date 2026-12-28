//! Built without games: the same calls as `mumina_games_server::Games`, offering nothing. The
//! games' tables in `mumina.db` are never touched.

use mumina_net::quinn;
use mumina_protocol::{AccountId, ChannelId, ServerCapabilities, SessionId, StreamKind};
use tokio::task::JoinHandle;

use crate::config::{GamesConfig, ServerError};
use crate::store::ServerStore;

pub(crate) struct Games;

#[allow(dead_code)] // Filled in by the server for the real games; nothing reads it here.
pub(crate) struct StreamPeer {
    pub(crate) session_id: SessionId,
    pub(crate) account_id: AccountId,
    pub(crate) display_name: String,
    pub(crate) is_admin: bool,
    pub(crate) is_bot: bool,
}

pub(crate) fn open_games(_store: &ServerStore, _config: GamesConfig) -> Result<Games, ServerError> {
    Ok(Games)
}

impl Games {
    pub(crate) fn offered(&self) -> ServerCapabilities {
        ServerCapabilities::default()
    }

    pub(crate) fn offers(&self, _kind: StreamKind) -> bool {
        false
    }

    pub(crate) fn spawn_tickers(&self) -> Vec<JoinHandle<()>> {
        Vec::new()
    }

    pub(crate) async fn serve(
        &self,
        _kind: StreamKind,
        _send: quinn::SendStream,
        _recv: quinn::RecvStream,
        _peer: StreamPeer,
    ) {
    }

    pub(crate) async fn connected(
        &self,
        _id: SessionId,
        _account_id: AccountId,
        _display_name: String,
        _channel_id: Option<ChannelId>,
        _is_bot: bool,
    ) {
    }

    pub(crate) async fn disconnected(&self, _id: SessionId, _account_id: AccountId) {}

    pub(crate) async fn moved(&self, _id: SessionId, _channel_id: Option<ChannelId>) {}

    pub(crate) async fn renamed(&self, _id: SessionId, _display_name: &str) {}
}
