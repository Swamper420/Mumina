//! Durable send receipts, identity-bound mentions, channel reactions, edit history, and read cursors.
use super::*;
use mumina_protocol::{
    AttachmentMetaDto, ChannelId, ChannelReadState, Mention, MessageEdit, PublicKeyBytes, Reaction,
};
use rusqlite::OptionalExtension;

#[path = "interactions_emoji.rs"]
mod emoji;

pub(super) fn migrate(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "
    CREATE TABLE IF NOT EXISTS chat_receipts(
        sender BLOB NOT NULL, token BLOB NOT NULL,
        message_id INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
        PRIMARY KEY(sender,token));
    CREATE TABLE IF NOT EXISTS mentions(
        message_id INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
        pubkey BLOB NOT NULL, nickname TEXT NOT NULL, PRIMARY KEY(message_id,pubkey));
    CREATE TABLE IF NOT EXISTS server_emojis(
        name TEXT PRIMARY KEY, owner BLOB NOT NULL, nonce BLOB NOT NULL, ciphertext BLOB NOT NULL);
    CREATE TABLE IF NOT EXISTS reactions(
        message_id INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
        emoji TEXT NOT NULL, pubkey BLOB NOT NULL, PRIMARY KEY(message_id,emoji,pubkey));
    CREATE TABLE IF NOT EXISTS message_edits(
        id INTEGER PRIMARY KEY AUTOINCREMENT,
        message_id INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
        edited_at_ms INTEGER NOT NULL,
        body_nonce BLOB NOT NULL,
        body_ciphertext BLOB NOT NULL);
    CREATE INDEX IF NOT EXISTS idx_message_edits_msg ON message_edits(message_id, id ASC);
    CREATE TABLE IF NOT EXISTS channel_reads(
        pubkey BLOB NOT NULL,
        channel_id INTEGER NOT NULL,
        last_read_message_id INTEGER NOT NULL,
        PRIMARY KEY(pubkey, channel_id));
    CREATE TABLE IF NOT EXISTS message_attachments(
        message_id INTEGER NOT NULL REFERENCES messages(id) ON DELETE CASCADE,
        position INTEGER NOT NULL,
        attachment_id TEXT NOT NULL REFERENCES attachments(media_id),
        PRIMARY KEY(message_id, position));
    CREATE INDEX IF NOT EXISTS idx_message_attachments_aid
        ON message_attachments(attachment_id, message_id DESC);
    INSERT OR IGNORE INTO message_attachments (message_id, position, attachment_id)
        SELECT id, 0, attachment_id FROM messages
        WHERE attachment_id IS NOT NULL AND deleted_at_ms IS NULL;",
    )
}

pub(super) fn message_attachments(
    db: &Connection,
    key: &StorageKey,
    message_id: i64,
) -> Result<Vec<AttachmentMetaDto>, ServerError> {
    let mut stmt = db.prepare_cached(
        "SELECT ma.attachment_id, a.byte_len, a.meta_nonce, a.meta_ciphertext
         FROM message_attachments ma
         JOIN attachments a ON a.media_id = ma.attachment_id
         WHERE ma.message_id = ?1
         ORDER BY ma.position ASC",
    )?;
    let mut rows = stmt.query([message_id])?;
    let mut out = Vec::new();
    while let Some(row) = rows.next()? {
        let aid: String = row.get(0)?;
        let byte_len: i64 = row.get(1)?;
        let nonce: Vec<u8> = row.get(2)?;
        let ct: Vec<u8> = row.get(3)?;
        out.push(decode_attachment_meta(key, &aid, byte_len, &nonce, &ct)?);
    }
    Ok(out)
}

pub(super) fn mentions(db: &Connection, id: i64) -> rusqlite::Result<Vec<Mention>> {
    let mut stmt = db.prepare_cached(
        "SELECT pubkey,nickname FROM mentions WHERE message_id=?1 ORDER BY rowid",
    )?;
    stmt.query_map([id], |r| {
        Ok(Mention {
            pubkey: r.get(0)?,
            nickname: r.get(1)?,
        })
    })?
    .collect()
}

// Resolve typed usernames and display names once. Picker selections and unchanged tags on edits take precedence.
// Never deliver an ambiguous plain-text tag to several different people.
pub(super) fn resolve(
    db: &Connection,
    id: i64,
    body: &str,
    mut roster: Vec<Mention>,
    picked: Vec<Mention>,
    previous: Vec<Mention>,
) -> Result<Vec<Mention>, ServerError> {
    if picked.len() > 10 {
        return Err(ServerError::Store("Too many mention targets".into()));
    }
    let mut usernames = if body.contains('@') {
        accounts::usernames(db)?
    } else {
        Vec::new()
    };
    let mut candidates = Vec::new();
    for tag in picked {
        if roster.contains(&tag)
            || db.query_row(
                "SELECT EXISTS(SELECT 1 FROM accounts WHERE account_id=?1
                               AND (display_name=?2 OR username=?2))
             OR EXISTS(SELECT 1 FROM messages WHERE sender_pubkey=?1 AND sender_nickname=?2)",
                params![tag.pubkey, tag.nickname],
                |r| r.get::<_, bool>(0),
            )?
        {
            candidates.push(tag);
        } else {
            // A stale picker selection must never silently ping a new holder of the name.
            let stale = tag.nickname.to_lowercase();
            roster.retain(|peer| peer.nickname.to_lowercase() != stale);
            usernames.retain(|(_, name)| name.to_lowercase() != stale);
        }
    }
    candidates.extend(previous);
    // A username belongs to one person, so it wins over someone else's equal display name.
    candidates.extend(
        usernames
            .into_iter()
            .map(|(pubkey, nickname)| Mention { nickname, pubkey }),
    );
    let explicit = candidates.len();
    candidates.append(&mut roster);
    let mut names: Vec<_> = candidates
        .iter()
        .enumerate()
        .map(|(i, m)| (m.nickname.to_lowercase(), i))
        .collect();
    names.sort_by_key(|(name, _)| std::cmp::Reverse(name.len()));
    let text = body.to_lowercase();
    let mut resolved = vec![];
    for (pos, _) in text.match_indices('@') {
        if text[..pos]
            .chars()
            .next_back()
            .is_some_and(|c| !c.is_whitespace() && !"([{<".contains(c))
        {
            continue;
        }
        let Some((name, index)) = names.iter().find(|(name, _)| {
            text[pos + 1..].strip_prefix(name).is_some_and(|tail| {
                tail.chars()
                    .next()
                    .is_none_or(|c| !c.is_alphanumeric() && !matches!(c, '_' | '-'))
            })
        }) else {
            continue;
        };
        let tag = &candidates[*index];
        if *index >= explicit
            && names
                .iter()
                .any(|(other, j)| other == name && candidates[*j].pubkey != tag.pubkey)
        {
            continue;
        }
        if resolved.iter().any(|m: &Mention| m.pubkey == tag.pubkey) {
            continue;
        }
        db.execute(
            "INSERT INTO mentions VALUES (?1,?2,?3)",
            params![id, tag.pubkey, tag.nickname],
        )?;
        resolved.push(tag.clone());
        if resolved.len() == 10 {
            break;
        }
    }
    Ok(resolved)
}

pub(super) fn reactions(db: &Connection, id: i64) -> rusqlite::Result<Vec<Reaction>> {
    let mut stmt = db.prepare_cached(
        "SELECT r.emoji,r.pubkey,COALESCE(a.display_name,'')
         FROM reactions r LEFT JOIN accounts a ON a.account_id=r.pubkey
         WHERE r.message_id=?1 ORDER BY r.rowid",
    )?;
    let mut rows = stmt.query([id])?;
    let mut groups: Vec<Reaction> = vec![];
    while let Some(row) = rows.next()? {
        let emoji: String = row.get(0)?;
        let key = row.get(1)?;
        let name = row.get(2)?;
        if let Some(group) = groups.iter_mut().find(|g| g.emoji == emoji) {
            group.users.push(key);
            group.names.push(name);
        } else {
            groups.push(Reaction {
                emoji,
                users: vec![key],
                names: vec![name],
            });
        }
    }
    Ok(groups)
}

/// Record the previous message body before overwriting it during an edit.
pub(super) fn record_edit(
    tx: &rusqlite::Transaction<'_>,
    key: &StorageKey,
    channel_id: ChannelId,
    message_id: i64,
    sender_pubkey: &PublicKeyBytes,
    previous_body: &str,
    edited_at_ms: i64,
) -> Result<(), ServerError> {
    tx.execute(
        "INSERT INTO message_edits (message_id, edited_at_ms, body_nonce, body_ciphertext)
         VALUES (?1, ?2, ?3, ?4)",
        params![message_id, edited_at_ms, &[][..], &[][..]],
    )?;
    let edit_id = tx.last_insert_rowid();
    let (nonce, ciphertext) = key.encrypt_message_edit(
        channel_id,
        message_id,
        edit_id,
        sender_pubkey,
        previous_body.as_bytes(),
    )?;
    tx.execute(
        "UPDATE message_edits SET body_nonce = ?1, body_ciphertext = ?2 WHERE id = ?3",
        params![nonce.as_slice(), ciphertext.as_slice(), edit_id],
    )?;
    Ok(())
}

/// Advance the read cursor for `(pubkey, channel_id)` monotonically inside a transaction.
pub(super) fn advance_read_in_tx(
    tx: &rusqlite::Transaction<'_>,
    pubkey: PublicKeyBytes,
    channel_id: ChannelId,
    last_read_message_id: i64,
) -> rusqlite::Result<()> {
    tx.execute(
        "INSERT INTO channel_reads (pubkey, channel_id, last_read_message_id)
         VALUES (?1, ?2, ?3)
         ON CONFLICT(pubkey, channel_id) DO UPDATE SET
             last_read_message_id = MAX(channel_reads.last_read_message_id, excluded.last_read_message_id)",
        params![pubkey.as_slice(), i64::from(channel_id), last_read_message_id],
    )?;
    Ok(())
}

fn read_state_for_channel(
    db: &Connection,
    pubkey: PublicKeyBytes,
    channel_id: ChannelId,
) -> rusqlite::Result<ChannelReadState> {
    let last_read: i64 = db
        .query_row(
            "SELECT last_read_message_id FROM channel_reads WHERE pubkey=?1 AND channel_id=?2",
            params![pubkey.as_slice(), i64::from(channel_id)],
            |r| r.get(0),
        )
        .optional()?
        .unwrap_or(0);
    let unread_count: i64 = db.query_row(
        "SELECT COUNT(*) FROM messages
         WHERE channel_id=?1 AND id>?2 AND deleted_at_ms IS NULL AND sender_pubkey!=?3",
        params![i64::from(channel_id), last_read, pubkey.as_slice()],
        |r| r.get(0),
    )?;
    let mention_count: i64 = db.query_row(
        "SELECT COUNT(*) FROM messages m
         JOIN mentions mn ON mn.message_id = m.id
         WHERE m.channel_id=?1 AND m.id>?2 AND m.deleted_at_ms IS NULL
           AND m.sender_pubkey!=?3 AND mn.pubkey=?3",
        params![i64::from(channel_id), last_read, pubkey.as_slice()],
        |r| r.get(0),
    )?;
    Ok(ChannelReadState {
        channel_id,
        last_read_message_id: last_read,
        unread_count: u32::try_from(unread_count.max(0)).unwrap_or(u32::MAX),
        mention_count: u32::try_from(mention_count.max(0)).unwrap_or(u32::MAX),
    })
}

impl ServerStore {
    pub(crate) async fn react(
        &self,
        channel: ChannelId,
        id: i64,
        user: PublicKeyBytes,
        emoji: String,
        selected: bool,
    ) -> Result<Vec<Reaction>, ServerError> {
        self.social_db(move |db, _| {
            let live: bool = db.query_row(
                "SELECT EXISTS(SELECT 1 FROM messages
                 WHERE channel_id=?1 AND id=?2 AND deleted_at_ms IS NULL)",
                params![channel, id],
                |r| r.get(0),
            )?;
            if !live {
                return Err(ServerError::Store("Message unavailable".into()));
            }
            if selected {
                let allowed = db.query_row(
                    "SELECT EXISTS(SELECT 1 FROM server_emojis WHERE ':'||name||':'=?1)",
                    [&emoji],
                    |r| r.get::<_, bool>(0),
                )?;
                if !allowed {
                    return Err(ServerError::Store("Unknown server emoji".into()));
                }
                let current = reactions(db, id)?;
                if current
                    .iter()
                    .any(|r| r.emoji == emoji && r.users.contains(&user))
                {
                    return Ok(current);
                }
                if current.iter().map(|r| r.users.len()).sum::<usize>() >= 64
                    || (current.len() >= 8 && !current.iter().any(|r| r.emoji == emoji))
                {
                    return Err(ServerError::Store(
                        "Reaction limit reached for this message".into(),
                    ));
                }
                db.execute(
                    "INSERT INTO reactions VALUES (?1,?2,?3)",
                    params![id, emoji, user],
                )?;
            } else {
                db.execute(
                    "DELETE FROM reactions WHERE message_id=?1 AND emoji=?2 AND pubkey=?3",
                    params![id, emoji, user],
                )?;
            }
            Ok(reactions(db, id)?)
        })
        .await
    }

    pub(crate) async fn edit_history(
        &self,
        message_id: i64,
    ) -> Result<Vec<MessageEdit>, ServerError> {
        self.social_db(move |db, key| {
            let meta = db
                .query_row(
                    "SELECT channel_id, sender_pubkey, deleted_at_ms FROM messages WHERE id=?1",
                    [message_id],
                    |r| {
                        Ok((
                            r.get::<_, i64>(0)?,
                            r.get::<_, Vec<u8>>(1)?,
                            r.get::<_, Option<i64>>(2)?,
                        ))
                    },
                )
                .optional()?;
            let Some((channel_raw, sender_blob, deleted_at)) = meta else {
                return Err(ServerError::Store("Message not found".into()));
            };
            if deleted_at.is_some() {
                return Err(ServerError::Store("Message has been deleted".into()));
            }
            let channel_id = u16::try_from(channel_raw)
                .map_err(|_| ServerError::Store("corrupt channel_id".into()))?;
            let sender_pubkey: PublicKeyBytes = sender_blob
                .try_into()
                .map_err(|_| ServerError::Store("corrupt sender_pubkey".into()))?;

            let mut stmt = db.prepare(
                "SELECT id, edited_at_ms, body_nonce, body_ciphertext
                 FROM message_edits
                 WHERE message_id=?1
                 ORDER BY id ASC",
            )?;
            let mut rows = stmt.query([message_id])?;
            let mut edits = Vec::new();
            while let Some(row) = rows.next()? {
                let edit_id: i64 = row.get(0)?;
                let edited_at_unix_ms: i64 = row.get(1)?;
                let nonce_vec: Vec<u8> = row.get(2)?;
                let ciphertext: Vec<u8> = row.get(3)?;
                let nonce: [u8; 24] = nonce_vec
                    .try_into()
                    .map_err(|_| ServerError::Store("corrupt edit nonce".into()))?;
                let plain = key.decrypt_message_edit(
                    channel_id,
                    message_id,
                    edit_id,
                    &sender_pubkey,
                    &nonce,
                    &ciphertext,
                )?;
                let body = String::from_utf8_lossy(&plain).into_owned();
                edits.push(MessageEdit {
                    body,
                    edited_at_unix_ms,
                });
            }
            Ok(edits)
        })
        .await
    }

    pub(crate) async fn read_states(
        &self,
        pubkey: PublicKeyBytes,
    ) -> Result<Vec<ChannelReadState>, ServerError> {
        self.social_db(move |db, _| {
            let mut stmt =
                db.prepare("SELECT id FROM channels ORDER BY is_default DESC, id ASC")?;
            let ids: Vec<ChannelId> = stmt
                .query_map([], |r| r.get::<_, i64>(0))?
                .filter_map(|r| r.ok().and_then(|id| ChannelId::try_from(id).ok()))
                .collect();
            let mut out = Vec::with_capacity(ids.len());
            for ch in ids {
                out.push(read_state_for_channel(db, pubkey, ch)?);
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn mark_read(
        &self,
        pubkey: PublicKeyBytes,
        channel_id: ChannelId,
        last_read_message_id: i64,
    ) -> Result<ChannelReadState, ServerError> {
        self.social_db(move |db, _| {
            let tx = db.unchecked_transaction()?;
            advance_read_in_tx(&tx, pubkey, channel_id, last_read_message_id.max(0))?;
            tx.commit()?;
            Ok(read_state_for_channel(db, pubkey, channel_id)?)
        })
        .await
    }
}

#[cfg(test)]
#[path = "interactions_tests.rs"]
mod tests;
