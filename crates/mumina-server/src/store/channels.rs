//! Channel CRUD, reordering, and known-peer persistence.

use std::sync::Arc;

use mumina_protocol::{
    ChannelId, ChannelInfo, MAX_CHANNEL_DESCRIPTION_CHARS, MAX_CHANNEL_NAME_CHARS, PublicKeyBytes,
};
use rusqlite::{Connection, OptionalExtension, params};

use crate::config::ServerError;

use super::{ServerStore, library, unix_now_ms};

impl ServerStore {
    /// Synchronously load all persisted channels (used during server startup).
    pub fn load_channels_sync(&self) -> Result<Vec<ChannelInfo>, ServerError> {
        let conn = self
            .inner
            .conn
            .lock()
            .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
        let mut stmt = conn.prepare(
            "SELECT id, name, description, is_default, position FROM channels
             ORDER BY position ASC, is_default DESC, id ASC",
        )?;
        let rows = stmt.query_map([], |row| {
            let id_i64: i64 = row.get(0)?;
            let name: String = row.get(1)?;
            let description: String = row.get(2)?;
            let is_default_i64: i64 = row.get(3)?;
            let position_i64: i64 = row.get(4)?;
            Ok(ChannelInfo {
                id: id_i64 as ChannelId,
                name,
                description,
                is_default: is_default_i64 != 0,
                position: u16::try_from(position_i64.max(0)).unwrap_or(u16::MAX),
            })
        })?;
        let mut out = Vec::new();
        for row in rows {
            out.push(row?);
        }
        Ok(out)
    }

    pub async fn create_channel(
        &self,
        name: String,
        description: String,
    ) -> Result<ChannelInfo, ServerError> {
        let clean_name = sanitize_channel_name(&name)?;
        let clean_desc = sanitize_channel_description(&description);
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let count: i64 =
                conn.query_row("SELECT COUNT(*) FROM channels", [], |row| row.get(0))?;
            if count >= 64 {
                return Err(ServerError::Store(
                    "maximum channel limit (64) reached".into(),
                ));
            }
            let next_pos: i64 = conn.query_row(
                "SELECT COALESCE(MAX(position), -1) + 1 FROM channels",
                [],
                |row| row.get(0),
            )?;
            conn.execute(
                "INSERT INTO channels (name, description, is_default, position) VALUES (?1, ?2, 0, ?3)",
                params![clean_name, clean_desc, next_pos],
            )?;
            let id_i64 = conn.last_insert_rowid();
            let id = ChannelId::try_from(id_i64)
                .map_err(|_| ServerError::Store("channel ID overflow".into()))?;
            Ok(ChannelInfo {
                id,
                name: clean_name,
                description: clean_desc,
                is_default: false,
                position: u16::try_from(next_pos.max(0)).unwrap_or(u16::MAX),
            })
        })
        .await
        .map_err(|e| ServerError::Store(format!("store task failed: {e}")))?
    }

    pub async fn update_channel(
        &self,
        channel_id: ChannelId,
        name: String,
        description: String,
    ) -> Result<ChannelInfo, ServerError> {
        let clean_name = sanitize_channel_name(&name)?;
        let clean_desc = sanitize_channel_description(&description);
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let row: Option<(i64, i64)> = conn
                .query_row(
                    "SELECT is_default, position FROM channels WHERE id = ?1",
                    params![i64::from(channel_id)],
                    |row| Ok((row.get(0)?, row.get(1)?)),
                )
                .optional()?;
            let Some((is_default, position)) = row else {
                return Err(ServerError::Store(format!(
                    "channel {channel_id} not found"
                )));
            };
            conn.execute(
                "UPDATE channels SET name = ?1, description = ?2 WHERE id = ?3",
                params![clean_name, clean_desc, i64::from(channel_id)],
            )?;
            Ok(ChannelInfo {
                id: channel_id,
                name: clean_name,
                description: clean_desc,
                is_default: is_default != 0,
                position: u16::try_from(position.max(0)).unwrap_or(u16::MAX),
            })
        })
        .await
        .map_err(|e| ServerError::Store(format!("store task failed: {e}")))?
    }

    pub async fn delete_channel(&self, channel_id: ChannelId) -> Result<ChannelId, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let is_default: Option<i64> = conn
                .query_row(
                    "SELECT is_default FROM channels WHERE id = ?1",
                    params![i64::from(channel_id)],
                    |row| row.get(0),
                )
                .optional()?;
            let Some(is_default) = is_default else {
                return Err(ServerError::Store(format!(
                    "channel {channel_id} not found"
                )));
            };
            if is_default != 0 {
                return Err(ServerError::Store(
                    "cannot delete the default channel".into(),
                ));
            }
            conn.execute(
                "DELETE FROM channels WHERE id = ?1",
                params![i64::from(channel_id)],
            )?;
            // Its files are no longer listed.
            library::notify_resync(&inner);
            Ok(channel_id)
        })
        .await
        .map_err(|e| ServerError::Store(format!("store task failed: {e}")))?
    }

    pub async fn reorder_channels(
        &self,
        channel_ids: Vec<ChannelId>,
    ) -> Result<Vec<ChannelInfo>, ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let mut conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            let tx = conn.transaction()?;
            let mut existing: Vec<ChannelId> = {
                let mut stmt = tx.prepare(
                    "SELECT id FROM channels ORDER BY position ASC, is_default DESC, id ASC",
                )?;
                stmt.query_map([], |r| r.get::<_, i64>(0))?
                    .filter_map(|r| r.ok().and_then(|id| ChannelId::try_from(id).ok()))
                    .collect()
            };
            // Build final ordered list: valid requested IDs first (deduplicated), then any remaining.
            let mut ordered = Vec::with_capacity(existing.len());
            for id in channel_ids {
                if let Some(pos) = existing.iter().position(|&x| x == id) {
                    ordered.push(existing.remove(pos));
                }
            }
            ordered.extend(existing);
            for (idx, id) in ordered.iter().enumerate() {
                tx.execute(
                    "UPDATE channels SET position = ?1 WHERE id = ?2",
                    params![idx as i64, i64::from(*id)],
                )?;
            }
            tx.commit()?;
            let mut stmt = conn.prepare(
                "SELECT id, name, description, is_default, position FROM channels
                 ORDER BY position ASC, is_default DESC, id ASC",
            )?;
            let channels = stmt
                .query_map([], |row| {
                    Ok(ChannelInfo {
                        id: row.get::<_, i64>(0)? as ChannelId,
                        name: row.get(1)?,
                        description: row.get(2)?,
                        is_default: row.get::<_, i64>(3)? != 0,
                        position: u16::try_from(row.get::<_, i64>(4)?.max(0)).unwrap_or(u16::MAX),
                    })
                })?
                .collect::<Result<Vec<_>, _>>()?;
            Ok(channels)
        })
        .await
        .map_err(|e| ServerError::Store(format!("reorder_channels task failed: {e}")))?
    }

    pub async fn upsert_known_peer(
        &self,
        pubkey: PublicKeyBytes,
        nickname: String,
        is_bot: bool,
    ) -> Result<(), ServerError> {
        let inner = Arc::clone(&self.inner);
        tokio::task::spawn_blocking(move || {
            let now = unix_now_ms();
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            conn.execute(
                "INSERT INTO known_peers (pubkey, last_nickname, first_seen_ms, last_seen_ms, is_bot)
                 VALUES (?1, ?2, ?3, ?3, ?4)
                 ON CONFLICT(pubkey) DO UPDATE SET
                     last_nickname = excluded.last_nickname,
                     last_seen_ms = excluded.last_seen_ms,
                     is_bot = excluded.is_bot",
                params![pubkey.as_slice(), nickname, now, i64::from(is_bot)],
            )?;
            Ok(())
        })
        .await
        .map_err(|e| ServerError::Store(format!("store task failed: {e}")))?
    }
}

pub(super) fn migrate_channel_positions(conn: &Connection) -> Result<(), ServerError> {
    let mut stmt = conn.prepare("PRAGMA table_info(channels)")?;
    let has_pos = stmt
        .query_map([], |r| r.get::<_, String>(1))?
        .any(|r| r.is_ok_and(|name| name == "position"));
    if !has_pos {
        conn.execute_batch("ALTER TABLE channels ADD COLUMN position INTEGER NOT NULL DEFAULT 0;")?;
        let ids: Vec<i64> = {
            let mut s = conn.prepare("SELECT id FROM channels ORDER BY is_default DESC, id ASC")?;
            s.query_map([], |r| r.get(0))?
                .collect::<Result<Vec<_>, _>>()?
        };
        for (idx, id) in ids.into_iter().enumerate() {
            conn.execute(
                "UPDATE channels SET position = ?1 WHERE id = ?2",
                params![idx as i64, id],
            )?;
        }
    }
    Ok(())
}

fn sanitize_channel_name(raw: &str) -> Result<String, ServerError> {
    let trimmed: String = raw
        .trim()
        .chars()
        .filter(|c| !c.is_control())
        .take(MAX_CHANNEL_NAME_CHARS)
        .collect();
    if trimmed.is_empty() {
        return Err(ServerError::Store("channel name cannot be empty".into()));
    }
    Ok(trimmed)
}

fn sanitize_channel_description(raw: &str) -> String {
    raw.trim()
        .chars()
        .filter(|c| !c.is_control() || *c == ' ')
        .take(MAX_CHANNEL_DESCRIPTION_CHARS)
        .collect()
}
