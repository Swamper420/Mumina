//! End-to-end Shared Files library test against a real `mumina-server` on loopback: library
//! uploads, live updates between clients, rename/remove permissions, posting a library file to
//! chat, and chat attachments appearing in (and leaving) the list.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use mumina_client_core::{
    ClientController, ConnectRequest, ConnectResult, SharedFileView, SharedFilesStatus,
    SharedFilesView,
};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-files-{tag}-{}", std::process::id()))
}

async fn connect(ctrl: &ClientController, port: u16, password: &str, fingerprint: &str) {
    let res = ctrl
        .connect(ConnectRequest {
            host: "127.0.0.1".to_string(),
            port,
            password: Some(password.to_string()),
            expected_fingerprint: Some(fingerprint.to_string()),
            save_bookmark: false,
            bookmark_label: None,
            remember_password: false,
        })
        .await
        .expect("connect");
    assert!(
        matches!(res, ConnectResult::Connected { .. }),
        "expected Connected, got {res:?}"
    );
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
    let password = "files-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let dir_a = temp_dir("alice");
    let dir_b = temp_dir("bob");
    for d in [&srv_dir, &dir_a, &dir_b] {
        let _ = std::fs::remove_dir_all(d);
    }

    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let port = server.local_addr().expect("local_addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let mut s = alice.settings().await;
    s.nickname = "Alice".to_string();
    alice.update_settings(s).await.expect("alice nick");
    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");
    let mut s = bob.settings().await;
    s.nickname = "Bob".to_string();
    bob.update_settings(s).await.expect("bob nick");

    // Not connected: no library.
    assert!(alice.shared_files().await.is_err());

    connect(&alice, port, password, &cert_fp).await;
    connect(&bob, port, password, &cert_fp).await;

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
    alice.upload_to_library(1, &song).await.expect("upload");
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
    assert!(bob.remove_shared_file(file.media_id.clone()).await.is_err());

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
        .remove_shared_file(file.media_id.clone())
        .await
        .expect("remove");
    wait_for(&bob, "the song left the library", |v| {
        find(v, "Opening Theme.flac").is_some_and(|f| !f.in_library)
    })
    .await;

    // Bob takes the image out of the library and deletes his message: it is gone for everyone.
    bob.remove_shared_file(meta.media_id.clone())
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
    connect(&bob, port, password, &cert_fp).await;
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
