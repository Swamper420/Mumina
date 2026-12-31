//! Hands what the games before the arcade saved (Mumina 10 and older) to the games that took
//! their place, once. The old tables stay as they are.
//!
//! The new games find it under `legacy/` keys, as CBOR.

use rusqlite::{Connection, params};
use serde::Serialize;
use tracing::{info, warn};

use crate::store::{ArcadeStore, StoreError};

/// Saved under this name, which no game can have.
const NOBODY: &str = "";
const DONE: &str = "legacy-imported";

/// For `chickens`, as `legacy/chicken/<account in hex>`.
#[derive(Serialize)]
struct Chicken {
    online_secs: i64,
    wins: i64,
    losses: i64,
    /// Seconds since 1970.
    last_seen: Option<i64>,
    #[serde(with = "serde_bytes")]
    profile: Vec<u8>,
    #[serde(with = "serde_bytes")]
    cluck: Option<Vec<u8>>,
}

/// For `race`, as `legacy/track/<name>`.
#[derive(Serialize)]
struct Track {
    #[serde(with = "serde_bytes")]
    owner: [u8; 32],
    #[serde(with = "serde_bytes")]
    track: Vec<u8>,
}

/// For `draw-and-guess`, as `legacy/words/<id>`.
#[derive(Serialize)]
struct Words {
    #[serde(with = "serde_bytes")]
    owner: [u8; 32],
    name: String,
    language: String,
    #[serde(with = "serde_bytes")]
    words: Vec<u8>,
}

fn exists(conn: &Connection, table: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        [table],
        |r| r.get(0),
    )
}

type Found = Vec<(&'static str, String, Vec<u8>)>;

/// One damaged row must not cost the others.
fn keep(found: &mut Found, game: &'static str, key: String, value: Result<Vec<u8>, StoreError>) {
    match value {
        Ok(value) => found.push((game, key, value)),
        Err(e) => warn!(game, key, "could not carry over: {e}"),
    }
}

fn chickens(store: &ArcadeStore, conn: &Connection, found: &mut Found) -> Result<(), StoreError> {
    let has_last_seen = conn
        .prepare("PRAGMA table_info(chickens)")?
        .query_map([], |r| r.get::<_, String>(1))?
        .any(|name| name.is_ok_and(|name| name == "last_seen"));
    let last_seen = if has_last_seen { "last_seen" } else { "NULL" };
    let mut rows = conn.prepare(&format!(
        "SELECT pubkey, online_secs, wins, losses, {last_seen}, nonce, ciphertext, cluck_nonce,
                cluck_ciphertext
         FROM chickens WHERE length(pubkey) = 32"
    ))?;
    let rows = rows.query_map([], |r| {
        let owner: [u8; 32] = r.get(0)?;
        let chicken = Chicken {
            online_secs: r.get(1)?,
            wins: r.get(2)?,
            losses: r.get(3)?,
            last_seen: r.get(4)?,
            profile: Vec::new(),
            cluck: None,
        };
        let profile: ([u8; 24], Vec<u8>) = (r.get(5)?, r.get(6)?);
        let cluck: (Option<[u8; 24]>, Option<Vec<u8>>) = (r.get(7)?, r.get(8)?);
        Ok((owner, chicken, profile, cluck))
    })?;
    let key = store.storage_key();
    for row in rows {
        let (owner, mut chicken, (nonce, profile), cluck) = row?;
        let value = key
            .decrypt_chicken(&owner, &nonce, &profile)
            .map(|profile| {
                chicken.profile = profile;
                if let (Some(nonce), Some(cluck)) = cluck {
                    chicken.cluck = key.decrypt_cluck(&owner, &nonce, &cluck).ok();
                }
                mumina_arcade::encode(&chicken)
            });
        let name = format!("legacy/chicken/{}", hex::encode(owner));
        keep(found, "chickens", name, value.map_err(Into::into));
    }
    Ok(())
}

fn tracks(store: &ArcadeStore, conn: &Connection, found: &mut Found) -> Result<(), StoreError> {
    let mut rows = conn.prepare(
        "SELECT name, owner, nonce, ciphertext FROM race_tracks WHERE length(owner) = 32",
    )?;
    let rows = rows.query_map([], |r| {
        let nonce: [u8; 24] = r.get(2)?;
        Ok((
            r.get::<_, String>(0)?,
            r.get(1)?,
            nonce,
            r.get::<_, Vec<u8>>(3)?,
        ))
    })?;
    for row in rows {
        let (name, owner, nonce, data) = row?;
        let track = store
            .storage_key()
            .decrypt_track(&owner, &name, &nonce, &data);
        let value = track.map(|track| mumina_arcade::encode(&Track { owner, track }));
        keep(
            found,
            "race",
            format!("legacy/track/{name}"),
            value.map_err(Into::into),
        );
    }
    Ok(())
}

fn words(store: &ArcadeStore, conn: &Connection, found: &mut Found) -> Result<(), StoreError> {
    let mut rows = conn.prepare(
        "SELECT id, revision, owner, name, language, words_nonce, words_ciphertext
         FROM draw_word_lists WHERE length(owner) = 32",
    )?;
    let rows = rows.query_map([], |r| {
        let ids: (u32, u32) = (r.get(0)?, r.get(1)?);
        let list = Words {
            owner: r.get(2)?,
            name: r.get(3)?,
            language: r.get(4)?,
            words: Vec::new(),
        };
        let nonce: [u8; 24] = r.get(5)?;
        Ok((ids, list, nonce, r.get::<_, Vec<u8>>(6)?))
    })?;
    for row in rows {
        let ((id, revision), mut list, nonce, data) = row?;
        let key = store.storage_key();
        let words = key.decrypt_draw_words(id, revision, &list.owner, &nonce, &data);
        let value = words.map(|words| {
            list.words = words;
            mumina_arcade::encode(&list)
        });
        keep(
            found,
            "draw-and-guess",
            format!("legacy/words/{id}"),
            value.map_err(Into::into),
        );
    }
    Ok(())
}

type Reader = fn(&ArcadeStore, &Connection, &mut Found) -> Result<(), StoreError>;

pub(crate) fn import(store: &ArcadeStore) -> Result<(), StoreError> {
    if store.get(NOBODY, DONE)?.is_some() {
        return Ok(());
    }
    let mut found = Found::new();
    let readers: [(&str, Reader); 3] = [
        ("chickens", chickens),
        ("race_tracks", tracks),
        ("draw_word_lists", words),
    ];
    let mut conn = store.conn();
    for (table, read) in readers {
        if exists(&conn, table)? {
            read(store, &conn, &mut found)?;
        }
    }
    if !found.is_empty() {
        info!(
            count = found.len(),
            "carrying over what the old games saved"
        );
    }
    found.push((NOBODY, DONE.into(), Vec::new()));
    // All of it or nothing, so that a server that stops in between starts over.
    let all = conn.transaction()?;
    for (game, key, value) in found {
        let (nonce, data) = store
            .storage_key()
            .encrypt_arcade_value(game, &key, &value)?;
        all.execute(
            "INSERT OR IGNORE INTO arcade_saves (game, key, nonce, ciphertext)
             VALUES (?1, ?2, ?3, ?4)",
            params![game, key, nonce, data],
        )?;
    }
    all.commit()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::sync::{Arc, Mutex};

    use mumina_crypto::StorageKey;
    use serde::Deserialize;

    use super::*;

    #[derive(Deserialize)]
    struct ReadTrack {
        #[serde(with = "serde_bytes")]
        track: Vec<u8>,
    }

    #[test]
    fn old_games_leave_their_things_to_the_new_ones() {
        let key = Arc::new(StorageKey::generate());
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(
            "CREATE TABLE race_tracks (name TEXT PRIMARY KEY, owner BLOB NOT NULL,
                 nonce BLOB NOT NULL, ciphertext BLOB NOT NULL);
             CREATE TABLE chickens (pubkey BLOB PRIMARY KEY, online_secs INTEGER NOT NULL,
                 wins INTEGER NOT NULL, losses INTEGER NOT NULL, nonce BLOB NOT NULL,
                 ciphertext BLOB NOT NULL, cluck_nonce BLOB, cluck_ciphertext BLOB);",
        )
        .unwrap();
        let owner = [9_u8; 32];
        let (nonce, data) = key.encrypt_track(&owner, "Dunes", b"circuit").unwrap();
        let add = "INSERT INTO race_tracks VALUES (?1, ?2, ?3, ?4)";
        conn.execute(add, params!["Dunes", owner, nonce, data])
            .unwrap();
        conn.execute(add, params!["Broken", owner, nonce, data])
            .unwrap();
        let (nonce, data) = key.encrypt_chicken(&owner, b"profile").unwrap();
        conn.execute(
            "INSERT INTO chickens VALUES (?1, 60, 2, 1, ?2, ?3, NULL, NULL)",
            params![owner, nonce, data],
        )
        .unwrap();
        let conn = Arc::new(Mutex::new(conn));

        let store = ArcadeStore::open(Arc::clone(&conn), Arc::clone(&key)).unwrap();
        assert_eq!(
            store.keys("race", "legacy/", None).unwrap(),
            ["legacy/track/Dunes"]
        );
        let track = store.get("race", "legacy/track/Dunes").unwrap().unwrap();
        let track: ReadTrack = mumina_arcade::decode(&track).unwrap();
        assert_eq!(track.track, b"circuit");
        assert_eq!(
            store
                .keys("chickens", "legacy/chicken/", None)
                .unwrap()
                .len(),
            1
        );

        // The new game is done with it. It must not come back with the next start.
        store.delete("race", "legacy/track/Dunes").unwrap();
        let store = ArcadeStore::open(conn, key).unwrap();
        assert!(store.keys("race", "", None).unwrap().is_empty());
    }
}
