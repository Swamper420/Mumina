//! Usage per hour, storage by person and type, and the log of who changed what.

use std::collections::{HashMap, HashSet};

use mumina_protocol::{ChangeEntry, DayUsage, MAX_CHANGES_PAGE, Statistics, StorageShare};
use rusqlite::{Connection, OpenFlags, params};

use super::{BUSY_TIMEOUT, ServerStore, ServerStoreInner, media_io, unix_now_ms};
use crate::config::ServerError;

const HOUR_MS: i64 = 60 * 60 * 1000;
const DAY_MS: i64 = 24 * HOUR_MS;
const KEEP_USAGE_DAYS: i64 = 400;
const KEEP_CHANGES: i64 = 5_000;
const MAX_DAYS: u16 = 365;

/// What happened since the last time it was saved.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct HourUsage {
    pub(crate) bytes_in: u64,
    pub(crate) bytes_out: u64,
    pub(crate) voice_secs: u64,
    pub(crate) peak_people: u32,
}

pub(super) fn create_tables(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS server_usage (
             hour INTEGER PRIMARY KEY,
             bytes_in INTEGER NOT NULL,
             bytes_out INTEGER NOT NULL,
             voice_secs INTEGER NOT NULL,
             peak_people INTEGER NOT NULL
         );
         CREATE TABLE IF NOT EXISTS server_changes (
             id INTEGER PRIMARY KEY AUTOINCREMENT,
             at_ms INTEGER NOT NULL,
             who TEXT NOT NULL,
             what TEXT NOT NULL
         );",
    )
}

fn signed(n: u64) -> i64 {
    i64::try_from(n).unwrap_or(i64::MAX)
}

fn unsigned(n: i64) -> u64 {
    u64::try_from(n).unwrap_or(0)
}

fn save_usage(conn: &Connection, usage: &HourUsage, now_ms: i64) -> rusqlite::Result<()> {
    let hour = now_ms / HOUR_MS;
    conn.execute(
        "INSERT INTO server_usage VALUES (?1, ?2, ?3, ?4, ?5)
         ON CONFLICT(hour) DO UPDATE SET
             bytes_in = bytes_in + excluded.bytes_in,
             bytes_out = bytes_out + excluded.bytes_out,
             voice_secs = voice_secs + excluded.voice_secs,
             peak_people = MAX(peak_people, excluded.peak_people)",
        params![
            hour,
            signed(usage.bytes_in),
            signed(usage.bytes_out),
            signed(usage.voice_secs),
            usage.peak_people
        ],
    )?;
    conn.execute(
        "DELETE FROM server_usage WHERE hour < ?1",
        [hour - KEEP_USAGE_DAYS * 24],
    )?;
    Ok(())
}

/// Days begin at midnight `offset_ms` from UTC.
fn days(
    conn: &Connection,
    count: u16,
    offset_ms: i64,
    now_ms: i64,
) -> rusqlite::Result<Vec<DayUsage>> {
    let count = i64::from(count.clamp(1, MAX_DAYS));
    let first = (now_ms + offset_ms).div_euclid(DAY_MS) - count + 1;
    let begin = first * DAY_MS - offset_ms;
    let mut out: Vec<DayUsage> = (0..count)
        .map(|day| DayUsage {
            start_ms: unsigned(begin + day * DAY_MS),
            ..DayUsage::default()
        })
        .collect();
    let day_of = |at_ms: i64| usize::try_from((at_ms - begin).div_euclid(DAY_MS)).ok();

    let mut stmt = conn.prepare(
        "SELECT hour, bytes_in, bytes_out, voice_secs, peak_people FROM server_usage
         WHERE hour >= ?1",
    )?;
    let mut rows = stmt.query([begin.div_euclid(HOUR_MS)])?;
    let mut voice_secs = vec![0u64; out.len()];
    while let Some(row) = rows.next()? {
        let Some(i) = day_of(row.get::<_, i64>(0)? * HOUR_MS).filter(|i| *i < out.len()) else {
            continue;
        };
        out[i].bytes_in += unsigned(row.get(1)?);
        out[i].bytes_out += unsigned(row.get(2)?);
        voice_secs[i] += unsigned(row.get(3)?);
        out[i].peak_people = out[i].peak_people.max(row.get(4)?);
    }
    for (day, secs) in out.iter_mut().zip(voice_secs) {
        day.voice_minutes = u32::try_from(secs / 60).unwrap_or(u32::MAX);
    }

    let mut stmt = conn.prepare(
        "SELECT (created_at_ms - ?1) / ?2, COUNT(*) FROM messages
         WHERE created_at_ms >= ?1 GROUP BY 1",
    )?;
    let mut rows = stmt.query([begin, DAY_MS])?;
    while let Some(row) = rows.next()? {
        let day = usize::try_from(row.get::<_, i64>(0)?).ok();
        if let Some(day) = day.and_then(|i| out.get_mut(i)) {
            day.messages = row.get(1)?;
        }
    }
    Ok(out)
}

fn kind_of(mime: &str) -> &'static str {
    match mime.split('/').next().unwrap_or_default() {
        "image" => "Pictures",
        "video" => "Videos",
        "audio" => "Sound",
        "text" => "Text",
        _ => "Other files",
    }
}

/// Bytes by uploader and by type. Content that several uploads share is on the disk once: it
/// counts once for each person who uploaded it, and once in its type.
fn storage(
    inner: &ServerStoreInner,
    conn: &Connection,
) -> Result<(Vec<StorageShare>, Vec<StorageShare>), ServerError> {
    let mut stmt = conn.prepare(
        "SELECT a.media_id, a.uploader_pubkey, COALESCE(a.blob_id, a.media_id), a.byte_len,
                a.meta_nonce, a.meta_ciphertext, acc.display_name
         FROM attachments a LEFT JOIN accounts acc ON acc.account_id = a.uploader_pubkey",
    )?;
    let mut rows = stmt.query([])?;
    let mut people: HashMap<Vec<u8>, StorageShare> = HashMap::new();
    let mut kinds: HashMap<&'static str, StorageShare> = HashMap::new();
    let (mut seen_by, mut seen) = (HashSet::new(), HashSet::new());
    while let Some(row) = rows.next()? {
        let media_id: String = row.get(0)?;
        let uploader: Vec<u8> = row.get(1)?;
        let blob: String = row.get(2)?;
        let byte_len: i64 = row.get(3)?;
        if seen_by.insert((uploader.clone(), blob.clone())) {
            let name: Option<String> = row.get(6)?;
            let share = people.entry(uploader).or_insert_with(|| StorageShare {
                name: name.unwrap_or_else(|| "Unknown".into()),
                bytes: 0,
                files: 0,
            });
            share.bytes += unsigned(byte_len);
            share.files += 1;
        }
        if !seen.insert(blob) {
            continue;
        }
        let (nonce, ciphertext): (Vec<u8>, Vec<u8>) = (row.get(4)?, row.get(5)?);
        let meta = media_io::decode_attachment_meta(
            &inner.storage_key,
            &media_id,
            byte_len,
            &nonce,
            &ciphertext,
        );
        // One damaged entry must not hide the rest.
        let kind = meta.map_or("Other files", |m| kind_of(&m.mime_type));
        let share = kinds.entry(kind).or_insert_with(|| StorageShare {
            name: kind.into(),
            bytes: 0,
            files: 0,
        });
        share.bytes += unsigned(byte_len);
        share.files += 1;
    }
    let sorted = |shares: Vec<StorageShare>| {
        let mut shares = shares;
        shares.sort_by(|a, b| b.bytes.cmp(&a.bytes).then_with(|| a.name.cmp(&b.name)));
        shares
    };
    Ok((
        sorted(people.into_values().collect()),
        sorted(kinds.into_values().collect()),
    ))
}

impl ServerStoreInner {
    /// A connection of its own for long reads, which would hold up the chat on the shared one.
    pub(super) fn reader(&self) -> Result<Connection, ServerError> {
        let path = self.media_dir.with_file_name("mumina.db");
        let conn = Connection::open_with_flags(path, OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        Ok(conn)
    }
}

impl ServerStore {
    pub(crate) async fn save_usage(&self, usage: HourUsage) -> Result<(), ServerError> {
        self.accounts_db(move |conn, now| Ok(save_usage(conn, &usage, now)?))
            .await
    }

    pub(crate) async fn statistics(
        &self,
        count: u16,
        utc_offset_mins: i32,
    ) -> Result<Statistics, ServerError> {
        // The furthest time zone is 14 hours from UTC.
        let offset_ms = i64::from(utc_offset_mins.clamp(-14 * 60, 14 * 60)) * 60_000;
        self.blocking(move |inner| {
            let conn = inner.reader()?;
            let days = days(&conn, count, offset_ms, unix_now_ms())?;
            let (storage_by_person, storage_by_type) = storage(inner, &conn)?;
            Ok(Statistics {
                days,
                storage_by_person,
                storage_by_type,
            })
        })
        .await
    }

    /// Bytes of the database file and of the uploaded files.
    pub(crate) async fn sizes(&self) -> Result<(u64, u64), ServerError> {
        self.blocking(|inner| {
            let path = inner.media_dir.with_file_name("mumina.db");
            let database = std::fs::metadata(path)?.len();
            let conn = inner.reader()?;
            Ok((database, super::blobs::total_unique_storage_bytes(&conn)?))
        })
        .await
    }

    /// Note that `who` did `what`.
    pub(crate) async fn log_change(&self, who: String, what: Vec<String>) {
        let logged = self
            .accounts_db(move |conn, now| {
                for what in what {
                    conn.execute(
                        "INSERT INTO server_changes (at_ms, who, what) VALUES (?1, ?2, ?3)",
                        params![now, who, what],
                    )?;
                }
                conn.execute(
                    "DELETE FROM server_changes
                     WHERE id <= (SELECT MAX(id) FROM server_changes) - ?1",
                    [KEEP_CHANGES],
                )?;
                Ok::<_, ServerError>(())
            })
            .await;
        if let Err(error) = logged {
            tracing::warn!(%error, "could not write the change log");
        }
    }

    /// Newest first.
    pub(crate) async fn changes(
        &self,
        before: Option<i64>,
    ) -> Result<Vec<ChangeEntry>, ServerError> {
        self.accounts_db(move |conn, _| {
            let mut stmt = conn.prepare_cached(
                "SELECT id, at_ms, who, what FROM server_changes WHERE id < ?1
                 ORDER BY id DESC LIMIT ?2",
            )?;
            let limit = i64::try_from(MAX_CHANGES_PAGE).unwrap_or(i64::MAX);
            let rows = stmt.query_map([before.unwrap_or(i64::MAX), limit], |r| {
                Ok(ChangeEntry {
                    id: r.get(0)?,
                    at_ms: unsigned(r.get(1)?),
                    who: r.get(2)?,
                    what: r.get(3)?,
                })
            })?;
            Ok(rows.collect::<Result<_, _>>()?)
        })
        .await
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hours_become_days_of_the_right_time_zone() {
        let conn = Connection::open_in_memory().unwrap();
        create_tables(&conn).unwrap();
        conn.execute_batch("CREATE TABLE messages (created_at_ms INTEGER NOT NULL);")
            .unwrap();
        let midnight = 20_000 * DAY_MS;
        let add = |at_ms: i64, voice_secs, peak_people| {
            let usage = HourUsage {
                bytes_in: 1,
                bytes_out: 10,
                voice_secs,
                peak_people,
            };
            save_usage(&conn, &usage, at_ms).unwrap();
            conn.execute("INSERT INTO messages VALUES (?1)", [at_ms])
                .unwrap();
        };
        add(midnight - HOUR_MS, 60, 5);
        add(midnight + HOUR_MS, 90, 2);
        add(midnight + HOUR_MS + 5, 90, 3);

        let utc = days(&conn, 2, 0, midnight + 2 * HOUR_MS).unwrap();
        let seen: Vec<_> = utc
            .iter()
            .map(|d| (d.bytes_out, d.messages, d.voice_minutes, d.peak_people))
            .collect();
        assert_eq!(seen, [(10, 1, 1, 5), (20, 2, 3, 3)]);
        assert_eq!(utc[1].start_ms, midnight as u64);

        // Two hours further east, 23:00 is the next day already.
        let east = days(&conn, 2, 2 * HOUR_MS, midnight + 2 * HOUR_MS).unwrap();
        assert_eq!(east[1].bytes_out, 30);
        assert_eq!(
            east[0],
            DayUsage {
                start_ms: (midnight - DAY_MS - 2 * HOUR_MS) as u64,
                ..DayUsage::default()
            }
        );
        assert_eq!(days(&conn, 0, 0, midnight).unwrap().len(), 1);
    }

    #[tokio::test]
    async fn the_change_log_is_newest_first_and_pages() {
        let dir = std::env::temp_dir().join(format!("mumina-changes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1024, 1024).unwrap();
        store
            .log_change("Ann".into(), vec!["one".into(), "two".into()])
            .await;
        let all = store.changes(None).await.unwrap();
        let texts: Vec<_> = all.iter().map(|c| c.what.as_str()).collect();
        assert_eq!(texts, ["two", "one"]);
        assert_eq!(all[0].who, "Ann");
        assert_eq!(store.changes(Some(all[0].id)).await.unwrap().len(), 1);
        let _ = std::fs::remove_dir_all(dir);
    }
}
