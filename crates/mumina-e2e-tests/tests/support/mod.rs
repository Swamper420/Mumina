//! What every test root here needs (included with `#[path]`): accounts to sign in with.

// Not every root uses every helper.
#![allow(dead_code)]

use std::net::SocketAddr;

use mumina_client_core::{AuthCredential, ConnectCredential, ConnectRequest, InviteKind, Role};
use mumina_server::{ServerConfig, ServerStore};

/// A second handle on the database of a test server, to make invites with. Open it before the
/// server starts.
pub fn open_store(config: &ServerConfig) -> ServerStore {
    ServerStore::open(
        &config.data_dir,
        config.max_upload_bytes,
        config.max_media_storage_bytes,
    )
    .expect("open the server's store")
}

/// The token of a new single-use invite.
pub async fn invite_token(store: &ServerStore, kind: InviteKind) -> String {
    let (_, token) = store
        .create_invite(kind, None, 1, None)
        .await
        .expect("create invite");
    token
}

/// Connect to `addr` with `credential`. Set `expected_fingerprint` to get past the certificate
/// question.
pub fn request(addr: SocketAddr, credential: ConnectCredential) -> ConnectRequest {
    ConnectRequest {
        address: addr.to_string(),
        credential,
        expected_fingerprint: None,
        save_bookmark: false,
        bookmark_label: None,
    }
}

async fn request_as(
    store: &ServerStore,
    addr: SocketAddr,
    username: &str,
    role: Role,
) -> ConnectRequest {
    let credential = ConnectCredential::Invite {
        token: invite_token(store, InviteKind::NewAccount { role }).await,
        username: username.to_string(),
        display_name: username.to_string(),
    };
    request(addr, credential)
}

/// Connect as a new member. `username` is also the display name.
pub async fn invite_request(
    store: &ServerStore,
    addr: SocketAddr,
    username: &str,
) -> ConnectRequest {
    request_as(store, addr, username, Role::Member).await
}

/// [`invite_request`] for an admin.
pub async fn admin_request(
    store: &ServerStore,
    addr: SocketAddr,
    username: &str,
) -> ConnectRequest {
    request_as(store, addr, username, Role::Admin).await
}

/// What a bare `ClientEngine` signs in with as a new member.
pub async fn invite_credential(store: &ServerStore, username: &str) -> AuthCredential {
    let role = Role::Member;
    AuthCredential::RedeemInvite {
        token: invite_token(store, InviteKind::NewAccount { role }).await,
        username: username.to_string(),
        display_name: username.to_string(),
        device_label: "Test".to_string(),
    }
}
