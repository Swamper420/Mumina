//! The queue as it was, so restarting the bot does not lose it.

use rusqlite::{Connection, params};

use super::SavedSong;
use crate::BotError;
use crate::music::cache::{CachedTrack, MusicCache, sqlite_err};

const CURRENT_KEY: &str = "queue_current";

pub(super) fn create_tables(conn: &Connection) -> Result<(), BotError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS queue_items (
             position INTEGER PRIMARY KEY,
             canonical_key TEXT,
             source_url TEXT NOT NULL,
             title TEXT NOT NULL,
             uploader TEXT,
             duration_ms INTEGER,
             requested_url TEXT,
             requested_by TEXT NOT NULL DEFAULT ''
         );",
    )
    .map_err(sqlite_err)
}

/// One song of the stored queue.
#[derive(Debug, Clone, PartialEq)]
pub struct QueuedSong {
    pub song: SavedSong,
    /// The link it was asked for with, when that differs from the song's own.
    pub requested_url: Option<String>,
    pub requested_by: String,
}

/// The stored queue: its songs with their cache entries, and the position of the current one.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct StoredQueue {
    pub songs: Vec<(QueuedSong, Option<CachedTrack>)>,
    pub current: Option<usize>,
}

impl MusicCache {
    /// Replace the stored queue.
    pub fn save_queue(&self, songs: &[QueuedSong], current: Option<usize>) -> Result<(), BotError> {
        let tx = self.conn.unchecked_transaction().map_err(sqlite_err)?;
        tx.execute("DELETE FROM queue_items", [])
            .map_err(sqlite_err)?;
        {
            let mut stmt = tx
                .prepare_cached(
                    "INSERT INTO queue_items (position, canonical_key, source_url, title, uploader,
                                              duration_ms, requested_url, requested_by)
                     VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
                )
                .map_err(sqlite_err)?;
            for (position, queued) in songs.iter().enumerate() {
                let song = &queued.song;
                stmt.execute(params![
                    i64::try_from(position).unwrap_or(i64::MAX),
                    song.canonical_key,
                    song.source_url,
                    song.title,
                    song.uploader,
                    song.duration_ms.and_then(|d| i64::try_from(d).ok()),
                    queued.requested_url,
                    queued.requested_by,
                ])
                .map_err(sqlite_err)?;
            }
        }
        // Part of the same transaction, so the position always belongs to the songs.
        self.save_queue_position(current)?;
        tx.commit().map_err(sqlite_err)
    }

    /// Store only which song is the current one.
    pub fn save_queue_position(&self, current: Option<usize>) -> Result<(), BotError> {
        let value = current.map_or_else(String::new, |c| c.to_string());
        self.set_state(CURRENT_KEY, &value)
    }

    pub fn load_queue(&self) -> Result<StoredQueue, BotError> {
        let songs: Vec<QueuedSong> = {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT canonical_key, source_url, title, uploader, duration_ms, requested_url,
                            requested_by
                     FROM queue_items ORDER BY position",
                )
                .map_err(sqlite_err)?;
            stmt.query_map([], |r| {
                Ok(QueuedSong {
                    song: SavedSong::from_row(r, 0)?,
                    requested_url: r.get(5)?,
                    requested_by: r.get(6)?,
                })
            })
            .map_err(sqlite_err)?
            .collect::<Result<_, _>>()
            .map_err(sqlite_err)?
        };
        let songs = songs
            .into_iter()
            .map(|queued| {
                let cached = self.cached_for(&queued.song)?;
                Ok((queued, cached))
            })
            .collect::<Result<Vec<_>, BotError>>()?;
        let current = self
            .get_state(CURRENT_KEY)?
            .and_then(|c| c.parse().ok())
            .filter(|c| *c < songs.len());
        Ok(StoredQueue { songs, current })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::music::library::test_support::{open, song};

    fn queued(n: u32) -> QueuedSong {
        QueuedSong {
            song: song(n),
            requested_url: (n == 1).then(|| "https://example.com/alias".to_string()),
            requested_by: "Alice".into(),
        }
    }

    #[test]
    fn the_queue_is_stored_whole_and_replaced_whole() {
        let (_dir, cache) = open("queue");
        assert_eq!(cache.load_queue().expect("empty"), StoredQueue::default());

        // The same song twice is fine.
        let songs = [queued(2), queued(1), queued(2)];
        cache.save_queue(&songs, Some(1)).expect("save");
        let stored = cache.load_queue().expect("load");
        assert!(stored.songs.iter().map(|(q, _)| q).eq(&songs));
        assert_eq!(stored.current, Some(1));

        cache.save_queue_position(Some(2)).expect("move on");
        assert_eq!(cache.load_queue().expect("load").current, Some(2));
        cache.save_queue_position(Some(3)).expect("past the end");
        assert_eq!(cache.load_queue().expect("load").current, None);

        cache.save_queue(&songs[..1], None).expect("shorter");
        let stored = cache.load_queue().expect("load");
        assert_eq!((stored.songs.len(), stored.current), (1, None));
        cache.save_queue(&[], None).expect("cleared");
        assert_eq!(cache.load_queue().expect("load"), StoredQueue::default());
    }

    #[test]
    fn ten_thousand_songs_save_quickly() {
        let (_dir, cache) = open("queue-long");
        let songs: Vec<_> = (0..10_000).map(queued).collect();
        let start = std::time::Instant::now();
        cache.save_queue(&songs, Some(9_999)).expect("save");
        let saved = start.elapsed();
        assert_eq!(cache.load_queue().expect("load").songs.len(), 10_000);
        println!(
            "saved in {saved:?}, saved and loaded in {:?}",
            start.elapsed()
        );
        assert!(saved < std::time::Duration::from_secs(5), "{saved:?}");
    }
}
