//! Chat message insert, reply, edit, delete, and history queries.

use std::sync::Arc;

use mumina_protocol::{
    ChannelId, ChatMessageDto, ChatPost, MAX_CHAT_BODY_BYTES, MAX_MESSAGE_ATTACHMENTS, Mention,
    PublicKeyBytes,
};
use rusqlite::{OptionalExtension, params};

use crate::config::ServerError;

use super::media_io::{is_valid_media_id, load_attachment_meta_in_tx};
use super::{ServerStore, interactions, library, social, unix_now_ms};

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

            let (nonce, ciphertext) =
                inner
                    .storage_key
                    .encrypt_message(channel_id, message_id, &sender_pubkey, b"")?;

            tx.execute(
                "UPDATE messages
                 SET body_nonce = ?1, body_ciphertext = ?2, deleted_at_ms = ?3, attachment_id = NULL
                 WHERE id = ?4",
                params![nonce.as_slice(), ciphertext.as_slice(), now, message_id],
            )?;

            let att_ids: Vec<String> = {
                let mut stmt = tx.prepare(
                    "SELECT attachment_id FROM message_attachments WHERE message_id = ?1",
                )?;
                stmt.query_map([message_id], |r| r.get(0))?
                    .collect::<Result<Vec<_>, _>>()?
            };
            tx.execute(
                "DELETE FROM message_attachments WHERE message_id=?1",
                [message_id],
            )?;
            tx.execute("DELETE FROM pins WHERE message_id=?1", [message_id])?;
            tx.execute("DELETE FROM mentions WHERE message_id=?1", [message_id])?;
            tx.execute("DELETE FROM reactions WHERE message_id=?1", [message_id])?;
            tx.execute(
                "DELETE FROM message_edits WHERE message_id=?1",
                [message_id],
            )?;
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
    pub(super) async fn history_slice(
        &self,
        channel_id: ChannelId,
        before_id: Option<i64>,
        forward: bool,
        limit: u16,
        pins_only: bool,
    ) -> Result<(Vec<ChatMessageDto>, bool), ServerError> {
        let clamped_limit = usize::from(if limit == 0 { 50 } else { limit.min(100) });
        let fetch_limit = i64::try_from(clamped_limit + 1).unwrap_or(101);
        let inner = Arc::clone(&self.inner);

        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;

            let mut out = Vec::new();
            let ordering = if pins_only {
                "p.message_id IS NOT NULL AND m.deleted_at_ms IS NULL AND m.id < ?2 ORDER BY m.id DESC"
            } else if forward {
                "m.id > ?2 ORDER BY m.id ASC"
            } else {
                "m.id < ?2 ORDER BY m.id DESC"
            };
            let mut stmt = conn.prepare(&format!(
                "SELECT m.id,m.sender_pubkey,m.sender_nickname,m.created_at_ms,m.edited_at_ms,
                        m.deleted_at_ms,m.body_nonce,m.body_ciphertext,m.attachment_id,
                        a.byte_len,a.meta_nonce,a.meta_ciphertext,
                        p.message_id IS NOT NULL,r.parent IS NOT NULL
                 FROM messages m LEFT JOIN attachments a ON m.attachment_id=a.media_id
                 LEFT JOIN pins p ON p.message_id=m.id LEFT JOIN replies r ON r.message_id=m.id
                 WHERE m.channel_id=?1 AND {ordering} LIMIT ?3"
            ))?;

            let map_row = |r: &rusqlite::Row<'_>| -> rusqlite::Result<RawMessageRow> {
                Ok(RawMessageRow {
                    id: r.get(0)?,
                    sender_pubkey: r.get(1)?,
                    sender_nickname: r.get(2)?,
                    created_at_ms: r.get(3)?,
                    edited_at_ms: r.get(4)?,
                    deleted_at_ms: r.get(5)?,
                    body_nonce: r.get(6)?,
                    body_ciphertext: r.get(7)?,
                    attachment_id: r.get(8)?,
                    attachment_byte_len: r.get(9)?,
                    attachment_meta_nonce: r.get(10)?,
                    attachment_meta_ct: r.get(11)?,
                    pinned: r.get(12)?,
                    has_reply: r.get(13)?,
                })
            };

            let rows: Vec<RawMessageRow>=stmt.query_map(params![i64::from(channel_id),before_id.unwrap_or(i64::MAX),fetch_limit],map_row)?.collect::<Result<Vec<_>,_>>()?;

            let has_more = rows.len() > clamped_limit;
            for row in rows.into_iter().take(clamped_limit) {
                let sender_pubkey: PublicKeyBytes = row
                    .sender_pubkey
                    .try_into()
                    .map_err(|_| ServerError::Store("corrupt sender_pubkey".into()))?;
                let nonce: [u8; 24] = row
                    .body_nonce
                    .try_into()
                    .map_err(|_| ServerError::Store("corrupt body_nonce".into()))?;

                let plaintext = inner.storage_key.decrypt_message(
                    channel_id,
                    row.id,
                    &sender_pubkey,
                    &nonce,
                    &row.body_ciphertext,
                )?;
                let body = if row.deleted_at_ms.is_some() {
                    String::new()
                } else {
                    String::from_utf8(plaintext)
                        .map_err(|_| ServerError::Store("corrupt UTF-8 message body".into()))?
                };

                let _ = (
                    row.attachment_id,
                    row.attachment_byte_len,
                    row.attachment_meta_nonce,
                    row.attachment_meta_ct,
                );
                let attachments = if row.deleted_at_ms.is_some() {
                    Vec::new()
                } else {
                    interactions::message_attachments(&conn, &inner.storage_key, row.id)?
                };

                out.push(ChatMessageDto {
                    mentions:interactions::mentions(&conn,row.id)?,
                    reactions:interactions::reactions(&conn,row.id)?,
                    reply: if row.has_reply && row.deleted_at_ms.is_none() {
                        social::preview(&conn, &inner.storage_key, channel_id, row.id)?
                    } else { None },
                    pinned: row.pinned,
                    id: row.id,
                    channel_id,
                    sender_pubkey,
                    sender_nickname: row.sender_nickname,
                    created_at_unix_ms: row.created_at_ms,
                    edited_at_unix_ms: row.edited_at_ms,
                    deleted_at_unix_ms: row.deleted_at_ms,
                    body,
                    attachments,
                });
            }

            if !forward{out.reverse();}
            Ok((out, has_more))
        })
        .await
        .map_err(|e| ServerError::Store(format!("fetch_history task failed: {e}")))?
    }
}

struct RawMessageRow {
    pinned: bool,
    has_reply: bool,
    id: i64,
    sender_pubkey: Vec<u8>,
    sender_nickname: String,
    created_at_ms: i64,
    edited_at_ms: Option<i64>,
    deleted_at_ms: Option<i64>,
    body_nonce: Vec<u8>,
    body_ciphertext: Vec<u8>,
    attachment_id: Option<String>,
    attachment_byte_len: Option<i64>,
    attachment_meta_nonce: Option<Vec<u8>>,
    attachment_meta_ct: Option<Vec<u8>>,
}
