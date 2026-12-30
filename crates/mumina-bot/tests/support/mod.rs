//! Accounts for the people and bots of these tests.

use mumina_client_core::{AuthCredential, InviteKind, InviteSecret, InviteUri, Role};
use mumina_crypto::format_cert_fingerprint;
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

async fn invite_token(store: &ServerStore, role: Role) -> String {
    let (_, token) = store
        .create_invite(InviteKind::NewAccount { role }, None, 1, None)
        .await
        .expect("create invite");
    token
}

/// What a member called `name` signs in with for the first time.
pub async fn human(store: &ServerStore, name: &str) -> AuthCredential {
    person(store, name, Role::Member).await
}

/// [`human`] with a role. The first admin of a server is its SuperUser.
pub async fn person(store: &ServerStore, name: &str, role: Role) -> AuthCredential {
    AuthCredential::RedeemInvite {
        token: invite_token(store, role).await,
        username: name.to_string(),
        display_name: name.to_string(),
        device_label: "Test".to_string(),
    }
}

/// A single-use bot invite link to the server on `port`.
pub async fn bot_invite(store: &ServerStore, port: u16, fingerprint: &[u8; 32]) -> String {
    let link = InviteUri {
        address: format!("127.0.0.1:{port}"),
        fingerprint: Some(format_cert_fingerprint(fingerprint)),
        secret: Some(InviteSecret::Invite(invite_token(store, Role::Bot).await)),
    };
    link.to_uri()
}
