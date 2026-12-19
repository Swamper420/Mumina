//! Pet chickens: an encrypted CBOR profile and an optional encrypted cluck per identity.
//! Online time and the battle record are also plain columns (they win on load).
use super::{ServerError, ServerStore, ServerStoreInner};
use mumina_protocol::coop::Chicken;
use mumina_protocol::{PublicKeyBytes, decode_cbor_payload, encode_cbor_frame};
use rusqlite::{Connection, OptionalExtension, params};
use std::sync::Arc;

pub(super) fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS chickens (
        pubkey BLOB PRIMARY KEY, online_secs INTEGER NOT NULL,
        wins INTEGER NOT NULL, losses INTEGER NOT NULL,
        nonce BLOB NOT NULL, ciphertext BLOB NOT NULL,
        cluck_nonce BLOB, cluck_ciphertext BLOB
    );",
    )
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
            conn.execute(
                "INSERT INTO chickens (pubkey,online_secs,wins,losses,nonce,ciphertext)
                 VALUES (?1,?2,?3,?4,?5,?6)
                 ON CONFLICT(pubkey) DO UPDATE SET online_secs=?2,wins=?3,losses=?4,
                 nonce=?5,ciphertext=?6",
                params![
                    chicken.pubkey,
                    i64::try_from(chicken.online_secs).unwrap_or(i64::MAX),
                    chicken.wins,
                    chicken.losses,
                    nonce,
                    encrypted
                ],
            )?;
            Ok(())
        })
        .await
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
}
