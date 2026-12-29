use std::path::PathBuf;

use mumina_protocol::{Role, SharedFileDto};
use sha2::{Digest, Sha256};
use tokio::sync::mpsc;

use super::*;

const ALICE: PublicKeyBytes = [0x11; 32];
const BOB: PublicKeyBytes = [0x22; 32];

struct Fixture {
    store: ServerStore,
    dir: PathBuf,
}

impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

impl Fixture {
    async fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("mumina-folders-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = ServerStore::open(&dir, 1 << 20, 1 << 24).expect("open");
        store.add_test_account(ALICE, "Alice", Role::Member).await;
        store.add_test_account(BOB, "Bob", Role::Member).await;
        Self { store, dir }
    }

    async fn folder(&self, place: FilesPlace, name: &str) -> FolderId {
        let made = self.store.create_folder(place, name.into(), ALICE).await;
        made.expect("create folder").folder_id
    }

    /// An upload to the library, straight into `place`.
    async fn file(&self, owner: PublicKeyBytes, place: FilesPlace, name: &str) -> String {
        self.content(owner, place, name, name).await
    }

    async fn content(
        &self,
        owner: PublicKeyBytes,
        place: FilesPlace,
        name: &str,
        text: &str,
    ) -> String {
        let data = text.as_bytes().to_vec();
        let (tx, rx) = mpsc::channel(1);
        let sha = Sha256::digest(&data).into();
        let len = data.len() as u64;
        tx.send(data).await.expect("queue");
        drop(tx);
        let meta = self
            .store
            .store_media_stream(1, owner, name.into(), "text/plain".into(), len, sha, rx)
            .await
            .expect("upload");
        let ids = vec![meta.media_id.clone()];
        let moved = self.store.move_files(ids, place, owner, false).await;
        moved.expect("into place");
        meta.media_id
    }

    async fn files(&self) -> Vec<SharedFileDto> {
        let pages = self.store.list_shared_files().await.expect("files");
        pages.into_iter().flatten().collect()
    }

    async fn place_of(&self, id: &str) -> Option<FilesPlace> {
        let files = self.files().await;
        files
            .iter()
            .find(|f| f.meta.media_id == id)
            .map(|f| FilesPlace {
                channel_id: f.channel_id,
                folder_id: f.folder_id,
            })
    }

    async fn folders(&self) -> HashMap<String, FolderDto> {
        let pages = self.store.list_folders().await.expect("folders");
        let all = pages.into_iter().flatten();
        all.map(|f| (f.name.clone(), f)).collect()
    }
}

const fn inside(channel_id: ChannelId, folder: FolderId) -> FilesPlace {
    FilesPlace {
        channel_id,
        folder_id: Some(folder),
    }
}

const LOBBY: FilesPlace = FilesPlace::channel(1);
const VOICE: FilesPlace = FilesPlace::channel(2);

#[tokio::test]
async fn folders_are_made_renamed_and_survive_a_restart() {
    let f = Fixture::new("crud").await;
    let mut feed = f.store.subscribe_library();
    let albums = f.folder(LOBBY, " Albums ").await;
    assert!(matches!(feed.recv().await, Ok(FilesFrame::FolderUpsert(d))
        if d.name == "Albums" && d.creator_nickname == "Alice" && d.parent_id.is_none()));
    let live = f.folder(inside(1, albums), "Live").await;

    // Names are unique within a place only, whatever their case.
    let make = |place, name: &str| f.store.create_folder(place, name.into(), BOB);
    assert!(make(LOBBY, "ALBUMS").await.is_err());
    assert!(make(LOBBY, " / ").await.is_err());
    assert!(make(FilesPlace::channel(99), "x").await.is_err());
    assert!(make(inside(1, 999), "x").await.is_err());
    make(VOICE, "Albums").await.expect("another channel");
    // The folder decides the channel, not the client.
    let odd = make(inside(2, albums), "Demos").await.expect("demos");
    assert_eq!(odd.channel_id, 1);

    // Only the creator or an admin renames one.
    let rename = |id, name: &str, who, admin| f.store.rename_folder(id, name.into(), who, admin);
    assert!(rename(live, "Bootlegs", BOB, false).await.is_err());
    assert!(rename(live, "demos", ALICE, false).await.is_err());
    rename(live, "live", ALICE, false).await.expect("own name");
    rename(live, "Bootlegs", BOB, true).await.expect("admin");

    // Stored encrypted, and readable after a restart.
    let raw = std::fs::read(f.dir.join("mumina.db")).expect("db");
    let wal = std::fs::read(f.dir.join("mumina.db-wal")).unwrap_or_default();
    for bytes in [&raw, &wal] {
        assert!(!bytes.windows(8).any(|w| w == b"Bootlegs"));
    }
    let again = ServerStore::open(&f.dir, 1 << 20, 1 << 24).expect("reopen");
    let pages = again.list_folders().await.expect("folders");
    let names: HashSet<_> = pages.iter().flatten().map(|d| d.name.as_str()).collect();
    assert_eq!(names, HashSet::from(["Albums", "Bootlegs", "Demos"]));
}

#[tokio::test]
async fn folders_nest_only_so_deep_and_never_in_themselves() {
    let f = Fixture::new("depth").await;
    let mut place = LOBBY;
    let mut chain = Vec::new();
    for n in 0..MAX_FOLDER_DEPTH {
        let id = f.folder(place, &format!("level {n}")).await;
        chain.push(id);
        place = inside(1, id);
    }
    let deeper = f.store.create_folder(place, "more".into(), ALICE).await;
    assert!(deeper.is_err());

    let go = |id, to| f.store.move_folder(id, to, ALICE, false);
    assert!(go(chain[0], inside(1, chain[3])).await.is_err());
    assert!(go(chain[2], inside(1, chain[2])).await.is_err());
    let side = f.folder(VOICE, "side").await;
    // Too deep with what is in it, but its last folder still fits.
    assert!(go(side, place).await.is_err());
    assert!(go(chain[0], inside(2, side)).await.is_err());
    go(chain[1], inside(2, side)).await.expect("fits exactly");
    let folders = f.folders().await;
    assert_eq!(folders["level 1"].parent_id, Some(side));
    assert!(folders.values().filter(|d| d.channel_id == 2).count() == MAX_FOLDER_DEPTH);
}

#[tokio::test]
async fn files_and_folders_move_together() {
    let f = Fixture::new("move").await;
    let albums = f.folder(LOBBY, "Albums").await;
    let live = f.folder(inside(1, albums), "Live").await;
    let song = f.file(ALICE, inside(1, live), "song.txt").await;
    let other = f.file(BOB, LOBBY, "bob.txt").await;
    assert_eq!(f.place_of(&song).await, Some(inside(1, live)));

    let files = |ids: &[&String], to, who| {
        let ids = ids.iter().map(|id| (*id).clone()).collect();
        f.store.move_files(ids, to, who, false)
    };
    // All or nothing: Alice may not move Bob's file.
    assert!(files(&[&song, &other], VOICE, ALICE).await.is_err());
    assert_eq!(f.place_of(&song).await, Some(inside(1, live)));
    // Anyone may put files in anyone's folder.
    files(&[&other], inside(1, albums), BOB)
        .await
        .expect("move");
    assert_eq!(f.place_of(&other).await, Some(inside(1, albums)));

    // A folder takes everything in it to another channel.
    let store = &f.store;
    assert!(store.move_folder(albums, VOICE, BOB, false).await.is_err());
    let mut feed = store.subscribe_library();
    let moved = store.move_folder(albums, VOICE, ALICE, false).await;
    moved.expect("move folder");
    assert!(matches!(feed.recv().await, Ok(FilesFrame::Resync)));
    assert_eq!(f.place_of(&song).await, Some(inside(2, live)));
    assert_eq!(f.place_of(&other).await, Some(inside(2, albums)));
    // A name that is taken there refuses the move.
    let twin = f.folder(LOBBY, "albums").await;
    assert!(store.move_folder(twin, VOICE, ALICE, false).await.is_err());
}

#[tokio::test]
async fn deleting_a_folder_keeps_or_deletes_what_is_in_it() {
    let f = Fixture::new("delete").await;
    let top = f.folder(LOBBY, "Top").await;
    let mid = f.folder(inside(1, top), "Mid").await;
    f.folder(inside(1, mid), "Deep").await;
    f.folder(inside(1, top), "deep").await;
    let song = f.file(ALICE, inside(1, mid), "song.txt").await;
    assert!(f.store.remove_folder(mid, false, BOB, false).await.is_err());
    let kept = f.store.remove_folder(mid, false, ALICE, false).await;
    kept.expect("delete the folder only");
    assert_eq!(f.place_of(&song).await, Some(inside(1, top)));
    let folders = f.folders().await;
    assert_eq!(folders["Deep (2)"].parent_id, Some(top));

    // With its files: hers go, one that is also in chat stays there, Bob's moves up.
    let deep = folders["Deep (2)"].folder_id;
    let posted = f.file(ALICE, inside(1, deep), "posted.txt").await;
    let post = f
        .store
        .insert_message(1, ALICE, "Alice".into(), "".into(), Some(posted.clone()))
        .await
        .expect("post");
    let bobs = f.file(BOB, inside(1, deep), "bob.txt").await;
    let blob = f.dir.join("media").join(format!("{song}.enc"));
    assert!(blob.exists());
    let gone = f.store.remove_folder(top, true, ALICE, false).await;
    gone.expect("delete with files");
    assert!(f.folders().await.is_empty());
    assert_eq!(f.place_of(&song).await, None);
    assert!(!blob.exists());
    assert_eq!(f.place_of(&bobs).await, Some(LOBBY));
    let files = f.files().await;
    let posted = files.iter().find(|f| f.meta.media_id == posted);
    let posted = posted.expect("still in chat");
    assert!(!posted.in_library);
    assert_eq!((posted.channel_id, posted.folder_id), (1, None));
    assert_eq!(posted.message_id, Some(post.id));
}

#[tokio::test]
async fn chat_files_join_the_library_when_moved() {
    let f = Fixture::new("chat").await;
    let folder = f.folder(VOICE, "Pictures").await;
    let id = f.file(ALICE, LOBBY, "cat.txt").await;
    let store = &f.store;
    store
        .insert_message(1, ALICE, "Alice".into(), "".into(), Some(id.clone()))
        .await
        .expect("post");
    let removed = store.remove_from_library(id.clone(), ALICE, false).await;
    removed.expect("only in chat now");
    let ids = vec![id.clone()];
    let moved = store.move_files(ids, inside(2, folder), ALICE, false).await;
    moved.expect("move");
    let file = f.files().await.remove(0);
    assert!(file.in_library);
    assert_eq!((file.channel_id, file.folder_id), (2, Some(folder)));
    // The message is still where it was.
    assert_eq!(file.message_channel_id, Some(1));
    let removed = store.remove_from_library(id.clone(), ALICE, false).await;
    removed.expect("remove");
    assert_eq!(f.place_of(&id).await, Some(LOBBY));
}

#[tokio::test]
async fn the_same_content_is_listed_once_per_folder() {
    let f = Fixture::new("same").await;
    let folder = f.folder(LOBBY, "Copies").await;
    let a = f.content(ALICE, LOBBY, "a.txt", "same").await;
    let mut feed = f.store.subscribe_library();
    let b = f.content(ALICE, inside(1, folder), "b.txt", "same").await;
    assert_eq!(f.files().await.len(), 2);
    let mut upserts = HashSet::new();
    while let Ok(event) = feed.try_recv() {
        match event {
            FilesFrame::Upsert(file) => {
                upserts.insert(file.meta.media_id);
            }
            FilesFrame::Removed { media_id } => assert!(media_id != a && media_id != b),
            _ => {}
        }
    }
    assert_eq!(upserts, HashSet::from([a.clone(), b.clone()]));

    // Uploaded twice to one place, it is one file: it moves and goes as one.
    let again = f.content(ALICE, LOBBY, "c.txt", "same").await;
    assert_eq!(f.files().await.len(), 2);
    let moved = f.store.move_files(vec![again], VOICE, ALICE, false).await;
    moved.expect("move");
    let places: Vec<_> = f.files().await.iter().map(|d| d.channel_id).collect();
    assert!(places.contains(&2) && places.contains(&1) && places.len() == 2);
    let listed = f.files().await;
    let shown = listed.iter().find(|d| d.channel_id == 2).expect("moved");
    let id = shown.meta.media_id.clone();
    let removed = f.store.remove_from_library(id, ALICE, false).await;
    removed.expect("remove");
    let left = f.files().await;
    assert_eq!(left.len(), 1);
    assert_eq!(left[0].meta.media_id, b);
}

#[tokio::test]
async fn an_upload_follows_its_folder() {
    let f = Fixture::new("upload").await;
    let folder = f.folder(LOBBY, "Inbox").await;
    let options = UploadOptions {
        library: true,
        folder_id: Some(folder),
        ..Default::default()
    };
    let at = |channel| {
        let conn = f.store.inner.conn.lock().expect("lock");
        upload_place(&conn, channel, options).expect("place")
    };
    assert_eq!(at(1), inside(1, folder));
    let moved = f.store.move_folder(folder, VOICE, ALICE, false).await;
    moved.expect("move");
    assert_eq!(at(1), inside(2, folder));
    let gone = f.store.remove_folder(folder, false, ALICE, false).await;
    gone.expect("remove");
    assert_eq!(at(1), LOBBY);
}
