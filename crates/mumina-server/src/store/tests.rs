use super::*;
use mumina_crypto::MEDIA_CHUNK_PLAINTEXT_LEN;
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

#[test]
fn blob_cleanup_respects_shared_and_legacy_references() {
    let mut conn = Connection::open_in_memory().expect("open");
    let tx = conn.transaction().expect("transaction");
    tx.execute_batch(
            "CREATE TABLE attachments (media_id TEXT PRIMARY KEY, blob_id TEXT);
             CREATE INDEX idx_attachments_blob_id ON attachments (blob_id);
             CREATE TABLE media_blobs (blob_id TEXT PRIMARY KEY);
             INSERT INTO attachments VALUES ('legacy', NULL), ('alias', 'shared'), ('other', 'shared');
             INSERT INTO media_blobs VALUES ('legacy'), ('shared'), ('alias');",
        ).expect("fixture");
    assert!(!blobs::cleanup_blob_if_unreferenced(&tx, "legacy").expect("legacy"));
    assert!(blobs::cleanup_blob_if_unreferenced(&tx, "alias").expect("alias"));
    tx.execute("DELETE FROM attachments WHERE media_id = 'alias'", [])
        .expect("unlink");
    assert!(!blobs::cleanup_blob_if_unreferenced(&tx, "shared").expect("shared"));
    tx.execute("DELETE FROM attachments WHERE media_id = 'other'", [])
        .expect("unlink last");
    assert!(blobs::cleanup_blob_if_unreferenced(&tx, "shared").expect("unused"));
}

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-store-{tag}-{}", std::process::id()))
}

#[tokio::test]
async fn message_crud_pagination_and_encryption_at_rest() {
    let dir = temp_dir("msg-crud");
    let _ = fs::remove_dir_all(&dir);

    let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open store");
    let alice = [0x11u8; 32];
    let bob = [0x22u8; 32];

    let m1 = store
        .insert_message(1, alice, "Alice".into(), "secret-alpha".into(), None)
        .await
        .expect("insert m1");
    let m2 = store
        .insert_message(1, bob, "Bob".into(), "secret-beta".into(), None)
        .await
        .expect("insert m2");
    let m3 = store
        .insert_message(1, alice, "Alice".into(), "secret-gamma".into(), None)
        .await
        .expect("insert m3");

    // Verify SQLite does not store plaintext message bodies.
    {
        let conn = Connection::open(dir.join("mumina.db")).expect("raw sqlite");
        let ct: Vec<u8> = conn
            .query_row(
                "SELECT body_ciphertext FROM messages WHERE id = ?1",
                params![m1.id],
                |r| r.get(0),
            )
            .expect("raw row");
        assert!(
            !ct.windows(b"secret-alpha".len())
                .any(|w| w == b"secret-alpha")
        );
    }

    // Bob cannot edit Alice's message.
    assert!(
        store
            .edit_message(m1.id, bob, "hijacked".into())
            .await
            .is_err()
    );

    let edited = store
        .edit_message(m1.id, alice, "secret-alpha-edited".into())
        .await
        .expect("edit m1");
    assert!(edited.edited_at_unix_ms.is_some());
    assert_eq!(edited.body, "secret-alpha-edited");

    let (page1, has_more1) = store.fetch_history(1, None, 2).await.expect("page1");
    assert!(has_more1);
    assert_eq!(page1.len(), 2);
    assert_eq!(page1[0].id, m2.id);
    assert_eq!(page1[1].id, m3.id);

    let (page2, has_more2) = store
        .fetch_history(1, Some(page1[0].id), 2)
        .await
        .expect("page2");
    assert!(!has_more2);
    assert_eq!(page2.len(), 1);
    assert_eq!(page2[0].body, "secret-alpha-edited");

    let (ch, del_id, del_ts) = store
        .delete_message(m2.id, bob, false)
        .await
        .expect("delete");
    assert_eq!(ch, 1);
    assert_eq!(del_id, m2.id);
    assert!(del_ts > 0);

    let (all, _) = store.fetch_history(1, None, 10).await.expect("all");
    assert_eq!(all[1].body, "");
    assert!(all[1].deleted_at_unix_ms.is_some());

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn resume_and_dedup_publish_only_on_commit() {
    use mumina_protocol::{
        ChunkUploadAck, ChunkedUploadInit, ChunkedUploadInitResponse as Init, FilesFrame,
        MediaDetails, UploadOptions,
    };
    let dir = temp_dir("library-resume");
    let _ = fs::remove_dir_all(&dir);
    let store = ServerStore::open(&dir, 1 << 20, 1 << 20).unwrap();
    let user = [37; 32];
    let bytes = vec![42u8; 65536];
    let req = ChunkedUploadInit {
        options: UploadOptions {
            library: true,
            details: MediaDetails {
                modified_ms: Some(42),
                dimensions: Some((512, 256)),
                duration_ms: Some(1300),
            },
        },
        channel_id: 1,
        filename: "example.mp4".into(),
        mime_type: "video/mp4".into(),
        byte_len: 131072,
        content_sha256: Sha256::digest(bytes.repeat(2)).into(),
        chunk_size: 65536,
        resume_upload_id: None,
    };
    let mut changes = store.subscribe_library();
    let Init::Ready { upload_id, .. } = store.init_chunked_upload(user, req.clone()).await.unwrap()
    else {
        panic!("new")
    };
    let hash = Sha256::digest(&bytes).into();
    store
        .append_upload_chunk(upload_id.clone(), 0, hash, bytes.clone())
        .await
        .unwrap();
    store.release_chunked_upload(upload_id.clone(), false).await;
    assert!(changes.try_recv().is_err());
    let Init::Ready {
        upload_id: resumed,
        next_offset,
        ..
    } = store.init_chunked_upload(user, req.clone()).await.unwrap()
    else {
        panic!("resume")
    };
    assert_eq!(resumed, upload_id);
    assert_eq!(next_offset, 65536);
    let ChunkUploadAck::Complete(meta) = store
        .append_upload_chunk(resumed, next_offset, hash, bytes)
        .await
        .unwrap()
    else {
        panic!("complete")
    };
    let Init::Deduplicated(copy) = store.init_chunked_upload(user, req.clone()).await.unwrap()
    else {
        panic!("dedup")
    };
    assert_ne!(meta.media_id, copy.media_id);
    let FilesFrame::Upsert(first) = changes.try_recv().unwrap() else {
        panic!("missing first upsert")
    };
    assert!(first.in_library);
    assert_eq!(first.meta, meta);
    assert_eq!(first.meta.details, req.options.details);

    // The deduplicated re-upload replaces the earlier duplicate in the file browser so
    // identical content is never shown twice.
    let mut second_upsert = None;
    let mut removed_first = false;
    while let Ok(frame) = changes.try_recv() {
        match frame {
            FilesFrame::Removed { media_id } if media_id == meta.media_id => {
                removed_first = true;
            }
            FilesFrame::Upsert(file) => second_upsert = Some(file),
            _ => {}
        }
    }
    let second = second_upsert.expect("missing second upsert");
    assert!(second.in_library);
    assert_eq!(second.meta.details, req.options.details);
    assert!(removed_first || second.meta.media_id == meta.media_id);
    let listed: Vec<_> = store
        .list_shared_files()
        .await
        .unwrap()
        .into_iter()
        .flatten()
        .collect();
    assert_eq!(listed.len(), 1);
    let _ = fs::remove_dir_all(&dir);
}
#[tokio::test]
async fn media_streaming_encryption_tamper_detection_and_quota() {
    let dir = temp_dir("media");
    let _ = fs::remove_dir_all(&dir);

    let max_upload = 256 * 1024;
    let max_total = 250 * 1024;
    let store = ServerStore::open(&dir, max_upload, max_total).expect("open store");
    let alice = [0x33u8; 32];

    // Build >2 chunks (150 KiB) of recognizable repeating ASCII payload.
    let payload: Vec<u8> = b"MUMINA_SECRET_MEDIA_PATTERN_"
        .iter()
        .copied()
        .cycle()
        .take(150 * 1024)
        .collect();
    let expected_sha: [u8; 32] = Sha256::digest(&payload).into();

    store
        .check_media_quota(payload.len() as u64)
        .await
        .expect("quota ok");

    let (tx, rx) = mpsc::channel(4);
    let payload_clone = payload.clone();
    tokio::spawn(async move {
        for chunk in payload_clone.chunks(MEDIA_CHUNK_PLAINTEXT_LEN) {
            let _ = tx.send(chunk.to_vec()).await;
        }
    });

    let meta = store
        .store_media_stream(
            1,
            alice,
            "../../etc/passwd\\..\\evil.png".into(),
            "IMAGE/PNG; charset=utf-8".into(),
            payload.len() as u64,
            expected_sha,
            rx,
        )
        .await
        .expect("store media");

    assert!(is_valid_media_id(&meta.media_id));
    assert_eq!(meta.filename, "evil.png");
    assert_eq!(meta.mime_type, "image/png");
    assert_eq!(meta.byte_len, payload.len() as u64);

    // Verify disk blob does not leak plaintext.
    let enc_path = dir.join("media").join(format!("{}.enc", meta.media_id));
    let disk_bytes = fs::read(&enc_path).expect("read enc blob");
    assert!(
        !disk_bytes
            .windows(b"MUMINA_SECRET_MEDIA_PATTERN_".len())
            .any(|w| w == b"MUMINA_SECRET_MEDIA_PATTERN_")
    );

    // Download and verify byte-exact round trip.
    let (dl_meta, dl_sha, mut dl_rx) = store
        .open_media_download(meta.media_id.clone())
        .await
        .expect("open download");
    assert_eq!(dl_meta, meta);
    assert_eq!(dl_sha, expected_sha);

    let mut recovered = Vec::new();
    while let Some(res) = dl_rx.recv().await {
        recovered.extend_from_slice(&res.expect("chunk ok"));
    }
    assert_eq!(recovered, payload);

    // Second upload of same size exceeds 300 KiB total quota.
    assert!(store.check_media_quota(payload.len() as u64).await.is_err());

    // Tampering with encrypted blob on disk must fail AEAD authentication.
    let mut tampered = disk_bytes;
    tampered[10] ^= 0xff;
    fs::write(&enc_path, tampered).expect("write tampered");

    let (_, _, mut bad_rx) = store
        .open_media_download(meta.media_id)
        .await
        .expect("open tampered");
    let first_chunk = bad_rx.recv().await.expect("first chunk result");
    assert!(first_chunk.is_err());

    let _ = fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn channel_crud_and_persistence() {
    let dir = temp_dir("channels");
    let _ = fs::remove_dir_all(&dir);
    let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open store");

    let initial = store.load_channels_sync().expect("load initial");
    assert_eq!(initial.len(), 2);
    assert_eq!(initial[0].name, "Lobby");
    assert!(initial[0].is_default);

    // Reject empty name
    assert!(
        store
            .create_channel("   ".into(), "desc".into())
            .await
            .is_err()
    );

    let created = store
        .create_channel("Gaming".into(), "Squad room".into())
        .await
        .expect("create channel");
    assert_eq!(created.name, "Gaming");
    assert_eq!(created.description, "Squad room");
    assert!(!created.is_default);

    let updated = store
        .update_channel(created.id, "Co-op".into(), "Updated".into())
        .await
        .expect("update channel");
    assert_eq!(updated.name, "Co-op");
    assert_eq!(updated.description, "Updated");

    // Default channel cannot be deleted
    assert!(store.delete_channel(initial[0].id).await.is_err());

    // Reopen store to verify persistence
    drop(store);
    let reopened = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("reopen store");
    let after_reopen = reopened.load_channels_sync().expect("load after reopen");
    assert!(
        after_reopen
            .iter()
            .any(|c| c.id == created.id && c.name == "Co-op")
    );

    let deleted_id = reopened
        .delete_channel(created.id)
        .await
        .expect("delete channel");
    assert_eq!(deleted_id, created.id);
    let final_list = reopened.load_channels_sync().expect("load final");
    assert!(!final_list.iter().any(|c| c.id == created.id));

    let _ = fs::remove_dir_all(&dir);
}
