//! Saved playlists and their songs.

use std::collections::HashSet;

use mumina_protocol::{MAX_PLAYLIST_NAME, MusicPlaylistKind, MusicReleaseInfo};
use rusqlite::{Connection, OptionalExtension, params};

use super::artist_info::{cover_key, picture_key, release_kind_from_code};
use super::playlist_kinds::{clean_artist, kind_code, kind_from_code};
use super::{MAX_PLAYLISTS, PlaylistItemRow, PlaylistRow, SavedSong, now_ms, to_u32};
use crate::BotError;
use crate::music::MAX_SONGS;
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
                        COUNT(i.id), COALESCE(SUM(i.duration_ms), 0), p.kind, p.artist,
                        p.release_kind, p.release_year, p.cover_url
                 FROM playlists p LEFT JOIN playlist_items i ON i.playlist_id = p.id
                 WHERE {filter}
                 GROUP BY p.id ORDER BY p.name COLLATE NOCASE"
            ))
            .map_err(sqlite_err)?;
        let mut rows: Vec<PlaylistRow> = stmt
            .query_map(args, |r| {
                let id = r.get(0)?;
                Ok(PlaylistRow {
                    id,
                    name: r.get(1)?,
                    created_by: r.get(2)?,
                    updated_at_unix_ms: r.get(3)?,
                    track_count: to_u32(r.get(4)?),
                    total_duration_ms: u64::try_from(r.get::<_, i64>(5)?).unwrap_or(0),
                    kind: kind_from_code(r.get(6)?),
                    artist: r.get(7)?,
                    cover_keys: r
                        .get::<_, Option<String>>(10)?
                        .map(|url| cover_key(id, &url))
                        .into_iter()
                        .collect(),
                    release: MusicReleaseInfo {
                        kind: r.get::<_, Option<i64>>(8)?.and_then(release_kind_from_code),
                        year: r.get(9)?,
                    },
                    artist_key: None,
                })
            })
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .collect();
        let pictures = self.picture_keys()?;
        for row in &mut rows {
            if row.kind != MusicPlaylistKind::Album || row.cover_keys.is_empty() {
                row.cover_keys = self.playlist_covers(row.id, row.kind)?;
            }
            if row.kind != MusicPlaylistKind::Album {
                row.release = MusicReleaseInfo::default();
            }
            row.artist_key = row
                .artist
                .as_deref()
                .map(picture_key)
                .filter(|key| pictures.contains(key));
        }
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

    /// File a playlist under `kind`; returns its name.
    pub fn set_playlist_kind(
        &self,
        id: i64,
        kind: MusicPlaylistKind,
        artist: Option<&str>,
    ) -> Result<String, BotError> {
        let row = self.require_playlist(id)?;
        let artist = clean_artist(kind, artist)?;
        self.conn
            .execute(
                "UPDATE playlists SET kind = ?1, artist = ?2 WHERE id = ?3",
                params![kind_code(kind), artist, id],
            )
            .map_err(sqlite_err)?;
        Ok(row.name)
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

    /// One page of a playlist's songs, and how many it has in all.
    pub fn playlist_page(
        &self,
        id: i64,
        offset: u32,
        limit: u16,
    ) -> Result<(Vec<PlaylistItemRow>, u32), BotError> {
        let total: i64 = self
            .conn
            .query_row(
                "SELECT COUNT(*) FROM playlist_items WHERE playlist_id = ?1",
                params![id],
                |r| r.get(0),
            )
            .map_err(sqlite_err)?;
        let items = self.query_items(
            "SELECT id, canonical_key, source_url, title, uploader, duration_ms
             FROM playlist_items WHERE playlist_id = ?1 ORDER BY position, id
             LIMIT ?2 OFFSET ?3",
            params![id, limit, offset],
        )?;
        Ok((items, to_u32(total)))
    }

    /// Identities of a playlist's songs (canonical key, else the link).
    pub fn playlist_keys(&self, id: i64) -> Result<HashSet<String>, BotError> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT COALESCE(canonical_key, source_url) FROM playlist_items
                 WHERE playlist_id = ?1",
            )
            .map_err(sqlite_err)?;
        stmt.query_map(params![id], |r| r.get(0))
            .map_err(sqlite_err)?
            .collect::<Result<_, _>>()
            .map_err(sqlite_err)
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
        if have + songs.len() > MAX_SONGS {
            return Err(BotError::Rejected(format!(
                "\"{}\" would exceed {MAX_SONGS} songs",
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
        touch(&tx, id)?;
        tx.commit().map_err(sqlite_err)?;
        Ok(songs.len())
    }

    /// Remove songs from a playlist; returns how many were still in it.
    pub fn remove_playlist_items(
        &self,
        playlist_id: i64,
        item_ids: &[i64],
    ) -> Result<usize, BotError> {
        self.require_playlist(playlist_id)?;
        let tx = self.conn.unchecked_transaction().map_err(sqlite_err)?;
        let mut removed = 0;
        for id in item_ids {
            removed += tx
                .execute(
                    "DELETE FROM playlist_items WHERE playlist_id = ?1 AND id = ?2",
                    params![playlist_id, id],
                )
                .map_err(sqlite_err)?;
        }
        if removed == 0 {
            return Err(BotError::Rejected(
                "that song is no longer in the playlist".into(),
            ));
        }
        touch(&tx, playlist_id)?;
        tx.commit().map_err(sqlite_err)?;
        Ok(removed)
    }

    /// Move songs, kept in playlist order, in front of item `before` (`None`: to the end);
    /// returns how many moved.
    pub fn move_playlist_items(
        &self,
        playlist_id: i64,
        item_ids: &[i64],
        before: Option<i64>,
    ) -> Result<usize, BotError> {
        self.require_playlist(playlist_id)?;
        let tx = self.conn.unchecked_transaction().map_err(sqlite_err)?;
        let order: Vec<i64> = {
            let mut stmt = tx
                .prepare(
                    "SELECT id FROM playlist_items WHERE playlist_id = ?1 ORDER BY position, id",
                )
                .map_err(sqlite_err)?;
            stmt.query_map(params![playlist_id], |r| r.get(0))
                .map_err(sqlite_err)?
                .collect::<Result<_, _>>()
                .map_err(sqlite_err)?
        };
        let picked: HashSet<i64> = item_ids.iter().copied().collect();
        let at = match before {
            Some(id) => order.iter().position(|o| *o == id),
            None => Some(order.len()),
        };
        let gone = || BotError::Rejected("the playlist has changed; try again".into());
        let at = at.ok_or_else(gone)?;
        let stay = |ids: &[i64]| -> Vec<i64> {
            ids.iter()
                .copied()
                .filter(|i| !picked.contains(i))
                .collect()
        };
        let block: Vec<i64> = order
            .iter()
            .copied()
            .filter(|i| picked.contains(i))
            .collect();
        if block.is_empty() || block.len() != picked.len() {
            return Err(gone());
        }
        let moved = [stay(&order[..at]), block, stay(&order[at..])].concat();
        for (position, id) in moved.iter().enumerate() {
            tx.execute(
                "UPDATE playlist_items SET position = ?1 WHERE id = ?2",
                params![i64::try_from(position).unwrap_or(i64::MAX), id],
            )
            .map_err(sqlite_err)?;
        }
        touch(&tx, playlist_id)?;
        tx.commit().map_err(sqlite_err)?;
        Ok(picked.len())
    }
}

/// Mark a playlist as changed now.
fn touch(conn: &Connection, id: i64) -> Result<(), BotError> {
    conn.execute(
        "UPDATE playlists SET updated_at_unix_ms = ?1 WHERE id = ?2",
        params![now_ms(), id],
    )
    .map_err(sqlite_err)?;
    Ok(())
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
            cache
                .remove_playlist_items(id, &[items[1].id])
                .expect("remove"),
            1
        );
        assert!(cache.remove_playlist_items(id, &[items[1].id]).is_err());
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

    #[test]
    fn a_full_library_is_listed_in_one_frame() {
        use mumina_protocol::{BotPanelFrame, BotPanelResponse, MusicPlaylistSummary};
        let lists = (0..MAX_PLAYLISTS)
            .map(|id| MusicPlaylistSummary {
                id: i64::from(u32::MAX) + id,
                name: "n".repeat(MAX_PLAYLIST_NAME),
                created_by: "c".repeat(32),
                track_count: u32::MAX,
                total_duration_ms: u64::MAX,
                updated_at_unix_ms: i64::MAX,
                kind: MusicPlaylistKind::Album,
                artist: Some("a".repeat(40)),
                cover_keys: vec!["youtube:dQw4w9WgXcQ".into()],
                release: MusicReleaseInfo {
                    kind: Some(mumina_protocol::MusicReleaseKind::Single),
                    year: Some(2026),
                },
                artist_key: Some("a".repeat(47)),
            })
            .collect();
        let frame = BotPanelFrame::Reply {
            bot_session_id: 1,
            request_id: 1,
            response: BotPanelResponse::Music(mumina_protocol::MusicResponse::Playlists(lists)),
        };
        let encoded = mumina_protocol::encode_cbor_frame(&frame).expect("fits");
        println!("{} KiB", encoded.len() / 1024);
    }

    #[test]
    fn playlist_songs_move_as_a_block() {
        let (_dir, cache) = open("playlist-order");
        let id = cache.create_playlist("Mix", "Alice").expect("create");
        let songs: Vec<_> = (1..=5).map(song).collect();
        cache.add_playlist_items(id, &songs, "Alice").expect("add");
        let order = || -> Vec<(i64, String)> {
            let items = cache.playlist_items(id).expect("items");
            items.into_iter().map(|i| (i.id, i.song.title)).collect()
        };
        let titles = || -> Vec<String> {
            let numbers = order().into_iter();
            numbers.map(|(_, t)| t.replace("Song ", "")).collect()
        };
        let ids: Vec<i64> = order().into_iter().map(|(i, _)| i).collect();
        let mv = |picked: &[i64], before| cache.move_playlist_items(id, picked, before);

        assert_eq!(mv(&[ids[3], ids[0]], Some(ids[2])).expect("move"), 2);
        assert_eq!(titles(), ["2", "1", "4", "3", "5"]);
        assert_eq!(mv(&[ids[1]], None).expect("to the end"), 1);
        assert_eq!(titles(), ["1", "4", "3", "5", "2"]);
        // In front of one of the moved songs: they gather there.
        assert_eq!(mv(&[ids[0], ids[2]], Some(ids[2])).expect("gather"), 2);
        assert_eq!(titles(), ["4", "1", "3", "5", "2"]);
        assert!(mv(&[ids[0]], Some(9_999)).is_err());
        assert!(mv(&[9_999], None).is_err());
        assert!(mv(&[], None).is_err());
        assert_eq!(titles(), ["4", "1", "3", "5", "2"]);
        // New songs still land at the end.
        cache
            .add_playlist_items(id, &[song(6)], "Bob")
            .expect("add");
        assert_eq!(titles().last().map(String::as_str), Some("6"));
    }

    #[test]
    fn long_playlists_are_read_in_pages() {
        let (_dir, cache) = open("playlist-pages");
        let id = cache
            .create_playlist("Everything", "Alice")
            .expect("create");
        let songs: Vec<_> = (0..1_250).map(song).collect();
        cache
            .add_playlist_items(id, &songs, "Alice")
            .expect("past the old limit");
        let mut titles = Vec::new();
        loop {
            let offset = u32::try_from(titles.len()).expect("offset");
            let (page, total) = cache.playlist_page(id, offset, 200).expect("page");
            assert_eq!(total, 1_250);
            if page.is_empty() {
                break;
            }
            titles.extend(page.into_iter().map(|i| i.song.title));
        }
        let all: Vec<_> = songs.iter().map(|s| s.title.clone()).collect();
        assert_eq!(titles, all);
        let keys = cache.playlist_keys(id).expect("keys");
        assert!(keys.len() == 1_250 && keys.contains("youtube:song7"));
        let too_many = vec![song(1); MAX_SONGS];
        assert!(cache.add_playlist_items(id, &too_many, "Alice").is_err());
    }
}
