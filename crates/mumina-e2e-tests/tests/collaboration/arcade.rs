//! A game from the arcade folder of a real server, played with the app's own player. Both halves
//! are a few lines of WebAssembly text.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::{connect, support::open_store};
use mumina_arcade_client::mumina_arcade::abi::{ClientEvent, Screen};
use mumina_arcade_client::mumina_arcade::package::Package;
use mumina_arcade_client::mumina_arcade::wire::Place;
use mumina_arcade_client::mumina_arcade::{ARCADE_API, Manifest, Rooms};
use mumina_arcade_client::{Arcade, Choice, Lobby, Play, Request, Shell, Status};
use mumina_client_core::ClientController;
use mumina_crypto::format_cert_fingerprint;
use mumina_net::generate_self_signed_cert;
use mumina_protocol::{AdminReply, AdminRequest};
use mumina_server::{MuminaServer, ServerConfig};
use tokio::sync::{Notify, watch};

/// Tells everybody "hi" whenever something happens.
const SERVER: &str = r#"(module
  (import "mumina_arcade" "call" (func $call (param i32 i32) (result i32)))
  (memory (export "memory") 32)
  (data (i32.const 0) "\a1\64Send\a3\62to\68Everyone\64data\42hi\66latest\f4")
  (func (export "arcade_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "arcade_event") (param i32 i32) (result i32)
    (drop (call $call (i32.const 0) (i32.const 35)))
    (i32.const 0)))"#;

/// Shows four white pixels once the server says something, and closes with any key. An event
/// starts with its name: byte 2 is `M` of `Message` or `K` of `Key`.
const CLIENT: &str = r#"(module
  (import "mumina_arcade" "call" (func $call (param i32 i32) (result i32)))
  (import "mumina_arcade" "present" (func $present (param i32 i32 i32)))
  (memory (export "memory") 32)
  (data (i32.const 0) "\65Close")
  (data (i32.const 16) "\ff\ff\ff\ff\ff\ff\ff\ff\ff\ff\ff\ff\ff\ff\ff\ff")
  (func (export "arcade_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "arcade_event") (param $at i32) (param i32) (result i32)
    (if (i32.eq (i32.load8_u offset=2 (local.get $at)) (i32.const 77))
      (then (call $present (i32.const 16) (i32.const 2) (i32.const 2))))
    (if (i32.eq (i32.load8_u offset=2 (local.get $at)) (i32.const 75))
      (then (drop (call $call (i32.const 0) (i32.const 6)))))
    (i32.const -1)))"#;

fn game(version: &str) -> Vec<u8> {
    let package = Package {
        manifest: Manifest {
            api: ARCADE_API,
            id: "pong".into(),
            name: "Pong".into(),
            version: version.into(),
            summary: String::new(),
            author: String::new(),
            rooms: Rooms::Rooms,
            max_players: 2,
            touch: true,
            landscape: false,
            gpu: false,
            permissions: Vec::new(),
            listens: Vec::new(),
        },
        icon: b"\x89PNG\r\n\x1a\n".to_vec(),
        server: wat::parse_str(SERVER).expect("server half"),
        client: wat::parse_str(CLIENT).expect("client half"),
    };
    package.to_file().expect("package")
}

#[derive(Default)]
struct Window(Notify);

impl Shell for Window {
    fn changed(&self) {
        self.0.notify_one();
    }

    fn request(&self, _: Request) {}

    fn save_picture(&self, _: &str, _: &[u8]) -> Result<(), String> {
        Ok(())
    }
}

const PATIENCE: Duration = Duration::from_secs(30);

/// Look at a game whenever it changes, until `done` is satisfied.
async fn until<T>(play: &Play, window: &Window, done: impl Fn(&Play) -> Option<T>) -> T {
    let looking = async {
        loop {
            if let Some(found) = done(play) {
                return found;
            }
            window.0.notified().await;
        }
    };
    let found = tokio::time::timeout(PATIENCE, looking).await;
    found.unwrap_or_else(|_| panic!("the game got stuck: {:?}", play.status()))
}

async fn lobby(arcade: &Arcade, done: impl FnMut(&Arc<Lobby>) -> bool) -> Arc<Lobby> {
    let mut lobby = arcade.lobby();
    let found = tokio::time::timeout(PATIENCE, lobby.wait_for(done)).await;
    Arc::clone(&found.expect("the lobby changes").expect("lobby"))
}

fn enter(arcade: &Arcade, place: Place) -> (Play, Arc<Window>) {
    let choice = Choice {
        game: "pong".into(),
        place,
        activity: None,
    };
    let screen = Screen {
        width: 640,
        height: 360,
        scale: 1.,
        touch: false,
    };
    let window = Arc::new(Window::default());
    (
        arcade.play(choice, screen, Arc::clone(&window) as _),
        window,
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_is_added_and_played_by_two() {
    let dir = std::env::temp_dir().join(format!("mumina-arcade-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let cert = generate_self_signed_cert(vec!["localhost".to_string()]).expect("cert");
    let fingerprint = format_cert_fingerprint(&cert.fingerprint_sha256);
    let mut config = ServerConfig::default_with_data_dir(dir.join("server"));
    config.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    let store = open_store(&config);
    let server = MuminaServer::bind(config, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
        .expect("bind server");
    let port = server.local_addr().expect("address").port();
    let (stop, stopped) = watch::channel(false);
    let server = tokio::spawn(async move { server.run(stopped).await });

    let open = |name: &str| -> (Arc<ClientController>, PathBuf) {
        let dir = dir.join(name);
        (
            Arc::new(ClientController::open_in_dir(&dir).expect("client")),
            dir.join("arcade"),
        )
    };
    let (alice, alice_dir) = open("alice");
    let (bob, bob_dir) = open("bob");
    let hers = Arcade::new(Arc::clone(&alice), alice_dir);
    let his = Arcade::new(Arc::clone(&bob), bob_dir);

    // Without a server there is nothing to play.
    let (play, window) = enter(&hers, Place::NewRoom("x".into()));
    let over = |play: &Play| match play.status() {
        Status::Over(reason) => Some(reason),
        _ => None,
    };
    assert!(until(&play, &window, over).await.is_some());

    // The first admin runs the server.
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut admin = super::support::admin_request(&store, addr, "Alice").await;
    admin.expected_fingerprint = Some(fingerprint.clone());
    alice.connect(admin).await.expect("connect");
    connect(&bob, &store, port, "Bob", &fingerprint).await;
    let empty = lobby(&hers, |lobby| lobby.known).await;
    assert!(empty.games.is_empty());

    let refused = bob.install_game(game("1")).await;
    assert!(refused.is_err(), "only SuperUsers add games");
    alice.install_game(game("1")).await.expect("install");
    let listed = alice.admin_request(AdminRequest::Arcade).await;
    assert!(matches!(listed, Ok(AdminReply::Arcade(games)) if games[0].name == "Pong"));
    lobby(&hers, |lobby| lobby.game("pong").is_some()).await;

    let picture = |play: &Play| play.take_picture();
    let (hers_play, her_window) = enter(&hers, Place::NewRoom("Friday".into()));
    let seen = until(&hers_play, &her_window, picture).await;
    assert_eq!((seen.width, seen.height, seen.rgba), (2, 2, vec![255; 16]));
    assert_eq!(hers_play.status(), Status::Running);

    // Bob finds her room in his list.
    let there = lobby(&his, |lobby| !lobby.activities.is_empty()).await;
    let (_, room) = &there.activities[0];
    assert_eq!((room.title.as_str(), room.players), ("Friday", 1));
    let (his_play, his_window) = enter(&his, Place::Room(room.id));
    until(&his_play, &his_window, picture).await;
    lobby(&hers, |lobby| {
        lobby.activities.iter().any(|(_, room)| room.players == 2)
    })
    .await;

    // His game closes itself. Hers ends when the game is updated.
    his_play.event(ClientEvent::Key {
        down: true,
        repeat: false,
        key: "Escape".into(),
        text: String::new(),
    });
    assert_eq!(until(&his_play, &his_window, over).await, None);
    alice.install_game(game("2")).await.expect("update");
    let reason = until(&hers_play, &her_window, over).await;
    assert!(reason.is_some(), "she reads why");

    drop((hers_play, his_play, play));
    hers.wait_for_games();
    his.wait_for_games();
    let _ = stop.send(true);
    let _ = tokio::time::timeout(PATIENCE, server).await;
    let _ = std::fs::remove_dir_all(&dir);
}
