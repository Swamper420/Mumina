//! Deleting a file everywhere: from the library and from the chat messages that carry it.

use std::sync::Arc;

use mumina_protocol::{ChatFrame, PublicKeyBytes};
use rusqlite::{Connection, Transaction, params};

use super::library::{
    check_manage, delete_blob_files, load_owner, notify_file_for_sha, remove_row, same_file_ids,
};
use super::{ServerStore, ServerStoreInner, history, is_valid_media_id, messages, unix_now_ms};
use crate::config::ServerError;

/// Posts with the content of `media_id` that `requester` may delete too. Files lists the same
/// picture once however often it was posted, so all of its posts go together.
fn same_posts(
    conn: &Connection,
    media_id: &str,
    requester: &PublicKeyBytes,
    is_admin: bool,
) -> Result<Vec<String>, ServerError> {
    let mut stmt = conn.prepare(
        "SELECT b.media_id FROM attachments a JOIN attachments b
           ON b.content_sha256 = a.content_sha256 AND b.library = 0
         WHERE a.media_id = ?1 AND length(a.content_sha256) > 0
           AND b.media_id != ?1 AND (?3 OR b.uploader_pubkey = ?2)
           AND EXISTS (SELECT 1 FROM message_attachments ma
                       JOIN messages m ON m.id = ma.message_id
                       WHERE ma.attachment_id = b.media_id AND m.deleted_at_ms IS NULL)",
    )?;
    let ids = stmt.query_map(params![media_id, requester.as_slice(), is_admin], |r| {
        r.get(0)
    })?;
    Ok(ids.collect::<Result<_, _>>()?)
}

/// Take `media_id` out of every message. Returns those messages, oldest first.
fn take_out_of_chat(tx: &Transaction<'_>, media_id: &str) -> Result<Vec<i64>, ServerError> {
    let messages: Vec<i64> = tx
        .prepare(
            "SELECT DISTINCT message_id FROM message_attachments
             WHERE attachment_id = ?1 ORDER BY message_id",
        )?
        .query_map([media_id], |r| r.get(0))?
        .collect::<Result<_, _>>()?;
    for message_id in &messages {
        // Numbered from 0 again: `messages.attachment_id` mirrors the attachment there, and
        // opening the store relies on that.
        let left: Vec<String> = tx
            .prepare(
                "SELECT attachment_id FROM message_attachments
                 WHERE message_id = ?1 AND attachment_id != ?2 ORDER BY position",
            )?
            .query_map(params![message_id, media_id], |r| r.get(0))?
            .collect::<Result<_, _>>()?;
        tx.execute(
            "DELETE FROM message_attachments WHERE message_id = ?1",
            [message_id],
        )?;
        for (position, id) in (0i64..).zip(&left) {
            tx.execute(
                "INSERT INTO message_attachments (message_id, position, attachment_id)
                 VALUES (?1, ?2, ?3)",
                params![message_id, position, id],
            )?;
        }
        tx.execute(
            "UPDATE messages SET attachment_id = ?2 WHERE id = ?1",
            params![message_id, left.first()],
        )?;
    }
    Ok(messages)
}

/// What the chat shows of `message_id` now. A message with nothing left in it is deleted.
fn after_removal(
    inner: &ServerStoreInner,
    tx: &Transaction<'_>,
    message_id: i64,
) -> Result<Option<ChatFrame>, ServerError> {
    let Some(message) = history::read_message(inner, tx, message_id)? else {
        return Ok(None);
    };
    if message.deleted_at_unix_ms.is_some() {
        return Ok(None);
    }
    if !message.body.trim().is_empty() || !message.attachments.is_empty() {
        return Ok(Some(ChatFrame::MessageUpdated(message)));
    }
    let now = unix_now_ms();
    messages::clear_message(inner, tx, &message, now)?;
    Ok(Some(ChatFrame::MessageDeleted {
        channel_id: message.channel_id,
        message_id,
        deleted_at_unix_ms: now,
    }))
}

impl ServerStore {
    /// Delete a file for everyone, wherever it is: in the library, posted in chat, or both.
    /// Returns how the messages that carried it changed.
    ///
    /// What a bot uploaded only leaves the list and the chat: bots post the same upload again
    /// (covers), so its content stays, as it does when the message is deleted.
    pub async fn delete_shared_file(
        &self,
        media_id: String,
        requester: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<Vec<ChatFrame>, ServerError> {
        if !is_valid_media_id(&media_id) {
            return Err(ServerError::Store("invalid media_id".into()));
        }
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;
            let (uploader, _) = load_owner(&tx, &media_id)?;
            check_manage(&uploader, &requester, is_admin)?;
            let sha256: Vec<u8> = tx.query_row(
                "SELECT content_sha256 FROM attachments WHERE media_id = ?1",
                [&media_id],
                |r| r.get(0),
            )?;
            let mut ids = same_file_ids(&tx, &media_id, &requester, is_admin)?;
            ids.extend(same_posts(&tx, &media_id, &requester, is_admin)?);

            let mut posts = Vec::new();
            let mut blobs = Vec::new();
            for id in &ids {
                posts.extend(take_out_of_chat(&tx, id)?);
                let from_bot: bool = tx.query_row(
                    "SELECT EXISTS (SELECT 1 FROM attachments a
                                    JOIN accounts acc ON acc.account_id = a.uploader_pubkey
                                    WHERE a.media_id = ?1 AND acc.role = 2)",
                    [id],
                    |r| r.get(0),
                )?;
                if from_bot {
                    tx.execute(
                        "UPDATE attachments SET library = 0, folder_id = NULL WHERE media_id = ?1",
                        [id],
                    )?;
                } else {
                    blobs.extend(remove_row(&tx, id)?.1);
                }
            }
            posts.sort_unstable();
            posts.dedup();
            let mut changes = Vec::new();
            for message_id in posts {
                changes.extend(after_removal(&inner, &tx, message_id)?);
            }
            tx.commit()?;
            delete_blob_files(&inner, &blobs);
            for id in &ids {
                notify_file_for_sha(&inner, &conn, id, Some(&sha256));
            }
            Ok(changes)
        })
        .await
        .map_err(|e| ServerError::Store(format!("delete_shared_file task failed: {e}")))?
    }
}

#[cfg(test)]
#[path = "posted_files_tests.rs"]
mod tests;
