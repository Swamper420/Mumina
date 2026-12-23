//! Authenticated shared circuits. Listing names never needs to decrypt the terrain.
use super::{ServerError, ServerStore};
use mumina_protocol::{PublicKeyBytes, decode_cbor_payload, encode_cbor_frame, racing::*};
use rusqlite::{Connection, OptionalExtension, params};

pub(super) fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS race_tracks (
        name TEXT PRIMARY KEY, owner BLOB NOT NULL,
        nonce BLOB NOT NULL, ciphertext BLOB NOT NULL
    );",
    )
}

impl ServerStore {
    pub(crate) async fn tracks(
        &self,
        req: TrackRequest,
        owner: PublicKeyBytes,
    ) -> Result<TrackResponse, ServerError> {
        let inner = self.inner.clone();
        let unavailable = || ServerError::Store("Circuit library unavailable".into());
        tokio::task::spawn_blocking(move || {
            let mut conn = inner.conn.lock().map_err(|_| unavailable())?;
            handle(&mut conn, &inner.storage_key, req, owner)
        })
        .await
        .map_err(|_| unavailable())?
    }
}

fn handle(
    conn: &mut Connection,
    key: &mumina_crypto::StorageKey,
    req: TrackRequest,
    owner: PublicKeyBytes,
) -> Result<TrackResponse, ServerError> {
    let tx = conn.transaction()?;
    let error = |s: &str| Ok(TrackResponse::Error(s.into()));
    match req {
        TrackRequest::List => {}
        TrackRequest::Load(name) => {
            let row = tx
                .query_row(
                    "SELECT owner,nonce,ciphertext FROM race_tracks WHERE name=?1",
                    [&name],
                    |r| {
                        Ok((
                            r.get::<_, PublicKeyBytes>(0)?,
                            r.get::<_, [u8; 24]>(1)?,
                            r.get::<_, Vec<u8>>(2)?,
                        ))
                    },
                )
                .optional()?;
            let Some((creator, nonce, encrypted)) = row else {
                return error("Circuit no longer available");
            };
            let bytes = key.decrypt_track(&creator, &name, &nonce, &encrypted)?;
            let t: Track = decode_cbor_payload(&bytes)?;
            if t.name != name || mumina_racing::validate(&t).is_err() {
                return error("Invalid saved circuit");
            }
            return Ok(TrackResponse::Loaded(t));
        }
        TrackRequest::Save(t) => {
            if let Err(e) = mumina_racing::validate(&t) {
                return error(e);
            }
            let prior = tx
                .query_row(
                    "SELECT owner FROM race_tracks WHERE name=?1",
                    [&t.name],
                    |r| r.get::<_, PublicKeyBytes>(0),
                )
                .optional()?;
            if prior.is_some_and(|p| p != owner) {
                return error("This name belongs to another driver. Choose a new name.");
            }
            if prior.is_none()
                && tx.query_row("SELECT COUNT(*) FROM race_tracks", [], |r| {
                    r.get::<_, u32>(0)
                })? >= 128
            {
                return error("Server library full. Delete one of your tracks first.");
            }
            let frame = encode_cbor_frame(&t)?;
            let (nonce, encrypted) = key.encrypt_track(&owner, &t.name, &frame[4..])?;
            tx.execute("INSERT OR REPLACE INTO race_tracks (name,owner,nonce,ciphertext) VALUES (?1,?2,?3,?4)",
                        params![t.name,owner,nonce,encrypted])?;
        }
        TrackRequest::Remove(name) => {
            if tx.execute(
                "DELETE FROM race_tracks WHERE name=?1 AND owner=?2",
                params![name, owner],
            )? == 0
            {
                return error("Only the creator can delete a saved circuit");
            }
        }
    }
    let catalog = tx
        .prepare("SELECT name,owner=?1 FROM race_tracks ORDER BY name COLLATE NOCASE")?
        .query_map([owner], |r| {
            Ok(TrackEntry {
                name: r.get(0)?,
                mine: r.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    tx.commit()?;
    Ok(TrackResponse::Catalog(catalog))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[tokio::test]
    async fn encrypted_library_survives_restart_and_enforces_identity() {
        let dir = std::env::temp_dir().join(format!("mumina-tracks-{}", std::process::id()));
        let open = || {
            let path = dir.clone();
            tokio::task::spawn_blocking(move || ServerStore::open(&path, 1024, 1024).unwrap())
        };
        let db = open().await.unwrap();
        // A huge circuit: more cells than a frame holds, so it is stored packed.
        let layout = Layout::Huge;
        let (columns, rows) = layout.hill_grid();
        let mut t = Track {
            layout,
            terrain: (0..layout.cells()).map(|i| (i / 700 % 10) as u8).collect(),
            hills: vec![90; columns * rows],
            ..mumina_racing::coast_run()
        };
        let start = usize::from(t.start.y) / 2;
        for y in start - 20..start + 20 {
            t.terrain[y * layout.columns()..][..layout.columns()].fill(0);
        }
        mumina_racing::validate(&t).unwrap();
        let save = || TrackRequest::Save(t.clone());
        assert!(matches!(
            db.tracks(save(), [1; 32]).await.unwrap(),
            TrackResponse::Catalog(_)
        ));
        drop(db);
        let db = open().await.unwrap();
        assert!(
            matches!(db.tracks(TrackRequest::Load(t.name.clone()),[2;32]).await.unwrap(),TrackResponse::Loaded(v) if v==t)
        );
        assert!(matches!(
            db.tracks(save(), [2; 32]).await.unwrap(),
            TrackResponse::Error(_)
        ));
        for owner in [2, 1] {
            let resp = db
                .tracks(TrackRequest::Remove(t.name.clone()), [owner; 32])
                .await
                .unwrap();
            assert_eq!(
                matches!(resp,TrackResponse::Catalog(v) if v.is_empty()),
                owner == 1
            );
        }
        drop(db);
        tokio::fs::remove_dir_all(dir).await.unwrap();
    }
}
