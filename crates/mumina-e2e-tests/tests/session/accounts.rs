//! Accounts over a real loopback server: an invite is used once and never stored, a second
//! device joins by pairing code, both devices are one person to everybody else but two
//! connections, and a device that was removed stays out until it is invited back.

use std::net::SocketAddr;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use super::support::{
    admin_request, invite_credential, invite_request, invite_token, open_store, request,
};
use mumina_audio::EncodedVoiceFrame;
use mumina_client_core::{
    AccountEvent, AccountRequest, AccountSnapshot, AuthCredential, AuthErrorCode, ClientController,
    ClientEngine, ClientError, ClientSession, ClientSnapshot, ConnectCredential, ConnectParams,
    ConnectRequest, ConnectResult, ConnectionState, ControllerEvent, InviteKind, InviteSecret,
    Role, SessionEvent, parse_invite_uri,
};
use mumina_net::{PinnedFingerprintPolicy, generate_self_signed_cert};
use mumina_protocol::{SocialEvent, VoiceDatagram, VoiceFlags};
use mumina_server::{MuminaServer, ServerConfig, ServerError, ServerStore};
use tokio::sync::{broadcast, watch};
use tokio::task::JoinHandle;

const WAIT: Duration = Duration::from_secs(5);

/// A running server with its own folder, which also holds the folders of its clients.
struct Rig {
    dir: PathBuf,
    addr: SocketAddr,
    store: ServerStore,
    fingerprint: [u8; 32],
    fingerprint_text: String,
    stop: watch::Sender<bool>,
    server: JoinHandle<Result<(), ServerError>>,
}

impl Rig {
    async fn start(tag: &str) -> Self {
        let dir =
            std::env::temp_dir().join(format!("mumina-accounts-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let mut config = ServerConfig::default_with_data_dir(dir.join("server"));
        config.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
        let store = open_store(&config);
        let cert = generate_self_signed_cert(vec!["localhost".into()]).expect("cert");
        let server = MuminaServer::bind(config, cert.cert_der.clone(), cert.key_pkcs8_der.clone())
            .expect("bind server");
        let addr = server.local_addr().expect("address");
        let (stop, stopped) = watch::channel(false);
        Self {
            dir,
            addr,
            store,
            fingerprint: cert.fingerprint_sha256,
            fingerprint_text: cert.fingerprint_display.clone(),
            stop,
            server: tokio::spawn(server.run(stopped)),
        }
    }

    /// The client that lives in folder `name`, with `name` as its device label.
    async fn client(&self, name: &str) -> ClientController {
        let client = ClientController::open_in_dir(&self.dir.join(name)).expect("open client");
        client
            .edit_settings(|s| {
                s.device_label = name.to_string();
                s.reconnect_max_backoff_secs = 2;
            })
            .await
            .expect("name the device");
        client
    }

    async fn try_connect(
        &self,
        client: &ClientController,
        request: ConnectRequest,
    ) -> Result<ClientSnapshot, ClientError> {
        let result = client
            .connect(ConnectRequest {
                expected_fingerprint: Some(self.fingerprint_text.clone()),
                ..request
            })
            .await?;
        match result {
            ConnectResult::Connected { snapshot } => Ok(*snapshot),
            other => panic!("expected Connected, got {other:?}"),
        }
    }

    async fn connect(&self, client: &ClientController, request: ConnectRequest) -> AccountSnapshot {
        let snapshot = self.try_connect(client, request).await.expect("connect");
        snapshot.account.expect("signed in")
    }

    /// Connect as the account this device already belongs to.
    async fn reconnect(&self, client: &ClientController) -> AccountSnapshot {
        let request = request(self.addr, ConnectCredential::Enrolled);
        self.connect(client, request).await
    }

    /// Add the new device `name` to the account `owner` is signed in to, through a shared link.
    async fn pair(
        &self,
        owner: &ClientController,
        name: &str,
    ) -> (ClientController, AccountSnapshot) {
        let mut events = owner.subscribe_events();
        owner
            .account_request(AccountRequest::CreateDevicePairing)
            .await
            .expect("ask for a code");
        let code = next(&mut events, "a pairing code", |event| match event {
            ControllerEvent::Account(AccountEvent::PairingCreated { code, .. }) => Some(code),
            _ => None,
        })
        .await;
        let link = owner.share_uri(InviteSecret::Pair(code)).expect("a link");
        let link = parse_invite_uri(&link).expect("parse link");
        let Some(InviteSecret::Pair(code)) = link.secret else {
            panic!("no pairing code in {link:?}");
        };
        let device = self.client(name).await;
        let request = request(self.addr, ConnectCredential::Pair { code });
        let account = self.connect(&device, request).await;
        (device, account)
    }

    async fn stop(self, clients: impl IntoIterator<Item = ClientController>) {
        for client in clients {
            client.disconnect().await;
        }
        let _ = self.stop.send(true);
        self.server
            .await
            .expect("server task")
            .expect("server shutdown");
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

async fn next<T>(
    events: &mut broadcast::Receiver<ControllerEvent>,
    what: &str,
    mut pick: impl FnMut(ControllerEvent) -> Option<T>,
) -> T {
    tokio::time::timeout(WAIT, async {
        loop {
            match events.recv().await {
                Ok(event) => {
                    if let Some(found) = pick(event) {
                        return found;
                    }
                }
                Err(broadcast::error::RecvError::Lagged(_)) => {}
                Err(broadcast::error::RecvError::Closed) => panic!("events closed"),
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

async fn wait_for(
    client: &ClientController,
    what: &str,
    pred: impl Fn(&ClientSnapshot) -> bool,
) -> ClientSnapshot {
    let deadline = tokio::time::Instant::now() + WAIT;
    loop {
        let snapshot = client.snapshot().await;
        if pred(&snapshot) {
            return snapshot;
        }
        assert!(
            tokio::time::Instant::now() < deadline,
            "timed out waiting for {what}"
        );
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

fn refused<T: std::fmt::Debug>(result: Result<T, ClientError>) -> AuthErrorCode {
    match result {
        Err(ClientError::Auth { code, reason }) => {
            assert!(!reason.is_empty());
            code
        }
        other => panic!("expected a refusal, got {other:?}"),
    }
}

#[tokio::test]
async fn an_invite_signs_up_and_the_device_key_is_enough_afterwards() {
    let rig = Rig::start("invite").await;
    let invited = invite_request(&rig.store, rig.addr, "Aino").await;
    let ConnectCredential::Invite { token, .. } = invited.credential.clone() else {
        unreachable!("invite_request makes invites");
    };
    let client = rig.client("Laptop").await;
    let stranger = request(rig.addr, ConnectCredential::Enrolled);
    assert_eq!(
        refused(rig.try_connect(&client, stranger).await),
        AuthErrorCode::NotEnrolled
    );
    let saved = ConnectRequest {
        save_bookmark: true,
        ..invited
    };
    let account = rig.connect(&client, saved).await;
    assert_eq!(
        (account.username.as_str(), account.display_name.as_str()),
        ("Aino", "Aino")
    );
    assert_eq!(account.role, Role::Member);
    client.disconnect().await;
    assert_eq!(client.snapshot().await.account, None);
    drop(client);

    let settings = std::fs::read_to_string(rig.dir.join("Laptop").join("settings.toml"));
    assert!(!settings.expect("settings").contains(&token));

    // A fresh start of the app.
    let client = rig.client("Laptop").await;
    assert_eq!(rig.reconnect(&client).await, account);

    // A new display name reaches our own snapshot; the username stays.
    client
        .account_request(AccountRequest::SetDisplayName {
            display_name: "Aino K".into(),
        })
        .await
        .expect("rename");
    let renamed = wait_for(&client, "the new name", |s| {
        s.account
            .as_ref()
            .is_some_and(|a| a.display_name == "Aino K")
    })
    .await;
    assert_eq!(renamed.account.expect("account").username, "Aino");
    rig.stop([client]).await;
}

#[tokio::test]
async fn a_paired_device_is_the_same_person_on_a_connection_of_its_own() {
    let rig = Rig::start("pair").await;
    let laptop = rig.client("Laptop").await;
    let bob = rig.client("Bob").await;
    let first = invite_request(&rig.store, rig.addr, "Aino").await;
    let account = rig.connect(&laptop, first).await;
    let second = invite_request(&rig.store, rig.addr, "Bob").await;
    rig.connect(&bob, second).await;

    let (phone, paired) = rig.pair(&laptop, "Phone").await;
    assert_eq!(paired.account_id, account.account_id);
    assert_eq!(paired.username, "Aino");
    assert_ne!(paired.device_pubkey, account.device_pubkey);

    let mut events = phone.subscribe_events();
    phone
        .account_request(AccountRequest::ListDevices)
        .await
        .expect("list devices");
    let devices = next(&mut events, "the device list", |event| match event {
        ControllerEvent::Account(AccountEvent::Devices(devices)) => Some(devices),
        _ => None,
    })
    .await;
    let mut labels: Vec<_> = devices.iter().map(|d| (&*d.label, d.current)).collect();
    labels.sort_unstable();
    assert_eq!(labels, [("Laptop", false), ("Phone", true)]);

    // Bob sees one person twice, and each device has a volume of its own.
    let snapshot = wait_for(&bob, "both devices", |s| {
        let same = s.peers.iter().filter(|p| p.pubkey == account.account_id);
        same.count() == 2
    })
    .await;
    let session = |label: &str| {
        let peer = snapshot.peers.iter().find(|p| p.device_label == label);
        peer.expect("device in the roster").session_id
    };
    let (on_laptop, on_phone) = (session("Laptop"), session("Phone"));
    bob.set_peer_volume(on_phone, 30, false)
        .await
        .expect("set volume");
    let volumes = |s: &ClientSnapshot| {
        let of = |id| s.peers.iter().find(|p| p.session_id == id);
        [on_laptop, on_phone].map(|id| of(id).map(|p| p.local_volume_pct))
    };
    assert_eq!(volumes(&bob.snapshot().await), [Some(100), Some(30)]);
    bob.disconnect().await;
    rig.reconnect(&bob).await;
    assert_eq!(volumes(&bob.snapshot().await), [Some(100), Some(30)]);

    rig.stop([laptop, phone, bob]).await;
}

async fn session_event<T>(
    session: &ClientSession,
    what: &str,
    mut pick: impl FnMut(SessionEvent) -> Option<T>,
) -> T {
    tokio::time::timeout(WAIT, async {
        loop {
            let event = session.recv_event().await.expect("session ended");
            if let Some(found) = pick(event) {
                return found;
            }
        }
    })
    .await
    .unwrap_or_else(|_| panic!("timed out waiting for {what}"))
}

/// Say `word` until `listener` hears it: datagrams may get lost.
async fn heard(speaker: &ClientSession, listener: &ClientSession, word: &[u8]) -> VoiceDatagram {
    let speak = async {
        let mut ticks = tokio::time::interval(Duration::from_millis(20));
        for seq in 0..u32::MAX {
            ticks.tick().await;
            let frame = EncodedVoiceFrame {
                flags: VoiceFlags::NONE,
                seq,
                timestamp: seq * 960,
                opus_payload: word.to_vec().into(),
            };
            speaker.send_voice_frame(1, frame).expect("send voice");
        }
    };
    tokio::select! {
        () = speak => unreachable!("speaks until it is heard"),
        heard = tokio::time::timeout(WAIT, listener.recv_voice_datagram()) => {
            heard.expect("timed out listening").expect("voice stream ended")
        }
    }
}

#[tokio::test]
async fn two_devices_of_one_account_hear_each_other() {
    let rig = Rig::start("voice").await;
    let sign_in = async |name: &str, credential: AuthCredential| {
        let engine = ClientEngine::open_in_dir(&rig.dir.join(name)).expect("open engine");
        let session = engine.connect(ConnectParams {
            server_addr: rig.addr,
            server_name: "localhost".into(),
            credential,
            tofu_policy: Arc::new(PinnedFingerprintPolicy {
                expected_sha256: rig.fingerprint,
            }),
        });
        session.await.expect("connect")
    };
    let laptop = sign_in("Laptop", invite_credential(&rig.store, "Aino").await).await;
    laptop
        .account_request(AccountRequest::CreateDevicePairing)
        .await
        .expect("ask for a code");
    let code = session_event(&laptop, "a pairing code", |event| match event {
        SessionEvent::Account(AccountEvent::PairingCreated { code, .. }) => Some(code),
        _ => None,
    })
    .await;
    let device_label = "Phone".to_string();
    let phone = sign_in("Phone", AuthCredential::PairDevice { code, device_label }).await;
    assert_eq!(phone.account_id(), laptop.account_id());
    assert_ne!(phone.session_id(), laptop.session_id());

    for session in [&laptop, &phone] {
        session.join_channel(Some(1)).await.expect("join");
        let own = session.session_id();
        session_event(session, "the channel", |event| match event {
            SessionEvent::PeerUpdated(p) if p.session_id == own => p.channel_id,
            _ => None,
        })
        .await;
    }
    for (speaker, listener) in [(&laptop, &phone), (&phone, &laptop)] {
        let word = speaker.session_id().to_le_bytes();
        let voice = heard(speaker, listener, &word).await;
        assert_eq!(voice.sender_id, speaker.session_id());
        assert_eq!(&voice.opus_payload[..], &word[..]);
    }

    laptop.disconnect().await;
    phone.disconnect().await;
    rig.stop([]).await;
}

#[tokio::test]
async fn reading_on_one_device_reads_on_the_other() {
    let rig = Rig::start("read").await;
    let laptop = rig.client("Laptop").await;
    let bob = rig.client("Bob").await;
    let first = invite_request(&rig.store, rig.addr, "Aino").await;
    rig.connect(&laptop, first).await;
    let second = invite_request(&rig.store, rig.addr, "Bob").await;
    rig.connect(&bob, second).await;
    let (phone, _) = rig.pair(&laptop, "Phone").await;

    let mut on_laptop = laptop.subscribe_events();
    let mut on_phone = phone.subscribe_events();
    bob.send_chat_message(1, "hello both".into(), None)
        .await
        .expect("send");
    let message = |event| match event {
        ControllerEvent::ChatMessage(m) if m.body == "hello both" => Some(m),
        _ => None,
    };
    let seen = next(&mut on_phone, "the message", message).await;
    assert_eq!(
        next(&mut on_laptop, "the message", message).await.id,
        seen.id
    );

    phone.mark_channel_read(1, seen.id).await.expect("read");
    next(&mut on_laptop, "the read state", |event| match event {
        ControllerEvent::Social(SocialEvent::ReadState(states)) => states
            .iter()
            .any(|s| s.channel_id == 1 && s.last_read_message_id == seen.id)
            .then_some(()),
        _ => None,
    })
    .await;

    // What one device writes is the other's own message too.
    phone
        .send_chat_message(1, "from my phone".into(), None)
        .await
        .expect("send");
    let own = next(&mut on_laptop, "the phone's message", |event| match event {
        ControllerEvent::ChatMessage(m) if m.body == "from my phone" => Some(m.is_own),
        _ => None,
    })
    .await;
    assert!(own);
    rig.stop([laptop, phone, bob]).await;
}

#[tokio::test]
async fn a_revoked_device_is_kicked_and_stays_away() {
    let rig = Rig::start("revoke").await;
    let laptop = rig.client("Laptop").await;
    let first = invite_request(&rig.store, rig.addr, "Aino").await;
    rig.connect(&laptop, first).await;
    let (phone, account) = rig.pair(&laptop, "Phone").await;

    laptop
        .account_request(AccountRequest::RevokeDevice {
            device: account.device_pubkey,
        })
        .await
        .expect("revoke");
    wait_for(&phone, "the phone to be thrown out", |s| {
        s.connection == ConnectionState::Disconnected
    })
    .await;
    // Longer than its first two reconnect attempts would take.
    tokio::time::sleep(Duration::from_secs(4)).await;
    let snapshot = phone.snapshot().await;
    assert_eq!(snapshot.connection, ConnectionState::Disconnected);
    assert_eq!(phone.share_uri(InviteSecret::Invite("x".into())), None);
    let again = request(rig.addr, ConnectCredential::Enrolled);
    assert_eq!(
        refused(rig.try_connect(&phone, again).await),
        AuthErrorCode::NotEnrolled
    );
    // The other device is not affected.
    let snapshot = laptop.snapshot().await;
    assert!(matches!(
        snapshot.connection,
        ConnectionState::Connected { .. }
    ));
    assert_eq!(snapshot.peers.len(), 1);
    rig.stop([laptop, phone]).await;
}

#[tokio::test]
async fn a_recovery_invite_gives_the_same_account_back() {
    let rig = Rig::start("recover").await;
    let lost = rig.client("Lost").await;
    let first = invite_request(&rig.store, rig.addr, "Aino").await;
    let account = rig.connect(&lost, first).await;
    lost.disconnect().await;

    // An admin makes the invite from their client.
    let admin = rig.client("Admin").await;
    let chief = admin_request(&rig.store, rig.addr, "Chief").await;
    assert_eq!(rig.connect(&admin, chief).await.role, Role::Admin);
    let mut events = admin.subscribe_events();
    admin
        .account_request(AccountRequest::CreateInvite {
            kind: InviteKind::RecoverAccount {
                account_id: account.account_id,
            },
            max_uses: 1,
            expires_in_secs: Some(3600),
        })
        .await
        .expect("create invite");
    let token = next(&mut events, "the recovery invite", |event| match event {
        ControllerEvent::Account(AccountEvent::InviteCreated { token, .. }) => Some(token),
        _ => None,
    })
    .await;

    let found = rig.client("Found").await;
    let recover = |token: String| {
        let credential = ConnectCredential::Invite {
            token,
            username: String::new(),
            display_name: String::new(),
        };
        request(rig.addr, credential)
    };
    let recovered = rig.connect(&found, recover(token.clone())).await;
    assert_eq!(recovered.account_id, account.account_id);
    assert_eq!(recovered.username, "Aino");
    assert_ne!(recovered.device_pubkey, account.device_pubkey);

    // It worked once.
    let thief = rig.client("Thief").await;
    assert_eq!(
        refused(rig.try_connect(&thief, recover(token)).await),
        AuthErrorCode::InvalidInvite
    );
    rig.stop([admin, found, lost, thief]).await;
}

#[tokio::test]
async fn wrong_invites_codes_and_usernames_are_told_apart() {
    let rig = Rig::start("refuse").await;
    let aino = rig.client("Aino").await;
    let first = invite_request(&rig.store, rig.addr, "Aino").await;
    rig.connect(&aino, first).await;

    let bob = rig.client("Bob").await;
    let role = Role::Member;
    let token = invite_token(&rig.store, InviteKind::NewAccount { role }).await;
    let sign_up = |token: &str, username: &str| {
        let credential = ConnectCredential::Invite {
            token: token.to_string(),
            username: username.to_string(),
            display_name: "Bob".to_string(),
        };
        request(rig.addr, credential)
    };
    for (request, code) in [
        (
            sign_up(&"0".repeat(64), "bob"),
            AuthErrorCode::InvalidInvite,
        ),
        (sign_up(&token, "aINO"), AuthErrorCode::UsernameTaken),
        (sign_up(&token, "two words"), AuthErrorCode::InvalidUsername),
        (
            request(
                rig.addr,
                ConnectCredential::Pair {
                    code: "K7M9-P4X2".into(),
                },
            ),
            AuthErrorCode::InvalidPairingCode,
        ),
    ] {
        assert_eq!(refused(rig.try_connect(&bob, request).await), code);
        assert_eq!(bob.snapshot().await.account, None);
    }
    // A refused name does not use the invite up.
    let account = rig.connect(&bob, sign_up(&token, "bob")).await;
    assert_eq!(account.username, "bob");
    rig.stop([aino, bob]).await;
}
