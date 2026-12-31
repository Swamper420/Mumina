//! Built with the arcade: open it on the server's database.

pub use mumina_arcade_server::folder;
pub(crate) use mumina_arcade_server::{Arcade, StreamPeer};

use crate::config::{ServerConfig, ServerError};
use crate::store::ServerStore;

/// Blocking (database).
pub(crate) fn open_arcade(
    store: &ServerStore,
    config: &ServerConfig,
) -> Result<Arcade, ServerError> {
    let dir = config.data_dir.join(super::ARCADE_DIR);
    // So that whoever wants to add a game finds the place for it.
    if let Err(e) = std::fs::create_dir_all(&dir) {
        tracing::warn!("could not create {}: {e}", dir.display());
    }
    Ok(Arcade::new(
        dir,
        store.arcade_store()?,
        config.arcade_enabled(),
    ))
}
