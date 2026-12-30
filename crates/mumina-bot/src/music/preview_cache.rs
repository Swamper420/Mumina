//! Persistent disk cache (`previews/` folder + `preview_thumbs` table in `cache.db`) for fetched
//! music cover art: artist pictures, album covers, search-result thumbs, and high-res song covers.
//!
//! Keeps remote thumbnails permanently on disk across bot restarts so YouTube/Google are not hit
//! again for images the server already fetched.

use std::fs;

use rusqlite::{Connection, OptionalExtension, params};

use crate::BotError;
use crate::music::cache::{MusicCache, safe_file_stem, sqlite_err};

/// Subdirectory inside the music cache root storing persisted preview JPEGs.
pub(super) const PREVIEWS_DIR_NAME: &str = "previews";

pub(super) fn create_table(conn: &Connection) -> Result<(), BotError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS preview_thumbs (
             thumb_key TEXT NOT NULL,
             max_px INTEGER NOT NULL,
             file_name TEXT NOT NULL,
             PRIMARY KEY (thumb_key, max_px)
         ) WITHOUT ROWID;",
    )
    .map_err(sqlite_err)
}

fn preview_file_name(thumb_key: &str, max_px: u16) -> String {
    format!("{}.jpg", safe_file_stem(&format!("{thumb_key}@{max_px}")))
}

impl MusicCache {
    /// Load a previously saved preview JPEG from disk.
    ///
    /// Self-heals if the file was deleted externally by removing its database row.
    pub fn load_preview_thumb(
        &self,
        thumb_key: &str,
        max_px: u16,
    ) -> Result<Option<Vec<u8>>, BotError> {
        let found: Option<String> = self
            .conn
            .query_row(
                "SELECT file_name FROM preview_thumbs
                 WHERE thumb_key = ?1 AND max_px = ?2",
                params![thumb_key, i64::from(max_px)],
                |r| r.get(0),
            )
            .optional()
            .map_err(sqlite_err)?;

        let Some(file_name) = found else {
            return Ok(None);
        };
        let path = self.previews_dir.join(&file_name);
        let Ok(bytes) = fs::read(&path) else {
            self.conn
                .execute(
                    "DELETE FROM preview_thumbs WHERE thumb_key = ?1 AND max_px = ?2",
                    params![thumb_key, i64::from(max_px)],
                )
                .map_err(sqlite_err)?;
            return Ok(None);
        };
        Ok(Some(bytes))
    }

    /// Save a fetched preview JPEG to disk atomically (no eviction limit).
    pub fn store_preview_thumb(
        &self,
        thumb_key: &str,
        max_px: u16,
        jpeg: &[u8],
    ) -> Result<(), BotError> {
        if jpeg.is_empty() {
            return Ok(());
        }
        let file_name = preview_file_name(thumb_key, max_px);
        let dst = self.previews_dir.join(&file_name);
        let tmp = self.tmp_dir.join(format!("preview_{file_name}.tmp"));
        fs::write(&tmp, jpeg)?;
        if fs::rename(&tmp, &dst).is_err() {
            fs::copy(&tmp, &dst)?;
            let _ = fs::remove_file(&tmp);
        }
        self.conn
            .execute(
                "INSERT INTO preview_thumbs (thumb_key, max_px, file_name)
                 VALUES (?1, ?2, ?3)
                 ON CONFLICT(thumb_key, max_px) DO UPDATE SET
                     file_name = excluded.file_name",
                params![thumb_key, i64::from(max_px), file_name],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }

    /// Delete every persisted size variant for `thumb_key` (e.g. when an artist's picture URL
    /// changes).
    pub fn delete_preview_thumbs(&self, thumb_key: &str) -> Result<(), BotError> {
        let files: Vec<String> = {
            let mut stmt = self
                .conn
                .prepare("SELECT file_name FROM preview_thumbs WHERE thumb_key = ?1")
                .map_err(sqlite_err)?;
            let iter = stmt
                .query_map(params![thumb_key], |r| r.get::<_, String>(0))
                .map_err(sqlite_err)?;
            iter.filter_map(Result::ok).collect()
        };
        for file_name in files {
            let _ = fs::remove_file(self.previews_dir.join(file_name));
        }
        self.conn
            .execute(
                "DELETE FROM preview_thumbs WHERE thumb_key = ?1",
                params![thumb_key],
            )
            .map_err(sqlite_err)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TestDir(std::path::PathBuf);

    impl TestDir {
        fn new(tag: &str) -> Self {
            let path = std::env::temp_dir()
                .join(format!("mumina-preview-cache-{tag}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&path);
            fs::create_dir_all(&path).expect("create test dir");
            Self(path)
        }

        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for TestDir {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn preview_thumbs_persist_across_reopen_and_self_heal() {
        let dir = TestDir::new("persist");
        let jpeg = vec![0xFF, 0xD8, 0xFF, 0xE0, 1, 2, 3, 4];

        {
            let cache = MusicCache::open(dir.path(), None).expect("open");
            assert_eq!(
                cache
                    .load_preview_thumb("artist:daftpunk", 96)
                    .expect("load"),
                None
            );
            cache
                .store_preview_thumb("artist:daftpunk", 96, &jpeg)
                .expect("store");
            assert_eq!(
                cache
                    .load_preview_thumb("artist:daftpunk", 96)
                    .expect("load"),
                Some(jpeg.clone())
            );
            assert_eq!(
                cache
                    .load_preview_thumb("artist:daftpunk", 512)
                    .expect("load"),
                None
            );
        }

        // Reopen simulates a bot restart.
        let cache = MusicCache::open(dir.path(), None).expect("reopen");
        assert_eq!(
            cache
                .load_preview_thumb("artist:daftpunk", 96)
                .expect("load"),
            Some(jpeg)
        );

        // Removing the file externally self-heals the DB row.
        let file = dir
            .path()
            .join(PREVIEWS_DIR_NAME)
            .join(preview_file_name("artist:daftpunk", 96));
        assert!(file.is_file());
        fs::remove_file(file).expect("remove");
        assert_eq!(
            cache
                .load_preview_thumb("artist:daftpunk", 96)
                .expect("load"),
            None
        );
    }

    #[test]
    fn delete_preview_thumbs_removes_all_sizes_for_key() {
        let dir = TestDir::new("delete");
        let cache = MusicCache::open(dir.path(), None).expect("open");

        cache
            .store_preview_thumb("artist:foo", 96, &[1u8; 8])
            .expect("store 96");
        cache
            .store_preview_thumb("artist:foo", 512, &[2u8; 8])
            .expect("store 512");
        cache
            .store_preview_thumb("artist:bar", 96, &[3u8; 8])
            .expect("store bar");

        cache
            .delete_preview_thumbs("artist:foo")
            .expect("delete foo");

        assert_eq!(
            cache.load_preview_thumb("artist:foo", 96).expect("load"),
            None
        );
        assert_eq!(
            cache.load_preview_thumb("artist:foo", 512).expect("load"),
            None
        );
        assert_eq!(
            cache.load_preview_thumb("artist:bar", 96).expect("load"),
            Some(vec![3u8; 8])
        );
    }
}
