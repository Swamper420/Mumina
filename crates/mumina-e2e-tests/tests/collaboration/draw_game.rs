//! End-to-end Draw & Guess over a real loopback server with two headless controllers: open a room
//! and join it from the list, submit custom words, start, choose, draw (canvas mirrored on the
//! guesser), guess, scores, and a room that closes once everybody left.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::time::Duration;

use super::support::open_store;
use super::{connect, games_in_dir};
use mumina_crypto::format_cert_fingerprint;
use mumina_draw::wire::{
    DrawChatKind, DrawGamePhase, DrawGameRequest, DrawOp, DrawRoomSummary, DrawWordListDraft,
    DrawWordListRequest, DrawWordListResponse,
};
use mumina_games_client::{DrawGameView, GamesClient};
use mumina_net::generate_self_signed_cert;
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::watch;

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!("mumina-draw-game-{tag}-{}", std::process::id()))
}

fn client(tag: &str) -> GamesClient {
    let dir = temp_dir(tag);
    let _ = std::fs::remove_dir_all(&dir);
    games_in_dir(&dir)
}

/// The room list once `test` holds for it.
async fn wait_rooms(
    games: &GamesClient,
    what: &str,
    test: impl Fn(&[DrawRoomSummary]) -> bool,
) -> Vec<DrawRoomSummary> {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let rooms = games.snapshot().await.draw_rooms;
        if test(&rooms) {
            return rooms;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for {what}: {rooms:#?}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

async fn wait_view<F>(games: &GamesClient, what: &str, mut pred: F) -> DrawGameView
where
    F: FnMut(&DrawGameView) -> bool,
{
    let deadline = tokio::time::Instant::now() + Duration::from_secs(5);
    loop {
        let view = games.draw_game_view().await;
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
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let srv_dir = temp_dir("server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
    let server = MuminaServer::bind(cfg, cert.cert_der, cert.key_pkcs8_der).expect("bind");
    let port = server.local_addr().expect("addr").port();
    let (shutdown_tx, shutdown_rx) = watch::channel(false);
    let server_handle = tokio::spawn(async move { server.run(shutdown_rx).await });

    let ann = client("ann");
    let bo = client("bo");
    connect(ann.controller(), &store, port, "Ann", &fingerprint).await;
    connect(bo.controller(), &store, port, "Bo", &fingerprint).await;

    // Ann opens a room; Bo finds it in the list and joins.
    ann.create_draw_room("  Friday night ".into())
        .await
        .expect("create");
    wait_view(&ann, "Ann's lobby", |v| v.state.is_some()).await;
    let listed = wait_rooms(&bo, "Ann's room", |rooms| !rooms.is_empty()).await;
    assert_eq!(listed.len(), 1);
    assert_eq!(
        (listed[0].name.as_str(), listed[0].host_name.as_str()),
        ("Friday night", "Ann")
    );
    let room_id = listed[0].room_id;
    let idle = bo.draw_game_request(DrawGameRequest::Start).await;
    assert!(idle.is_err(), "Bo is in no room yet");
    bo.join_draw_room(room_id).await.expect("join");
    wait_view(&ann, "two players", |v| {
        v.state.as_ref().is_some_and(|s| s.players.len() == 2)
    })
    .await;
    wait_view(&bo, "Bo's lobby", |v| v.state.is_some()).await;
    assert_eq!(bo.snapshot().await.draw_room_id, Some(room_id));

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

    // Ann goes to a room of her own, and Bo hosts the old one.
    ann.create_draw_room(String::new()).await.expect("create");
    let view = wait_view(&bo, "Bo hosting", |v| {
        v.state.as_ref().is_some_and(|s| s.players.len() == 1)
    })
    .await;
    let own = bo.controller().snapshot().await.session_id;
    assert_eq!(view.state.map(|s| s.host_session_id), own);
    bo.refresh_draw_rooms().await.expect("refresh");
    wait_rooms(&bo, "both rooms", |rooms| rooms.len() == 2).await;

    // A room closes with its last player.
    bo.leave_draw_game().await;
    assert!(bo.draw_game_view().await.state.is_none());
    let left = wait_rooms(&bo, "the closed room to go", |rooms| rooms.len() == 1).await;
    assert_ne!(left[0].room_id, room_id);
    let closed = bo.join_draw_room(room_id).await;
    assert!(closed.is_err_and(|text| text.contains("closed")));
    assert_eq!(bo.snapshot().await.draw_room_id, None);
    // So does the end of its host's connection.
    ann.controller().disconnect().await;
    assert_eq!(ann.snapshot().await.draw_room_id, None);
    wait_rooms(&bo, "no rooms", <[_]>::is_empty).await;
    bo.controller().disconnect().await;
    let _ = shutdown_tx.send(true);
    let _ = server_handle.await;
    for tag in ["server", "ann", "bo"] {
        let _ = std::fs::remove_dir_all(temp_dir(tag));
    }
}

#[tokio::test]
async fn saved_word_list_survives_restart_and_supplies_the_game() {
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).unwrap();
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let srv_dir = temp_dir("list-server");
    let _ = std::fs::remove_dir_all(&srv_dir);
    let mut cfg = ServerConfig::default_with_data_dir(srv_dir);
    cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&cfg);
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
    let bo = client("list-bo");
    connect(bo.controller(), &store, port, "Bo", &fingerprint).await;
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
    bo.controller().disconnect().await;
    stop.send(true).unwrap();
    server.await.unwrap().unwrap();

    let (port, stop, server) = start_server();
    let ann = client("list-ann");
    connect(bo.controller(), &store, port, "Bo", &fingerprint).await;
    connect(ann.controller(), &store, port, "Ann", &fingerprint).await;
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

    ann.create_draw_room("Taide".into()).await.unwrap();
    let view = wait_view(&ann, "lobby", |v| v.state.is_some()).await;
    let room_id = view.state.as_ref().unwrap().room_id;
    bo.join_draw_room(room_id).await.unwrap();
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

    ann.controller().disconnect().await;
    bo.controller().disconnect().await;
    stop.send(true).unwrap();
    server.await.unwrap().unwrap();
    for tag in ["list-server", "list-ann", "list-bo"] {
        let _ = std::fs::remove_dir_all(temp_dir(tag));
    }
}
