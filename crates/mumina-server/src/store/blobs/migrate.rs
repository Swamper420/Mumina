//! Schema migration that moves per-attachment blobs into the deduplicated `media_blobs` table.

use std::fs;
use std::path::{Path, PathBuf};

use rusqlite::{Connection, OptionalExtension, params};

use crate::config::ServerError;

/// Idempotently add `media_blobs` and `attachments.blob_id`, backfilling and deduplicating any
/// pre-existing rows.
pub(in crate::store) fn migrate_blobs(
    conn: &mut Connection,
    media_dir: &Path,
) -> Result<(), ServerError> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS media_blobs (
             content_sha256 BLOB PRIMARY KEY,
             blob_id TEXT NOT NULL UNIQUE,
             byte_len INTEGER NOT NULL,
             file_nonce_prefix BLOB NOT NULL,
             dek_nonce BLOB NOT NULL,
             dek_ciphertext BLOB NOT NULL,
             created_at_ms INTEGER NOT NULL
         );",
    )?;

    if !has_column(conn, "attachments", "blob_id")? {
        conn.execute_batch("ALTER TABLE attachments ADD COLUMN blob_id TEXT;")?;
    }

    struct LegacyAttachmentRow {
        media_id: String,
        byte_len: i64,
        sha: Vec<u8>,
        prefix: Vec<u8>,
        dek_nonce: Vec<u8>,
        dek_ct: Vec<u8>,
        created_at_ms: i64,
    }

    let mut redundant_files: Vec<PathBuf> = Vec::new();
    {
        let tx = conn.transaction()?;
        let pending: Vec<LegacyAttachmentRow> = {
            let mut stmt = tx.prepare(
                "SELECT media_id, byte_len, content_sha256, file_nonce_prefix,
                        dek_nonce, dek_ciphertext, created_at_ms
                 FROM attachments
                 WHERE blob_id IS NULL
                 ORDER BY created_at_ms ASC, media_id ASC",
            )?;
            stmt.query_map([], |r| {
                Ok(LegacyAttachmentRow {
                    media_id: r.get(0)?,
                    byte_len: r.get(1)?,
                    sha: r.get(2)?,
                    prefix: r.get(3)?,
                    dek_nonce: r.get(4)?,
                    dek_ct: r.get(5)?,
                    created_at_ms: r.get(6)?,
                })
            })?
            .collect::<Result<Vec<_>, _>>()?
        };

        for row in pending {
            let LegacyAttachmentRow {
                media_id,
                byte_len,
                sha,
                prefix,
                dek_nonce,
                dek_ct,
                created_at_ms,
            } = row;
            let existing: Option<(String, i64)> = tx
                .query_row(
                    "SELECT blob_id, byte_len FROM media_blobs WHERE content_sha256 = ?1",
                    params![&sha],
                    |r| Ok((r.get(0)?, r.get(1)?)),
                )
                .optional()?;

            let chosen_blob_id = match existing {
                Some((existing_id, existing_len))
                    if existing_len == byte_len
                        && media_dir.join(format!("{existing_id}.enc")).exists() =>
                {
                    if existing_id != media_id {
                        redundant_files.push(media_dir.join(format!("{media_id}.enc")));
                    }
                    existing_id
                }
                _ => {
                    tx.execute(
                        "INSERT OR REPLACE INTO media_blobs (
                             content_sha256, blob_id, byte_len,
                             file_nonce_prefix, dek_nonce, dek_ciphertext, created_at_ms
                         ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                        params![
                            &sha,
                            &media_id,
                            byte_len,
                            &prefix,
                            &dek_nonce,
                            &dek_ct,
                            created_at_ms,
                        ],
                    )?;
                    media_id.clone()
                }
            };

            tx.execute(
                "UPDATE attachments SET blob_id = ?1 WHERE media_id = ?2",
                params![&chosen_blob_id, &media_id],
            )?;
        }
        tx.commit()?;
    }

    for path in redundant_files {
        let _ = fs::remove_file(path);
    }

    conn.execute_batch(
        "CREATE INDEX IF NOT EXISTS idx_attachments_blob_id ON attachments (blob_id);
         CREATE INDEX IF NOT EXISTS idx_attachments_sha256 ON attachments (content_sha256);",
    )?;
    Ok(())
}

fn has_column(conn: &Connection, table: &str, column: &str) -> Result<bool, ServerError> {
    let mut stmt = conn.prepare(&format!("PRAGMA table_info({table})"))?;
    let names = stmt.query_map([], |row| row.get::<_, String>(1))?;
    for name in names {
        if name? == column {
            return Ok(true);
        }
    }
    Ok(false)
}
