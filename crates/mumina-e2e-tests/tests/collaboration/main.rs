mod arcade;
mod chat_and_media;
mod chunked_dedup_media;
mod hidden_data;
mod shared_files;
mod watch_party_queue;

#[path = "../support/mod.rs"]
mod support;

use std::net::SocketAddr;
use std::path::Path;
use std::sync::Arc;

use mumina_client_core::{ClientController, ConnectRequest, ConnectResult};
use mumina_server::ServerStore;
use support::invite_request;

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
