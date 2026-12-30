//! Uploads that nothing shows anymore: their message was deleted, or never sent.

use std::collections::{HashMap, HashSet};

use mumina_protocol::{MAX_UNLISTED_PAGE, UnlistedFile, UnlistedFiles};
use rusqlite::{Connection, params};

use super::library::{delete_blob_files, remove_row};
use super::{ServerStore, is_valid_media_id, media_io, unix_now_ms};
use crate::config::ServerError;

/// Somebody may still be writing the message for a younger upload.
const MIN_AGE_MS: i64 = 24 * 60 * 60 * 1000;

/// Attachments older than `?1` that no live message and not the library shows. Uploads of bots are
/// left out: bots post the same upload again (covers).
const UNLISTED: &str = "a.library = 0 AND a.created_at_ms < ?1
    AND NOT EXISTS (SELECT 1 FROM message_attachments ma JOIN messages m ON m.id = ma.message_id
                    WHERE ma.attachment_id = a.media_id AND m.deleted_at_ms IS NULL)
    AND NOT EXISTS (SELECT 1 FROM accounts bot
                    WHERE bot.account_id = a.uploader_pubkey AND bot.role = 2)";

fn bytes(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

/// What deleting all of `unlisted` would free: files that something else still uses stay.
fn freeable(conn: &Connection, blobs: &HashMap<String, (u32, i64)>) -> Result<u64, ServerError> {
    let mut stmt =
        conn.prepare("SELECT COUNT(*) FROM attachments WHERE COALESCE(blob_id, media_id) = ?1")?;
    let mut sum = 0;
    for (blob, (unlisted, byte_len)) in blobs {
        let users: u32 = stmt.query_row([blob], |r| r.get(0))?;
        if users <= *unlisted {
            sum += bytes(*byte_len);
        }
    }
    Ok(sum)
}

impl ServerStore {
    /// `in_use` is played right now, although nothing shows it.
    pub(crate) async fn unlisted_files(
        &self,
        in_use: HashSet<String>,
    ) -> Result<UnlistedFiles, ServerError> {
        self.blocking(move |inner| {
            let conn = inner.reader()?;
            let mut stmt = conn.prepare(&format!(
                "SELECT a.media_id, a.byte_len, a.meta_nonce, a.meta_ciphertext, a.created_at_ms,
                        COALESCE(a.blob_id, a.media_id), acc.display_name
                 FROM attachments a LEFT JOIN accounts acc ON acc.account_id = a.uploader_pubkey
                 WHERE {UNLISTED} ORDER BY a.byte_len DESC, a.media_id"
            ))?;
            let mut rows = stmt.query([unix_now_ms() - MIN_AGE_MS])?;
            let mut out = UnlistedFiles::default();
            let mut blobs: HashMap<String, (u32, i64)> = HashMap::new();
            while let Some(row) = rows.next()? {
                let media_id: String = row.get(0)?;
                if in_use.contains(&media_id) {
                    continue;
                }
                let byte_len: i64 = row.get(1)?;
                blobs.entry(row.get(5)?).or_insert((0, byte_len)).0 += 1;
                out.total_files += 1;
                if out.files.len() == MAX_UNLISTED_PAGE {
                    continue;
                }
                let (nonce, ciphertext): (Vec<u8>, Vec<u8>) = (row.get(2)?, row.get(3)?);
                let meta = media_io::decode_attachment_meta(
                    &inner.storage_key,
                    &media_id,
                    byte_len,
                    &nonce,
                    &ciphertext,
                );
                let uploader: Option<String> = row.get(6)?;
                out.files.push(UnlistedFile {
                    filename: meta.map_or_else(|_| "(unreadable name)".into(), |m| m.filename),
                    media_id,
                    byte_len: bytes(byte_len),
                    uploader: uploader.unwrap_or_else(|| "Unknown".into()),
                    created_at_ms: bytes(row.get(4)?),
                });
            }
            out.freeable_bytes = freeable(&conn, &blobs)?;
            Ok(out)
        })
        .await
    }

    /// Delete those of `media_ids` that are still unlisted. Returns how many files went and how
    /// many bytes that freed.
    pub(crate) async fn delete_unlisted(
        &self,
        media_ids: Vec<String>,
        in_use: HashSet<String>,
    ) -> Result<(u32, u64), ServerError> {
        self.blocking(move |inner| {
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;
            let before = super::blobs::total_unique_storage_bytes(&tx)?;
            let mut removed = 0;
            let mut unused = Vec::new();
            for media_id in &media_ids {
                if !is_valid_media_id(media_id) || in_use.contains(media_id) {
                    continue;
                }
                // It may have been posted since the list was made.
                let still: bool = tx.query_row(
                    &format!(
                        "SELECT EXISTS(SELECT 1 FROM attachments a
                                       WHERE a.media_id = ?2 AND {UNLISTED})"
                    ),
                    params![unix_now_ms() - MIN_AGE_MS, media_id],
                    |r| r.get(0),
                )?;
                if still {
                    unused.extend(remove_row(&tx, media_id)?.1);
                    removed += 1;
                }
            }
            let after = super::blobs::total_unique_storage_bytes(&tx)?;
            tx.commit()?;
            drop(conn);
            delete_blob_files(inner, &unused);
            Ok((removed, before.saturating_sub(after)))
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};

    #[tokio::test]
    async fn only_old_uploads_nothing_shows_are_deleted() {
        let dir = std::env::temp_dir().join(format!("mumina-cleanup-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1 << 20, 1 << 20).unwrap();
        let ann = [1; 32];
        let upload = async |name: &str, content: &[u8]| {
            let (tx, rx) = tokio::sync::mpsc::channel(1);
            tx.send(content.to_vec()).await.unwrap();
            drop(tx);
            let len = content.len() as u64;
            let sha = Sha256::digest(content).into();
            let mime = "text/plain".into();
            let stored = store.store_media_stream(1, ann, name.into(), mime, len, sha, rx);
            stored.await.unwrap().media_id
        };
        let posted = upload("posted.txt", b"posted").await;
        let shared = upload("copy.txt", b"posted").await;
        let old = upload("old.txt", b"old content").await;
        let playing = upload("playing.txt", b"playing").await;
        store
            .insert_message(1, ann, "Ann".into(), String::new(), Some(posted.clone()))
            .await
            .unwrap();
        let none = HashSet::new;
        assert_eq!(
            store.unlisted_files(none()).await.unwrap().total_files,
            0,
            "too young"
        );
        store
            .accounts_db(|conn, now| {
                conn.execute(
                    "UPDATE attachments SET created_at_ms = ?1",
                    [now - 2 * MIN_AGE_MS],
                )?;
                Ok::<_, ServerError>(())
            })
            .await
            .unwrap();
        // A new upload, not posted yet.
        let young = upload("young.txt", b"young").await;

        let in_use = HashSet::from([playing.clone()]);
        let list = store.unlisted_files(in_use.clone()).await.unwrap();
        let ids: Vec<_> = list.files.iter().map(|f| f.media_id.clone()).collect();
        assert_eq!(ids, [old.clone(), shared.clone()], "largest first");
        assert_eq!(list.freeable_bytes, 11, "the other one shares its content");

        let everything = vec![
            posted.clone(),
            shared,
            old.clone(),
            playing.clone(),
            young.clone(),
        ];
        let deleted = store.delete_unlisted(everything, in_use).await.unwrap();
        assert_eq!(deleted, (2, 11));
        for kept in [posted, playing, young] {
            assert!(store.attachment_meta(kept).await.is_ok());
        }
        assert!(store.attachment_meta(old).await.is_err());
        let _ = std::fs::remove_dir_all(dir);
    }
}
