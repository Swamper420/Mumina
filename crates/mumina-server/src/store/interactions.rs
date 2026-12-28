//! Durable send receipts, identity-bound mentions, channel reactions, edit history, and read cursors.
use super::*;
use mumina_protocol::{
    AttachmentMetaDto, ChannelReadState, EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS,
    MAX_EMOJI_FRAMES, MIN_EMOJI_FRAME_DELAY_MS, Mention, MessageEdit, Reaction, ServerEmoji,
    decode_cbor_payload, encode_cbor_frame,
};
use mumina_protocol::{ChannelId, PublicKeyBytes};
use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};

#[derive(Serialize, Deserialize)]
struct StoredEmoji {
    frame_delay_ms: u16,
    frames: Vec<Vec<u8>>,
}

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

/// Deterministic 8-byte content hash of an emoji payload (delay + encoded frames).
pub(super) fn emoji_hash(frame_delay_ms: u16, frames: &[Vec<u8>]) -> [u8; 8] {
    let mut hasher = Sha256::new();
    hasher.update(frame_delay_ms.to_be_bytes());
    hasher.update((frames.len() as u32).to_be_bytes());
    for frame in frames {
        hasher.update((frame.len() as u32).to_be_bytes());
        hasher.update(frame);
    }
    let digest = hasher.finalize();
    let mut out = [0u8; 8];
    out.copy_from_slice(&digest[..8]);
    out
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

fn is_valid_image_frame(bytes: &[u8]) -> bool {
    // PNG, JPEG, or WebP magic header.
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || (bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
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

    pub(crate) async fn emoji_catalog(&self) -> Result<Vec<EmojiSummary>, ServerError> {
        self.social_db(|db, key| {
            let mut stmt =
                db.prepare("SELECT name,owner,nonce,ciphertext FROM server_emojis ORDER BY name")?;
            let mut rows = stmt.query([])?;
            let mut out = vec![];
            while let Some(row) = rows.next()? {
                let name: String = row.get(0)?;
                let owner = row.get(1)?;
                let plain =
                    key.decrypt_emoji(&owner, &name, &row.get(2)?, &row.get::<_, Vec<u8>>(3)?)?;
                let Some(payload) = plain.get(4..) else {
                    continue;
                };
                let Ok(stored) = decode_cbor_payload::<StoredEmoji>(payload) else {
                    continue;
                };
                if stored.frames.is_empty() {
                    continue;
                }
                let hash = emoji_hash(stored.frame_delay_ms, &stored.frames);
                out.push(EmojiSummary { name, owner, hash });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn emojis_by_names(
        &self,
        names: Vec<String>,
    ) -> Result<Vec<ServerEmoji>, ServerError> {
        self.social_db(move |db, key| {
            let mut stmt = db
                .prepare_cached("SELECT owner,nonce,ciphertext FROM server_emojis WHERE name=?1")?;
            let mut out = Vec::new();
            for raw in names.into_iter().take(256) {
                let name = raw.trim().trim_matches(':').to_ascii_lowercase();
                let row = stmt
                    .query_row([&name], |r| {
                        Ok((
                            r.get::<_, PublicKeyBytes>(0)?,
                            r.get::<_, [u8; 24]>(1)?,
                            r.get::<_, Vec<u8>>(2)?,
                        ))
                    })
                    .optional()?;
                let Some((owner, nonce, ct)) = row else {
                    continue;
                };
                let plain = key.decrypt_emoji(&owner, &name, &nonce, &ct)?;
                let Some(payload) = plain.get(4..) else {
                    continue;
                };
                let Ok(stored) = decode_cbor_payload::<StoredEmoji>(payload) else {
                    continue;
                };
                if stored.frames.is_empty() {
                    continue;
                }
                let hash = emoji_hash(stored.frame_delay_ms, &stored.frames);
                out.push(ServerEmoji {
                    name,
                    owner,
                    hash,
                    frame_delay_ms: stored.frame_delay_ms,
                    frames: stored.frames,
                });
            }
            Ok(out)
        })
        .await
    }

    pub(crate) async fn set_emoji(
        &self,
        user: PublicKeyBytes,
        admin: bool,
        name: String,
        mut frame_delay_ms: u16,
        frames: Vec<Vec<u8>>,
    ) -> Result<ServerEmoji, ServerError> {
        let name = name.trim().to_ascii_lowercase();
        if !(1..=24).contains(&name.len())
            || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
        {
            return Err(ServerError::Store(
                "Emoji names need 1–24 letters (a–z), digits or underscores".into(),
            ));
        }
        if !frames.is_empty() {
            if frames.len() > MAX_EMOJI_FRAMES {
                return Err(ServerError::Store(format!(
                    "Emoji exceeds maximum frame count ({MAX_EMOJI_FRAMES})"
                )));
            }
            let total_bytes: usize = frames.iter().map(Vec::len).sum();
            if total_bytes == 0 || total_bytes > MAX_EMOJI_BYTES {
                return Err(ServerError::Store(format!(
                    "Emoji payload exceeds maximum size ({} KiB)",
                    MAX_EMOJI_BYTES / 1024
                )));
            }
            if !frames.iter().all(|f| is_valid_image_frame(f)) {
                return Err(ServerError::Store(
                    "Emoji frames must be PNG, JPEG, or WebP images".into(),
                ));
            }
            if frames.len() == 1 {
                frame_delay_ms = 0;
            } else {
                if frame_delay_ms < MIN_EMOJI_FRAME_DELAY_MS {
                    return Err(ServerError::Store(format!(
                        "Animated emoji frame delay must be at least {MIN_EMOJI_FRAME_DELAY_MS} ms"
                    )));
                }
                let duration_ms = (frames.len() as u32).saturating_mul(u32::from(frame_delay_ms));
                if duration_ms > MAX_EMOJI_DURATION_MS {
                    return Err(ServerError::Store(format!(
                        "Animated emoji duration exceeds {} seconds",
                        MAX_EMOJI_DURATION_MS / 1000
                    )));
                }
            }
        } else {
            frame_delay_ms = 0;
        }
        self.social_db(move |db, key| {
            let tx = db.unchecked_transaction()?;
            let existing: Option<PublicKeyBytes> = tx
                .query_row(
                    "SELECT owner FROM server_emojis WHERE name=?1",
                    [&name],
                    |r| r.get(0),
                )
                .optional()?;
            if existing.is_some_and(|key| key != user) && !admin {
                return Err(ServerError::Store(
                    "Only the creator or an admin can change this emoji".into(),
                ));
            }
            let owner = existing.unwrap_or(user);
            if frames.is_empty() {
                tx.execute("DELETE FROM server_emojis WHERE name=?1", [&name])?;
                tx.execute(
                    "DELETE FROM reactions WHERE emoji=?1",
                    [format!(":{name}:")],
                )?;
            } else {
                let encoded = encode_cbor_frame(&StoredEmoji {
                    frame_delay_ms,
                    frames: frames.clone(),
                })
                .map_err(|e| ServerError::Store(format!("failed to encode emoji: {e}")))?;
                let (nonce, data) = key.encrypt_emoji(&owner, &name, &encoded)?;
                tx.execute(
                    "INSERT OR REPLACE INTO server_emojis VALUES (?1,?2,?3,?4)",
                    params![name, owner, nonce, data],
                )?;
            }
            let hash = if frames.is_empty() {
                [0u8; 8]
            } else {
                emoji_hash(frame_delay_ms, &frames)
            };
            tx.commit()?;
            Ok(ServerEmoji {
                name,
                owner,
                hash,
                frame_delay_ms,
                frames,
            })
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
mod tests {
    use super::*;
    use mumina_protocol::ChatPost;

    fn fake_png() -> Vec<u8> {
        let mut bytes = b"\x89PNG\r\n\x1a\n".to_vec();
        bytes.extend_from_slice(&[0u8; 32]);
        bytes
    }

    #[tokio::test]
    async fn identity_mentions_receipts_and_custom_reaction_permissions() {
        let dir = std::env::temp_dir().join(format!("mumina-interactions-{}", std::process::id()));
        let open = || ServerStore::open(&dir, 1 << 20, 1 << 24).unwrap();
        let db = open();
        let user = [1; 32];
        let peer = |key| Mention {
            pubkey: [key; 32],
            nickname: "Mäki Lee".into(),
        };
        let post = ChatPost {
            client_id: mumina_crypto::new_message_id(),
            channel_id: 1,
            body: "hello (@MÄKI Lee)!".into(),
            attachment_ids: vec![],
            reply_to: None,
            mentions: vec![],
        };
        let (id, msg) = db
            .commit_post(user, "Sender".into(), post.clone(), vec![peer(2), peer(3)])
            .await
            .unwrap();
        assert!(msg.unwrap().mentions.is_empty());
        let edit = db
            .edit_with_roster(
                id,
                user,
                post.body.clone(),
                vec![peer(2), peer(3)],
                vec![peer(3)],
            )
            .await
            .unwrap();
        assert_eq!(edit.mentions, [peer(3)]);
        drop(db);
        let db = open();
        let receipt = db
            .commit_post(user, "Renamed".into(), post.clone(), vec![])
            .await
            .unwrap();
        assert_eq!(receipt, (id, None));
        let edit = db
            .edit_with_roster(id, user, post.body, vec![peer(2)], vec![])
            .await
            .unwrap();
        assert_eq!(edit.mentions, [peer(3)]);
        let edit = db
            .edit_message(id, user, "mail@Mäki Lee.org @Mäki Lee_2".into())
            .await
            .unwrap();
        assert!(edit.mentions.is_empty());

        // Edit history captures previous body.
        let history = db.edit_history(id).await.unwrap();
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].body, "hello (@MÄKI Lee)!");

        // Unread counts for another user.
        let bob = [9; 32];
        let states = db.read_states(bob).await.unwrap();
        assert_eq!(states[0].unread_count, 1);
        let updated = db.mark_read(bob, 1, id).await.unwrap();
        assert_eq!(updated.unread_count, 0);

        let name = "cat".to_owned();
        assert!(
            db.set_emoji(user, false, name.clone(), 0, vec![vec![1]])
                .await
                .is_err()
        );
        db.set_emoji(user, false, name.clone(), 0, vec![fake_png()])
            .await
            .unwrap();
        // Animated emoji (> 5s rejected, <= 5s accepted).
        assert!(
            db.set_emoji(user, false, "long".into(), 200, vec![fake_png(); 30])
                .await
                .is_err()
        );
        db.set_emoji(user, false, "vid".into(), 100, vec![fake_png(); 50])
            .await
            .unwrap();
        assert!(
            db.set_emoji([2; 32], false, name.clone(), 0, vec![])
                .await
                .is_err()
        );
        // Premade unicode reactions are no longer allowed.
        assert!(db.react(1, id, user, "👍".into(), true).await.is_err());
        assert!(db.react(2, id, user, ":cat:".into(), true).await.is_err());
        for _ in 0..2 {
            let groups = db.react(1, id, user, ":cat:".into(), true).await.unwrap();
            assert_eq!(groups[0].users, [user]);
        }
        db.set_emoji([2; 32], true, name, 0, vec![]).await.unwrap();
        assert!(
            db.edit_message(id, user, "ok".into())
                .await
                .unwrap()
                .reactions
                .is_empty()
        );
        let history = db.edit_history(id).await.unwrap();
        assert_eq!(history.len(), 2);
        drop(db);
        fs::remove_dir_all(dir).unwrap();
    }

    #[tokio::test]
    async fn a_username_wins_over_an_equal_display_name() {
        let dir = std::env::temp_dir().join(format!("mumina-usernames-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let db = ServerStore::open(&dir, 1 << 20, 1 << 24).unwrap();
        db.add_test_account([2; 32], "bob", mumina_protocol::Role::Member)
            .await;
        let mention = |key: u8, name: &str| Mention {
            pubkey: [key; 32],
            nickname: name.into(),
        };
        let post = |body: &str, mentions| ChatPost {
            client_id: mumina_crypto::new_message_id(),
            channel_id: 1,
            body: body.into(),
            attachment_ids: vec![],
            reply_to: None,
            mentions,
        };
        for (body, picked, want) in [
            // Bob is offline, and somebody else calls themselves Bob.
            ("hi @bob", vec![], vec![mention(2, "bob")]),
            // Picked from the list, the other Bob is meant.
            ("hi @Bob", vec![mention(3, "Bob")], vec![mention(3, "Bob")]),
            // Whoever was picked is no longer called that: nobody else is pinged instead.
            ("hi @bob", vec![mention(4, "bob")], vec![]),
        ] {
            let sent = db
                .commit_post(
                    [1; 32],
                    "Ann".into(),
                    post(body, picked),
                    vec![mention(3, "Bob")],
                )
                .await
                .unwrap();
            assert_eq!(sent.1.unwrap().mentions, want, "{body}");
        }
        drop(db);
        let _ = fs::remove_dir_all(&dir);
    }
}
