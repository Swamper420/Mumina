//! What games save, encrypted, in the server's `mumina.db`.
//!
//! Games run on threads of their own, so the calls here may block.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use mumina_arcade::abi::{MAX_KEY_BYTES, MAX_KEYS, MAX_VALUE_BYTES};
use mumina_crypto::StorageKey;
use rusqlite::{Connection, OptionalExtension, params};
use thiserror::Error;

/// How much one game may save.
pub const QUOTA_BYTES: u64 = 256 * 1024 * 1024;
/// Overhead charged per saved row toward quota.
const ROW_OVERHEAD: u64 = 64;
/// Most rows one game may save.
const MAX_ROWS_PER_GAME: u64 = 100_000;

#[derive(Debug, Error)]
pub enum StoreError {
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("crypto error: {0}")]
    Crypto(#[from] mumina_crypto::CryptoError),
    #[error("keys must have 1 to {MAX_KEY_BYTES} bytes")]
    BadKey,
    #[error("values may have at most {} MiB", MAX_VALUE_BYTES / 1024 / 1024)]
    TooLarge,
    #[error("this game has saved as much as it may ({} MiB)", QUOTA_BYTES / 1024 / 1024)]
    Full,
}

#[derive(Clone)]
pub struct ArcadeStore {
    conn: Arc<Mutex<Connection>>,
    key: Arc<StorageKey>,
    /// `(bytes, row_count)` each game has saved, once somebody asked.
    /// Always locked after `conn` so DB reads, quota checks, writes, and cache updates are atomic.
    used: Arc<Mutex<HashMap<String, (u64, u64)>>>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

fn query_usage(conn: &Connection, game: &str) -> Result<(u64, u64), StoreError> {
    let (used, rows): (i64, i64) = conn.query_row(
        "SELECT COALESCE(SUM(length(ciphertext) + length(CAST(key AS BLOB)) + ?2), 0), COUNT(*)
         FROM arcade_saves WHERE game = ?1",
        params![game, ROW_OVERHEAD as i64],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    Ok((used.unsigned_abs(), rows.unsigned_abs()))
}

impl ArcadeStore {
    /// Use the server's open database. Blocking.
    ///
    /// # Errors
    /// Database failure.
    pub fn open(conn: Arc<Mutex<Connection>>, key: Arc<StorageKey>) -> Result<Self, StoreError> {
        lock(&conn).execute_batch(
            "CREATE TABLE IF NOT EXISTS arcade_saves (
                 game TEXT NOT NULL,
                 key TEXT NOT NULL,
                 nonce BLOB NOT NULL,
                 ciphertext BLOB NOT NULL,
                 PRIMARY KEY (game, key)
             ) WITHOUT ROWID;",
        )?;
        let store = Self {
            conn,
            key,
            used: Arc::default(),
        };
        crate::legacy::import(&store)?;
        Ok(store)
    }

    pub(crate) fn conn(&self) -> MutexGuard<'_, Connection> {
        lock(&self.conn)
    }

    pub(crate) fn storage_key(&self) -> &StorageKey {
        &self.key
    }

    pub(crate) fn get(&self, game: &str, key: &str) -> Result<Option<Vec<u8>>, StoreError> {
        let row: Option<([u8; 24], Vec<u8>)> = self
            .conn()
            .query_row(
                "SELECT nonce, ciphertext FROM arcade_saves WHERE game = ?1 AND key = ?2",
                params![game, key],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        row.map(|(nonce, data)| Ok(self.key.decrypt_arcade_value(game, key, &nonce, &data)?))
            .transpose()
    }

    pub(crate) fn put(&self, game: &str, key: &str, value: &[u8]) -> Result<(), StoreError> {
        if !(1..=MAX_KEY_BYTES).contains(&key.len()) {
            return Err(StoreError::BadKey);
        }
        if value.len() > MAX_VALUE_BYTES {
            return Err(StoreError::TooLarge);
        }
        let (nonce, data) = self.key.encrypt_arcade_value(game, key, value)?;
        let row_size = |data_len: u64| data_len + key.len() as u64 + ROW_OVERHEAD;
        let new_size = row_size(data.len() as u64);
        let conn = self.conn();
        let mut cache = lock(&self.used);
        let (mut used, mut rows) = match cache.get(game) {
            Some(&entry) => entry,
            None => query_usage(&conn, game)?,
        };
        let old: Option<i64> = conn
            .query_row(
                "SELECT length(ciphertext) FROM arcade_saves WHERE game = ?1 AND key = ?2",
                params![game, key],
                |r| r.get(0),
            )
            .optional()?;
        match old {
            Some(len) => {
                used = used.saturating_sub(row_size(len.unsigned_abs()));
            }
            None => {
                if rows >= MAX_ROWS_PER_GAME {
                    return Err(StoreError::Full);
                }
                rows = rows.saturating_add(1);
            }
        }
        used = used.saturating_add(new_size);
        if used > QUOTA_BYTES {
            return Err(StoreError::Full);
        }
        conn.execute(
            "INSERT INTO arcade_saves (game, key, nonce, ciphertext) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (game, key) DO UPDATE SET nonce = ?3, ciphertext = ?4",
            params![game, key, nonce, data],
        )?;
        cache.insert(game.to_owned(), (used, rows));
        Ok(())
    }

    pub(crate) fn delete(&self, game: &str, key: &str) -> Result<(), StoreError> {
        let conn = self.conn();
        let old: Option<i64> = conn
            .query_row(
                "SELECT length(ciphertext) FROM arcade_saves WHERE game = ?1 AND key = ?2",
                params![game, key],
                |r| r.get(0),
            )
            .optional()?;
        conn.execute(
            "DELETE FROM arcade_saves WHERE game = ?1 AND key = ?2",
            params![game, key],
        )?;
        let mut cache = lock(&self.used);
        if let (Some(len), Some((used, rows))) = (old, cache.get_mut(game)) {
            let removed = len.unsigned_abs() + key.len() as u64 + ROW_OVERHEAD;
            *used = used.saturating_sub(removed);
            *rows = rows.saturating_sub(1);
        }
        Ok(())
    }

    /// Keys in order that start with `prefix` and come after `after`.
    pub(crate) fn keys(
        &self,
        game: &str,
        prefix: &str,
        after: Option<&str>,
    ) -> Result<Vec<String>, StoreError> {
        let from = after.map_or(prefix, |after| after.max(prefix));
        let conn = self.conn();
        let mut rows = conn.prepare_cached(
            "SELECT key FROM arcade_saves WHERE game = ?1 AND key >= ?2 ORDER BY key LIMIT ?3",
        )?;
        let keys = rows.query_map(params![game, from, MAX_KEYS as i64 + 1], |r| r.get(0))?;
        let mut out: Vec<String> = Vec::new();
        for key in keys {
            let key: String = key?;
            if !key.starts_with(prefix) {
                break;
            }
            if after != Some(key.as_str()) && out.len() < MAX_KEYS {
                out.push(key);
            }
        }
        Ok(out)
    }

    /// Bytes a game has saved.
    pub(crate) fn used(&self, game: &str) -> Result<u64, StoreError> {
        let conn = self.conn();
        let mut cache = lock(&self.used);
        if let Some(&(used, _)) = cache.get(game) {
            return Ok(used);
        }
        let (used, rows) = query_usage(&conn, game)?;
        cache.insert(game.to_owned(), (used, rows));
        Ok(used)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub(crate) fn store() -> ArcadeStore {
        let conn = Connection::open_in_memory().unwrap();
        ArcadeStore::open(Arc::new(Mutex::new(conn)), Arc::new(StorageKey::generate())).unwrap()
    }

    #[test]
    fn games_only_see_what_they_saved_themselves() {
        let store = store();
        store.put("pong", "best", b"7").unwrap();
        store.put("pong", "best", b"8").unwrap();
        store.put("golf", "best", b"70").unwrap();
        assert_eq!(store.get("pong", "best").unwrap().unwrap(), b"8");
        store.delete("pong", "best").unwrap();
        assert_eq!(store.get("pong", "best").unwrap(), None);
        assert_eq!(store.get("golf", "best").unwrap().unwrap(), b"70");
        assert_eq!(store.used("pong").unwrap(), 0);
    }

    #[test]
    fn keys_come_in_pages_and_only_with_their_prefix() {
        let store = store();
        for i in 0..MAX_KEYS + 5 {
            store.put("pong", &format!("a/{i:05}"), b"").unwrap();
        }
        store.put("pong", "a", b"").unwrap();
        store.put("pong", "b/1", b"").unwrap();
        let first = store.keys("pong", "a/", None).unwrap();
        assert_eq!((first.len(), first[0].as_str()), (MAX_KEYS, "a/00000"));
        let rest = store
            .keys("pong", "a/", first.last().map(String::as_str))
            .unwrap();
        assert_eq!(rest.len(), 5);
        assert_eq!(store.keys("pong", "c", None).unwrap(), Vec::<String>::new());
    }

    #[test]
    fn a_game_has_a_limit() {
        let store = store();
        let big = vec![0; MAX_VALUE_BYTES];
        assert!(matches!(
            store.put("pong", "", b"x"),
            Err(StoreError::BadKey)
        ));
        assert!(matches!(
            store.put("pong", "x", &vec![0; MAX_VALUE_BYTES + 1]),
            Err(StoreError::TooLarge)
        ));
        lock(&store.used).insert("pong".into(), (QUOTA_BYTES - 100, 1));
        assert!(matches!(
            store.put("pong", "x", &big),
            Err(StoreError::Full)
        ));
        store.put("golf", "x", &big).unwrap();
        store.put("golf", "x", b"small again").unwrap();
        assert!(store.used("golf").unwrap() < 200);
    }
}
