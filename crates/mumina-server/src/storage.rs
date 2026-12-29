//! Read-only storage inspection. Opening ServerStore here would clear active uploads.
use std::fs;
use std::io::ErrorKind;
use std::path::Path;

use mumina_server::{ServerConfig, ServerError};
use rusqlite::{Connection, OpenFlags};

#[derive(Debug, PartialEq)]
struct Usage {
    stored: u64,
    unlisted: u64,
    exclusive: u64,
    reserved: u64,
    staged: u64,
}

fn inspect(data: &Path) -> Result<Usage, ServerError> {
    let conn =
        Connection::open_with_flags(data.join("mumina.db"), OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    // A hidden alias may share a blob with a listed attachment. Count only
    // blobs without any visible reference towards the retained byte total.
    let mut usage = conn.query_row(
        "WITH links AS (
            SELECT COALESCE(a.blob_id,a.media_id) AS blob,
               c.id IS NOT NULL AND (a.library OR EXISTS (
                 SELECT 1 FROM message_attachments ma JOIN messages m ON m.id=ma.message_id
                 WHERE ma.attachment_id=a.media_id AND m.deleted_at_ms IS NULL
               )) AS visible
            FROM attachments a LEFT JOIN channels c ON c.id=a.channel_id
        ), by_blob AS (
            SELECT blob, MAX(visible) AS listed FROM links GROUP BY blob
        )
        SELECT COALESCE(SUM(b.byte_len),0),
               (SELECT COUNT(*) FROM links WHERE NOT visible),
               COALESCE(SUM(CASE WHEN l.listed=0 THEN b.byte_len ELSE 0 END),0)
        FROM media_blobs b LEFT JOIN by_blob l ON l.blob=b.blob_id",
        [],
        |r| {
            let count = |column: usize| {
                let value = r.get::<_, i64>(column)?;
                u64::try_from(value)
                    .map_err(|_| rusqlite::Error::IntegralValueOutOfRange(column, value))
            };
            Ok(Usage {
                stored: count(0)?,
                unlisted: count(1)?,
                exclusive: count(2)?,
                staged: 0,
                reserved: 0,
            })
        },
    )?;
    let staging = data.join("media").join(".uploads");
    let entries = match fs::read_dir(staging) {
        Ok(entries) => entries,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(usage),
        Err(e) => return Err(e.into()),
    };
    for entry in entries {
        let entry = entry?;
        let name = entry.file_name();
        let Some(stem) = name.to_str().and_then(|n| n.strip_suffix(".enc.part")) else {
            continue;
        };
        let stat = match entry.metadata() {
            Ok(meta) if meta.is_file() => meta,
            Ok(_) => continue,
            // A transfer can finish while this snapshot is being read.
            Err(e) if e.kind() == ErrorKind::NotFound => continue,
            Err(e) => return Err(e.into()),
        };
        usage.staged = usage.staged.saturating_add(stat.len());
        if let Some((_, len)) = stem.rsplit_once('.')
            && let Ok(bytes) = len.parse::<u64>()
        {
            usage.reserved = usage.reserved.saturating_add(bytes);
        }
    }
    Ok(usage)
}

pub(super) fn report(cfg: &ServerConfig) -> Result<(), ServerError> {
    let usage = inspect(&cfg.data_dir)?;
    let limit = cfg.max_media_storage_bytes;
    let available = limit
        .saturating_sub(usage.stored)
        .saturating_sub(usage.reserved);
    println!("Media quota             {limit} bytes");
    println!("Unique stored content   {} bytes", usage.stored);
    println!("Upload reservations     {} bytes", usage.reserved);
    println!("Available quota         {available} bytes");
    println!("Encrypted staging files {} bytes", usage.staged);
    #[cfg(target_os = "linux")]
    {
        let disk = rustix::fs::statvfs(cfg.data_dir.join("media")).map_err(std::io::Error::from)?;
        println!(
            "Filesystem available    {} bytes",
            disk.f_bavail.saturating_mul(disk.f_frsize)
        );
    }
    println!("Unlisted attachments    {}", usage.unlisted);
    println!("Unlisted-only content   {} bytes", usage.exclusive);
    println!("Unlisted files may still be used by bots or pending posts. No files were removed.");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::{ChunkUploadAck, ChunkedUploadInit, ChunkedUploadInitResponse as Init};
    use mumina_server::ServerStore;
    use sha2::{Digest, Sha256};

    #[tokio::test]
    async fn live_report_preserves_reservations_and_counts_hidden_aliases_once() {
        let dir = std::env::temp_dir().join(format!("mumina-storage-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 131072, 131072).unwrap();
        let payload = vec![1; 65536];
        let req = ChunkedUploadInit {
            options: Default::default(),
            channel_id: 1,
            filename: "sample.bin".into(),
            mime_type: "application/octet-stream".into(),
            byte_len: 131072,
            content_sha256: Sha256::digest(payload.repeat(2)).into(),
            chunk_size: 65536,
            resume_upload_id: None,
        };
        let user = [7; 32];
        let Init::Ready { upload_id, .. } =
            store.init_chunked_upload(user, req.clone()).await.unwrap()
        else {
            panic!()
        };
        let hash = Sha256::digest(&payload).into();
        store
            .append_upload_chunk(upload_id.clone(), 0, hash, payload.clone())
            .await
            .unwrap();
        assert_eq!(
            inspect(&dir).unwrap(),
            Usage {
                stored: 0,
                reserved: 131072,
                staged: 65552,
                exclusive: 0,
                unlisted: 0
            }
        );
        let ChunkUploadAck::Complete(meta) = store
            .append_upload_chunk(upload_id, 65536, hash, payload)
            .await
            .unwrap()
        else {
            panic!()
        };
        assert!(matches!(
            store.init_chunked_upload(user, req).await.unwrap(),
            Init::Deduplicated(_)
        ));
        assert_eq!(
            inspect(&dir).unwrap(),
            Usage {
                stored: 131072,
                reserved: 0,
                staged: 0,
                exclusive: 131072,
                unlisted: 2
            }
        );
        let msg = store
            .insert_message(
                1,
                user,
                "Alice".into(),
                "Example".into(),
                Some(meta.media_id),
            )
            .await
            .unwrap();
        let listed = inspect(&dir).unwrap();
        assert_eq!((listed.unlisted, listed.exclusive), (1, 0));
        store.delete_message(msg.id, user, false).await.unwrap();
        assert_eq!(inspect(&dir).unwrap().exclusive, 131072);
        let _ = fs::remove_dir_all(&dir);
    }
}
