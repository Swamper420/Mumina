//! End-to-end Shared Files library test against a real `mumina-server` on loopback: library
//! uploads, live updates between clients, rename/remove permissions, posting a library file to
//! chat, and chat attachments appearing in (and leaving) the list.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use super::{
    connect,
    support::{admin_request, open_store},
};
use mumina_client_core::{
    ClientController, ClientError, ConnectRequest, ControllerEvent, FilesPlace, SharedFileView,
    SharedFilesStatus, SharedFilesView, SharedFolderView, TransferObserver,
};
use mumina_crypto::format_cert_fingerprint;
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-files-{tag}-{}", std::process::id()))
}

/// Poll the controller's library until `pred` holds.
async fn wait_for(
    ctrl: &ClientController,
    what: &str,
    mut pred: impl FnMut(&SharedFilesView) -> bool,
) -> SharedFilesView {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let view = ctrl.shared_files().await.expect("shared files");
        if pred(&view) {
            return view;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for {what}; last view: {view:?}"
        );
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
}

fn find<'a>(view: &'a SharedFilesView, name: &str) -> Option<&'a SharedFileView> {
    view.files.iter().find(|f| f.filename == name)
}

#[tokio::test]
async fn shared_files_library_end_to_end() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let dir_a = temp_dir("alice");
    let dir_b = temp_dir("bob");
    for d in [&srv_dir, &dir_a, &dir_b] {
        let _ = std::fs::remove_dir_all(d);
    }

    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");

    // Not connected: no library.
    assert!(alice.shared_files().await.is_err());

    connect(&alice, &store, port, "Alice", &cert_fp).await;
    connect(&bob, &store, port, "Bob", &cert_fp).await;

    // Both open the library: empty and ready.
    let mut bob_events = bob.subscribe_events();
    wait_for(&alice, "alice ready", |v| {
        v.status == SharedFilesStatus::Ready
    })
    .await;
    wait_for(&bob, "bob ready", |v| {
        v.status == SharedFilesStatus::Ready && v.files.is_empty()
    })
    .await;

    // Alice uploads a song to the Lobby folder; Bob sees it live.
    let song = dir_a.join("track01.flac");
    std::fs::write(&song, vec![7u8; 150 * 1024]).expect("write song");
    alice
        .upload_to_library(FilesPlace::channel(1), &song)
        .await
        .expect("upload");
    let view = wait_for(&bob, "bob sees the song", |v| {
        find(v, "track01.flac").is_some()
    })
    .await;
    let file = find(&view, "track01.flac").expect("song").clone();
    assert_eq!(file.channel_id, 1);
    assert_eq!(file.byte_len, 150 * 1024);
    assert!(file.details.modified_ms.is_some());
    assert_eq!(file.mime_type, "audio/flac");
    assert_eq!(file.uploader_nickname, "Alice");
    assert!(file.in_library);
    assert!(!file.own);
    assert!(!file.can_manage);
    assert_eq!(file.message_id, None);
    // The change reached Bob as an event, not only by polling.
    let got_event = tokio::time::timeout(Duration::from_secs(2), async {
        loop {
            if let Ok(mumina_client_core::ControllerEvent::SharedFilesChanged) =
                bob_events.recv().await
            {
                break;
            }
        }
    })
    .await;
    assert!(got_event.is_ok(), "bob got SharedFilesChanged");
    let mine = wait_for(&alice, "alice sees her song", |v| {
        find(v, "track01.flac").is_some()
    })
    .await;
    let mine = find(&mine, "track01.flac").expect("own song");
    assert!(mine.own && mine.can_manage);

    // Bob may download it, but not rename or remove it.
    let bytes = bob
        .download_media_bytes(&file.media_id)
        .await
        .expect("download");
    assert_eq!(bytes.bytes.len(), 150 * 1024);
    assert!(
        bob.rename_shared_file(file.media_id.clone(), "mine.flac".into())
            .await
            .is_err()
    );
    assert!(
        bob.remove_shared_file(file.media_id.clone(), false)
            .await
            .is_err()
    );

    // Alice renames it.
    alice
        .rename_shared_file(file.media_id.clone(), "Opening Theme.flac".into())
        .await
        .expect("rename");
    wait_for(&bob, "bob sees the new name", |v| {
        find(v, "Opening Theme.flac").is_some() && find(v, "track01.flac").is_none()
    })
    .await;

    // Alice posts the library file in chat.
    alice
        .post_shared_file(file.media_id.clone(), "Listen to this".into())
        .await
        .expect("post");
    wait_for(&bob, "the song has a chat message", |v| {
        find(v, "Opening Theme.flac").is_some_and(|f| f.message_id.is_some())
    })
    .await;

    // A chat attachment from Bob appears in Alice's list.
    let meta = bob
        .upload_media_bytes(2, "cat.png".into(), "image/png".into(), vec![1u8; 2048])
        .await
        .expect("bob upload");
    bob.send_chat_message(2, "look".into(), Some(meta.media_id.clone()))
        .await
        .expect("bob post");
    let view = wait_for(&alice, "alice sees the chat image", |v| {
        find(v, "cat.png").is_some()
    })
    .await;
    let cat = find(&view, "cat.png").expect("cat");
    assert!(!cat.in_library);
    assert_eq!(cat.channel_id, 2);
    let cat_message = cat.message_id.expect("chat message id");

    // Bob may publish his own chat file to the library; Alice may not.
    assert!(alice.add_to_library(meta.media_id.clone()).await.is_err());
    bob.add_to_library(meta.media_id.clone())
        .await
        .expect("publish chat file");
    wait_for(&alice, "the image is in the library", |v| {
        find(v, "cat.png").is_some_and(|f| f.in_library)
    })
    .await;

    // Alice takes her song out of the library: it stays listed because the chat post carries it.
    alice
        .remove_shared_file(file.media_id.clone(), false)
        .await
        .expect("remove");
    wait_for(&bob, "the song left the library", |v| {
        find(v, "Opening Theme.flac").is_some_and(|f| !f.in_library)
    })
    .await;

    // Bob takes the image out of the library and deletes his message: it is gone for everyone.
    bob.remove_shared_file(meta.media_id.clone(), false)
        .await
        .expect("remove image");
    bob.delete_chat_message(cat_message).await.expect("delete");
    wait_for(&alice, "the image is gone", |v| {
        find(v, "cat.png").is_none()
    })
    .await;

    // After a reconnect the library is opened again on the new session.
    bob.disconnect().await;
    assert!(bob.shared_files().await.is_err());
    connect(&bob, &store, port, "Bob", &cert_fp).await;
    wait_for(&bob, "bob's list after reconnecting", |v| {
        v.status == SharedFilesStatus::Ready && find(v, "Opening Theme.flac").is_some()
    })
    .await;

    alice.disconnect().await;
    bob.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(5), server_handle).await;
    for d in [&srv_dir, &dir_a, &dir_b] {
        let _ = std::fs::remove_dir_all(d);
    }
}

/// What is only posted in chat can be deleted from Files: by who shared it and by admins.
#[tokio::test]
async fn posted_files_are_deleted_for_everyone() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);
    let tmp = temp_dir("posted");
    let _ = std::fs::remove_dir_all(&tmp);
    let mut cfg = ServerConfig::default_with_data_dir(tmp.join("server"));
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let addr = server.local_addr().expect("local_addr");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });
    let open = |name: &str| ClientController::open_in_dir(&tmp.join(name)).expect("open");
    let (admin, bob, carol) = (open("admin"), open("bob"), open("carol"));
    let request = ConnectRequest {
        expected_fingerprint: Some(cert_fp.clone()),
        ..admin_request(&store, addr, "Admin").await
    };
    admin.connect(request).await.expect("connect");
    connect(&bob, &store, addr.port(), "Bob", &cert_fp).await;
    connect(&carol, &store, addr.port(), "Carol", &cert_fp).await;

    let mut posted = Vec::new();
    for (n, body) in ["", "my holiday"].into_iter().enumerate() {
        let name = format!("photo{n}.png");
        let data = vec![n as u8 + 1; 2048];
        let meta = bob
            .upload_media_bytes(1, name, "image/png".into(), data)
            .await
            .expect("upload");
        bob.send_chat_message(1, body.into(), Some(meta.media_id.clone()))
            .await
            .expect("post");
        posted.push(meta.media_id);
    }
    let both = |v: &SharedFilesView| v.files.len() == 2;
    let view = wait_for(&admin, "admin sees both", both).await;
    assert!(view.files.iter().all(|f| f.can_manage && !f.in_library));
    let view = wait_for(&carol, "carol sees both", both).await;
    assert!(view.files.iter().all(|f| !f.can_manage));

    // Not theirs, and nothing changes for a removal from the library alone.
    async fn remove(who: &ClientController, id: &str, chat: bool) -> Result<(), ClientError> {
        who.remove_shared_file(id.to_owned(), chat).await
    }
    assert!(remove(&carol, &posted[0], true).await.is_err());
    assert!(remove(&admin, &posted[0], false).await.is_err());

    // A picture on its own takes its message along; text stays.
    let mut events = carol.subscribe_events();
    remove(&admin, &posted[0], true).await.expect("admin");
    remove(&bob, &posted[1], true).await.expect("uploader");
    let (mut deleted, mut updated) = (false, false);
    tokio::time::timeout(Duration::from_secs(5), async {
        while !(deleted && updated) {
            match events.recv().await.expect("event") {
                ControllerEvent::ChatMessageDeleted(_) => deleted = true,
                ControllerEvent::ChatMessageUpdated(m) => {
                    assert_eq!(m.body, "my holiday");
                    assert!(m.attachments.is_empty());
                    updated = true;
                }
                _ => {}
            }
        }
    })
    .await
    .expect("carol's chat follows");
    wait_for(&carol, "both are gone", |v| v.files.is_empty()).await;
    for id in &posted {
        assert!(carol.download_media_bytes(id).await.is_err());
    }

    let _ = shutdown_tx.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(5), server_handle).await;
    let _ = std::fs::remove_dir_all(&tmp);
}

fn folder<'a>(view: &'a SharedFilesView, name: &str) -> Option<&'a SharedFolderView> {
    view.folders.iter().find(|f| f.name == name)
}

#[tokio::test]
async fn folders_end_to_end() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);
    let tmp = temp_dir("folders");
    let _ = std::fs::remove_dir_all(&tmp);
    let mut cfg = ServerConfig::default_with_data_dir(tmp.join("server"));
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });
    let open = |name: &str| ClientController::open_in_dir(&tmp.join(name)).expect("open");
    let (alice, bob) = (open("alice"), open("bob"));
    connect(&alice, &store, port, "Alice", &cert_fp).await;
    connect(&bob, &store, port, "Bob", &cert_fp).await;
    let ready = |v: &SharedFilesView| v.status == SharedFilesStatus::Ready;
    wait_for(&alice, "alice ready", ready).await;
    wait_for(&bob, "bob ready", ready).await;

    // Alice makes a folder, and Bob sees it live.
    let lobby = FilesPlace::channel(1);
    let trips = alice.create_shared_folder(lobby, "Trips".into()).await;
    let trips = trips.expect("create");
    let trips_id = trips.folder_id.expect("a folder");
    let view = wait_for(&bob, "bob sees the folder", |v| {
        folder(v, "Trips").is_some()
    })
    .await;
    let seen = folder(&view, "Trips").expect("folder");
    assert_eq!((seen.channel_id, seen.parent_id), (1, None));
    assert_eq!(seen.creator_nickname, "Alice");
    assert!(!seen.can_manage);
    let refused = bob.rename_shared_folder(trips_id, "Mine".into()).await;
    let refused = refused.expect_err("not his").to_string();
    assert_eq!(
        refused,
        "only the folder's creator or an admin can change it"
    );

    // Bob uploads a whole folder into it, twice: its folders are made once.
    let local = tmp.join("Norway");
    std::fs::create_dir_all(local.join("Day 1")).expect("dirs");
    std::fs::write(local.join("map.txt"), "a map").expect("write");
    std::fs::write(local.join("Day 1/notes.txt"), "it rained").expect("write");
    for _ in 0..2 {
        let plan = bob.prepare_folder_upload(trips, local.clone()).await;
        let plan = plan.expect("prepare");
        assert_eq!(plan.files.len(), 2);
        for (path, place) in plan.files {
            bob.upload_to_library(place, &path).await.expect("upload");
        }
    }
    let view = wait_for(&alice, "alice sees both files", |v| v.files.len() == 2).await;
    assert_eq!(view.folders.len(), 3);
    let day = folder(&view, "Day 1").expect("day folder");
    let norway = folder(&view, "Norway").expect("norway folder");
    assert_eq!(day.parent_id, Some(norway.folder_id));
    assert_eq!(norway.parent_id, Some(trips_id));
    let notes = find(&view, "notes.txt").expect("notes").clone();
    assert_eq!(notes.folder_id, Some(day.folder_id));

    // Downloading keeps the folders.
    let downloads = tmp.join("alice").join("downloads");
    let names = ["Norway".to_string(), "Day 1".to_string()];
    let saved = alice
        .save_shared_file(&notes.media_id, &names, &TransferObserver::default())
        .await
        .expect("save");
    let expected = downloads.join("Norway").join("Day 1").join("notes.txt");
    assert_eq!(PathBuf::from(saved.path), expected);
    assert_eq!(std::fs::read(expected).expect("read"), b"it rained");

    // Bob moves his file and his folder; the folder takes the rest with it.
    let ids = vec![notes.media_id.clone()];
    assert!(alice.move_shared_files(ids.clone(), lobby).await.is_err());
    bob.move_shared_files(ids, lobby).await.expect("move file");
    let voice = FilesPlace::channel(2);
    let norway_id = norway.folder_id;
    bob.move_shared_folder(norway_id, voice)
        .await
        .expect("move folder");
    let view = wait_for(&alice, "the folder moved", |v| {
        folder(v, "Norway").is_some_and(|f| f.channel_id == 2)
            && find(v, "notes.txt").is_some_and(|f| f.folder_id.is_none())
    })
    .await;
    let map = find(&view, "map.txt").expect("map");
    assert_eq!((map.channel_id, map.folder_id), (2, Some(norway_id)));

    // Deleting it with its files takes the map along.
    bob.remove_shared_folder(norway_id, true)
        .await
        .expect("delete");
    let view = wait_for(&alice, "the folder is gone", |v| v.folders.len() == 1).await;
    assert!(find(&view, "map.txt").is_none());
    assert_eq!(view.files.len(), 1);

    // A new session lists the folders again.
    bob.disconnect().await;
    connect(&bob, &store, port, "Bob", &cert_fp).await;
    wait_for(&bob, "bob's folders after reconnecting", |v| {
        ready(v) && folder(v, "Trips").is_some()
    })
    .await;

    alice.disconnect().await;
    bob.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = tokio::time::timeout(Duration::from_secs(5), server_handle).await;
    let _ = std::fs::remove_dir_all(&tmp);
}
