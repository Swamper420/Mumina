use std::path::PathBuf;

use mumina_crypto::MEDIA_CHUNK_PLAINTEXT_LEN;
use mumina_protocol::{ChatPost, FilesFrame, Role, SharedFileDto};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use super::*;

const ALICE: PublicKeyBytes = [0x11; 32];
const BOB: PublicKeyBytes = [0x22; 32];
const BOT: PublicKeyBytes = [0x33; 32];

struct Bench {
    store: ServerStore,
    dir: PathBuf,
}

impl Bench {
    async fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mumina-posted-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1024 * 1024, 10 * 1024 * 1024).expect("open");
        store.add_test_account(ALICE, "Alice", Role::Member).await;
        store.add_test_account(BOB, "Bob", Role::Member).await;
        store.add_test_account(BOT, "Music", Role::Bot).await;
        Self { store, dir }
    }

    async fn upload(&self, owner: PublicKeyBytes, name: &str, data: &str) -> String {
        let payload = data.as_bytes().to_vec();
        let sha: [u8; 32] = Sha256::digest(&payload).into();
        let len = payload.len() as u64;
        let (tx, rx) = mpsc::channel(4);
        tokio::spawn(async move {
            for chunk in payload.chunks(MEDIA_CHUNK_PLAINTEXT_LEN) {
                let _ = tx.send(chunk.to_vec()).await;
            }
        });
        let (name, mime) = (name.to_string(), "image/png".to_string());
        let stored = self
            .store
            .store_media_stream(1, owner, name, mime, len, sha, rx);
        stored.await.expect("upload").media_id
    }

    async fn post(&self, from: PublicKeyBytes, body: &str, files: &[&str]) -> i64 {
        let post = ChatPost {
            client_id: mumina_crypto::random_bytes(),
            channel_id: 1,
            body: body.into(),
            attachment_ids: files.iter().map(ToString::to_string).collect(),
            reply_to: None,
            mentions: vec![],
        };
        let posted = self.store.commit_post(from, "Someone".into(), post, vec![]);
        posted.await.expect("post").0
    }

    async fn listed(&self) -> Vec<SharedFileDto> {
        let pages = self.store.list_shared_files().await.expect("list");
        pages.into_iter().flatten().collect()
    }

    fn blobs(&self) -> usize {
        let files = std::fs::read_dir(self.dir.join("media")).expect("media");
        files
            .filter_map(Result::ok)
            .filter(|f| f.path().extension().is_some_and(|e| e == "enc"))
            .count()
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

#[tokio::test]
async fn a_posted_file_leaves_every_message_and_the_disk() {
    let b = Bench::new("everywhere").await;
    let (cat, dog) = (
        b.upload(ALICE, "cat.png", "cat").await,
        b.upload(ALICE, "dog.png", "dog").await,
    );
    let alone = b.post(ALICE, "", &[&cat]).await;
    let text = b.post(BOB, "look at that", &[&cat]).await;
    let pair = b.post(ALICE, " ", &[&cat, &dog]).await;
    assert_eq!(b.blobs(), 2);

    // Bob only passed it on.
    let denied = b.store.delete_shared_file(cat.clone(), BOB, false).await;
    assert!(denied.is_err());
    assert_eq!(b.listed().await.len(), 2);

    let mut feed = b.store.subscribe_library();
    let changes = b.store.delete_shared_file(cat.clone(), BOB, true).await;
    let changes = changes.expect("an admin may");
    let [
        ChatFrame::MessageDeleted { message_id, .. },
        ChatFrame::MessageUpdated(second),
        ChatFrame::MessageUpdated(third),
    ] = changes.as_slice()
    else {
        panic!("{changes:?}");
    };
    assert_eq!((*message_id, second.id, third.id), (alone, text, pair));
    assert_eq!(second.body, "look at that");
    assert!(second.attachments.is_empty() && second.edited_at_unix_ms.is_none());
    assert_eq!(third.attachments.len(), 1);
    assert_eq!(third.attachments[0].media_id, dog);
    assert!(matches!(feed.try_recv(), Ok(FilesFrame::Removed { media_id }) if media_id == cat));

    // The other picture stays, also after the server starts again.
    assert_eq!(b.blobs(), 1);
    let store = ServerStore::open(&b.dir, 1024 * 1024, 10 * 1024 * 1024).expect("reopen");
    let (history, _) = store
        .history_slice(1, None, false, 50, false)
        .await
        .expect("history");
    let shown: Vec<_> = history
        .iter()
        .map(|m| (m.id, m.attachments.len(), m.deleted_at_unix_ms.is_some()))
        .collect();
    assert_eq!(
        shown,
        [(alone, 0, true), (text, 0, false), (pair, 1, false)]
    );
    assert!(store.attachment_meta(cat).await.is_err());
    assert!(store.attachment_meta(dog).await.is_ok());
}

#[tokio::test]
async fn the_same_picture_goes_with_all_the_posts_one_may_delete() {
    let b = Bench::new("same").await;
    let first = b.upload(ALICE, "a.png", "same").await;
    let again = b.upload(ALICE, "b.png", "same").await;
    let bobs = b.upload(BOB, "c.png", "same").await;
    for (who, id) in [(ALICE, &first), (ALICE, &again), (BOB, &bobs)] {
        b.post(who, "", &[id]).await;
    }
    assert_eq!(b.listed().await.len(), 1);
    let changes = b.store.delete_shared_file(first, ALICE, false).await;
    assert_eq!(changes.expect("hers").len(), 2);
    let left = b.listed().await;
    assert_eq!(left.len(), 1, "Bob's post of it is not hers to delete");
    assert_eq!(left[0].meta.media_id, bobs);
    assert_eq!(b.blobs(), 1);

    // In the library as well: one deletion takes both.
    let added = b.store.add_to_library(bobs.clone(), BOB, false).await;
    added.expect("publish");
    let changes = b.store.delete_shared_file(bobs, BOB, false).await;
    assert_eq!(changes.expect("his").len(), 1);
    assert!(b.listed().await.is_empty());
    assert_eq!(b.blobs(), 0);
}

#[tokio::test]
async fn bots_can_post_a_deleted_cover_again() {
    let b = Bench::new("covers").await;
    let cover = b.upload(BOT, "cover.jpg", "cover").await;
    b.post(BOT, "Playing", &[&cover]).await;
    let changes = b.store.delete_shared_file(cover.clone(), ALICE, true).await;
    assert_eq!(changes.expect("an admin may").len(), 1);
    assert!(b.listed().await.is_empty());
    b.post(BOT, "Playing", &[&cover]).await;
    assert_eq!(b.listed().await.len(), 1);
}
