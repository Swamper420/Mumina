use super::{
    ServerError, ServerStore, ServerStoreInner, decode_attachment_meta, interactions, social,
};
use mumina_protocol::{
    ChannelId, ChatMessageDto, HistoryQuery, PublicKeyBytes, search::match_token,
};
use rusqlite::{Connection, OptionalExtension, params, params_from_iter};
use std::{collections::HashMap, sync::Arc};

impl ServerStore {
    pub async fn history_page(
        &self,
        channel: ChannelId,
        query: HistoryQuery,
        limit: u16,
    ) -> Result<(Vec<ChatMessageDto>, bool), ServerError> {
        self.history_page_until(channel, query, limit, || false)
            .await
    }

    pub(crate) async fn history_page_until(
        &self,
        channel: ChannelId,
        query: HistoryQuery,
        limit: u16,
        superseded: impl Fn() -> bool,
    ) -> Result<(Vec<ChatMessageDto>, bool), ServerError> {
        // Even a full page of maximum-length bodies must fit in one CBOR frame.
        let limit = limit.clamp(1, 32);
        match query {
            HistoryQuery::Pinned(id) => self.history_slice(channel, id, false, limit, true).await,
            HistoryQuery::Before(id) => self.fetch_history(channel, id, limit).await,
            HistoryQuery::After(id) => {
                self.history_slice(channel, Some(id), true, limit, false)
                    .await
            }
            HistoryQuery::Around(id) => {
                let older = limit / 2;
                let (mut messages, more) = if older == 0 {
                    (vec![], false)
                } else {
                    self.fetch_history(channel, Some(id), older).await?
                };
                let (next, _) = self
                    .history_slice(
                        channel,
                        Some(id.saturating_sub(1)),
                        true,
                        limit - older,
                        false,
                    )
                    .await?;
                messages.extend(next);
                Ok((messages, more))
            }
            HistoryQuery::Search { query, mut before } => {
                if query.trim().is_empty() || query.len() > 256 {
                    return Err(ServerError::Store("Search needs 1–256 bytes".into()));
                }
                let tokens = Arc::new(
                    query
                        .to_lowercase()
                        .split_whitespace()
                        .map(|t| t.chars().collect::<Vec<_>>())
                        .collect::<Vec<_>>(),
                );
                let limit = usize::from(limit);
                let mut hits = Vec::with_capacity(limit + 1);
                loop {
                    // Finish each blocking batch before taking a replacement.
                    // Dropping a running spawn_blocking task would leave it running.
                    if superseded() {
                        return Err(ServerError::Store("Search superseded".into()));
                    }
                    let inner = self.inner.clone();
                    let tokens = tokens.clone();
                    let needed = limit + 1 - hits.len();
                    let (ids, next) = tokio::task::spawn_blocking(move || {
                        scan_batch(&inner, channel, before.unwrap_or(i64::MAX), &tokens, needed)
                    })
                    .await
                    .map_err(|e| ServerError::Store(e.to_string()))??;
                    hits.extend(ids);
                    if hits.len() > limit || next.is_none() {
                        break;
                    }
                    before = next;
                }
                let more = hits.len() > limit;
                hits.truncate(limit);
                if hits.is_empty() {
                    return Ok((vec![], false));
                }
                let inner = self.inner.clone();
                let messages = tokio::task::spawn_blocking(move || {
                    let marks = std::iter::repeat_n("?", hits.len())
                        .collect::<Vec<_>>()
                        .join(",");
                    let sql =
                        format!("m.deleted_at_ms IS NULL AND m.id IN ({marks}) ORDER BY m.id");
                    read_page(&inner, channel, &sql, &hits, limit).map(|p| p.0)
                })
                .await
                .map_err(|e| ServerError::Store(e.to_string()))??;
                Ok((messages, more))
            }
        }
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
            let ordering = if pins_only {
                "p.message_id IS NOT NULL AND m.deleted_at_ms IS NULL AND m.id < ?2 ORDER BY m.id DESC"
            } else if forward {
                "m.id > ?2 ORDER BY m.id ASC"
            } else {
                "m.id < ?2 ORDER BY m.id DESC"
            };
            let (mut out, more) = read_page(&inner, channel_id, &format!("{ordering} LIMIT ?3"),
                &[before_id.unwrap_or(i64::MAX), fetch_limit], clamped_limit)?;
            if !forward { out.reverse(); }
            Ok((out, more))
        }).await.map_err(|e| ServerError::Store(format!("fetch_history task failed: {e}")))?
    }
}

/// Hydrate the final page only. All selection clauses are internal SQL and
/// message IDs are bound as parameters, including searches across sparse hits.
fn read_page(
    inner: &ServerStoreInner,
    channel_id: ChannelId,
    selection: &str,
    values: &[i64],
    limit: usize,
) -> Result<(Vec<ChatMessageDto>, bool), ServerError> {
    let conn = inner
        .conn
        .lock()
        .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
    read_rows(inner, &conn, channel_id, selection, values, limit)
}

/// One message as the chat shows it now.
pub(super) fn read_message(
    inner: &ServerStoreInner,
    conn: &Connection,
    message_id: i64,
) -> Result<Option<ChatMessageDto>, ServerError> {
    let channel_id: Option<ChannelId> = conn
        .query_row(
            "SELECT channel_id FROM messages WHERE id = ?1",
            [message_id],
            |r| r.get(0),
        )
        .optional()?;
    let Some(channel_id) = channel_id else {
        return Ok(None);
    };
    let (mut found, _) = read_rows(inner, conn, channel_id, "m.id = ?2", &[message_id], 1)?;
    Ok(found.pop())
}

fn read_rows(
    inner: &ServerStoreInner,
    conn: &Connection,
    channel_id: ChannelId,
    selection: &str,
    values: &[i64],
    limit: usize,
) -> Result<(Vec<ChatMessageDto>, bool), ServerError> {
    let mut stmt = conn.prepare_cached(&format!(
        "SELECT m.id,m.sender_pubkey,m.sender_nickname,m.created_at_ms,m.edited_at_ms,
                m.deleted_at_ms,m.body_nonce,m.body_ciphertext,
                p.message_id IS NOT NULL,r.parent IS NOT NULL
         FROM messages m
         LEFT JOIN pins p ON p.message_id=m.id LEFT JOIN replies r ON r.message_id=m.id
         WHERE m.channel_id=?1 AND {selection}"
    ))?;
    let args = std::iter::once(i64::from(channel_id)).chain(values.iter().copied());
    let mut rows = stmt.query(params_from_iter(args))?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        if out.len() == limit {
            return Ok((out, true));
        }
        let id = row.get(0)?;
        let sender_pubkey: PublicKeyBytes = row.get(1)?;
        let deleted_at_unix_ms: Option<i64> = row.get(5)?;
        let body = if deleted_at_unix_ms.is_some() {
            String::new()
        } else {
            decrypt(
                inner,
                channel_id,
                id,
                &sender_pubkey,
                &row.get(6)?,
                &row.get::<_, Vec<u8>>(7)?,
            )?
            .to_string()
        };
        let attachments = if deleted_at_unix_ms.is_some() {
            Vec::new()
        } else {
            interactions::message_attachments(conn, &inner.storage_key, id)?
        };
        out.push(ChatMessageDto {
            mentions: interactions::mentions(conn, id)?,
            reactions: interactions::reactions(conn, id)?,
            reply: if row.get::<_, bool>(9)? && deleted_at_unix_ms.is_none() {
                social::preview(conn, &inner.storage_key, channel_id, id)?
            } else {
                None
            },
            pinned: row.get(8)?,
            id,
            channel_id,
            sender_pubkey,
            sender_nickname: row.get(2)?,
            created_at_unix_ms: row.get(3)?,
            edited_at_unix_ms: row.get(4)?,
            deleted_at_unix_ms,
            body,
            attachments,
        });
    }
    Ok((out, false))
}

fn decrypt(
    inner: &ServerStoreInner,
    channel: ChannelId,
    id: i64,
    sender: &PublicKeyBytes,
    nonce: &[u8; 24],
    ciphertext: &[u8],
) -> Result<Arc<str>, ServerError> {
    let cache = &inner.caches.messages;
    if let Some((of, body)) = cache.get(&id)
        && of == *nonce
    {
        return Ok(body);
    }
    let body = inner
        .storage_key
        .decrypt_message(channel, id, sender, nonce, ciphertext)?;
    let body: Arc<str> = String::from_utf8(body)
        .map_err(|_| ServerError::Store("corrupt UTF-8 message body".into()))?
        .into();
    cache.insert(id, (*nonce, Arc::clone(&body)), body.len());
    Ok(body)
}

struct Candidate {
    id: i64,
    sender: PublicKeyBytes,
    nickname: String,
    nonce: [u8; 24],
    ciphertext: Vec<u8>,
    attached: bool,
}

struct File {
    id: String,
    size: i64,
    nonce: Vec<u8>,
    ciphertext: Vec<u8>,
}

fn scan_batch(
    inner: &ServerStoreInner,
    channel: ChannelId,
    before: i64,
    tokens: &[Vec<char>],
    needed: usize,
) -> Result<(Vec<i64>, Option<i64>), ServerError> {
    const BATCH: usize = 100;
    let (rows, files) = {
        let conn = inner
            .conn
            .lock()
            .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
        let mut stmt = conn.prepare_cached(
            "SELECT id,sender_pubkey,sender_nickname,body_nonce,body_ciphertext,attachment_id IS NOT NULL
             FROM messages WHERE channel_id=?1 AND id<?2 AND deleted_at_ms IS NULL
             ORDER BY id DESC LIMIT ?3")?;
        let rows = stmt
            .query_map(params![channel, before, BATCH as i64], |r| {
                Ok(Candidate {
                    id: r.get(0)?,
                    sender: r.get(1)?,
                    nickname: r.get(2)?,
                    nonce: r.get(3)?,
                    ciphertext: r.get(4)?,
                    attached: r.get(5)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?;
        // attachment_id mirrors the first attachment. Skip the entire second query
        // for text-only batches, otherwise include every attachment position.
        let mut files = HashMap::<i64, Vec<File>>::new();
        if let Some(last) = rows.last()
            && rows.iter().any(|r| r.attached)
        {
            let mut stmt = conn.prepare_cached(
                "SELECT ma.message_id, a.media_id,a.byte_len,a.meta_nonce,a.meta_ciphertext
                 FROM messages m JOIN message_attachments ma ON m.id=ma.message_id
                 JOIN attachments a ON ma.attachment_id=a.media_id
                 WHERE m.channel_id=?1 AND m.id>=?2 AND m.id<?3 AND m.deleted_at_ms IS NULL",
            )?;
            let mut attachments = stmt.query(params![channel, last.id, before])?;
            while let Some(r) = attachments.next()? {
                files.entry(r.get(0)?).or_default().push(File {
                    id: r.get(1)?,
                    size: r.get(2)?,
                    nonce: r.get(3)?,
                    ciphertext: r.get(4)?,
                });
            }
        }
        (rows, files)
    };

    // Expensive crypto and fuzzy matching happen after releasing the DB lock.
    let next = rows.last().filter(|_| rows.len() == BATCH).map(|r| r.id);
    let mut hits = Vec::new();
    for row in rows {
        let body = decrypt(
            inner,
            channel,
            row.id,
            &row.sender,
            &row.nonce,
            &row.ciphertext,
        )?;
        // A text-only miss short-circuits on the first unmatched word.
        // Decrypt file metadata once, and only if a token still needs it.
        let mut names = Vec::new();
        let mut matches = true;
        for word in tokens {
            if match_token(&body, word).is_some() || match_token(&row.nickname, word).is_some() {
                continue;
            }
            let Some(attachments) = files.get(&row.id) else {
                matches = false;
                break;
            };
            if names.is_empty() {
                names.reserve(attachments.len());
                for file in attachments {
                    let meta = decode_attachment_meta(
                        &inner.storage_key,
                        &file.id,
                        file.size,
                        &file.nonce,
                        &file.ciphertext,
                    )?;
                    names.push(meta.filename);
                }
            }
            if !names.iter().any(|name| match_token(name, word).is_some()) {
                matches = false;
                break;
            }
        }
        if matches {
            hits.push(row.id);
            if hits.len() == needed {
                break;
            }
        }
    }
    Ok((hits, next))
}
