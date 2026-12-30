//! Chat message insert, reply, edit, delete, and history queries.

use std::sync::Arc;

use mumina_protocol::{
    ChannelId, ChatMessageDto, ChatPost, MAX_CHAT_BODY_BYTES, MAX_MESSAGE_ATTACHMENTS, Mention,
    PublicKeyBytes,
};
use rusqlite::{OptionalExtension, Transaction, params};

use crate::config::ServerError;

use super::media_io::{is_valid_media_id, load_attachment_meta_in_tx};
use super::{ServerStore, ServerStoreInner, interactions, library, social, unix_now_ms};

/// Empty `message`, which keeps its place in the chat as deleted.
pub(super) fn clear_message(
    inner: &ServerStoreInner,
    tx: &Transaction<'_>,
    message: &ChatMessageDto,
    now: i64,
) -> Result<(), ServerError> {
    let at = (message.channel_id, message.id);
    clear(inner, tx, at, &message.sender_pubkey, now)
}

fn clear(
    inner: &ServerStoreInner,
    tx: &Transaction<'_>,
    (channel_id, message_id): (ChannelId, i64),
    sender: &PublicKeyBytes,
    now: i64,
) -> Result<(), ServerError> {
    let (nonce, ciphertext) = inner
        .storage_key
        .encrypt_message(channel_id, message_id, sender, b"")?;
    inner.caches.messages.remove(&message_id);
    tx.execute(
        "UPDATE messages
         SET body_nonce = ?1, body_ciphertext = ?2, deleted_at_ms = ?3, attachment_id = NULL
         WHERE id = ?4",
        params![nonce.as_slice(), ciphertext.as_slice(), now, message_id],
    )?;
    for table in [
        "message_attachments",
        "pins",
        "mentions",
        "reactions",
        "message_edits",
    ] {
        tx.execute(
            &format!("DELETE FROM {table} WHERE message_id=?1"),
            [message_id],
        )?;
    }
    Ok(())
}

impl ServerStore {
    pub async fn insert_message(
        &self,
        channel_id: ChannelId,
        sender_pubkey: PublicKeyBytes,
        sender_nickname: String,
        body: String,
        attachment_id: Option<String>,
    ) -> Result<ChatMessageDto, ServerError> {
        self.insert_reply(
            channel_id,
            sender_pubkey,
            sender_nickname,
            body,
            attachment_id,
            None,
        )
        .await
    }
    pub async fn insert_reply(
        &self,
        channel_id: ChannelId,
        sender_pubkey: PublicKeyBytes,
        sender_nickname: String,
        body: String,
        attachment_id: Option<String>,
        reply_to: Option<i64>,
    ) -> Result<ChatMessageDto, ServerError> {
        let post = ChatPost {
            client_id: mumina_crypto::new_message_id(),
            channel_id,
            body,
            attachment_ids: attachment_id.into_iter().collect(),
            reply_to,
            mentions: vec![],
        };
        self.commit_post(sender_pubkey, sender_nickname, post, vec![])
            .await?
            .1
            .ok_or_else(|| ServerError::Store("Unexpected duplicate".into()))
    }
    pub(crate) async fn commit_post(
        &self,
        sender_pubkey: PublicKeyBytes,
        sender_nickname: String,
        post: ChatPost,
        roster: Vec<Mention>,
    ) -> Result<(i64, Option<ChatMessageDto>), ServerError> {
        let ChatPost {
            client_id,
            channel_id,
            body,
            attachment_ids,
            reply_to,
            mentions: picked,
        } = post;
        if body.len() > MAX_CHAT_BODY_BYTES {
            return Err(ServerError::Store(format!(
                "message exceeds maximum length ({MAX_CHAT_BODY_BYTES} bytes)"
            )));
        }
        if attachment_ids.len() > MAX_MESSAGE_ATTACHMENTS {
            return Err(ServerError::Store(format!(
                "too many attachments (maximum {MAX_MESSAGE_ATTACHMENTS})"
            )));
        }
        let mut unique_ids = Vec::with_capacity(attachment_ids.len());
        for aid in attachment_ids {
            if !is_valid_media_id(&aid) {
                return Err(ServerError::Store("invalid attachment id".into()));
            }
            if !unique_ids.contains(&aid) {
                unique_ids.push(aid);
            }
        }
        if body.trim().is_empty() && unique_ids.is_empty() {
            return Err(ServerError::Store(
                "cannot send an empty message without an attachment".into(),
            ));
        }

        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let now = unix_now_ms();
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;

            let receipt: Option<(i64, ChannelId)> = tx
                .query_row(
                    "SELECT m.id,m.channel_id FROM chat_receipts r JOIN messages m
                 ON m.id=r.message_id WHERE sender=?1 AND token=?2",
                    params![sender_pubkey, client_id],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;
            if let Some((id, channel)) = receipt {
                if channel != channel_id {
                    return Err(ServerError::Store(
                        "Delivery token used in another channel".into(),
                    ));
                }
                return Ok((id, None));
            }
            let mut attachments = Vec::with_capacity(unique_ids.len());
            for aid in &unique_ids {
                attachments.push(load_attachment_meta_in_tx(
                    &tx,
                    &inner.storage_key,
                    aid,
                    Some(channel_id),
                )?);
            }
            let first_aid = unique_ids.first().map(String::as_str);

            tx.execute(
                "INSERT INTO messages (
                     channel_id, sender_pubkey, sender_nickname,
                     created_at_ms, edited_at_ms, deleted_at_ms,
                     body_nonce, body_ciphertext, attachment_id
                 ) VALUES (?1, ?2, ?3, ?4, NULL, NULL, ?5, ?6, ?7)",
                params![
                    i64::from(channel_id),
                    sender_pubkey.as_slice(),
                    &sender_nickname,
                    now,
                    &[][..],
                    &[][..],
                    first_aid,
                ],
            )?;
            let message_id = tx.last_insert_rowid();
            for (pos, aid) in unique_ids.iter().enumerate() {
                tx.execute(
                    "INSERT INTO message_attachments (message_id, position, attachment_id)
                     VALUES (?1, ?2, ?3)",
                    params![message_id, pos as i64, aid],
                )?;
            }
            tx.execute(
                "INSERT INTO chat_receipts VALUES (?1,?2,?3)",
                params![sender_pubkey, client_id, message_id],
            )?;
            let mentions = interactions::resolve(&tx, message_id, &body, roster, picked, vec![])?;
            if let Some(parent) = reply_to {
                let inserted = tx.execute(
                    "INSERT INTO replies SELECT ?1,id FROM messages
                     WHERE id=?2 AND channel_id=?3 AND deleted_at_ms IS NULL AND id < ?1",
                    params![message_id, parent, channel_id],
                )?;
                if inserted == 0 {
                    return Err(ServerError::Store(
                        "Original message unavailable in this channel".into(),
                    ));
                }
            }
            let reply = social::preview(&tx, &inner.storage_key, channel_id, message_id)?;

            let (nonce, ciphertext) = inner.storage_key.encrypt_message(
                channel_id,
                message_id,
                &sender_pubkey,
                body.as_bytes(),
            )?;

            tx.execute(
                "UPDATE messages SET body_nonce = ?1, body_ciphertext = ?2 WHERE id = ?3",
                params![nonce.as_slice(), ciphertext.as_slice(), message_id],
            )?;
            interactions::advance_read_in_tx(&tx, sender_pubkey, channel_id, message_id)?;

            tx.commit()?;
            for aid in &unique_ids {
                library::notify_file(&inner, &conn, aid);
            }

            Ok((
                message_id,
                Some(ChatMessageDto {
                    mentions,
                    reactions: vec![],
                    reply,
                    pinned: false,
                    id: message_id,
                    channel_id,
                    sender_pubkey,
                    sender_nickname,
                    created_at_unix_ms: now,
                    edited_at_unix_ms: None,
                    deleted_at_unix_ms: None,
                    body,
                    attachments,
                }),
            ))
        })
        .await
        .map_err(|e| ServerError::Store(format!("insert_message task failed: {e}")))?
    }

    pub async fn edit_message(
        &self,
        message_id: i64,
        requester_pubkey: PublicKeyBytes,
        new_body: String,
    ) -> Result<ChatMessageDto, ServerError> {
        self.edit_with_roster(message_id, requester_pubkey, new_body, vec![], vec![])
            .await
    }
    pub(crate) async fn edit_with_roster(
        &self,
        message_id: i64,
        requester_pubkey: PublicKeyBytes,
        new_body: String,
        roster: Vec<Mention>,
        picked: Vec<Mention>,
    ) -> Result<ChatMessageDto, ServerError> {
        if new_body.trim().is_empty() {
            return Err(ServerError::Store(
                "edited message body cannot be empty".into(),
            ));
        }
        if new_body.len() > MAX_CHAT_BODY_BYTES {
            return Err(ServerError::Store(format!(
                "message exceeds maximum length ({MAX_CHAT_BODY_BYTES} bytes)"
            )));
        }

        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let now = unix_now_ms();
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;

            let row = tx
                .query_row(
                    "SELECT channel_id, sender_pubkey, sender_nickname, created_at_ms,
                            deleted_at_ms, attachment_id, body_nonce, body_ciphertext
                     FROM messages WHERE id = ?1",
                    params![message_id],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Vec<u8>>(1)?,
                            r.get::<_, String>(2)?,
                            r.get::<_, i64>(3)?,
                            r.get::<_, Option<i64>>(4)?,
                            r.get::<_, Option<String>>(5)?,
                            r.get::<_, Vec<u8>>(6)?,
                            r.get::<_, Vec<u8>>(7)?,
                        ))
                    },
                )
                .optional()?;

            let Some((
                channel_raw,
                sender_blob,
                sender_nickname,
                created_at_ms,
                deleted_at,
                att_id,
                old_nonce_vec,
                old_ciphertext,
            )) = row
            else {
                return Err(ServerError::Store("message not found".into()));
            };

            let channel_id = u16::try_from(channel_raw)
                .map_err(|_| ServerError::Store("corrupt channel_id".into()))?;
            let sender_pubkey: PublicKeyBytes = sender_blob
                .try_into()
                .map_err(|_| ServerError::Store("corrupt sender_pubkey".into()))?;

            if sender_pubkey != requester_pubkey {
                return Err(ServerError::Store(
                    "only the message author can edit this message".into(),
                ));
            }
            if deleted_at.is_some() {
                return Err(ServerError::Store("cannot edit a deleted message".into()));
            }

            if let Ok(old_nonce) = <[u8; 24]>::try_from(old_nonce_vec.as_slice())
                && let Ok(old_plain) = inner.storage_key.decrypt_message(
                    channel_id,
                    message_id,
                    &sender_pubkey,
                    &old_nonce,
                    &old_ciphertext,
                )
            {
                let old_body = String::from_utf8_lossy(&old_plain);
                if old_body != new_body {
                    interactions::record_edit(
                        &tx,
                        &inner.storage_key,
                        channel_id,
                        message_id,
                        &sender_pubkey,
                        &old_body,
                        now,
                    )?;
                }
            }

            let (nonce, ciphertext) = inner.storage_key.encrypt_message(
                channel_id,
                message_id,
                &sender_pubkey,
                new_body.as_bytes(),
            )?;

            tx.execute(
                "UPDATE messages
                 SET body_nonce = ?1, body_ciphertext = ?2, edited_at_ms = ?3
                 WHERE id = ?4",
                params![nonce.as_slice(), ciphertext.as_slice(), now, message_id],
            )?;

            let _ = att_id;
            let attachments =
                interactions::message_attachments(&tx, &inner.storage_key, message_id)?;

            let reply = social::preview(&tx, &inner.storage_key, channel_id, message_id)?;
            let pinned = social::pinned(&tx, message_id)?;
            let previous = interactions::mentions(&tx, message_id)?;
            tx.execute("DELETE FROM mentions WHERE message_id=?1", [message_id])?;
            let mentions =
                interactions::resolve(&tx, message_id, &new_body, roster, picked, previous)?;
            let reactions = interactions::reactions(&tx, message_id)?;
            tx.commit()?;

            Ok(ChatMessageDto {
                mentions,
                reactions,
                reply,
                pinned,
                id: message_id,
                channel_id,
                sender_pubkey,
                sender_nickname,
                created_at_unix_ms: created_at_ms,
                edited_at_unix_ms: Some(now),
                deleted_at_unix_ms: None,
                body: new_body,
                attachments,
            })
        })
        .await
        .map_err(|e| ServerError::Store(format!("edit_message task failed: {e}")))?
    }

    pub async fn delete_message(
        &self,
        message_id: i64,
        requester_pubkey: PublicKeyBytes,
        is_admin: bool,
    ) -> Result<(ChannelId, i64, i64), ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let now = unix_now_ms();
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;

            let row = tx
                .query_row(
                    "SELECT channel_id, sender_pubkey, deleted_at_ms, attachment_id
                     FROM messages WHERE id = ?1",
                    params![message_id],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Vec<u8>>(1)?,
                            r.get::<_, Option<i64>>(2)?,
                            r.get::<_, Option<String>>(3)?,
                        ))
                    },
                )
                .optional()?;

            let Some((channel_raw, sender_blob, deleted_at, attachment_id)) = row else {
                return Err(ServerError::Store("message not found".into()));
            };

            let channel_id = u16::try_from(channel_raw)
                .map_err(|_| ServerError::Store("corrupt channel_id".into()))?;
            let sender_pubkey: PublicKeyBytes = sender_blob
                .try_into()
                .map_err(|_| ServerError::Store("corrupt sender_pubkey".into()))?;

            if sender_pubkey != requester_pubkey && !is_admin {
                return Err(ServerError::Store(
                    "permission denied to delete message".into(),
                ));
            }
            if deleted_at.is_some() {
                return Err(ServerError::Store("message already deleted".into()));
            }

            let att_ids: Vec<String> = {
                let mut stmt = tx.prepare(
                    "SELECT attachment_id FROM message_attachments WHERE message_id = ?1",
                )?;
                stmt.query_map([message_id], |r| r.get(0))?
                    .collect::<Result<Vec<_>, _>>()?
            };
            clear(&inner, &tx, (channel_id, message_id), &sender_pubkey, now)?;
            tx.commit()?;
            for aid in &att_ids {
                library::notify_file(&inner, &conn, aid);
            }
            if att_ids.is_empty()
                && let Some(aid) = &attachment_id
            {
                library::notify_file(&inner, &conn, aid);
            }
            Ok((channel_id, message_id, now))
        })
        .await
        .map_err(|e| ServerError::Store(format!("delete_message task failed: {e}")))?
    }

    pub async fn fetch_history(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        limit: u16,
    ) -> Result<(Vec<ChatMessageDto>, bool), ServerError> {
        self.history_slice(channel_id, before_id, false, limit, false)
            .await
    }
}
