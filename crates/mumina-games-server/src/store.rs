//! The games' tables in the server's `mumina.db`: chickens, shared circuits and word lists.
//!
//! The connection and storage key are shared with the server's own store. All `rusqlite` work
//! runs inside `tokio::task::spawn_blocking`.

use std::sync::{Arc, Mutex};

use mumina_crypto::StorageKey;
use rusqlite::Connection;
use thiserror::Error;

mod chickens;
mod draw_word_lists;
mod tracks;

/// Why a game could not read or write its tables.
#[derive(Debug, Error)]
pub enum GameError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("crypto error: {0}")]
    Crypto(#[from] mumina_crypto::CryptoError),
    #[error("protocol error: {0}")]
    Protocol(#[from] mumina_protocol::ProtocolError),
    #[error("storage error: {0}")]
    Store(String),
}

/// Handle on the games' tables.
#[derive(Clone)]
pub struct GameStore {
    conn: Arc<Mutex<Connection>>,
    key: Arc<StorageKey>,
}

impl GameStore {
    /// Use the server's open database, creating or upgrading the games' tables in it. Blocking.
    ///
    /// # Errors
    /// Database failure.
    pub fn open(conn: Arc<Mutex<Connection>>, key: Arc<StorageKey>) -> Result<Self, GameError> {
        let store = Self { conn, key };
        store.with_conn(|conn| {
            tracks::migrate(conn)?;
            chickens::migrate(conn)?;
            draw_word_lists::migrate(conn)
        })?;
        Ok(store)
    }

    /// Stop every chicken's neglect clock while the server doesn't offer chickens: their owners
    /// can't be seen until it does again, and then they count as seen at that moment. Blocking.
    pub(crate) fn pause_neglect(&self) -> Result<(), GameError> {
        self.with_conn(chickens::forget_all_last_seen)
    }

    fn with_conn(
        &self,
        f: impl FnOnce(&Connection) -> rusqlite::Result<()>,
    ) -> Result<(), GameError> {
        let conn = self
            .conn
            .lock()
            .map_err(|_| GameError::Store("The database is unavailable".into()))?;
        Ok(f(&conn)?)
    }

    /// A database and key of its own in `dir`, laid out like the server's data directory.
    #[cfg(test)]
    pub(crate) fn open_in_dir(dir: &std::path::Path) -> Result<Self, GameError> {
        std::fs::create_dir_all(dir).expect("create a test directory");
        let key = StorageKey::load_or_create(&dir.join("storage.key"))?;
        let conn = Connection::open(dir.join("mumina.db"))?;
        Self::open(Arc::new(Mutex::new(conn)), Arc::new(key))
    }
}
