//! Encrypted custom server emoji storage (catalog, batch fetch, create/update/remove).

use super::super::*;
use mumina_protocol::{
    EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES,
    MIN_EMOJI_FRAME_DELAY_MS, PublicKeyBytes, ServerEmoji, decode_cbor_payload, encode_cbor_frame,
};
use rusqlite::OptionalExtension;
use sha2::{Digest, Sha256};

#[derive(Serialize, Deserialize)]
struct StoredEmoji {
    frame_delay_ms: u16,
    frames: Vec<Vec<u8>>,
}

/// Deterministic 8-byte content hash of an emoji payload (delay + encoded frames).
fn emoji_hash(frame_delay_ms: u16, frames: &[Vec<u8>]) -> [u8; 8] {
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

fn is_valid_image_frame(bytes: &[u8]) -> bool {
    // PNG, JPEG, or WebP magic header.
    bytes.starts_with(b"\x89PNG\r\n\x1a\n")
        || bytes.starts_with(&[0xFF, 0xD8, 0xFF])
        || (bytes.len() >= 12 && &bytes[..4] == b"RIFF" && &bytes[8..12] == b"WEBP")
}

impl ServerStore {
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
}
