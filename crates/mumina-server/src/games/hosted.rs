//! Built with games: open them on the server's database.

use mumina_games_server::{GameError, Offered};

use crate::config::{GamesConfig, ServerError};
use crate::store::ServerStore;

pub(crate) use mumina_games_server::{Games, StreamPeer};

/// Set up the games `config` switches on. Blocking (database).
pub(crate) fn open_games(store: &ServerStore, config: GamesConfig) -> Result<Games, ServerError> {
    let offered = Offered {
        racing: config.enabled && config.racing,
        draw: config.enabled && config.draw,
        chickens: config.enabled && config.chickens,
    };
    Ok(Games::open(store.game_store()?, offered)?)
}

impl From<GameError> for ServerError {
    fn from(err: GameError) -> Self {
        match err {
            GameError::Sqlite(e) => Self::Sqlite(e),
            GameError::Crypto(e) => Self::Crypto(e),
            GameError::Protocol(e) => Self::Protocol(e),
            GameError::Store(e) => Self::Store(e),
        }
    }
}
