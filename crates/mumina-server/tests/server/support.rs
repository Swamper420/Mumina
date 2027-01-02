//! A running server and hand-made clients.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use mumina_crypto::IdentityKeypair;
use mumina_net::{
    PinnedFingerprintPolicy, bind_client_endpoint_for, build_tofu_client_config,
    generate_self_signed_cert, quinn, read_cbor_frame, write_cbor_frame, write_stream_kind,
};
use mumina_protocol::{
    AccountEvent, AccountId, AccountRequest, AuthCredential, AuthErrorCode, ControlMessage,
    InviteKind, PeerInfo, Role, ServerCapabilities, SessionId, StreamKind,
};
use mumina_server::{MuminaServer, ServerConfig, ServerError, ServerStore, Stopped};
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// Longer than the server takes to give up on a peer that stopped reading.
const WAIT: Duration = Duration::from_secs(40);

pub struct Server {
    pub dir: PathBuf,
    pub store: ServerStore,
    pub port: u16,
    pub fingerprint: [u8; 32],
    pub shutdown: watch::Sender<bool>,
    pub handle: JoinHandle<Result<Stopped, ServerError>>,
}

impl Server {
    pub async fn start(tag: &str, configure: impl FnOnce(&mut ServerConfig)) -> Self {
        let dir = std::env::temp_dir().join(format!("mumina-server-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut cfg = ServerConfig::default_with_data_dir(dir);
        cfg.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
        configure(&mut cfg);
        let dir = cfg.data_dir.clone();
        let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("cert");
        std::fs::create_dir_all(&dir).expect("data dir");
        let config_path = dir.join("mumina-server.toml");
        cfg.save(&config_path).expect("config");
        let (cert_der, key) = (cert.cert_der.clone(), cert.key_pkcs8_der.clone());
        let server = MuminaServer::bind_with_file(cfg, Some(config_path), cert_der, key);
        let server = server.expect("bind");
        let store = ServerStore::open(&dir, 1 << 20, 1 << 24).expect("store");
        let port = server.local_addr().expect("addr").port();
        let (shutdown, stop) = watch::channel(false);
        Self {
            dir,
            store,
            port,
            fingerprint: cert.fingerprint_sha256,
            shutdown,
            handle: tokio::spawn(server.run_until_stopped(stop)),
        }
    }

    /// Stop it and return its folder, for the test to look into and delete.
    pub async fn stop(self) -> PathBuf {
        let _ = self.shutdown.send(true);
        self.handle.await.expect("server task").expect("server");
        self.dir
    }

    /// Wait until it stops by itself.
    pub async fn stopped(self) -> (PathBuf, Stopped) {
        let stopped = tokio::time::timeout(WAIT, self.handle).await;
        let stopped = stopped.expect("the server stops").expect("server task");
        (self.dir, stopped.expect("server"))
    }

    /// The token of a new invite that works once.
    pub async fn invite(&self, kind: InviteKind) -> String {
        let made = self.store.create_invite(kind, None, 1, None).await;
        made.expect("invite").1
    }

    /// Connect as somebody new.
    pub async fn join(&self, name: &str, role: Role) -> Client {
        let token = self.invite(InviteKind::NewAccount { role }).await;
        let device = IdentityKeypair::generate();
        self.sign_in(&device, redeem(&token, name))
            .await
            .expect("join")
    }

    /// Connect with a device that is enrolled.
    pub async fn log_in(&self, device: &IdentityKeypair) -> Result<Client, AuthErrorCode> {
        self.sign_in(device, AuthCredential::EnrolledDevice).await
    }

    pub async fn sign_in(
        &self,
        device: &IdentityKeypair,
        credential: AuthCredential,
    ) -> Result<Client, AuthErrorCode> {
        self.sign_in_for(device, credential, self.fingerprint).await
    }

    /// A connection that has not said anything yet.
    pub async fn dial(&self) -> (quinn::Endpoint, quinn::Connection) {
        self.try_dial().await.expect("connection")
    }

    /// Wait until the server answers, while it is starting or restarting.
    pub async fn wait_until_up(&self) {
        let up = async {
            while self.try_dial().await.is_err() {
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        };
        tokio::time::timeout(WAIT, up).await.expect("no answer");
    }

    async fn try_dial(
        &self,
    ) -> Result<(quinn::Endpoint, quinn::Connection), quinn::ConnectionError> {
        let addr = SocketAddr::from(([127, 0, 0, 1], self.port));
        let policy = Arc::new(PinnedFingerprintPolicy {
            expected_sha256: self.fingerprint,
        });
        let config = build_tofu_client_config(policy).expect("client config");
        let endpoint = bind_client_endpoint_for(addr, config).expect("endpoint");
        let connecting = endpoint.connect(addr, "localhost").expect("connect");
        let conn = connecting.await?;
        Ok((endpoint, conn))
    }

    /// Sign the challenge for the certificate `signed_for`, which should be this server's.
    pub async fn sign_in_for(
        &self,
        device: &IdentityKeypair,
        credential: AuthCredential,
        signed_for: [u8; 32],
    ) -> Result<Client, AuthErrorCode> {
        let (endpoint, conn) = self.dial().await;
        let (mut send, mut recv) = conn.open_bi().await.expect("control stream");
        write_stream_kind(&mut send, StreamKind::Control)
            .await
            .expect("stream kind");
        let hello = read_cbor_frame(&mut recv).await.expect("hello");
        let Some(ControlMessage::ServerHello { nonce, .. }) = hello else {
            panic!("expected ServerHello, got {hello:?}");
        };
        let auth = ControlMessage::ClientAuth {
            device_pubkey: device.public_key_bytes(),
            signature: device.sign_auth_challenge(&nonce, &signed_for).to_vec(),
            credential,
        };
        write_cbor_frame(&mut send, &auth).await.expect("auth");
        match read_cbor_frame(&mut recv).await.expect("auth reply") {
            Some(ControlMessage::AuthOk {
                session_id,
                account_id,
                role,
                peers,
                capabilities,
                ..
            }) => Ok(Client {
                device: IdentityKeypair::from_secret_bytes(device.secret_bytes()),
                session_id,
                account_id,
                role,
                peers,
                capabilities,
                conn,
                control: (send, recv),
                _endpoint: endpoint,
            }),
            Some(ControlMessage::AuthErr { reason, code }) => {
                assert!(!reason.is_empty());
                Err(code)
            }
            other => panic!("expected an answer to the login, got {other:?}"),
        }
    }
}

pub fn redeem(token: &str, name: &str) -> AuthCredential {
    AuthCredential::RedeemInvite {
        token: token.to_string(),
        username: name.to_string(),
        display_name: name.to_string(),
        device_label: format!("{name}'s device"),
    }
}

/// An authenticated connection.
pub struct Client {
    pub device: IdentityKeypair,
    pub session_id: SessionId,
    pub account_id: AccountId,
    pub role: Role,
    /// The roster as it was when this client came in.
    pub peers: Vec<PeerInfo>,
    pub capabilities: ServerCapabilities,
    pub conn: quinn::Connection,
    control: (quinn::SendStream, quinn::RecvStream),
    _endpoint: quinn::Endpoint,
}

impl Client {
    pub async fn send(&mut self, message: ControlMessage) {
        write_cbor_frame(&mut self.control.0, &message)
            .await
            .expect("send");
    }

    pub async fn request(&mut self, request: AccountRequest) {
        self.send(ControlMessage::Account(request)).await;
    }

    /// Read until `pick` finds what it looks for.
    pub async fn until<T>(
        &mut self,
        what: &str,
        mut pick: impl FnMut(ControlMessage) -> Option<T>,
    ) -> T {
        let read = async {
            loop {
                let message = read_cbor_frame(&mut self.control.1).await;
                let message = message.unwrap_or_else(|e| panic!("lost waiting for {what}: {e}"));
                let message = message.unwrap_or_else(|| panic!("closed waiting for {what}"));
                if let Some(found) = pick(message) {
                    return found;
                }
            }
        };
        tokio::time::timeout(WAIT, read)
            .await
            .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
    }

    pub async fn event<T>(
        &mut self,
        what: &str,
        mut pick: impl FnMut(AccountEvent) -> Option<T>,
    ) -> T {
        self.until(what, |message| match message {
            ControlMessage::AccountEvent(event) => pick(event),
            _ => None,
        })
        .await
    }

    /// Make a request that must fail, and return the message.
    pub async fn refused(&mut self, request: AccountRequest) -> String {
        self.request(request).await;
        self.event("a refusal", |event| match event {
            AccountEvent::Error { message } => Some(message),
            _ => None,
        })
        .await
    }

    /// The next roster change of `session` that `pred` accepts.
    pub async fn peer(
        &mut self,
        session: SessionId,
        what: &str,
        pred: impl Fn(&PeerInfo) -> bool,
    ) -> PeerInfo {
        self.until(what, |message| match message {
            ControlMessage::PeerUpdated(p) if p.session_id == session && pred(&p) => Some(p),
            _ => None,
        })
        .await
    }

    /// Read until the server closes the connection, and return the reason it gave before.
    pub async fn kicked(mut self) -> (IdentityKeypair, String) {
        let reason = self
            .until("being kicked", |message| match message {
                ControlMessage::Kicked { reason } => Some(reason),
                _ => None,
            })
            .await;
        tokio::time::timeout(WAIT, self.conn.closed())
            .await
            .expect("the connection closes");
        (self.device, reason)
    }
}
