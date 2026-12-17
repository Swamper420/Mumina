//! Channel-scoped chat references and per-identity avatar storage.
use super::*;
use mumina_protocol::{AVATAR_BYTES, ChannelId, PublicKeyBytes, ReplyPreview};

pub(super) fn pinned(conn: &Connection, id: i64) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM pins WHERE message_id=?1)",
        [id],
        |r| r.get(0),
    )
}

pub(super) fn preview(
    conn: &Connection,
    key: &StorageKey,
    channel: ChannelId,
    id: i64,
) -> Result<Option<ReplyPreview>, ServerError> {
    let mut stmt=conn.prepare_cached("SELECT m.id,m.sender_nickname,m.deleted_at_ms,m.sender_pubkey,m.body_nonce,m.body_ciphertext
      FROM replies r JOIN messages m ON m.id=r.parent WHERE r.message_id=?1 AND m.channel_id=?2")?;
    let mut rows = stmt.query(params![id, channel])?;
    let Some(row) = rows.next()? else {
        return Ok(None);
    };
    let parent = row.get(0)?;
    let excerpt = if row.get::<_, Option<i64>>(2)?.is_some() {
        None
    } else {
        let text = key.decrypt_message(
            channel,
            parent,
            &row.get(3)?,
            &row.get(4)?,
            &row.get::<_, Vec<u8>>(5)?,
        )?;
        let body = String::from_utf8_lossy(&text);
        Some(if body.trim().is_empty() {
            "Attachment".into()
        } else {
            body.chars().take(120).collect()
        })
    };
    Ok(Some(ReplyPreview {
        id: parent,
        author: row.get(1)?,
        excerpt,
    }))
}

impl ServerStore {
    pub(super) async fn social_db<T: Send + 'static>(
        &self,
        action: impl FnOnce(&Connection, &StorageKey) -> Result<T, ServerError> + Send + 'static,
    ) -> Result<T, ServerError> {
        let inner = self.inner.clone();
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            action(&conn, &inner.storage_key)
        })
        .await
        .map_err(|e| ServerError::Store(e.to_string()))?
    }

    pub(crate) async fn set_pin(
        &self,
        channel: ChannelId,
        id: i64,
        pin: bool,
    ) -> Result<(), ServerError> {
        self.social_db(move |conn, _| {
            let exists: bool = conn.query_row(
                "SELECT EXISTS(SELECT 1 FROM messages
                 WHERE channel_id=?1 AND id=?2 AND deleted_at_ms IS NULL)",
                params![channel, id],
                |r| r.get(0),
            )?;
            if !exists {
                return Err(ServerError::Store(
                    "Message unavailable in this channel".into(),
                ));
            }
            let sql = if pin {
                "INSERT OR IGNORE INTO pins VALUES (?1)"
            } else {
                "DELETE FROM pins WHERE message_id=?1"
            };
            conn.execute(sql, [id])?;
            Ok(())
        })
        .await
    }

    pub(crate) async fn set_avatar(
        &self,
        owner: PublicKeyBytes,
        rgba: Vec<u8>,
    ) -> Result<(), ServerError> {
        self.social_db(move |conn, key| {
            if rgba.is_empty() {
                conn.execute("DELETE FROM avatars WHERE owner=?1", [owner])?;
            } else {
                if rgba.len() != AVATAR_BYTES {
                    return Err(ServerError::Store("Invalid avatar size".into()));
                }
                let (nonce, data) = key.encrypt_avatar(&owner, &rgba)?;
                conn.execute(
                    "INSERT OR REPLACE INTO avatars VALUES (?1,?2,?3)",
                    params![owner, nonce, data],
                )?;
            }
            Ok(())
        })
        .await
    }

    pub(crate) async fn avatars(&self) -> Result<Vec<(PublicKeyBytes, Vec<u8>)>, ServerError> {
        self.social_db(|conn, key| {
            let mut stmt = conn.prepare("SELECT owner,nonce,ciphertext FROM avatars")?;
            let mut rows = stmt.query([])?;
            let mut avatars = vec![];
            while let Some(row) = rows.next()? {
                let owner = row.get(0)?;
                avatars.push((
                    owner,
                    key.decrypt_avatar(&owner, &row.get(1)?, &row.get::<_, Vec<u8>>(2)?)?,
                ));
            }
            Ok(avatars)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::HistoryQuery;

    #[tokio::test]
    async fn references_require_live_messages_in_the_same_channel() {
        let dir = std::env::temp_dir().join(format!("mumina-social-{}", std::process::id()));
        let db = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).unwrap();
        let key = [13; 32];
        let msg = db
            .insert_message(1, key, "Alice".into(), "Original".into(), None)
            .await
            .unwrap();
        assert!(db.set_pin(2, msg.id, true).await.is_err());
        assert!(
            db.insert_reply(
                2,
                key,
                "Alice".into(),
                "Wrong channel".into(),
                None,
                Some(msg.id)
            )
            .await
            .is_err()
        );
        db.set_pin(1, msg.id, true).await.unwrap();
        db.delete_message(msg.id, key, false).await.unwrap();
        assert!(db.set_pin(1, msg.id, true).await.is_err());
        assert!(
            db.insert_reply(
                1,
                key,
                "Alice".into(),
                "Too late".into(),
                None,
                Some(msg.id)
            )
            .await
            .is_err()
        );
        assert!(
            db.history_page(1, HistoryQuery::Pinned(None), 5)
                .await
                .unwrap()
                .0
                .is_empty()
        );
        assert!(db.set_avatar(key, vec![1]).await.is_err());
        db.set_avatar(key, vec![7; AVATAR_BYTES]).await.unwrap();
        db.set_avatar(key, vec![]).await.unwrap();
        assert!(db.avatars().await.unwrap().is_empty());
        drop(db);
        let _ = fs::remove_dir_all(dir);
    }
}
