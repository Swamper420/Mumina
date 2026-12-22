//! Pet chickens: an encrypted CBOR profile and an optional encrypted cluck per identity.
//! Online time and the battle record are also plain columns (they win on load). `last_seen`
//! (unix seconds) is when the owner was last connected: 14 days away and the chicken dies.
use super::{ServerError, ServerStore, ServerStoreInner};
use mumina_protocol::coop::Chicken;
use mumina_protocol::{PublicKeyBytes, decode_cbor_payload, encode_cbor_frame};
use rusqlite::{Connection, OptionalExtension, params};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

pub(super) fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS chickens (
        pubkey BLOB PRIMARY KEY, online_secs INTEGER NOT NULL,
        wins INTEGER NOT NULL, losses INTEGER NOT NULL,
        nonce BLOB NOT NULL, ciphertext BLOB NOT NULL,
        cluck_nonce BLOB, cluck_ciphertext BLOB, last_seen INTEGER
    );",
    )?;
    let has_last_seen = conn
        .prepare("PRAGMA table_info(chickens)")?
        .query_map([], |r| r.get::<_, String>(1))?
        .collect::<rusqlite::Result<Vec<_>>>()?
        .iter()
        .any(|c| c == "last_seen");
    if !has_last_seen {
        conn.execute_batch("ALTER TABLE chickens ADD COLUMN last_seen INTEGER;")?;
    }
    // Rows from before the column count as seen now: nobody's chicken dies on upgrade.
    conn.execute(
        "UPDATE chickens SET last_seen=?1 WHERE last_seen IS NULL",
        [db_secs(unix_now())],
    )?;
    Ok(())
}

/// Wall-clock unix seconds.
fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn db_secs(secs: u64) -> i64 {
    i64::try_from(secs).unwrap_or(i64::MAX)
}

type Row = (i64, i64, i64, [u8; 24], Vec<u8>, bool);
type Sealed = (Option<[u8; 24]>, Option<Vec<u8>>);

impl ServerStore {
    async fn coop_db<T: Send + 'static>(
        &self,
        f: impl FnOnce(&Connection, &ServerStoreInner) -> Result<T, ServerError> + Send + 'static,
    ) -> Result<T, ServerError> {
        let inner: Arc<ServerStoreInner> = self.inner.clone();
        let unavailable = || ServerError::Store("Chicken coop unavailable".into());
        tokio::task::spawn_blocking(move || {
            let conn = inner.conn.lock().map_err(|_| unavailable())?;
            f(&conn, &inner)
        })
        .await
        .map_err(|_| unavailable())?
    }

    /// The chicken of `pubkey`, if it ever had one.
    ///
    /// # Errors
    /// Database, decryption or decoding failure.
    pub async fn load_chicken(
        &self,
        pubkey: PublicKeyBytes,
    ) -> Result<Option<Chicken>, ServerError> {
        self.coop_db(move |conn, inner| {
            let row: Option<Row> = conn
                .query_row(
                    "SELECT online_secs,wins,losses,nonce,ciphertext,cluck_ciphertext IS NOT NULL
                     FROM chickens WHERE pubkey=?1",
                    [pubkey],
                    |r| {
                        Ok((
                            r.get(0)?,
                            r.get(1)?,
                            r.get(2)?,
                            r.get(3)?,
                            r.get(4)?,
                            r.get(5)?,
                        ))
                    },
                )
                .optional()?;
            let Some((online_secs, wins, losses, nonce, encrypted, has_cluck)) = row else {
                return Ok(None);
            };
            let bytes = inner
                .storage_key
                .decrypt_chicken(&pubkey, &nonce, &encrypted)?;
            let mut chicken: Chicken = decode_cbor_payload(&bytes)?;
            if chicken.pubkey != pubkey {
                return Err(ServerError::Store(
                    "Stored chicken belongs to someone else".into(),
                ));
            }
            chicken.online_secs = u64::try_from(online_secs).unwrap_or(0);
            chicken.wins = u32::try_from(wins).unwrap_or(0);
            chicken.losses = u32::try_from(losses).unwrap_or(0);
            chicken.has_cluck = has_cluck;
            Ok(Some(chicken))
        })
        .await
    }

    /// Insert or replace the profile of `chicken.pubkey` (keeps its cluck).
    ///
    /// # Errors
    /// Database, encryption or encoding failure.
    pub async fn save_chicken(&self, chicken: &Chicken) -> Result<(), ServerError> {
        let chicken = chicken.clone();
        self.coop_db(move |conn, inner| {
            let frame = encode_cbor_frame(&chicken)?;
            let (nonce, encrypted) = inner
                .storage_key
                .encrypt_chicken(&chicken.pubkey, &frame[4..])?;
            // A new row counts as seen now; updates leave `last_seen` to `touch_chickens`.
            conn.execute(
                "INSERT INTO chickens (pubkey,online_secs,wins,losses,nonce,ciphertext,last_seen)
                 VALUES (?1,?2,?3,?4,?5,?6,?7)
                 ON CONFLICT(pubkey) DO UPDATE SET online_secs=?2,wins=?3,losses=?4,
                 nonce=?5,ciphertext=?6",
                params![
                    chicken.pubkey,
                    db_secs(chicken.online_secs),
                    chicken.wins,
                    chicken.losses,
                    nonce,
                    encrypted,
                    db_secs(unix_now())
                ],
            )?;
            Ok(())
        })
        .await
    }

    /// When the owner of `pubkey` was last connected (unix seconds), if it has a chicken.
    ///
    /// # Errors
    /// Database failure.
    pub async fn load_last_seen(&self, pubkey: PublicKeyBytes) -> Result<Option<u64>, ServerError> {
        self.coop_db(move |conn, _| {
            let seen: Option<Option<i64>> = conn
                .query_row(
                    "SELECT last_seen FROM chickens WHERE pubkey=?1",
                    [pubkey],
                    |r| r.get(0),
                )
                .optional()?;
            // A row without a time (written by an older server mid-upgrade) counts as now.
            Ok(seen.map(|s| s.map_or_else(unix_now, |s| u64::try_from(s).unwrap_or(0))))
        })
        .await
    }

    /// Record that the owners of `pubkeys` were connected at `secs` (unix seconds).
    ///
    /// # Errors
    /// Database failure.
    pub async fn touch_chickens(
        &self,
        pubkeys: Vec<PublicKeyBytes>,
        secs: u64,
    ) -> Result<(), ServerError> {
        if pubkeys.is_empty() {
            return Ok(());
        }
        self.coop_db(move |conn, _| {
            let tx = conn.unchecked_transaction()?;
            {
                let mut stmt = tx.prepare("UPDATE chickens SET last_seen=?2 WHERE pubkey=?1")?;
                for pubkey in pubkeys {
                    stmt.execute(params![pubkey, db_secs(secs)])?;
                }
            }
            tx.commit()?;
            Ok(())
        })
        .await
    }

    /// Clear `last_seen` of `pubkey`, like a row from before the column existed.
    #[cfg(test)]
    pub(crate) async fn forget_last_seen(&self, pubkey: PublicKeyBytes) {
        self.coop_db(move |conn, _| {
            conn.execute(
                "UPDATE chickens SET last_seen=NULL WHERE pubkey=?1",
                [pubkey],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    }

    /// Save `chicken` the way a server from before careers did: its CBOR has no such field.
    #[cfg(test)]
    pub(crate) async fn save_chicken_without_career(&self, chicken: &Chicken) {
        fn bytes<S: serde::Serializer>(v: &[u8], s: S) -> Result<S::Ok, S::Error> {
            s.serialize_bytes(v)
        }
        #[derive(serde::Serialize)]
        struct Old {
            pubkey: PublicKeyBytes,
            name: String,
            online_secs: u64,
            color: u32,
            #[serde(serialize_with = "bytes")]
            pattern: Vec<u8>,
            hat: Option<u8>,
            hats: Vec<u8>,
            moves: Vec<u8>,
            learned_level: u8,
            wins: u32,
            losses: u32,
            has_cluck: bool,
            breed: u8,
            egg_style: u8,
        }
        self.save_chicken(chicken).await.unwrap();
        let c = chicken.clone();
        let old = Old {
            pubkey: c.pubkey,
            name: c.name,
            online_secs: c.online_secs,
            color: c.color,
            pattern: c.pattern,
            hat: c.hat,
            hats: c.hats,
            moves: c.moves,
            learned_level: c.learned_level,
            wins: c.wins,
            losses: c.losses,
            has_cluck: c.has_cluck,
            breed: c.breed,
            egg_style: c.egg_style,
        };
        self.coop_db(move |conn, inner| {
            let frame = encode_cbor_frame(&old)?;
            let (nonce, encrypted) = inner
                .storage_key
                .encrypt_chicken(&old.pubkey, &frame[4..])?;
            conn.execute(
                "UPDATE chickens SET nonce=?2,ciphertext=?3 WHERE pubkey=?1",
                params![old.pubkey, nonce, encrypted],
            )?;
            Ok(())
        })
        .await
        .unwrap();
    }

    /// The recorded cluck of `pubkey` (`encode_cluck` bytes), if any.
    ///
    /// # Errors
    /// Database or decryption failure.
    pub async fn load_cluck(&self, pubkey: PublicKeyBytes) -> Result<Option<Vec<u8>>, ServerError> {
        self.coop_db(move |conn, inner| {
            let row: Option<Sealed> = conn
                .query_row(
                    "SELECT cluck_nonce,cluck_ciphertext FROM chickens WHERE pubkey=?1",
                    [pubkey],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            match row {
                Some((Some(nonce), Some(encrypted))) => Ok(Some(
                    inner
                        .storage_key
                        .decrypt_cluck(&pubkey, &nonce, &encrypted)?,
                )),
                _ => Ok(None),
            }
        })
        .await
    }

    /// Replace (or with `None` remove) the cluck of a saved chicken.
    ///
    /// # Errors
    /// The chicken was never saved, or a database or encryption failure.
    pub async fn save_cluck(
        &self,
        pubkey: PublicKeyBytes,
        cluck: Option<Vec<u8>>,
    ) -> Result<(), ServerError> {
        self.coop_db(move |conn, inner| {
            let sealed = cluck
                .map(|c| inner.storage_key.encrypt_cluck(&pubkey, &c))
                .transpose()?;
            let (nonce, encrypted) = sealed.unzip();
            let changed = conn.execute(
                "UPDATE chickens SET cluck_nonce=?2,cluck_ciphertext=?3 WHERE pubkey=?1",
                params![pubkey, nonce, encrypted],
            )?;
            if changed == 0 {
                return Err(ServerError::Store(
                    "Save the chicken before its cluck".into(),
                ));
            }
            Ok(())
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn encrypted_chickens_and_clucks_survive_restart() {
        let dir = std::env::temp_dir().join(format!("mumina-chickens-{}", std::process::id()));
        let open = || {
            let path = dir.clone();
            tokio::task::spawn_blocking(move || ServerStore::open(&path, 1024, 1024).unwrap())
        };
        let db = open().await.unwrap();
        let chicken = Chicken {
            pubkey: [4; 32],
            name: "Nugget".into(),
            online_secs: 12_345,
            color: 0x12_34_56,
            pattern: vec![0x21; mumina_protocol::coop::PATTERN_BYTES],
            hat: Some(3),
            hats: vec![3, 3, 7],
            moves: vec![0, 1],
            learned_level: 1,
            wins: 2,
            losses: 5,
            has_cluck: true,
            breed: 2,
            egg_style: 3,
            career: Some(mumina_protocol::coop::Career {
                xp: 321,
                badges: 0b101,
                ..Default::default()
            }),
        };
        assert!(db.load_chicken([4; 32]).await.unwrap().is_none());
        assert!(db.save_cluck([4; 32], Some(vec![0, 1, 9])).await.is_err());
        db.save_chicken(&chicken).await.unwrap();
        db.save_cluck([4; 32], Some(vec![0, 1, 9])).await.unwrap();
        drop(db);

        let db = open().await.unwrap();
        assert_eq!(
            db.load_chicken([4; 32]).await.unwrap(),
            Some(chicken.clone())
        );
        assert_eq!(db.load_cluck([4; 32]).await.unwrap(), Some(vec![0, 1, 9]));
        // Profiles and clucks are sealed: nothing readable in the table.
        let raw: Vec<u8> = db
            .coop_db(|conn, _| {
                Ok(conn.query_row("SELECT ciphertext FROM chickens", [], |r| r.get(0))?)
            })
            .await
            .unwrap();
        assert!(!raw.windows(6).any(|w| w == b"Nugget"));
        // A profile moved to another identity fails authentication.
        db.coop_db(|conn, _| Ok(conn.execute("UPDATE chickens SET pubkey=?1", [[5u8; 32]])?))
            .await
            .unwrap();
        assert!(db.load_chicken([5; 32]).await.is_err());
        assert!(db.load_cluck([5; 32]).await.is_err());
        db.coop_db(|conn, _| Ok(conn.execute("UPDATE chickens SET pubkey=?1", [[4u8; 32]])?))
            .await
            .unwrap();

        db.save_cluck([4; 32], None).await.unwrap();
        assert_eq!(db.load_cluck([4; 32]).await.unwrap(), None);
        let reloaded = db.load_chicken([4; 32]).await.unwrap().unwrap();
        assert!(!reloaded.has_cluck);
        drop(db);
        tokio::fs::remove_dir_all(dir).await.unwrap();
    }

    #[tokio::test]
    async fn last_seen_persists_and_upgraded_rows_count_as_seen_now() {
        let dir = std::env::temp_dir().join(format!("mumina-last-seen-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let open = || {
            let path = dir.clone();
            tokio::task::spawn_blocking(move || ServerStore::open(&path, 1024, 1024).unwrap())
        };
        let db = open().await.unwrap();
        let chicken = Chicken {
            pubkey: [6; 32],
            name: "Old".into(),
            ..Chicken::default()
        };
        assert_eq!(db.load_last_seen([6; 32]).await.unwrap(), None);
        db.save_chicken(&chicken).await.unwrap();
        let fresh = db.load_last_seen([6; 32]).await.unwrap().unwrap();
        assert!(fresh.abs_diff(unix_now()) < 60);
        db.touch_chickens(vec![[6; 32]], 1_000).await.unwrap();
        // Saving the profile again leaves the time alone.
        db.save_chicken(&chicken).await.unwrap();
        drop(db);

        let db = open().await.unwrap();
        assert_eq!(db.load_last_seen([6; 32]).await.unwrap(), Some(1_000));
        // Rebuild the table the way an older server made it (no `last_seen`).
        db.coop_db(|conn, _| {
            conn.execute_batch(
                "CREATE TABLE old_chickens (
                    pubkey BLOB PRIMARY KEY, online_secs INTEGER NOT NULL,
                    wins INTEGER NOT NULL, losses INTEGER NOT NULL,
                    nonce BLOB NOT NULL, ciphertext BLOB NOT NULL,
                    cluck_nonce BLOB, cluck_ciphertext BLOB);
                 INSERT INTO old_chickens SELECT pubkey,online_secs,wins,losses,nonce,
                    ciphertext,cluck_nonce,cluck_ciphertext FROM chickens;
                 DROP TABLE chickens;
                 ALTER TABLE old_chickens RENAME TO chickens;",
            )?;
            Ok(())
        })
        .await
        .unwrap();
        drop(db);

        let db = open().await.unwrap();
        let upgraded = db.load_last_seen([6; 32]).await.unwrap().unwrap();
        assert!(upgraded.abs_diff(unix_now()) < 60);
        assert_eq!(db.load_chicken([6; 32]).await.unwrap(), Some(chicken));
        drop(db);
        tokio::fs::remove_dir_all(dir).await.unwrap();
    }
}
