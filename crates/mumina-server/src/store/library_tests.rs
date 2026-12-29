use std::path::PathBuf;

use mumina_crypto::MEDIA_CHUNK_PLAINTEXT_LEN;
use mumina_protocol::Role;
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use super::*;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-library-{tag}-{}", std::process::id()))
}

async fn upload(store: &ServerStore, channel: u16, owner: PublicKeyBytes, name: &str) -> String {
    let payload = format!("contents of {name}").into_bytes();
    let sha: [u8; 32] = Sha256::digest(&payload).into();
    let (tx, rx) = mpsc::channel(4);
    let data = payload.clone();
    tokio::spawn(async move {
        for chunk in data.chunks(MEDIA_CHUNK_PLAINTEXT_LEN) {
            let _ = tx.send(chunk.to_vec()).await;
        }
    });
    store
        .store_media_stream(
            channel,
            owner,
            name.into(),
            "text/plain".into(),
            payload.len() as u64,
            sha,
            rx,
        )
        .await
        .expect("upload")
        .media_id
}

async fn listed(store: &ServerStore) -> Vec<SharedFileDto> {
    store
        .list_shared_files()
        .await
        .expect("list")
        .into_iter()
        .flatten()
        .collect()
}

#[tokio::test]
async fn library_add_rename_remove_and_permissions() {
    let dir = temp_dir("crud");
    let _ = std::fs::remove_dir_all(&dir);
    let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
    let alice = [0x11u8; 32];
    let bob = [0x22u8; 32];
    store.add_test_account(alice, "Alice", Role::Member).await;
    let mut feed = store.subscribe_library();

    // An upload that is neither published nor posted is not listed.
    let id = upload(&store, 1, alice, "notes.txt").await;
    assert!(listed(&store).await.is_empty());

    // Only the uploader (or an admin) may publish it.
    assert!(store.add_to_library(id.clone(), bob, false).await.is_err());
    let file = store
        .add_to_library(id.clone(), alice, false)
        .await
        .expect("publish");
    assert!(file.in_library);
    assert_eq!(file.message_id, None);
    assert_eq!(file.uploader_nickname, "Alice");
    assert_eq!(file.meta.filename, "notes.txt");
    assert!(matches!(feed.recv().await, Ok(FilesFrame::Upsert(f)) if f.meta.media_id == id));
    assert_eq!(listed(&store).await.len(), 1);

    // Rename: uploader or admin, sanitized, empty names refused.
    assert!(
        store
            .rename_shared_file(id.clone(), bob, false, "x.txt".into())
            .await
            .is_err()
    );
    assert!(
        store
            .rename_shared_file(id.clone(), alice, false, "  ..  ".into())
            .await
            .is_err()
    );
    let renamed = store
        .rename_shared_file(id.clone(), bob, true, "../Plans/final.txt".into())
        .await
        .expect("admin rename");
    assert_eq!(renamed.meta.filename, "final.txt");
    assert_eq!(renamed.meta.mime_type, "text/plain");
    assert!(
        matches!(feed.recv().await, Ok(FilesFrame::Upsert(f)) if f.meta.filename == "final.txt")
    );

    // Removing an unposted library file deletes it and its blob.
    assert!(
        store
            .remove_from_library(id.clone(), bob, false)
            .await
            .is_err()
    );
    let blob = dir.join("media").join(format!("{id}.enc"));
    assert!(blob.exists());
    assert_eq!(
        store
            .remove_from_library(id.clone(), alice, false)
            .await
            .expect("remove"),
        LibraryRemoval::Deleted
    );
    assert!(!blob.exists());
    assert!(matches!(feed.recv().await, Ok(FilesFrame::Removed { media_id }) if media_id == id));
    assert!(listed(&store).await.is_empty());
    assert!(store.attachment_meta(id).await.is_err());

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn chat_attachments_are_listed_while_their_message_lives() {
    let dir = temp_dir("chat");
    let _ = std::fs::remove_dir_all(&dir);
    let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
    let alice = [0x11u8; 32];
    let bot = [0x33u8; 32];
    store.add_test_account(bot, "Music", Role::Bot).await;

    let thumb = upload(&store, 2, bot, "cover.jpg").await;
    let first = store
        .insert_message(
            2,
            bot,
            "Music".into(),
            "Playing".into(),
            Some(thumb.clone()),
        )
        .await
        .expect("post");
    let second = store
        .insert_message(2, bot, "Music".into(), "Again".into(), Some(thumb.clone()))
        .await
        .expect("repost");
    let files = listed(&store).await;
    assert_eq!(
        files.len(),
        1,
        "one entry per file, however often it was posted"
    );
    assert_eq!(files[0].message_id, Some(second.id));
    assert!(files[0].uploader_is_bot);
    assert!(!files[0].in_library);

    // A chat-only file cannot be renamed or removed through the library.
    assert!(
        store
            .rename_shared_file(thumb.clone(), bot, false, "x.jpg".into())
            .await
            .is_err()
    );
    assert!(
        store
            .remove_from_library(thumb.clone(), bot, false)
            .await
            .is_err()
    );

    store
        .delete_message(second.id, bot, false)
        .await
        .expect("delete");
    assert_eq!(listed(&store).await[0].message_id, Some(first.id));
    store
        .delete_message(first.id, bot, false)
        .await
        .expect("delete");
    assert!(listed(&store).await.is_empty());
    // The blob stays: bots reuse uploaded media ids.
    assert!(store.attachment_meta(thumb).await.is_ok());

    // A published file that is also posted stays in chat when it leaves the library.
    let doc = upload(&store, 1, alice, "doc.pdf").await;
    store
        .add_to_library(doc.clone(), alice, false)
        .await
        .expect("publish");
    let post = store
        .insert_message(1, alice, "Alice".into(), String::new(), Some(doc.clone()))
        .await
        .expect("post");
    assert_eq!(
        store
            .remove_from_library(doc.clone(), alice, false)
            .await
            .expect("remove"),
        LibraryRemoval::KeptInChat
    );
    let files = listed(&store).await;
    assert_eq!(files.len(), 1);
    assert!(!files[0].in_library);
    assert_eq!(files[0].message_id, Some(post.id));

    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn files_of_deleted_channels_are_hidden_and_the_schema_migrates_once() {
    let dir = temp_dir("channels");
    let _ = std::fs::remove_dir_all(&dir);
    let alice = [0x11u8; 32];
    {
        let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
        let channel = store
            .create_channel("Temp".into(), String::new())
            .await
            .expect("channel");
        let id = upload(&store, channel.id, alice, "a.txt").await;
        store
            .add_to_library(id, alice, false)
            .await
            .expect("publish");
        assert_eq!(listed(&store).await.len(), 1);
        let mut feed = store.subscribe_library();
        store.delete_channel(channel.id).await.expect("delete");
        assert!(matches!(feed.recv().await, Ok(FilesFrame::Resync)));
        assert!(listed(&store).await.is_empty());
    }
    // Reopening runs the migration again without failing.
    let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("reopen");
    assert!(listed(&store).await.is_empty());
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn listings_are_paged() {
    let dir = temp_dir("pages");
    let _ = std::fs::remove_dir_all(&dir);
    let store = ServerStore::open(&dir, 1024 * 1024, 100 * 1024 * 1024).expect("open");
    let alice = [0x11u8; 32];
    for i in 0..(FILES_LIST_PAGE + 3) {
        let id = upload(&store, 1, alice, &format!("f{i}.txt")).await;
        store
            .add_to_library(id, alice, false)
            .await
            .expect("publish");
    }
    let pages = store.list_shared_files().await.expect("list");
    assert_eq!(pages.len(), 2);
    assert_eq!(pages[0].len(), FILES_LIST_PAGE);
    assert_eq!(pages[1].len(), 3);
    let _ = std::fs::remove_dir_all(&dir);
}

#[tokio::test]
async fn duplicate_uploads_with_same_content_are_listed_once() {
    let dir = temp_dir("dedup");
    let _ = std::fs::remove_dir_all(&dir);
    let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
    let alice = [0x11u8; 32];
    let bob = [0x22u8; 32];

    // Upload the exact same bytes twice (two distinct media_ids, same content_sha256).
    let id1 = upload(&store, 1, alice, "same.txt").await;
    let id2 = upload(&store, 1, bob, "same.txt").await;
    assert_ne!(id1, id2);

    let m1 = store
        .insert_message(1, alice, "Alice".into(), "first".into(), Some(id1.clone()))
        .await
        .expect("post 1");
    assert_eq!(listed(&store).await.len(), 1);

    let mut feed = store.subscribe_library();
    let m2 = store
        .insert_message(1, bob, "Bob".into(), "second".into(), Some(id2.clone()))
        .await
        .expect("post 2");
    let files = listed(&store).await;
    assert_eq!(files.len(), 1, "identical uploads should not duplicate");

    // Drain feed events and verify no duplicate remains.
    let mut seen_upsert = false;
    while let Ok(frame) = feed.try_recv() {
        if matches!(frame, FilesFrame::Upsert(_)) {
            seen_upsert = true;
        }
    }
    assert!(seen_upsert);

    // Publishing id1 to the library makes id1 the canonical representative.
    store
        .add_to_library(id1.clone(), alice, false)
        .await
        .expect("publish id1");
    let files = listed(&store).await;
    assert_eq!(files.len(), 1);
    assert_eq!(files[0].meta.media_id, id1);
    assert!(files[0].in_library);

    // Deleting both chat messages and removing id1 leaves the listing empty.
    store
        .delete_message(m1.id, alice, false)
        .await
        .expect("del m1");
    store
        .delete_message(m2.id, bob, false)
        .await
        .expect("del m2");
    assert_eq!(listed(&store).await.len(), 1);
    store
        .remove_from_library(id1, alice, false)
        .await
        .expect("remove id1");
    assert!(listed(&store).await.is_empty());

    let _ = std::fs::remove_dir_all(&dir);
}
