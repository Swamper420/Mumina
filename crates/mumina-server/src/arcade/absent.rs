//! Built without the arcade: the same calls as `mumina_arcade_server::Arcade`, offering nothing.
//! What games saved in `mumina.db` is never touched.

use mumina_net::quinn;
use mumina_protocol::{AccountId, ArcadeGame, ChannelId, SessionId};

use crate::config::{ServerConfig, ServerError};
use crate::store::ServerStore;

const ABSENT: &str = "This server was built without the arcade.";

#[derive(Clone)]
pub(crate) struct Arcade;

#[allow(dead_code)] // Filled in by the server for the real arcade; nothing reads it here.
pub(crate) struct StreamPeer {
    pub(crate) session_id: SessionId,
    pub(crate) account_id: AccountId,
    pub(crate) display_name: String,
    pub(crate) is_admin: bool,
}

pub(crate) fn open_arcade(
    _store: &ServerStore,
    _config: &ServerConfig,
) -> Result<Arcade, ServerError> {
    Ok(Arcade)
}

impl Arcade {
    pub(crate) const fn is_on(&self) -> bool {
        false
    }

    pub(crate) fn switch(&self, _on: bool) {}

    pub(crate) async fn run(self) {}

    pub(crate) fn stop(&self) {}

    pub(crate) fn install(&self, _bytes: &[u8]) -> Result<String, String> {
        Err(ABSENT.into())
    }

    pub(crate) fn remove(&self, _id: &str) -> std::io::Result<bool> {
        Ok(false)
    }

    pub(crate) fn switch_game(&self, _id: &str, _on: bool) -> std::io::Result<bool> {
        Ok(false)
    }

    pub(crate) fn list(&self) -> Vec<ArcadeGame> {
        Vec::new()
    }

    pub(crate) async fn serve(
        &self,
        _send: quinn::SendStream,
        _recv: quinn::RecvStream,
        _peer: StreamPeer,
    ) {
    }

    pub(crate) fn connected(
        &self,
        _session: SessionId,
        _account: AccountId,
        _name: String,
        _channel: Option<ChannelId>,
        _bot: bool,
    ) {
    }

    pub(crate) fn disconnected(&self, _session: SessionId) {}

    pub(crate) fn moved(&self, _session: SessionId, _channel: Option<ChannelId>) {}

    pub(crate) fn renamed(&self, _session: SessionId, _name: &str) {}
}
