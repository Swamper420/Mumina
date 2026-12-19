mod chat_and_media;
mod chunked_dedup_media;
mod coop;
mod draw_game;
mod racing;
mod shared_files;
mod watch_party_queue;

use mumina_client_core::{ClientController, ConnectRequest, ConnectResult};

async fn connect(ctrl: &ClientController, port: u16, password: &str, fingerprint: &str) {
    let res = ctrl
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
    assert!(
        matches!(res, ConnectResult::Connected { .. }),
        "expected Connected, got {res:?}"
    );
}
