//! Saved playlists and their songs.

use mumina_protocol::MAX_PLAYLIST_NAME;
use rusqlite::{OptionalExtension, params};

use super::{
    MAX_PLAYLIST_ITEMS, MAX_PLAYLISTS, PlaylistItemRow, PlaylistRow, SavedSong, now_ms, to_u32,
};
use crate::BotError;
use crate::music::cache::{MusicCache, sqlite_err};

/// Trim a playlist name and check it.
pub fn clean_playlist_name(raw: &str) -> Result<String, BotError> {
    let name = raw.trim();
    if name.is_empty() {
        return Err(BotError::Rejected("give the playlist a name".into()));
    }
    if name.chars().count() > MAX_PLAYLIST_NAME {
        return Err(BotError::Rejected(format!(
            "playlist names are at most {MAX_PLAYLIST_NAME} characters"
        )));
    }
    if name.chars().any(char::is_control) {
        return Err(BotError::Rejected(
            "playlist names cannot contain control characters".into(),
        ));
    }
    Ok(name.to_string())
}

impl MusicCache {
    pub fn list_playlists(&self) -> Result<Vec<PlaylistRow>, BotError> {
        self.query_playlists("1 = 1", params![])
    }

    pub fn playlist(&self, id: i64) -> Result<Option<PlaylistRow>, BotError> {
        Ok(self.query_playlists("p.id = ?1", params![id])?.pop())
    }

    fn query_playlists(
        &self,
        filter: &str,
        args: impl rusqlite::Params,
    ) -> Result<Vec<PlaylistRow>, BotError> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT p.id, p.name, p.created_by, p.updated_at_unix_ms,
                        COUNT(i.id), COALESCE(SUM(i.duration_ms), 0)
                 FROM playlists p LEFT JOIN playlist_items i ON i.playlist_id = p.id
                 WHERE {filter}
                 GROUP BY p.id ORDER BY p.name COLLATE NOCASE"
            ))
            .map_err(sqlite_err)?;
        let rows = stmt
            .query_map(args, |r| {
                Ok(PlaylistRow {
                    id: r.get(0)?,
                    name: r.get(1)?,
                    created_by: r.get(2)?,
                    updated_at_unix_ms: r.get(3)?,
                    track_count: to_u32(r.get(4)?),
                    total_duration_ms: u64::try_from(r.get::<_, i64>(5)?).unwrap_or(0),
                })
            })
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .collect();
        Ok(rows)
    }

    fn require_playlist(&self, id: i64) -> Result<PlaylistRow, BotError> {
        self.playlist(id)?
            .ok_or_else(|| BotError::Rejected("that playlist no longer exists".into()))
    }

    fn name_taken(&self, name: &str, except: Option<i64>) -> Result<bool, BotError> {
        let found: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM playlists WHERE name = ?1 COLLATE NOCASE",
                params![name],
                |r| r.get(0),
            )
            .optional()
            .map_err(sqlite_err)?;
        Ok(found.is_some_and(|id| Some(id) != except))
    }

    /// Create an empty playlist; returns its id.
    pub fn create_playlist(&self, name: &str, created_by: &str) -> Result<i64, BotError> {
        let name = clean_playlist_name(name)?;
        let count: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM playlists", [], |r| r.get(0))
            .map_err(sqlite_err)?;
        if count >= MAX_PLAYLISTS {
            return Err(BotError::Rejected(format!(
                "the bot already keeps {MAX_PLAYLISTS} playlists; delete one first"
            )));
        }
        if self.name_taken(&name, None)? {
            return Err(BotError::Rejected(format!(
                "a playlist named \"{name}\" already exists"
            )));
        }
        let now = now_ms();
        self.conn
            .execute(
                "INSERT INTO playlists (name, created_by, created_at_unix_ms, updated_at_unix_ms)
                 VALUES (?1, ?2, ?3, ?3)",
                params![name, created_by, now],
            )
            .map_err(sqlite_err)?;
        Ok(self.conn.last_insert_rowid())
    }

    pub fn rename_playlist(&self, id: i64, name: &str) -> Result<(), BotError> {
        let name = clean_playlist_name(name)?;
        self.require_playlist(id)?;
        if self.name_taken(&name, Some(id))? {
            return Err(BotError::Rejected(format!(
                "a playlist named \"{name}\" already exists"
            )));
        }
        self.conn
            .execute(
                "UPDATE playlists SET name = ?1, updated_at_unix_ms = ?2 WHERE id = ?3",
                params![name, now_ms(), id],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// Delete a playlist and its songs; returns its name.
    pub fn delete_playlist(&self, id: i64) -> Result<String, BotError> {
        let row = self.require_playlist(id)?;
        self.conn
            .execute(
                "DELETE FROM playlist_items WHERE playlist_id = ?1",
                params![id],
            )
            .map_err(sqlite_err)?;
        self.conn
            .execute("DELETE FROM playlists WHERE id = ?1", params![id])
            .map_err(sqlite_err)?;
        Ok(row.name)
    }

    pub fn playlist_items(&self, id: i64) -> Result<Vec<PlaylistItemRow>, BotError> {
        self.query_items(
            "SELECT id, canonical_key, source_url, title, uploader, duration_ms
             FROM playlist_items WHERE playlist_id = ?1 ORDER BY position, id",
            params![id],
        )
    }

    pub fn playlist_item(
        &self,
        playlist_id: i64,
        item_id: i64,
    ) -> Result<Option<PlaylistItemRow>, BotError> {
        Ok(self
            .query_items(
                "SELECT id, canonical_key, source_url, title, uploader, duration_ms
                 FROM playlist_items WHERE playlist_id = ?1 AND id = ?2",
                params![playlist_id, item_id],
            )?
            .pop())
    }

    pub fn playlist_item_by_id(&self, item_id: i64) -> Result<Option<PlaylistItemRow>, BotError> {
        Ok(self
            .query_items(
                "SELECT id, canonical_key, source_url, title, uploader, duration_ms
                 FROM playlist_items WHERE id = ?1",
                params![item_id],
            )?
            .pop())
    }

    fn query_items(
        &self,
        sql: &str,
        args: impl rusqlite::Params,
    ) -> Result<Vec<PlaylistItemRow>, BotError> {
        let raw: Vec<(i64, SavedSong)> = {
            let mut stmt = self.conn.prepare(sql).map_err(sqlite_err)?;
            stmt.query_map(args, |r| Ok((r.get(0)?, SavedSong::from_row(r, 1)?)))
                .map_err(sqlite_err)?
                .filter_map(Result::ok)
                .collect()
        };
        raw.into_iter()
            .map(|(id, song)| {
                let cached = self.cached_for(&song)?;
                Ok(PlaylistItemRow { id, song, cached })
            })
            .collect()
    }

    /// Append `songs` to a playlist; returns how many were added.
    pub fn add_playlist_items(
        &self,
        id: i64,
        songs: &[SavedSong],
        added_by: &str,
    ) -> Result<usize, BotError> {
        let row = self.require_playlist(id)?;
        let have = row.track_count as usize;
        if have + songs.len() > MAX_PLAYLIST_ITEMS {
            return Err(BotError::Rejected(format!(
                "\"{}\" would exceed {MAX_PLAYLIST_ITEMS} songs",
                row.name
            )));
        }
        let tx = self.conn.unchecked_transaction().map_err(sqlite_err)?;
        let mut position: i64 = tx
            .query_row(
                "SELECT COALESCE(MAX(position), -1) FROM playlist_items WHERE playlist_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(sqlite_err)?;
        for song in songs {
            position += 1;
            tx.execute(
                "INSERT INTO playlist_items (
                     playlist_id, position, canonical_key, source_url, title, uploader,
                     duration_ms, added_by
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                params![
                    id,
                    position,
                    song.canonical_key,
                    song.source_url,
                    song.title,
                    song.uploader,
                    song.duration_ms.and_then(|d| i64::try_from(d).ok()),
                    added_by,
                ],
            )
            .map_err(sqlite_err)?;
        }
        tx.execute(
            "UPDATE playlists SET updated_at_unix_ms = ?1 WHERE id = ?2",
            params![now_ms(), id],
        )
        .map_err(sqlite_err)?;
        tx.commit().map_err(sqlite_err)?;
        Ok(songs.len())
    }

    /// Remove one song from a playlist; returns its title.
    pub fn remove_playlist_item(&self, playlist_id: i64, item_id: i64) -> Result<String, BotError> {
        let item = self
            .playlist_item(playlist_id, item_id)?
            .ok_or_else(|| BotError::Rejected("that song is no longer in the playlist".into()))?;
        self.conn
            .execute(
                "DELETE FROM playlist_items WHERE playlist_id = ?1 AND id = ?2",
                params![playlist_id, item_id],
            )
            .map_err(sqlite_err)?;
        self.conn
            .execute(
                "UPDATE playlists SET updated_at_unix_ms = ?1 WHERE id = ?2",
                params![now_ms(), playlist_id],
            )
            .map_err(sqlite_err)?;
        Ok(item.song.title)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::library::test_support::{open, song};

    #[test]
    fn playlists_round_trip_with_unique_names() {
        let (_dir, cache) = open("playlists");
        let id = cache
            .create_playlist("  Road Trip ", "Alice")
            .expect("create");
        assert!(matches!(
            cache.create_playlist("road trip", "Bob"),
            Err(BotError::Rejected(_))
        ));
        assert!(matches!(
            cache.create_playlist("   ", "Bob"),
            Err(BotError::Rejected(_))
        ));
        assert_eq!(
            cache
                .add_playlist_items(id, &[song(1), song(2), song(3)], "Alice")
                .expect("add"),
            3
        );
        let lists = cache.list_playlists().expect("list");
        assert_eq!(lists.len(), 1);
        assert_eq!(lists[0].name, "Road Trip");
        assert_eq!(lists[0].track_count, 3);
        assert_eq!(lists[0].total_duration_ms, 180_000);

        let items = cache.playlist_items(id).expect("items");
        let titles: Vec<&str> = items.iter().map(|i| i.song.title.as_str()).collect();
        assert_eq!(titles, ["Song 1", "Song 2", "Song 3"]);
        assert_eq!(
            cache.remove_playlist_item(id, items[1].id).expect("remove"),
            "Song 2"
        );
        assert_eq!(cache.playlist_items(id).expect("items").len(), 2);

        let other = cache.create_playlist("Chill", "Bob").expect("create 2");
        assert!(matches!(
            cache.rename_playlist(other, "ROAD TRIP"),
            Err(BotError::Rejected(_))
        ));
        cache.rename_playlist(other, "Chill Beats").expect("rename");
        assert_eq!(cache.delete_playlist(id).expect("delete"), "Road Trip");
        assert!(cache.playlist(id).expect("lookup").is_none());
        assert!(cache.playlist_items(id).expect("items").is_empty());
        assert_eq!(cache.list_playlists().expect("list")[0].name, "Chill Beats");
    }
}
