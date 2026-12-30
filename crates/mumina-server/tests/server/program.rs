//! The server program itself: restarting in place, and stopping when it is told to.

use std::net::UdpSocket;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use mumina_crypto::{IdentityKeypair, parse_cert_fingerprint};
use mumina_protocol::{AdminReply, AdminRequest, AuthCredential, ServerOverview};
use mumina_server::{ServerConfig, ServerStore, init_data_dir};
use tokio::sync::watch;

use crate::superuser::ask;
use crate::support::{Client, Server, redeem};

const WAIT: Duration = Duration::from_secs(20);

/// Kills the program when a test fails.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

async fn overview(client: &Client) -> ServerOverview {
    match ask(client, AdminRequest::Overview).await {
        Some(AdminReply::Overview(overview)) => *overview,
        other => panic!("expected the overview, got {other:?}"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restart_keeps_the_process_and_a_signal_ends_it() {
    let dir = std::env::temp_dir().join(format!("mumina-program-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let init = init_data_dir(&dir, vec!["localhost".into()]).expect("init");
    let path = dir.join("mumina-server.toml");
    let mut config = ServerConfig::load(&path).expect("config");
    let free = UdpSocket::bind("127.0.0.1:0").expect("a port");
    config.listen_addr = free.local_addr().expect("address");
    drop(free);
    config.save(&path).expect("save");

    let mut command = Command::new(env!("CARGO_BIN_EXE_mumina-server"));
    command.args(["run", "--config"]).arg(&path);
    command.stdout(Stdio::null()).stderr(Stdio::null());
    let mut program = Program(command.spawn().expect("start"));
    let server = Server {
        dir: dir.clone(),
        store: ServerStore::open(&dir, 1 << 20, 1 << 24).expect("store"),
        port: config.listen_addr.port(),
        fingerprint: parse_cert_fingerprint(&init.fingerprint).expect("fingerprint"),
        shutdown: watch::Sender::new(false),
        handle: tokio::spawn(std::future::pending()),
    };
    let device = IdentityKeypair::generate();
    server.wait_until_up().await;
    let credential = redeem(&init.admin_invite_token, "Root");
    let owner = server.sign_in(&device, credential).await.expect("join");
    let before = overview(&owner).await;
    tokio::time::sleep(Duration::from_millis(1200)).await;
    assert!(overview(&owner).await.uptime_secs > before.uptime_secs);

    let asked = ask(&owner, AdminRequest::Restart { delay_secs: 0 }).await;
    assert!(matches!(asked, Some(AdminReply::Done { .. })), "{asked:?}");
    let closed = tokio::time::timeout(WAIT, owner.conn.closed()).await;
    closed.expect("the old server says goodbye");
    drop(owner);
    server.wait_until_up().await;
    let owner = server.sign_in(&device, AuthCredential::EnrolledDevice);
    let owner = owner.await.expect("back again");
    assert_eq!(overview(&owner).await.uptime_secs, 0);
    assert_eq!(program.0.try_wait().expect("status"), None, "same process");
    drop(owner);

    let id = program.0.id().to_string();
    let sent = Command::new("kill").args(["-TERM", &id]).status();
    assert!(sent.expect("kill").success());
    let started = Instant::now();
    let status = loop {
        if let Some(status) = program.0.try_wait().expect("status") {
            break status;
        }
        assert!(started.elapsed() < WAIT, "it ignores the signal");
        tokio::time::sleep(Duration::from_millis(20)).await;
    };
    assert!(status.success(), "{status}");
    let _ = std::fs::remove_dir_all(dir);
}
