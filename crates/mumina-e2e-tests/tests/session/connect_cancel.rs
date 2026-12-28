//! Connecting to an address where nothing answers must never lock the client up: the attempt
//! can be cancelled (or superseded by Disconnect) at any time and gives up on its own well
//! before the 30 s QUIC idle timeout.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_client_core::{
    ClientController, ClientError, ConnectCredential, ConnectRequest, ConnectionState,
};

fn temp_dir(tag: &str) -> PathBuf {
    std::env::temp_dir().join(format!(
        "mumina-connect-cancel-{tag}-{}",
        std::process::id()
    ))
}

/// A UDP port that swallows every datagram, like a wrong address or a firewalled server.
fn black_hole() -> std::net::UdpSocket {
    std::net::UdpSocket::bind("127.0.0.1:0").expect("bind black-hole socket")
}

fn request(port: u16) -> ConnectRequest {
    ConnectRequest {
        address: format!("127.0.0.1:{port}"),
        credential: ConnectCredential::Enrolled,
        expected_fingerprint: None,
        save_bookmark: false,
        bookmark_label: None,
    }
}

fn open_controller(tag: &str) -> Arc<ClientController> {
    let dir = temp_dir(tag);
    let _ = std::fs::remove_dir_all(&dir);
    Arc::new(ClientController::open_in_dir(&dir).expect("open controller"))
}

#[tokio::test]
async fn unanswered_connect_can_be_cancelled_and_disconnected() {
    let hole = black_hole();
    let port = hole.local_addr().expect("addr").port();
    let client = open_controller("cancel");

    // Explicit cancel (the Connect dialog's Stop button).
    let task = tokio::spawn({
        let client = Arc::clone(&client);
        async move { client.connect(request(port)).await }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let started = Instant::now();
    client.cancel_connect();
    let res = tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .expect("cancelled connect returns promptly")
        .expect("join");
    assert!(matches!(res, Err(ClientError::Cancelled)), "got {res:?}");
    assert!(started.elapsed() < Duration::from_secs(1));

    // Disconnect while a connect is in flight must not wait for it.
    let task = tokio::spawn({
        let client = Arc::clone(&client);
        async move { client.connect(request(port)).await }
    });
    tokio::time::sleep(Duration::from_millis(300)).await;
    let snap = tokio::time::timeout(Duration::from_secs(2), client.disconnect())
        .await
        .expect("disconnect is not blocked by a pending connect");
    assert_eq!(snap.connection, ConnectionState::Disconnected);
    let res = tokio::time::timeout(Duration::from_secs(2), task)
        .await
        .expect("superseded connect returns")
        .expect("join");
    assert!(matches!(res, Err(ClientError::Cancelled)), "got {res:?}");
    drop(hole);
}

#[tokio::test]
async fn unanswered_connect_times_out_well_before_quic_idle_timeout() {
    let hole = black_hole();
    let port = hole.local_addr().expect("addr").port();
    let client = open_controller("timeout");

    let started = Instant::now();
    let res = tokio::time::timeout(Duration::from_secs(20), client.connect(request(port)))
        .await
        .expect("connect gives up on its own");
    let elapsed = started.elapsed();
    let err = res.expect_err("nothing answers");
    assert!(
        matches!(&err, ClientError::Io(e) if e.kind() == std::io::ErrorKind::TimedOut),
        "got {err:?}"
    );
    assert!(elapsed < Duration::from_secs(12), "took {elapsed:?}");
    drop(hole);
}
