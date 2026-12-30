mod chat_and_media;
mod chunked_dedup_media;
mod coop;
mod draw_game;
mod hidden_data;
mod racing;
mod shared_files;
mod watch_party_queue;

#[path = "../support/mod.rs"]
mod support;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use mumina_client_core::{ClientController, ConnectRequest, ConnectResult};
use mumina_games_client::GamesClient;
use mumina_server::ServerStore;
use support::invite_request;

/// The games on top of a controller of their own (`GamesClient::controller`).
fn games_in_dir(dir: &Path) -> GamesClient {
    GamesClient::new(Arc::new(
        ClientController::open_in_dir(dir).expect("open controller"),
    ))
}

/// Connect as `username`: the first time as a new member, later as the one this device already is.
async fn connect(
    ctrl: &ClientController,
    store: &ServerStore,
    port: u16,
    username: &str,
    fingerprint: &str,
) {
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let res = ctrl
        .connect(ConnectRequest {
            expected_fingerprint: Some(fingerprint.to_string()),
            ..invite_request(store, addr, username).await
        })
        .await
        .expect("connect");
    assert!(
        matches!(res, ConnectResult::Connected { .. }),
        "expected Connected, got {res:?}"
    );
}
