//! End-to-end Milestone 4 integration tests:
//! - Live encrypted chat broadcast, edit, unauthorized edit rejection, soft delete, and pagination
//! - Multi-chunk (>130 KiB) streaming encrypted media upload, download, SHA-256 verification, and disk save
//! - Oversized upload rejection without breaking the active session
//! - Server restart persistence on the same data directory

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use super::support::{admin_request, invite_request, open_store, request};
use mumina_client_core::{
    AccountRequest, ChatMessageDeletedEvent, ChatMessageView, ClientController, ConnectCredential,
    ConnectRequest, ConnectResult, ControllerEvent,
};
use mumina_crypto::format_cert_fingerprint;
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::{broadcast, watch};

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-m4-{tag}-{}", std::process::id()))
}

#[cfg(target_os = "linux")]
#[tokio::test]
async fn server_generates_jpeg_for_an_uploaded_video() {
    let ffmpeg_available = std::process::Command::new("ffmpeg")
        .arg("-version")
        .output()
        .is_ok_and(|output| output.status.success());
    if !ffmpeg_available {
        assert_ne!(std::env::var("MUMINA_REQUIRE_FFMPEG").as_deref(), Ok("1"));
        eprintln!("skipping video thumbnail test: ffmpeg executable unavailable");
        return;
    }
    let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("certificate");
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let root = temp_dir("thumbnail");
    let mut config = ServerConfig::default_with_data_dir(root.join("server"));
    config.listen_addr = ([127, 0, 0, 1], 0).into();
    let store = open_store(&config);
    let server = MuminaServer::bind(config, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("server");
    let addr = server.local_addr().expect("address");
    let (shutdown, shutdown_rx) = watch::channel(false);
    let task = tokio::spawn(server.run(shutdown_rx));

    let client = ClientController::open_in_dir(&root.join("client")).expect("client");
    let connected = client
        .connect(ConnectRequest {
            expected_fingerprint: Some(fingerprint),
            save_bookmark: false,
            bookmark_label: None,
            ..invite_request(&store, addr, "Alice").await
        })
        .await
        .expect("connect");
    assert!(matches!(connected, ConnectResult::Connected { .. }));

    // A single, uncompressed frame makes a genuine video fixture without shipping binary data.
    let mut video = b"YUV4MPEG2 W160 H90 F10:1 Ip A1:1 C420jpeg\nFRAME\n".to_vec();
    video.extend(std::iter::repeat_n(100, 160 * 90));
    video.extend(std::iter::repeat_n(128, 160 * 90 / 2));
    let attachment = client
        .upload_media_bytes(
            1,
            "frame.y4m".into(),
            "video/x-yuv4mpeg".into(),
            video.clone(),
        )
        .await
        .expect("upload video");
    let id = &attachment.media_id;
    let (first, second) = tokio::join!(
        client.download_video_thumbnail(id),
        client.download_video_thumbnail(id)
    );
    let jpeg = first.expect("first thumbnail request").expect("JPEG");
    assert!(jpeg.starts_with(b"\xff\xd8\xff") && jpeg.ends_with(b"\xff\xd9"));
    assert!(jpeg.len() < video.len());
    assert_eq!(second.expect("concurrent thumbnail request"), Some(jpeg));
    assert_eq!(
        client
            .download_media_bytes(id)
            .await
            .expect("original video")
            .bytes,
        video
    );

    // Server-side video emoji creation: convert an uploaded video (6 frames @ 10 fps) and delete the original.
    let mut anim = b"YUV4MPEG2 W160 H90 F10:1 Ip A1:1 C420jpeg\n".to_vec();
    for f in 0u8..6 {
        anim.extend_from_slice(b"FRAME\n");
        anim.extend(std::iter::repeat_n(80u8.wrapping_add(f * 20), 160 * 90));
        anim.extend(std::iter::repeat_n(128, 160 * 90 / 2));
    }
    let mut events = client.subscribe_events();
    let vid_att = client
        .upload_media_bytes(1, "spin.y4m".into(), "video/x-yuv4mpeg".into(), anim)
        .await
        .expect("upload video emoji source");
    client
        .create_video_emoji("spin".into(), vid_att.media_id.clone())
        .await
        .expect("create video emoji");
    let emoji = next_event_matching(&mut events, |ev| match ev {
        ControllerEvent::Social(mumina_protocol::SocialEvent::Emoji(e)) if e.name == "spin" => {
            Some(e)
        }
        _ => None,
    })
    .await;
    assert_eq!(emoji.frame_delay_ms, 100);
    assert!(emoji.frames.len() >= 2 && emoji.frames.len() <= mumina_protocol::MAX_EMOJI_FRAMES);
    assert!(
        client
            .download_media_bytes(&vid_att.media_id)
            .await
            .is_err(),
        "original uploaded video must be deleted after video emoji conversion"
    );
    assert!(
        client
            .download_video_thumbnail("missing")
            .await
            .expect("missing thumbnail")
            .is_none()
    );

    client.disconnect().await;
    let _ = shutdown.send(true);
    task.await.expect("server task").expect("server shutdown");
    let _ = std::fs::remove_dir_all(root);
}

#[track_caller]
fn next_event_matching<'a, F, T>(
    rx: &'a mut broadcast::Receiver<ControllerEvent>,
    mut pred: F,
) -> impl std::future::Future<Output = T> + 'a
where
    F: FnMut(ControllerEvent) -> Option<T> + 'a,
{
    let caller = std::panic::Location::caller();
    async move {
        let mut seen = Vec::new();
        tokio::time::timeout(Duration::from_secs(20), async {
            loop {
                match rx.recv().await {
                    Ok(ev) => {
                        let summary = format!("{ev:?}");
                        if let Some(val) = pred(ev) {
                            return val;
                        }
                        if seen.len() >= 10 {
                            seen.remove(0);
                        }
                        seen.push(summary.chars().take(160).collect::<String>());
                    }
                    Err(broadcast::error::RecvError::Lagged(n)) => {
                        seen.push(format!("<Lagged({n})>"));
                        continue;
                    }
                    Err(broadcast::error::RecvError::Closed) => {
                        panic!("controller event stream closed unexpectedly at {caller}");
                    }
                }
            }
        })
        .await
        .unwrap_or_else(|e| {
            panic!(
                "timed out waiting for controller event at {caller}: {e}; recent events: {seen:?}"
            )
        })
    }
}

#[tokio::test]
async fn encrypted_chat_media_streaming_and_server_restart_persistence() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let srv_dir = temp_dir("server");
    let dir_a = temp_dir("alice");
    let dir_b = temp_dir("bob");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    cfg.max_upload_bytes = 256 * 1024;
    cfg.max_media_storage_bytes = 2 * 1024 * 1024;

    let store = open_store(&cfg);
    let server = MuminaServer::bind(
        cfg.clone(),
        cert.cert_der.clone(),
        cert.key_pkcs8_der.clone(),
    )
    .expect("bind server");
    let addr = server.local_addr().expect("local_addr");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");

    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");

    let mut rx_a = alice.subscribe_events();
    let mut rx_b = bob.subscribe_events();

    let res_a = alice
        .connect(ConnectRequest {
            expected_fingerprint: Some(cert_fp.clone()),
            save_bookmark: false,
            bookmark_label: None,
            ..invite_request(&store, addr, "Alice").await
        })
        .await
        .expect("connect alice");
    match res_a {
        ConnectResult::Connected { snapshot } => {
            assert_eq!(snapshot.max_upload_bytes, Some(256 * 1024));
        }
        other => panic!("expected Connected, got {other:?}"),
    }

    let res_b = bob
        .connect(ConnectRequest {
            expected_fingerprint: Some(cert_fp.clone()),
            save_bookmark: false,
            bookmark_label: None,
            ..invite_request(&store, addr, "Bob").await
        })
        .await
        .expect("connect bob");
    assert!(matches!(res_b, ConnectResult::Connected { .. }));

    // 1. Live chat broadcast (Alice -> Bob)
    alice
        .send_chat_message(1, "hello encrypted chat".to_string(), None)
        .await
        .expect("send msg 1");

    let msg_a: ChatMessageView = next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::ChatMessage(m) if m.body == "hello encrypted chat" => Some(m),
        _ => None,
    })
    .await;
    assert!(msg_a.is_own);

    let msg_b: ChatMessageView = next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::ChatMessage(m) if m.id == msg_a.id => Some(m),
        _ => None,
    })
    .await;
    assert!(!msg_b.is_own);
    assert_eq!(msg_b.sender_nickname, "Alice");

    // 2. Unauthorized edit by Bob must yield ChatError without modifying the message
    bob.edit_chat_message(msg_a.id, "hijacked".to_string())
        .await
        .expect("send unauthorized edit");
    let err_msg = next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::ChatError { message } => Some(message),
        _ => None,
    })
    .await;
    assert!(err_msg.contains("author"));

    // 3. Authorized edit by Alice updates both clients
    alice
        .edit_chat_message(msg_a.id, "hello edited chat".to_string())
        .await
        .expect("send edit");
    let updated_b: ChatMessageView = next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::ChatMessageUpdated(m) if m.id == msg_a.id => Some(m),
        _ => None,
    })
    .await;
    assert_eq!(updated_b.body, "hello edited chat");
    assert!(updated_b.edited_at_unix_ms.is_some());

    // 4. Multi-chunk (>130 KiB) encrypted media upload + attach + download + save to disk
    let media_bytes: Vec<u8> = b"MUMINA_E2E_IMAGE_BYTES_"
        .iter()
        .copied()
        .cycle()
        .take(150 * 1024)
        .collect();
    let uploaded_meta = alice
        .upload_media_bytes(
            1,
            "diagram.png".to_string(),
            "image/png".to_string(),
            media_bytes.clone(),
        )
        .await
        .expect("upload 150 KiB media");
    assert_eq!(uploaded_meta.filename, "diagram.png");
    assert_eq!(uploaded_meta.mime_type, "image/png");
    assert_eq!(uploaded_meta.byte_len, media_bytes.len() as u64);

    alice
        .send_chat_message(
            1,
            "here is the diagram".to_string(),
            Some(uploaded_meta.media_id.clone()),
        )
        .await
        .expect("send media message");

    let media_msg_b: ChatMessageView = next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::ChatMessage(m) if !m.attachments.is_empty() => Some(m),
        _ => None,
    })
    .await;
    let att = media_msg_b
        .attachments
        .into_iter()
        .next()
        .expect("attachment present");
    assert_eq!(att.media_id, uploaded_meta.media_id);

    let downloaded = bob
        .download_media_bytes(&att.media_id)
        .await
        .expect("download media bytes");
    assert_eq!(downloaded.meta, uploaded_meta);
    assert_eq!(downloaded.bytes, media_bytes);

    let saved = bob
        .save_media_to_downloads(&att.media_id)
        .await
        .expect("save media to downloads");
    assert_eq!(saved.byte_len, media_bytes.len() as u64);
    let saved_disk = std::fs::read(&saved.path).expect("read saved download");
    assert_eq!(saved_disk, media_bytes);
    let control = mumina_client_core::TransferControl::new();
    control.pause();
    let observer = mumina_client_core::TransferObserver {
        control: Some(control.clone()),
        ..Default::default()
    };
    let (copy, other, cancelled) = tokio::join!(
        bob.save_media_to_downloads(&att.media_id),
        async {
            let result = bob.save_media_to_downloads(&att.media_id).await;
            control.cancel();
            result
        },
        bob.save_media_to_downloads_with_progress(&att.media_id, &observer)
    );
    let (copy, other) = (copy.unwrap(), other.unwrap());
    assert!(cancelled.is_err());
    assert_ne!(copy.path, other.path);
    for file in [copy.path, other.path] {
        assert_ne!(file, saved.path);
        assert_eq!(std::fs::read(file).unwrap(), media_bytes);
    }

    // 5. Oversized upload rejection (> max_upload_bytes) leaves session healthy
    let oversized = vec![0x42u8; 300 * 1024];
    let oversized_err = alice
        .upload_media_bytes(
            1,
            "too-big.bin".to_string(),
            "application/octet-stream".to_string(),
            oversized,
        )
        .await
        .expect_err("oversized upload must fail");
    assert!(oversized_err.to_string().contains("exceeds"));

    // Session still works after rejected upload
    bob.send_chat_message(1, "third message".to_string(), None)
        .await
        .expect("send third message");
    let third_msg = next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::ChatMessage(m) if m.body == "third message" => Some(m),
        _ => None,
    })
    .await;

    // 6. Soft-delete third message
    bob.delete_chat_message(third_msg.id)
        .await
        .expect("delete third message");
    let deleted_ev: ChatMessageDeletedEvent = next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::ChatMessageDeleted(d) if d.message_id == third_msg.id => Some(d),
        _ => None,
    })
    .await;
    assert_eq!(deleted_ev.channel_id, 1);

    // 7. Pagination before_id + limit
    let page1 = bob
        .fetch_chat_history(1, None, 2)
        .await
        .expect("fetch page 1");
    assert!(page1.has_more);
    assert_eq!(page1.messages.len(), 2);
    assert_eq!(page1.messages[0].id, media_msg_b.id);
    assert_eq!(page1.messages[1].id, third_msg.id);
    assert!(page1.messages[1].deleted_at_unix_ms.is_some());

    let page2 = bob
        .fetch_chat_history(1, Some(page1.messages[0].id), 2)
        .await
        .expect("fetch page 2");
    assert!(!page2.has_more);
    assert_eq!(page2.messages.len(), 1);
    assert_eq!(page2.messages[0].body, "hello edited chat");

    use mumina_protocol::HistoryQuery;
    let mid = media_msg_b.id;
    let around = bob
        .query_chat_history(1, HistoryQuery::Around(mid), 3)
        .await
        .unwrap();
    assert_eq!(around.messages.len(), 3);
    assert_eq!(around.messages[1].id, mid);
    let after = bob
        .query_chat_history(1, HistoryQuery::After(mid), 1)
        .await
        .unwrap();
    assert_eq!(after.messages[0].id, third_msg.id);
    let hits = bob
        .query_chat_history(
            1,
            HistoryQuery::Search {
                query: "edietd hello".into(),
                before: None,
            },
            5,
        )
        .await
        .unwrap();
    assert_eq!(hits.messages, page2.messages);
    use mumina_protocol::{ChatPost, SocialEvent};
    let old_id = bob.snapshot().await.session_id;
    let rename = |name: &str| AccountRequest::SetDisplayName {
        display_name: name.into(),
    };
    bob.account_request(rename("Bobby")).await.unwrap();
    next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::StateChanged(s)
            if s.peers
                .iter()
                .any(|p| Some(p.session_id) == old_id && p.nickname == "Bobby") =>
        {
            Some(())
        }
        _ => None,
    })
    .await;
    let post = ChatPost {
        client_id: mumina_client_core::new_message_id(),
        channel_id: 1,
        body: "@Alice thanks".into(),
        attachment_ids: vec![],
        reply_to: Some(msg_a.id),
        mentions: vec![],
    };
    let snap = bob.snapshot().await;
    let receipt = bob
        .send_post_to(
            snap.server_fingerprint.unwrap(),
            &snap.identity_fingerprint,
            post.clone(),
        )
        .await
        .unwrap();
    assert_eq!(bob.send_post(post.clone()).await.unwrap(), receipt);
    assert!(
        bob.send_post(ChatPost {
            client_id: mumina_client_core::new_message_id(),
            reply_to: Some(-1),
            ..post.clone()
        })
        .await
        .is_err()
    );
    let reply = next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::ChatMessage(m) if m.reply.is_some() => Some(m),
        _ => None,
    })
    .await;
    assert_eq!(
        reply.reply.as_ref().unwrap().excerpt.as_deref(),
        Some("hello edited chat")
    );
    assert_eq!(reply.id, receipt);
    assert!(reply.mentioned);
    assert_eq!(reply.sender_nickname, "Bobby");
    alice.account_request(rename("Ally")).await.unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    png.extend_from_slice(&[134; 64]);
    bob.set_server_emoji("wave".into(), 0, vec![png.clone()])
        .await
        .unwrap();
    next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::Social(SocialEvent::Emoji(e))
            if e.name == "wave" && e.frame_delay_ms == 0 && e.frames == vec![png.clone()] =>
        {
            Some(())
        }
        _ => None,
    })
    .await;
    // Animated video emoji (50 frames @ 100ms = 5s)
    let anim_frames = vec![png.clone(); 5];
    bob.set_server_emoji("dance".into(), 100, anim_frames.clone())
        .await
        .unwrap();
    next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::Social(SocialEvent::Emoji(e))
            if e.name == "dance" && e.frame_delay_ms == 100 && e.frames == anim_frames =>
        {
            Some(())
        }
        _ => None,
    })
    .await;
    // Typing indicator broadcast (start & stop)
    bob.set_typing(1, true).await.unwrap();
    next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::Social(SocialEvent::Typing {
            channel_id: 1,
            typing: true,
            ref nickname,
            ..
        }) if nickname == "Bobby" => Some(()),
        _ => None,
    })
    .await;
    bob.set_typing(1, false).await.unwrap();
    next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::Social(SocialEvent::Typing {
            channel_id: 1,
            typing: false,
            ..
        }) => Some(()),
        _ => None,
    })
    .await;
    // Edit history for msg_a (edited from "hello encrypted chat" to "hello edited chat")
    let edits = bob.fetch_edit_history(msg_a.id).await.unwrap();
    assert_eq!(edits.len(), 1);
    assert_eq!(edits[0].body, "hello encrypted chat");
    alice
        .set_reaction(1, reply.id, ":wave:".into(), true)
        .await
        .unwrap();
    next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::Social(SocialEvent::Reactions {
            message_id,
            reactions,
            ..
        }) if message_id == reply.id && reactions[0].users.len() == 1 => Some(()),
        _ => None,
    })
    .await;
    alice
        .set_reaction(1, reply.id, ":wave:".into(), true)
        .await
        .unwrap();
    alice.set_chat_pin(1, reply.id, true).await.unwrap();
    next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::PinChanged {
            message_id,
            pinned: true,
            ..
        } if message_id == reply.id => Some(()),
        _ => None,
    })
    .await;
    let avatar = vec![42; mumina_protocol::AVATAR_BYTES];
    bob.set_avatar(avatar.clone()).await.unwrap();

    next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::AvatarChanged { rgba, .. } if rgba == avatar => Some(()),
        _ => None,
    })
    .await;
    // Multi-attachment post (2 files in one message, sent by Bob so Alice still has unreads on reconnect)
    let att2 = bob
        .upload_media_bytes(1, "second.txt".into(), "text/plain".into(), b"two".to_vec())
        .await
        .expect("upload second attachment");
    let multi_id = bob
        .send_post(ChatPost {
            client_id: mumina_client_core::new_message_id(),
            channel_id: 1,
            body: "two files".into(),
            attachment_ids: vec![uploaded_meta.media_id.clone(), att2.media_id.clone()],
            reply_to: None,
            mentions: vec![],
        })
        .await
        .expect("send multi-attachment post");
    let multi_msg = next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::ChatMessage(m) if m.id == multi_id => Some(m),
        _ => None,
    })
    .await;
    assert_eq!(multi_msg.attachments.len(), 2);

    // Channel reorder
    alice.reorder_channels(vec![2, 1]).await.unwrap();
    next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::StateChanged(s)
            if s.channels.len() >= 2 && s.channels[0].id == 2 && s.channels[1].id == 1 =>
        {
            Some(())
        }
        _ => None,
    })
    .await;

    // 8. Server restart persistence check on same data_dir
    alice.disconnect().await;
    bob.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = server_handle.await;

    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let server2 = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("rebind server");
    let addr2 = server2.local_addr().expect("local_addr 2");
    let (shutdown_tx2, shutdown_rx2) = watch::channel(false);
    let server_handle2 = tokio::spawn(async move { server2.run(shutdown_rx2).await });

    let mut avatar_events = alice.subscribe_events();
    let reconnect = alice
        .connect(ConnectRequest {
            expected_fingerprint: Some(cert_fp),
            save_bookmark: false,
            bookmark_label: None,
            ..request(addr2, ConnectCredential::Enrolled)
        })
        .await
        .expect("reconnect alice");
    assert!(matches!(reconnect, ConnectResult::Connected { .. }));

    let persisted = alice
        .fetch_chat_history(1, None, 10)
        .await
        .expect("fetch persisted history");
    assert_eq!(persisted.messages.len(), 5);
    assert!(persisted.messages[3].mentioned);
    assert_eq!(persisted.messages[3].reactions[0].users.len(), 1);
    assert_eq!(persisted.messages[3].reactions[0].names, ["Ally"]);
    assert_eq!(persisted.messages[4].attachments.len(), 2);
    // Persisted channel order after restart
    let snap_after = alice.snapshot().await;
    assert_eq!(snap_after.channels[0].id, 2);
    assert_eq!(snap_after.channels[1].id, 1);
    // Server sends AvatarChanged, then EmojiCatalog, then ReadState on connect.
    next_event_matching(&mut avatar_events, |ev| match ev {
        ControllerEvent::AvatarChanged { rgba, .. } if rgba == avatar => Some(()),
        _ => None,
    })
    .await;
    let catalog = next_event_matching(&mut avatar_events, |ev| match ev {
        ControllerEvent::Social(SocialEvent::EmojiCatalog(list)) => Some(list),
        _ => None,
    })
    .await;
    assert!(catalog.iter().any(|e| e.name == "wave"));
    assert!(catalog.iter().any(|e| e.name == "dance"));
    next_event_matching(&mut avatar_events, |ev| match ev {
        ControllerEvent::Social(SocialEvent::ReadState(states))
            if states
                .iter()
                .any(|s| s.channel_id == 1 && s.unread_count >= 1 && s.mention_count >= 1) =>
        {
            Some(())
        }
        _ => None,
    })
    .await;
    alice
        .fetch_emojis(vec!["wave".to_string()])
        .await
        .expect("fetch uncached emoji");
    next_event_matching(&mut avatar_events, |ev| match ev {
        ControllerEvent::Social(SocialEvent::Emoji(e))
            if e.name == "wave" && !e.frames.is_empty() =>
        {
            Some(())
        }
        _ => None,
    })
    .await;
    alice.mark_channel_read(1, multi_id).await.unwrap();
    next_event_matching(&mut avatar_events, |ev| match ev {
        ControllerEvent::Social(SocialEvent::ReadState(states))
            if states
                .iter()
                .any(|s| s.channel_id == 1 && s.unread_count == 0 && s.mention_count == 0) =>
        {
            Some(())
        }
        _ => None,
    })
    .await;
    alice
        .set_reaction(1, reply.id, ":wave:".into(), false)
        .await
        .unwrap();
    assert!(
        alice.fetch_chat_history(1, None, 1).await.unwrap().messages[0]
            .reactions
            .is_empty()
    );
    let pins = alice
        .query_chat_history(1, HistoryQuery::Pinned(None), 10)
        .await
        .unwrap();
    assert_eq!(pins.messages.len(), 1);
    assert!(pins.messages[0].pinned);
    assert_eq!(pins.messages[0].reply, reply.reply);
    alice.delete_chat_message(msg_a.id).await.unwrap();
    let pins = alice
        .query_chat_history(1, HistoryQuery::Pinned(None), 10)
        .await
        .unwrap();
    assert_eq!(pins.messages[0].reply.as_ref().unwrap().excerpt, None);
    alice.set_chat_pin(1, reply.id, false).await.unwrap();
    assert!(
        alice
            .query_chat_history(1, HistoryQuery::Pinned(None), 10)
            .await
            .unwrap()
            .messages
            .is_empty()
    );
    assert_eq!(persisted.messages[0].body, "hello edited chat");
    assert_eq!(persisted.messages[1].body, "here is the diagram");
    let persisted_att = persisted.messages[1]
        .attachments
        .first()
        .expect("persisted attachment");
    assert_eq!(persisted_att.media_id, uploaded_meta.media_id);
    assert!(persisted.messages[2].deleted_at_unix_ms.is_some());

    let re_downloaded = alice
        .download_media_bytes(&persisted_att.media_id)
        .await
        .expect("download persisted media after restart");
    assert_eq!(re_downloaded.bytes, media_bytes);

    alice.disconnect().await;
    let _ = shutdown_tx2.send(true);
    let _ = server_handle2.await;

    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

#[tokio::test]
async fn admin_moderation_mute_move_and_kick() {
    let srv_dir = temp_dir("mod-srv");
    let dir_a = temp_dir("mod-alice");
    let dir_b = temp_dir("mod-bob");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);

    let alice = ClientController::open_in_dir(&dir_a).expect("open alice");
    let bob = ClientController::open_in_dir(&dir_b).expect("open bob");

    let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("cert");
    let cert_fp = format_cert_fingerprint(&cert.fingerprint_sha256);

    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server =
        MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone()).expect("bind");
    let addr = server.local_addr().expect("addr");
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let handle = tokio::spawn(server.run(shutdown_rx));

    let as_admin = admin_request(&store, addr, "Alice").await;
    let as_member = invite_request(&store, addr, "Bob").await;
    for (client, request) in [(&alice, as_admin), (&bob, as_member)] {
        let res = client
            .connect(ConnectRequest {
                expected_fingerprint: Some(cert_fp.clone()),
                ..request
            })
            .await
            .expect("connect");
        assert!(matches!(res, ConnectResult::Connected { .. }));
    }

    let bob_sid = bob.snapshot().await.session_id.expect("bob sid");
    let mut rx_a = alice.subscribe_events();
    let mut rx_b = bob.subscribe_events();

    // Non-admin (Bob) cannot server-mute Alice.
    let alice_sid = alice.snapshot().await.session_id.expect("alice sid");
    bob.server_mute_peer(alice_sid, true).await.unwrap();
    next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::ChatError { message } if message.contains("admin") => Some(()),
        _ => None,
    })
    .await;

    // Admin (Alice) server-mutes Bob.
    alice.server_mute_peer(bob_sid, true).await.unwrap();
    next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::StateChanged(s)
            if s.peers
                .iter()
                .any(|p| p.session_id == bob_sid && p.server_muted) =>
        {
            Some(())
        }
        _ => None,
    })
    .await;

    // Admin deletes Bob's message. Bob cannot do that to hers.
    bob.send_chat_message(1, "spam".into(), None).await.unwrap();
    alice
        .send_chat_message(1, "rules".into(), None)
        .await
        .unwrap();
    let mut posted = Vec::new();
    while posted.len() < 2 {
        posted.push(
            next_event_matching(&mut rx_b, |ev| match ev {
                ControllerEvent::ChatMessage(m) => Some((m.id, m.is_own)),
                _ => None,
            })
            .await,
        );
    }
    let id_of = |own| posted.iter().find(|m| m.1 == own).expect("message").0;
    bob.delete_chat_message(id_of(false)).await.unwrap();
    next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::ChatError { message } if message.contains("permission") => Some(()),
        _ => None,
    })
    .await;
    alice.delete_chat_message(id_of(true)).await.unwrap();
    next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::ChatMessageDeleted(gone) if gone.message_id == id_of(true) => Some(()),
        _ => None,
    })
    .await;

    // Admin moves Bob into channel 2.
    alice.move_peer(bob_sid, Some(2)).await.unwrap();
    next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::StateChanged(s) if s.current_channel_id == Some(2) => Some(()),
        _ => None,
    })
    .await;

    assert!(
        bob.snapshot().await.self_muted,
        "a move from outside voice must never open the microphone"
    );

    // Admin kicks Bob; Bob receives kick notice and disconnects without auto-reconnecting.
    alice
        .kick_peer(bob_sid, Some("testing kick".into()))
        .await
        .unwrap();
    next_event_matching(&mut rx_b, |ev| match ev {
        ControllerEvent::ChatError { message } if message.contains("testing kick") => Some(()),
        _ => None,
    })
    .await;
    next_event_matching(&mut rx_a, |ev| match ev {
        ControllerEvent::StateChanged(s) if !s.peers.iter().any(|p| p.session_id == bob_sid) => {
            Some(())
        }
        _ => None,
    })
    .await;

    alice.disconnect().await;
    bob.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = handle.await;
    let _ = std::fs::remove_dir_all(&srv_dir);
    let _ = std::fs::remove_dir_all(&dir_a);
    let _ = std::fs::remove_dir_all(&dir_b);
}

#[tokio::test]
async fn an_upload_batch_never_continues_on_another_server() {
    let dir = temp_dir("batch-client");
    let _ = std::fs::remove_dir_all(&dir);
    let alice = ClientController::open_in_dir(&dir).expect("open alice");

    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let mut servers = Vec::new();
    let mut requests = Vec::new();
    for name in ["batch-first", "batch-second"] {
        let srv_dir = temp_dir(name);
        let _ = std::fs::remove_dir_all(&srv_dir);
        let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("cert");
        let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone());
        cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
        let store = open_store(&cfg);
        let server = MuminaServer::bind(cfg, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
            .expect("bind");
        let addr = server.local_addr().expect("addr");
        requests.push(ConnectRequest {
            expected_fingerprint: Some(format_cert_fingerprint(&cert.fingerprint_sha256)),
            ..invite_request(&store, addr, "Alice").await
        });
        servers.push((srv_dir, tokio::spawn(server.run(shutdown_rx.clone()))));
    }
    let second = requests.pop().expect("second request");
    let first = requests.pop().expect("first request");

    assert!(matches!(
        alice.connect(first).await.expect("connect first"),
        ConnectResult::Connected { .. }
    ));
    let snapshot = alice.snapshot().await;
    let server = snapshot.server_fingerprint.expect("fingerprint");
    let identity = snapshot.identity_fingerprint;
    let batch = alice
        .chat_upload_batch(server, &identity)
        .await
        .expect("batch");
    let upload = |name: &str| {
        batch.upload_media_bytes(1, name.into(), "image/png".into(), name.as_bytes().to_vec())
    };
    let sent = upload("one.png").await.expect("first file");

    // The user switches servers between two files. Channel 1 exists there as well.
    assert!(matches!(
        alice.connect(second).await.expect("connect second"),
        ConnectResult::Connected { .. }
    ));
    assert!(upload("two.png").await.is_err());
    assert!(alice.chat_upload_batch(server, &identity).await.is_err());
    let post = mumina_protocol::ChatPost {
        client_id: mumina_client_core::new_message_id(),
        channel_id: 1,
        body: "caption".into(),
        attachment_ids: vec![sent.media_id],
        reply_to: None,
        mentions: vec![],
    };
    assert!(alice.send_post_to(server, &identity, post).await.is_err());
    let history = alice
        .fetch_chat_history(1, None, 10)
        .await
        .expect("history");
    assert!(history.messages.is_empty());

    alice.disconnect().await;
    let _ = shutdown_tx.send(true);
    for (srv_dir, handle) in servers {
        let _ = handle.await;
        let _ = std::fs::remove_dir_all(&srv_dir);
    }
    let _ = std::fs::remove_dir_all(&dir);
}
