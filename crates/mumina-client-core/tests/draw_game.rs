//! End-to-end Draw & Guess over a real loopback server with two headless controllers:
//! open + join from a channel, submit custom words, start, choose, draw (canvas mirrored on
//! the guesser), guess, scores, and leaving closes the game listing.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use mumina_client_core::{
    ClientController, ConnectRequest, ConnectResult, DrawGameRequest, DrawGameView,
};
use mumina_crypto::{format_cert_fingerprint, hash_password};
use mumina_net::generate_self_signed_cert;
use mumina_protocol::{
    DrawChatKind, DrawGamePhase, DrawOp, DrawWordListDraft, DrawWordListRequest,
    DrawWordListResponse,
};
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-draw-game-{tag}-{}", std::process::id()))
}

async fn controller(tag: &str, nickname: &str) -> ClientController {
    let dir = temp_dir(tag);
    let _ = std::fs::remove_dir_all(&dir);
    let ctrl = ClientController::open_in_dir(&dir).expect("open controller");
    let mut settings = ctrl.settings().await;
    settings.nickname = nickname.to_string();
    ctrl.update_settings(settings).await.expect("settings");
    ctrl
}

async fn connect(ctrl: &ClientController, port: u16, password: &str, fingerprint: &str) {
    let result = ctrl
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
    assert!(matches!(result, ConnectResult::Connected { .. }));
}

async fn wait_view<F>(ctrl: &ClientController, what: &str, mut pred: F) -> DrawGameView
where
    F: FnMut(&DrawGameView) -> bool,
{
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let view = ctrl.draw_game_view().await;
        if pred(&view) {
            return view;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for {what}: {view:#?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn two_players_draw_and_guess_over_loopback() {
    let password = "draw-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .expect("hash task")
        .expect("argon2 hash");
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let srv_dir = temp_dir("server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir.clone(), pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind");
    let port = server.local_addr().expect("addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let ann = controller("ann", "Ann").await;
    let bo = controller("bo", "Bo").await;
    connect(&ann, port, password, &fingerprint).await;
    connect(&bo, port, password, &fingerprint).await;
    let channel_id = ann.snapshot().await.channels[0].id;

    // Ann opens a game; Bo sees the listing and joins.
    ann.draw_game_request(DrawGameRequest::Create { channel_id })
        .await
        .expect("create");
    wait_view(&ann, "Ann's lobby", |v| v.state.is_some()).await;
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while bo.snapshot().await.draw_games.is_empty() {
        assert!(
            tokio::time::Instant::now() < deadline,
            "listing never reached Bo"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    let listed = &bo.snapshot().await.draw_games[0];
    assert_eq!(
        (listed.channel_id, listed.host_nickname.as_str()),
        (channel_id, "Ann")
    );
    bo.draw_game_request(DrawGameRequest::Join { channel_id })
        .await
        .expect("join");
    wait_view(&ann, "two players", |v| {
        v.state.as_ref().is_some_and(|s| s.players.len() == 2)
    })
    .await;
    assert_eq!(bo.snapshot().await.draw_game_channel_id, Some(channel_id));

    // Bo's custom word is the only one Ann (who draws first) is offered.
    bo.draw_game_request(DrawGameRequest::SubmitWords {
        words: vec!["Lava Lamp".to_string()],
    })
    .await
    .expect("submit");
    wait_view(&bo, "Bo's word list", |v| {
        v.state.as_ref().is_some_and(|s| s.my_words.len() == 1)
    })
    .await;
    let mut settings = ann.draw_game_view().await.state.expect("state").settings;
    settings.custom_words_only = true;
    ann.draw_game_request(DrawGameRequest::Configure { settings })
        .await
        .expect("configure");
    ann.draw_game_request(DrawGameRequest::Start)
        .await
        .expect("start");
    let view = wait_view(&ann, "word choice", |v| {
        v.state.as_ref().is_some_and(
            |s| matches!(&s.phase, DrawGamePhase::Choosing { choices, .. } if !choices.is_empty()),
        )
    })
    .await;
    let Some(DrawGamePhase::Choosing { choices, .. }) = view.state.map(|s| s.phase) else {
        unreachable!();
    };
    assert_eq!(choices, vec!["Lava Lamp".to_string()]);
    ann.draw_game_request(DrawGameRequest::ChooseWord { index: 0 })
        .await
        .expect("choose");

    // Bo sees a masked hint, never the word.
    let view = wait_view(&bo, "drawing phase", |v| {
        matches!(
            v.state.as_ref().map(|s| &s.phase),
            Some(DrawGamePhase::Drawing { .. })
        )
    })
    .await;
    let Some(DrawGamePhase::Drawing { hint, word, .. }) = view.state.map(|s| s.phase) else {
        unreachable!();
    };
    assert_eq!((hint.as_str(), word), ("____ ____", None));

    // Ann draws a stroke in two batches, undoes and redoes it; Bo's canvas mirrors hers.
    let ops = [
        vec![DrawOp::Stroke {
            color: 0x33_66CC,
            points: vec![400, 400, 32, 800, 600, 32],
        }],
        vec![
            DrawOp::Extend {
                points: vec![1_200, 900, 32, 1_200, 900, 32],
            },
            DrawOp::Fill {
                x: 10,
                y: 10,
                color: 0xFF_EE00,
            },
            DrawOp::Undo,
        ],
    ];
    for batch in ops {
        ann.draw_game_request(DrawGameRequest::Draw { ops: batch })
            .await
            .expect("draw");
    }
    let ann_canvas = ann.draw_game_view().await.canvas_ops;
    let bo_view = wait_view(&bo, "mirrored canvas", |v| v.canvas_ops == ann_canvas).await;
    assert_eq!(bo_view.canvas_ops.len(), 3, "stroke + redoable fill + undo");

    // A wrong guess is public; the right one ends the turn (only two players).
    bo.draw_game_request(DrawGameRequest::Guess {
        text: "volcano".to_string(),
    })
    .await
    .expect("guess");
    bo.draw_game_request(DrawGameRequest::Guess {
        text: "lava lamp".to_string(),
    })
    .await
    .expect("guess");
    let view = wait_view(&ann, "reveal", |v| {
        matches!(
            v.state.as_ref().map(|s| &s.phase),
            Some(DrawGamePhase::Reveal { .. })
        )
    })
    .await;
    assert!(
        view.chat
            .iter()
            .any(|c| c.kind == DrawChatKind::Guess && c.text == "volcano")
    );
    assert!(view.chat.iter().any(|c| c.kind == DrawChatKind::Correct));
    let state = view.state.expect("state");
    assert!(state.players.iter().all(|p| p.score > 0), "{state:#?}");

    // Errors come back as game chat.
    bo.draw_game_request(DrawGameRequest::Start)
        .await
        .expect("send");
    wait_view(&bo, "host-only error", |v| {
        v.chat.iter().any(|c| c.kind == DrawChatKind::Error)
    })
    .await;

    // Both leave: the game closes for everyone.
    ann.leave_draw_game().await;
    bo.leave_draw_game().await;
    assert!(bo.draw_game_view().await.state.is_none());
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    while !ann.snapshot().await.draw_games.is_empty() {
        assert!(tokio::time::Instant::now() < deadline, "game never closed");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }

    ann.disconnect().await;
    bo.disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = server_handle.await;
    for tag in ["server", "ann", "bo"] {
        let _ = std::fs::remove_dir_all(temp_dir(tag));
    }
}

#[tokio::test]
async fn saved_word_list_survives_restart_and_supplies_the_game() {
    let password = "list-secret";
    let pw_hash = tokio::task::spawn_blocking(move || hash_password(password))
        .await
        .unwrap()
        .unwrap();
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).unwrap();
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let srv_dir = temp_dir("list-server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir, pw_hash);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let start_server = || {
        let server = MuminaServer::bind(
            cfg.clone(),
            cert.cert_der.clone(),
            cert.key_pkcs8_der.clone(),
        )
        .unwrap();
        let port = server.local_addr().unwrap().port();
        let (shutdown, rx) = watch::channel(false);
        (port, shutdown, tokio::spawn(server.run(rx)))
    };

    let (port, stop, server) = start_server();
    let bo = controller("list-bo", "Bo").await;
    connect(&bo, port, password, &fingerprint).await;
    let save = |version, word: &str| DrawWordListRequest::Save {
        version,
        draft: DrawWordListDraft {
            name: "Arjen sanat".into(),
            language: "Suomi".into(),
            words: vec![word.into(), word.to_uppercase()],
        },
    };
    let DrawWordListResponse::Catalog(created) = bo
        .draw_word_list_request(save(None, "sähkö"))
        .await
        .unwrap()
    else {
        panic!("catalog after creation");
    };
    let version = created[0].version;
    assert_eq!(created[0].word_count, 1);
    bo.disconnect().await;
    stop.send(true).unwrap();
    server.await.unwrap().unwrap();

    let (port, stop, server) = start_server();
    let ann = controller("list-ann", "Ann").await;
    connect(&bo, port, password, &fingerprint).await;
    connect(&ann, port, password, &fingerprint).await;
    let DrawWordListResponse::Catalog(persisted) = ann
        .draw_word_list_request(DrawWordListRequest::List)
        .await
        .unwrap()
    else {
        panic!("catalog after restarting");
    };
    assert_eq!(persisted[0].version, version);
    assert_eq!(persisted[0].language, "Suomi");
    assert!(!persisted[0].can_edit);
    let edit = DrawWordListRequest::Edit { id: version.id };
    assert!(ann.draw_word_list_request(edit.clone()).await.is_err());
    assert!(
        ann.draw_word_list_request(save(Some(version), "unauthorized"))
            .await
            .is_err()
    );
    let DrawWordListResponse::Draft { draft, .. } = bo.draw_word_list_request(edit).await.unwrap()
    else {
        panic!("owner can edit after restarting");
    };
    assert_eq!(draft.words, vec!["sähkö"]);
    bo.draw_word_list_request(save(Some(version), "jäätelö"))
        .await
        .unwrap();
    assert!(
        bo.draw_word_list_request(save(Some(version), "stale"))
            .await
            .is_err()
    );

    let channel_id = ann.snapshot().await.channels[0].id;
    ann.draw_game_request(DrawGameRequest::Create { channel_id })
        .await
        .unwrap();
    let view = wait_view(&ann, "lobby", |v| v.state.is_some()).await;
    bo.draw_game_request(DrawGameRequest::Join { channel_id })
        .await
        .unwrap();
    wait_view(&ann, "two players", |v| {
        v.state.as_ref().is_some_and(|s| s.players.len() == 2)
    })
    .await;
    let mut settings = view.state.unwrap().settings;
    settings.word_list_id = Some(version.id);
    ann.draw_game_request(DrawGameRequest::Configure { settings })
        .await
        .unwrap();
    ann.draw_game_request(DrawGameRequest::Start).await.unwrap();
    let view = wait_view(&ann, "saved list prompts", |v| {
        matches!(
            v.state.as_ref().map(|s| &s.phase),
            Some(DrawGamePhase::Choosing { .. })
        )
    })
    .await;
    assert!(
        matches!(view.state.unwrap().phase, DrawGamePhase::Choosing { choices, .. } if choices == ["jäätelö"])
    );
    let peer = wait_view(&bo, "guesser's choosing phase", |v| {
        matches!(
            v.state.as_ref().map(|s| &s.phase),
            Some(DrawGamePhase::Choosing { .. })
        )
    })
    .await;
    assert!(
        matches!(peer.state.unwrap().phase, DrawGamePhase::Choosing { choices, .. } if choices.is_empty())
    );
    ann.draw_game_request(DrawGameRequest::ChooseWord { index: 0 })
        .await
        .unwrap();
    wait_view(&bo, "drawing", |v| {
        matches!(
            v.state.as_ref().map(|s| &s.phase),
            Some(DrawGamePhase::Drawing { .. })
        )
    })
    .await;
    bo.draw_game_request(DrawGameRequest::Guess {
        text: "JA\u{308}A\u{308}TELÖ".into(),
    })
    .await
    .unwrap();
    wait_view(&ann, "correct multilingual guess", |v| {
        v.chat.iter().any(|c| c.kind == DrawChatKind::Correct)
    })
    .await;

    ann.disconnect().await;
    bo.disconnect().await;
    stop.send(true).unwrap();
    server.await.unwrap().unwrap();
    for tag in ["list-server", "list-ann", "list-bo"] {
        let _ = std::fs::remove_dir_all(temp_dir(tag));
    }
}
