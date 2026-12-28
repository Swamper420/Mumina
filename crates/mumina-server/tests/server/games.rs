//! Which game streams and requests a server answers, over a real loopback connection.

use std::path::PathBuf;
use std::time::Duration;

use mumina_chicken::{CoopEvent, CoopRequest};
use mumina_draw::{DrawGameEvent, DrawRoomOpen, DrawWordListRequest, DrawWordListResponse};
use mumina_net::{read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{Role, StreamKind};
use mumina_racing::wire as racing;
use mumina_server::GamesConfig;
use serde::Serialize;
use serde::de::DeserializeOwned;

use crate::support::{Client, Server};

async fn start(tag: &str, games: GamesConfig) -> Server {
    Server::start(tag, |cfg| cfg.games = games).await
}

async fn clean_up(server: Server) {
    let dir: PathBuf = server.stop().await;
    let _ = std::fs::remove_dir_all(dir);
}

impl Client {
    /// Open a stream, send the opening request and return the first answer.
    async fn ask<A: DeserializeOwned>(&self, kind: StreamKind, request: &impl Serialize) -> A {
        let (mut send, mut recv) = self.conn.open_bi().await.expect("stream");
        write_stream_kind(&mut send, kind).await.expect("kind");
        write_cbor_frame(&mut send, request).await.expect("request");
        tokio::time::timeout(Duration::from_secs(10), read_cbor_frame(&mut recv))
            .await
            .expect("an answer in time")
            .expect("a readable answer")
            .expect("an answer")
    }

    async fn assert_all_refused(&self) {
        let coop = self.ask(StreamKind::Coop, &CoopRequest::Hello).await;
        assert!(matches!(coop, CoopEvent::Error(_)), "{coop:?}");
        let race = self
            .ask(StreamKind::Racing, &racing::Request::ListLobbies)
            .await;
        assert!(matches!(race, racing::Event::Error(_)));
        let tracks = self
            .ask(StreamKind::TrackLibrary, &racing::TrackRequest::List)
            .await;
        assert!(matches!(tracks, racing::TrackResponse::Error(_)));
        let lists = self
            .ask(StreamKind::DrawWordLists, &DrawWordListRequest::List)
            .await;
        assert!(matches!(lists, DrawWordListResponse::Error(_)));
        let rooms = self.ask(StreamKind::DrawGame, &DrawRoomOpen::List).await;
        let DrawGameEvent::Error(text) = rooms else {
            panic!("expected a refusal, got {rooms:?}");
        };
        assert!(text.contains("doesn't offer"), "{text}");
        let offered = &self.capabilities;
        assert!(!offered.racing && !offered.draw && !offered.chickens);
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn switched_off_games_are_refused() {
    let games = GamesConfig {
        enabled: false,
        ..GamesConfig::default()
    };
    let server = start("games-off", games).await;
    let client = server.join("Ann", Role::Member).await;
    client.assert_all_refused().await;
    drop(client);
    clean_up(server).await;
}

/// Built without the `games` feature, the config can't switch anything on.
#[cfg(not(feature = "games"))]
#[tokio::test(flavor = "multi_thread")]
async fn a_server_without_games_refuses_them_all() {
    let server = start("games-absent", GamesConfig::default()).await;
    let client = server.join("Ann", Role::Member).await;
    client.assert_all_refused().await;
    drop(client);
    clean_up(server).await;
}

#[cfg(feature = "games")]
mod hosted {
    use super::*;
    use mumina_server::{GameStore, ServerStore};

    /// The games' tables of a stopped server.
    fn tables(dir: &std::path::Path) -> GameStore {
        ServerStore::open(dir, 1024, 1024)
            .expect("store")
            .game_store()
            .expect("game store")
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn only_the_switched_off_game_is_refused() {
        let games = GamesConfig {
            racing: false,
            ..GamesConfig::default()
        };
        let server = start("games-some", games).await;
        let client = server.join("Ann", Role::Member).await;
        let offered = &client.capabilities;
        assert!(!offered.racing && offered.draw && offered.chickens);
        let race: racing::Event = client
            .ask(StreamKind::Racing, &racing::Request::ListLobbies)
            .await;
        assert!(matches!(race, racing::Event::Error(_)));
        let lists = client
            .ask(StreamKind::DrawWordLists, &DrawWordListRequest::List)
            .await;
        assert!(matches!(lists, DrawWordListResponse::Catalog(_)));
        let coop = client.ask(StreamKind::Coop, &CoopRequest::Hello).await;
        assert!(matches!(coop, CoopEvent::Me(_)), "{coop:?}");
        drop(client);
        clean_up(server).await;
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn a_chicken_is_stored_only_after_the_first_coop_stream() {
        let server = start("games-opt-in", GamesConfig::default()).await;
        let a = server.join("Ann", Role::Member).await;
        let b = server.join("Bo", Role::Member).await;
        let (ann, bo) = (a.account_id, b.account_id);
        // Both are connected; only Ann opens the coop. Bo looks at another game.
        let egg = a.ask(StreamKind::Coop, &CoopRequest::Hello).await;
        assert!(matches!(egg, CoopEvent::Me(c) if c.level().is_none()));
        let race = b
            .ask(StreamKind::Racing, &racing::Request::ListLobbies)
            .await;
        assert!(matches!(race, racing::Event::Lobbies(_)));
        drop((a, b));
        let dir = server.stop().await;

        let path = dir.clone();
        let store = tokio::task::spawn_blocking(move || tables(&path))
            .await
            .expect("store task");
        assert!(store.load_chicken(ann).await.expect("load").is_some());
        assert!(store.load_chicken(bo).await.expect("load").is_none());
        drop(store);
        let _ = std::fs::remove_dir_all(dir);
    }
}
