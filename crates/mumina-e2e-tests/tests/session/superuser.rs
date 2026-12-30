//! Running the server from the client: settings reach everybody at once, a restart is announced,
//! and clients come back by themselves.

use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use super::support::{admin_request, invite_request, open_store};
use mumina_client_core::{
    ClientController, ClientError, ClientSnapshot, ConnectRequest, ConnectResult,
};
use mumina_net::{GeneratedServerCert, generate_self_signed_cert};
use mumina_protocol::{AdminReply, AdminRequest};
use mumina_server::{MuminaServer, ServerConfig, Stopped};
use tokio::sync::watch;
use tokio::task::JoinHandle;

fn run(config: &Path, addr: SocketAddr, cert: &GeneratedServerCert) -> (SocketAddr, Running) {
    let mut settings = ServerConfig::load(config).expect("read the configuration");
    settings.listen_addr = addr;
    let server = MuminaServer::bind_with_file(
        settings,
        Some(config.to_path_buf()),
        cert.cert_der.clone(),
        cert.key_pkcs8_der.clone(),
    )
    .expect("bind server");
    let addr = server.local_addr().expect("address");
    let (stop, stopped) = watch::channel(false);
    let task = tokio::spawn(async move {
        let why = server.run_until_stopped(stopped).await;
        why.expect("run the server")
    });
    (addr, Running { stop, task })
}

struct Running {
    stop: watch::Sender<bool>,
    task: JoinHandle<Stopped>,
}

async fn client(
    dir: PathBuf,
    cert: &GeneratedServerCert,
    request: ConnectRequest,
) -> ClientController {
    let client = ClientController::open_in_dir(&dir).expect("open client");
    client
        .edit_settings(|s| s.reconnect_max_backoff_secs = 2)
        .await
        .expect("settings");
    let request = ConnectRequest {
        expected_fingerprint: Some(cert.fingerprint_display.clone()),
        ..request
    };
    let result = client.connect(request).await.expect("connect");
    assert!(matches!(result, ConnectResult::Connected { .. }));
    client
}

async fn wait_for(
    client: &ClientController,
    what: &str,
    pred: impl Fn(&ClientSnapshot) -> bool,
) -> ClientSnapshot {
    for _ in 0..500 {
        let snapshot = client.snapshot().await;
        if pred(&snapshot) {
            return snapshot;
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    panic!("timed out waiting for {what}");
}

#[tokio::test(flavor = "multi_thread")]
async fn a_superuser_runs_the_server_from_the_client() {
    let dir = std::env::temp_dir().join(format!("mumina-e2e-superuser-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("folder");
    let config = dir.join("mumina-server.toml");
    let mut settings = ServerConfig::default_with_data_dir(dir.join("server"));
    settings.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
    settings.save(&config).expect("write the configuration");
    let store = open_store(&settings);
    let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("cert");
    let (addr, server) = run(&config, settings.listen_addr, &cert);

    let request = admin_request(&store, addr, "Root").await;
    let owner = client(dir.join("owner"), &cert, request).await;
    let request = invite_request(&store, addr, "Ann").await;
    let ann = client(dir.join("ann"), &cert, request).await;
    assert!(owner.snapshot().await.can_run_server());
    let of_ann = ann.snapshot().await;
    assert!(!of_ann.can_run_server());
    let superusers = of_ann.peers.iter().filter(|p| p.is_superuser);
    assert_eq!(
        superusers.map(|p| &*p.username).collect::<Vec<_>>(),
        ["Root"]
    );
    match ann.admin_request(AdminRequest::Overview).await {
        Err(ClientError::Server(why)) => assert!(why.contains("SuperUser"), "{why}"),
        other => panic!("expected a refusal, got {other:?}"),
    }

    // A new upload limit reaches people who are connected.
    let reply = owner.admin_request(AdminRequest::Settings).await;
    let Ok(AdminReply::Settings(read)) = reply else {
        panic!("no settings: {reply:?}");
    };
    let mut wanted = read.settings;
    wanted.max_upload_bytes = 7 << 20;
    wanted.memory.total_mb = 256;
    let save = AdminRequest::SaveSettings {
        revision: read.revision,
        settings: Box::new(wanted.clone()),
    };
    owner.admin_request(save).await.expect("save");
    wait_for(&ann, "the new upload limit", |s| {
        s.max_upload_bytes == Some(7 << 20)
    })
    .await;

    owner.join_channel(Some(1)).await.expect("join");
    let restart = |delay_secs| owner.admin_request(AdminRequest::Restart { delay_secs });
    restart(60).await.expect("restart later");
    let notice = |s: &ClientSnapshot| s.capabilities.notice.clone();
    let warned = wait_for(&ann, "the warning", |s| notice(s).is_some()).await;
    assert!(notice(&warned).is_some_and(|n| n.restart_in_secs.is_some()));
    let cancelled = owner.admin_request(AdminRequest::CancelRestart).await;
    cancelled.expect("cancel");
    wait_for(&ann, "the end of the warning", |s| notice(s).is_none()).await;

    restart(0).await.expect("restart now");
    assert_eq!(server.task.await.expect("server task"), Stopped::Restart);
    for person in [&owner, &ann] {
        wait_for(person, "the end of the connection", |s| {
            s.session_id.is_none()
        })
        .await;
    }
    let (_, server) = run(&config, addr, &cert);
    let back = wait_for(&owner, "a new connection", |s| {
        s.session_id.is_some() && s.current_channel_id == Some(1)
    })
    .await;
    assert!(back.can_run_server());
    let back = wait_for(&ann, "a new connection", |s| s.session_id.is_some()).await;
    assert_eq!(notice(&back), None);
    let reply = owner.admin_request(AdminRequest::Settings).await;
    assert!(matches!(reply, Ok(AdminReply::Settings(s)) if s.settings == wanted));

    owner.disconnect().await;
    ann.disconnect().await;
    let _ = server.stop.send(true);
    assert_eq!(server.task.await.expect("server task"), Stopped::Shutdown);
    drop((owner, ann, store));
    let _ = std::fs::remove_dir_all(dir);
}
