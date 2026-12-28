//! Play history: every song that started playing, newest first.

use rusqlite::params;

use super::{HistoryRow, MAX_HISTORY_ROWS, SavedSong, now_ms, to_u32};
use crate::BotError;
use crate::music::cache::{MusicCache, sqlite_err};

impl MusicCache {
    /// Remember that `song` started playing now.
    pub fn record_history(&self, song: &SavedSong, requested_by: &str) -> Result<(), BotError> {
        self.conn
            .execute(
                "INSERT INTO play_history (
                     canonical_key, source_url, title, uploader, duration_ms, requested_by,
                     played_at_unix_ms
                 ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                params![
                    song.canonical_key,
                    song.source_url,
                    song.title,
                    song.uploader,
                    song.duration_ms.and_then(|d| i64::try_from(d).ok()),
                    requested_by,
                    now_ms(),
                ],
            )
            .map_err(sqlite_err)?;
        self.conn
            .execute(
                "DELETE FROM play_history WHERE id <= (
                     SELECT id FROM play_history ORDER BY id DESC LIMIT 1 OFFSET ?1
                 )",
                params![MAX_HISTORY_ROWS],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// Plays newest first, and how many there are.
    pub fn history_page(
        &self,
        offset: u32,
        limit: u16,
    ) -> Result<(Vec<HistoryRow>, u32), BotError> {
        let total: i64 = self
            .conn
            .query_row("SELECT COUNT(*) FROM play_history", [], |r| r.get(0))
            .map_err(sqlite_err)?;
        let rows = self.query_history(
            "SELECT id, canonical_key, source_url, title, uploader, duration_ms, requested_by,
                    played_at_unix_ms
             FROM play_history ORDER BY id DESC LIMIT ?1 OFFSET ?2",
            params![i64::from(limit.max(1)), i64::from(offset)],
        )?;
        Ok((rows, to_u32(total)))
    }

    pub fn history_entry(&self, id: i64) -> Result<Option<HistoryRow>, BotError> {
        Ok(self
            .query_history(
                "SELECT id, canonical_key, source_url, title, uploader, duration_ms, requested_by,
                        played_at_unix_ms
                 FROM play_history WHERE id = ?1",
                params![id],
            )?
            .pop())
    }

    fn query_history(
        &self,
        sql: &str,
        args: impl rusqlite::Params,
    ) -> Result<Vec<HistoryRow>, BotError> {
        let raw: Vec<(i64, SavedSong, String, i64)> = {
            let mut stmt = self.conn.prepare(sql).map_err(sqlite_err)?;
            stmt.query_map(args, |r| {
                Ok((r.get(0)?, SavedSong::from_row(r, 1)?, r.get(6)?, r.get(7)?))
            })
            .map_err(sqlite_err)?
            .filter_map(Result::ok)
            .collect()
        };
        raw.into_iter()
            .map(|(id, song, requested_by, played_at_unix_ms)| {
                let cached = self.cached_for(&song)?;
                Ok(HistoryRow {
                    id,
                    song,
                    requested_by,
                    played_at_unix_ms,
                    cached,
                })
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use crate::music::library::test_support::{open, song};

    #[test]
    fn history_is_newest_first_and_bounded() {
        let (_dir, cache) = open("history");
        for n in 0..3 {
            cache.record_history(&song(n), "Alice").expect("record");
        }
        let (rows, total) = cache.history_page(0, 2).expect("page");
        assert_eq!(total, 3);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].song.title, "Song 2");
        assert_eq!(rows[0].requested_by, "Alice");
        assert!(rows[0].cached.is_none(), "never downloaded");
        let (older, _) = cache.history_page(2, 50).expect("page 2");
        assert_eq!(older[0].song.title, "Song 0");
        let one = cache
            .history_entry(older[0].id)
            .expect("entry")
            .expect("some");
        assert_eq!(one.song, song(0));
    }
}
