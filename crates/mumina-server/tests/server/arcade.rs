//! Games in the arcade folder, reached like an app does it. The game's server half is a few lines
//! of WebAssembly text; `mumina-arcade-server` tests the rest.

use std::time::Duration;

use mumina_arcade::package::{ClientPart, Package, digest};
use mumina_arcade::wire::{
    Activity, DownloadReply, Game, Open, Place, PlayEvent, PlayRequest, WatchEvent,
};
use mumina_arcade::{ARCADE_API, Manifest, Rooms};
use mumina_net::{quinn, read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{AdminReply, AdminRequest, Role, StreamKind};
use serde::de::DeserializeOwned;
use serde_bytes::ByteBuf;

use crate::support::{Client, Server};

/// `{"Send": {"to": "Everyone", "data": h'6869', "latest": false}}`, for every event.
const GAME: &str = r#"(module
  (import "mumina_arcade" "call" (func $call (param i32 i32) (result i32)))
  (memory (export "memory") 32)
  (data (i32.const 0) "\a1\64Send\a3\62to\68Everyone\64data\42hi\66latest\f4")
  (func (export "arcade_alloc") (param i32) (result i32) (i32.const 1024))
  (func (export "arcade_event") (param i32 i32) (result i32)
    (drop (call $call (i32.const 0) (i32.const 35)))
    (i32.const 0)))"#;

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
        server: wat::parse_str(GAME).expect("wat"),
        client: format!("\0asm{version}").into_bytes(),
    };
    package.to_file().expect("package")
}

struct Stream(quinn::SendStream, quinn::RecvStream);

impl Stream {
    async fn open(client: &Client, open: &Open) -> Self {
        let (mut send, recv) = client.conn.open_bi().await.expect("stream");
        write_stream_kind(&mut send, StreamKind::Arcade)
            .await
            .expect("kind");
        write_cbor_frame(&mut send, open).await.expect("open");
        Self(send, recv)
    }

    async fn next<T: DeserializeOwned>(&mut self) -> T {
        let next = tokio::time::timeout(Duration::from_secs(30), read_cbor_frame(&mut self.1));
        next.await.expect("in time").expect("read").expect("more")
    }

    /// The next update of the kind that `pick` picks and likes.
    async fn watch<T>(&mut self, pick: impl Fn(WatchEvent) -> Option<T>) -> T {
        loop {
            if let Some(found) = pick(self.next().await) {
                return found;
            }
        }
    }

    async fn games(&mut self) -> Vec<Game> {
        self.watch(|event| match event {
            WatchEvent::Games(games) if !games.is_empty() => Some(games),
            _ => None,
        })
        .await
    }

    async fn heard_hi(&mut self) {
        let event: PlayEvent = self.next().await;
        assert_eq!(event, PlayEvent::Message(ByteBuf::from("hi")));
    }
}

fn play(game: &Game, room: Place) -> Open {
    Open::Play {
        game: game.manifest.id.clone(),
        digest: game.digest,
        room,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_in_the_folder_is_downloaded_and_played_together() {
    let server = Server::start("arcade", |cfg| {
        let dir = cfg.data_dir.join("arcade");
        std::fs::create_dir_all(&dir).expect("folder");
        std::fs::write(dir.join("whatever.mgame"), game("1.0")).expect("game");
    })
    .await;
    let ann = server.join("ann", Role::Member).await;
    let bo = server.join("bo", Role::Member).await;
    assert!(ann.capabilities.arcade);

    let mut lobby = Stream::open(&bo, &Open::Watch).await;
    let game = lobby.games().await.remove(0);
    assert_eq!(game.manifest.name, "Pong");
    let icon = lobby.watch(|event| match event {
        WatchEvent::Icon { game, png } => Some((game, png.len())),
        _ => None,
    });
    assert_eq!(icon.await, ("pong".into(), 8));

    let wanted = Open::Download {
        game: "pong".into(),
        digest: game.digest,
    };
    let mut download = Stream::open(&ann, &wanted).await;
    let reply: DownloadReply = download.next().await;
    assert_eq!(
        reply,
        DownloadReply::Sending {
            bytes: game.download_bytes
        }
    );
    let mut file = Vec::new();
    while (file.len() as u64) < game.download_bytes {
        file.extend(download.next::<ByteBuf>().await.into_vec());
    }
    assert_eq!(digest(&file), game.digest);
    assert_eq!(
        ClientPart::from_file(&file).expect("client").client,
        b"\0asm1.0"
    );

    let mut hers = Stream::open(&ann, &play(&game, Place::NewRoom("Friday".into()))).await;
    let PlayEvent::Joined { player, room } = hers.next().await else {
        panic!("not joined");
    };
    let (room, name) = room.expect("a room");
    assert_eq!((player.name.as_str(), name.as_str()), ("ann", "Friday"));
    hers.heard_hi().await;
    let listed: Activity = lobby
        .watch(|event| match event {
            WatchEvent::Activities(mut all) => all.pop().map(|(_, activity)| activity),
            _ => None,
        })
        .await;
    assert_eq!((listed.id, listed.title.as_str()), (room, "Friday"));

    let mut his = Stream::open(&bo, &play(&game, Place::Room(room))).await;
    assert!(matches!(his.next().await, PlayEvent::Joined { .. }));
    his.heard_hi().await;
    hers.heard_hi().await;
    write_cbor_frame(&mut his.0, &PlayRequest::Message(ByteBuf::from("x")))
        .await
        .expect("send");
    hers.heard_hi().await;

    // When somebody's connection is gone, the others hear about it.
    bo.conn.close(0_u32.into(), b"bye");
    his.heard_hi().await;
    hers.heard_hi().await;

    let old = Open::Play {
        game: "pong".into(),
        digest: [0; 32],
        room: Place::Room(room),
    };
    let refused: PlayEvent = Stream::open(&ann, &old).await.next().await;
    assert!(matches!(refused, PlayEvent::Refused(_)), "{refused:?}");

    let stop = server.stop();
    let end = async {
        loop {
            if let PlayEvent::Ended(reason) = hers.next().await {
                return reason;
            }
        }
    };
    let (dir, reason) = tokio::join!(stop, end);
    assert!(reason.contains("restarting"), "{reason}");
    let _ = std::fs::remove_dir_all(dir);
}

async fn admin(client: &Client, request: AdminRequest, file: &[u8]) -> AdminReply {
    let (mut send, mut recv) = client.conn.open_bi().await.expect("stream");
    write_stream_kind(&mut send, StreamKind::ServerAdmin)
        .await
        .expect("kind");
    write_cbor_frame(&mut send, &request).await.expect("ask");
    let _ = send.write_all(file).await;
    read_cbor_frame(&mut recv)
        .await
        .expect("read")
        .expect("answer")
}

#[tokio::test(flavor = "multi_thread")]
async fn only_a_superuser_adds_updates_and_removes_games() {
    let server = Server::start("arcade-admin", |_| {}).await;
    // The first admin is the SuperUser.
    let owner = server.join("owner", Role::Admin).await;
    let other = server.join("other", Role::Admin).await;
    let install = |file: &[u8]| AdminRequest::InstallGame {
        bytes: file.len() as u64,
    };
    let first = game("1.0");
    let refused = admin(&other, install(&first), &first).await;
    assert!(
        matches!(refused, AdminReply::Failed { .. }),
        "an admin is not enough"
    );

    let broken = admin(&owner, install(b"MZ"), b"MZ").await;
    assert!(matches!(broken, AdminReply::Failed { .. }), "{broken:?}");
    let mut lobby = Stream::open(&owner, &Open::Watch).await;
    let added = admin(&owner, install(&first), &first).await;
    assert!(matches!(added, AdminReply::Done { .. }), "{added:?}");
    let old = lobby.games().await.remove(0);

    let mut playing = Stream::open(&owner, &play(&old, Place::NewRoom(String::new()))).await;
    assert!(matches!(playing.next().await, PlayEvent::Joined { .. }));
    let second = game("2.0");
    admin(&owner, install(&second), &second).await;
    assert_eq!(lobby.games().await[0].manifest.version, "2.0");
    while !matches!(playing.next().await, PlayEvent::Ended(_)) {}

    let id = || "pong".to_owned();
    admin(
        &owner,
        AdminRequest::SwitchGame {
            id: id(),
            on: false,
        },
        &[],
    )
    .await;
    let AdminReply::Arcade(games) = admin(&owner, AdminRequest::Arcade, &[]).await else {
        panic!("no list");
    };
    assert_eq!(games.len(), 1);
    assert_eq!((games[0].on, games[0].version.as_str()), (false, "2.0"));
    lobby
        .watch(|event| matches!(event, WatchEvent::Games(g) if g.is_empty()).then_some(()))
        .await;
    admin(&owner, AdminRequest::RemoveGame { id: id() }, &[]).await;
    let list = admin(&owner, AdminRequest::Arcade, &[]).await;
    assert_eq!(list, AdminReply::Arcade(Vec::new()));

    let dir = server.stop().await;
    let _ = std::fs::remove_dir_all(dir);
}
