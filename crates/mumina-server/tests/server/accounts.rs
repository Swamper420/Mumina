//! Signing in, and everything that changes who may be connected or do what.

use std::time::Duration;

use bytes::Bytes;
use mumina_crypto::IdentityKeypair;
use mumina_net::{recv_voice_datagram, send_voice_datagram};
use mumina_protocol::{
    AccountEvent, AccountInfo, AccountRequest, AuthCredential, AuthErrorCode, ControlMessage,
    DeviceInfo, InviteInfo, InviteKind, PROTOCOL_VERSION, Role, StreamKind, VoiceDatagram,
    VoiceFlags,
};
use mumina_server::admin::AccountAdmin;
use mumina_server::{ServerStore, init_data_dir};

use crate::support::{Client, Server, redeem};

const MEMBER: InviteKind = InviteKind::NewAccount { role: Role::Member };
const ADMIN: InviteKind = InviteKind::NewAccount { role: Role::Admin };

pub async fn start(tag: &str) -> Server {
    Server::start(tag, |_| {}).await
}

pub async fn clean_up(server: Server) {
    let dir = server.stop().await;
    let _ = std::fs::remove_dir_all(dir);
}

fn devices(event: AccountEvent) -> Option<Vec<DeviceInfo>> {
    match event {
        AccountEvent::Devices(devices) => Some(devices),
        _ => None,
    }
}

fn accounts(event: AccountEvent) -> Option<Vec<AccountInfo>> {
    match event {
        AccountEvent::Accounts(accounts) => Some(accounts),
        _ => None,
    }
}

fn invites(event: AccountEvent) -> Option<Vec<InviteInfo>> {
    match event {
        AccountEvent::Invites(invites) => Some(invites),
        _ => None,
    }
}

async fn pairing_code(owner: &mut Client) -> String {
    owner.request(AccountRequest::CreateDevicePairing).await;
    owner
        .event("a pairing code", |event| match event {
            AccountEvent::PairingCreated { code, .. } => Some(code),
            _ => None,
        })
        .await
}

fn pair(code: &str) -> AuthCredential {
    AuthCredential::PairDevice {
        code: code.to_string(),
        device_label: "Phone".to_string(),
    }
}

/// Add a new, connected device to the account of `owner`.
pub async fn add_device(server: &Server, owner: &mut Client) -> Client {
    let code = pairing_code(owner).await;
    let device = IdentityKeypair::generate();
    server.sign_in(&device, pair(&code)).await.expect("pair")
}

fn create_invite(kind: InviteKind) -> AccountRequest {
    AccountRequest::CreateInvite {
        kind,
        max_uses: 1,
        expires_in_secs: Some(3600),
    }
}

fn create_channel(name: &str) -> ControlMessage {
    ControlMessage::CreateChannel {
        name: name.to_string(),
        description: String::new(),
    }
}

async fn token_from(client: &mut Client, kind: InviteKind) -> String {
    client.request(create_invite(kind)).await;
    client
        .event("an invite", |event| match event {
            AccountEvent::InviteCreated { token, .. } => Some(token),
            _ => None,
        })
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn the_first_invite_makes_an_admin_and_the_key_is_enough_afterwards() {
    let dir = std::env::temp_dir().join(format!("mumina-server-first-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let path = dir.clone();
    let token = tokio::task::spawn_blocking(move || {
        let done = init_data_dir(&path, vec!["localhost".into()]).expect("init");
        done.admin_invite_token
    })
    .await
    .expect("init task");
    let server = Server::start("first-run", |cfg| {
        cfg.data_dir.clone_from(&dir);
        cfg.allow_member_invites = true;
    })
    .await;

    let device = IdentityKeypair::generate();
    let admin = server.sign_in(&device, redeem(&token, "Terry")).await;
    let admin = admin.expect("redeem");
    assert_eq!(admin.role, Role::Admin);
    assert!(admin.capabilities.member_invites);
    let me = &admin.peers[0];
    assert_eq!(
        (me.session_id, me.account_id, me.is_admin),
        (admin.session_id, admin.account_id, true)
    );
    assert_eq!(
        (me.username.as_str(), me.device_label.as_str()),
        ("Terry", "Terry's device")
    );
    let account = admin.account_id;
    drop(admin);
    let again = server.log_in(&device).await.expect("log in");
    assert_eq!(again.account_id, account);
    drop(again);
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn refusals_say_why_and_cost_nothing() {
    let server = start("refusals").await;
    let ann = server.join("Ann", Role::Member).await;
    let stranger = IdentityKeypair::generate();
    let code = |result: Result<Client, AuthErrorCode>| result.err().expect("a refusal");

    let refused = server.log_in(&stranger).await;
    assert_eq!(code(refused), AuthErrorCode::NotEnrolled);
    let refused = server.sign_in(&stranger, redeem("guess", "Bo")).await;
    assert_eq!(code(refused), AuthErrorCode::InvalidInvite);
    let refused = server.sign_in(&stranger, pair("0000-0000")).await;
    assert_eq!(code(refused), AuthErrorCode::InvalidPairingCode);
    // A challenge that was signed for another server's certificate.
    let enrolled = AuthCredential::EnrolledDevice;
    let refused = server.sign_in_for(&ann.device, enrolled, [7; 32]).await;
    assert_eq!(code(refused), AuthErrorCode::Other);

    let token = server.invite(MEMBER).await;
    let refused = server.sign_in(&stranger, redeem(&token, "ann")).await;
    assert_eq!(code(refused), AuthErrorCode::UsernameTaken);
    let refused = server.sign_in(&stranger, redeem(&token, "Bo B")).await;
    assert_eq!(code(refused), AuthErrorCode::InvalidUsername);
    let bo = server.sign_in(&stranger, redeem(&token, "Bo")).await;
    let bo = bo.expect("the invite still works");
    drop((ann, bo));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn guessing_is_cut_off_for_invites_and_codes_together() {
    let server = start("guessing").await;
    let ann = server.join("Ann", Role::Member).await;
    let token = server.invite(MEMBER).await;
    let guesser = IdentityKeypair::generate();
    for n in 0..10 {
        let credential = if n % 2 == 0 {
            redeem(&format!("{n:064x}"), "Bo")
        } else {
            pair("not a code")
        };
        assert!(server.sign_in(&guesser, credential).await.is_err());
    }
    for credential in [redeem(&token, "Bo"), pair("0000-0000")] {
        let refused = server.sign_in(&guesser, credential).await.err();
        assert_eq!(refused, Some(AuthErrorCode::TooManyAttempts));
    }
    // Whoever has an account is not locked out by a guessing neighbour.
    server.log_in(&ann.device).await.expect("log in");
    drop(ann);
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_full_server_does_not_use_up_the_invite() {
    let server = Server::start("full", |cfg| cfg.max_users = 1).await;
    let mut ann = server.join("Ann", Role::Member).await;
    let code = pairing_code(&mut ann).await;
    let token = server.invite(MEMBER).await;
    let bo = IdentityKeypair::generate();
    for credential in [redeem(&token, "Bo"), pair(&code)] {
        let refused = server.sign_in(&bo, credential).await.err();
        assert_eq!(refused, Some(AuthErrorCode::ServerFull));
    }
    ann.conn.close(0u32.into(), b"bye");
    drop(ann);
    // The place is free once the server has noticed.
    for _ in 0..100 {
        let refused = server.sign_in(&bo, redeem(&token, "Bo")).await.err();
        if refused.is_none() {
            return clean_up(server).await;
        }
        assert_eq!(refused, Some(AuthErrorCode::ServerFull));
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    panic!("the place never became free");
}

pub fn spoken(channel_id: u16, seq: u32) -> VoiceDatagram {
    VoiceDatagram {
        generation: 0,
        version: PROTOCOL_VERSION,
        flags: VoiceFlags::NONE,
        channel_id,
        // The server must not believe this.
        sender_id: 999,
        seq,
        timestamp: seq * 960,
        opus_payload: Bytes::from_static(b"hello"),
    }
}

/// Speak until `listener` hears something, and return who it came from.
async fn heard_from(speaker: &Client, listener: &Client) -> u16 {
    let speak = async {
        for seq in 0..u32::MAX {
            send_voice_datagram(&speaker.conn, &spoken(1, seq)).expect("speak");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::select! {
        () = speak => unreachable!("speaks until it is heard"),
        heard = tokio::time::timeout(
            Duration::from_secs(10),
            recv_voice_datagram(&listener.conn),
        ) => heard.expect("in time").expect("voice").sender_id,
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn two_devices_of_one_account_share_a_voice_channel() {
    let server = start("two-devices").await;
    let mut laptop = server.join("Ann", Role::Member).await;
    let mut phone = add_device(&server, &mut laptop).await;
    assert_eq!(phone.account_id, laptop.account_id);
    assert_ne!(phone.session_id, laptop.session_id);
    let entries: Vec<_> = phone
        .peers
        .iter()
        .map(|p| (p.session_id, p.device_label.as_str()))
        .collect();
    assert_eq!(
        entries,
        [
            (laptop.session_id, "Ann's device"),
            (phone.session_id, "Phone")
        ]
    );

    // The first device hears about the second one without asking.
    let list = laptop
        .event("both devices", |e| devices(e).filter(|d| d.len() == 2))
        .await;
    assert!(list.iter().all(|d| d.online));
    let current: Vec<_> = list.iter().filter(|d| d.current).collect();
    assert_eq!(current.len(), 1);
    assert_eq!(current[0].pubkey, laptop.device.public_key_bytes());

    for client in [&mut laptop, &mut phone] {
        let channel_id = Some(1);
        client
            .send(ControlMessage::JoinChannel { channel_id })
            .await;
        let own = client.session_id;
        client
            .peer(own, "the channel", |p| p.channel_id == channel_id)
            .await;
    }
    // Neither ever gets its own voice back.
    assert_eq!(heard_from(&laptop, &phone).await, laptop.session_id);
    assert_eq!(heard_from(&phone, &laptop).await, phone.session_id);
    drop((laptop, phone));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_pairing_code_works_once_and_can_be_cancelled() {
    let server = start("pairing").await;
    let mut ann = server.join("Ann", Role::Member).await;
    let code = pairing_code(&mut ann).await;
    let phone = IdentityKeypair::generate();
    drop(server.sign_in(&phone, pair(&code)).await.expect("pair"));
    // Its answer may have got lost, so the same device may show the code again.
    drop(server.sign_in(&phone, pair(&code)).await.expect("retry"));
    let other = IdentityKeypair::generate();
    let refused = server.sign_in(&other, pair(&code)).await.err();
    assert_eq!(refused, Some(AuthErrorCode::InvalidPairingCode));

    let code = pairing_code(&mut ann).await;
    ann.request(AccountRequest::CancelDevicePairing).await;
    // Requests are handled in order: once this is answered, the code is gone.
    ann.request(AccountRequest::ListDevices).await;
    ann.event("the devices", devices).await;
    let refused = server.sign_in(&other, pair(&code)).await.err();
    assert_eq!(refused, Some(AuthErrorCode::InvalidPairingCode));
    drop(ann);
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn revoking_a_device_disconnects_it_at_once() {
    let server = start("revoke").await;
    let mut laptop = server.join("Ann", Role::Member).await;
    let mut bo = server.join("Bo", Role::Member).await;
    let phone = add_device(&server, &mut laptop).await;
    let device = phone.device.public_key_bytes();
    let session = phone.session_id;

    let message = bo.refused(AccountRequest::RevokeDevice { device }).await;
    assert!(message.contains("Unknown device"), "{message}");
    laptop
        .request(AccountRequest::RevokeDevice { device })
        .await;
    let (phone, reason) = phone.kicked().await;
    assert!(reason.contains("removed"), "{reason}");
    let left = bo.until("the phone leaving", |message| match message {
        ControlMessage::PeerLeft { session_id } => Some(session_id),
        _ => None,
    });
    assert_eq!(left.await, session);
    laptop
        .event("one device", |e| devices(e).filter(|d| d.len() == 1))
        .await;
    let refused = server.log_in(&phone).await.err();
    assert_eq!(refused, Some(AuthErrorCode::NotEnrolled));
    drop((laptop, bo));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn disabling_an_account_ends_all_its_sessions() {
    let server = start("disable").await;
    let mut admin = server.join("Root", Role::Admin).await;
    let mut laptop = server.join("Ann", Role::Member).await;
    let phone = add_device(&server, &mut laptop).await;
    let code = pairing_code(&mut laptop).await;
    let account_id = laptop.account_id;
    let set = |disabled| AccountRequest::SetDisabled {
        account_id,
        disabled,
    };
    admin.request(set(true)).await;
    let (laptop, _) = laptop.kicked().await;
    let (phone, reason) = phone.kicked().await;
    assert!(reason.contains("disabled"), "{reason}");
    let ann = |list: Vec<AccountInfo>| list.into_iter().find(|a| a.account_id == account_id);
    admin
        .event("Ann disabled", |e| {
            accounts(e).and_then(ann).filter(|a| a.disabled)
        })
        .await;
    for device in [&laptop, &phone] {
        let refused = server.log_in(device).await.err();
        assert_eq!(refused, Some(AuthErrorCode::AccountDisabled));
    }
    let other = IdentityKeypair::generate();
    let refused = server.sign_in(&other, pair(&code)).await.err();
    assert_eq!(refused, Some(AuthErrorCode::InvalidPairingCode));

    admin.request(set(false)).await;
    let back = admin.event("Ann enabled", |e| {
        accounts(e).and_then(ann).filter(|a| !a.disabled)
    });
    assert_eq!(back.await.device_count, 2);
    server.log_in(&laptop).await.expect("back again");
    drop(admin);
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn members_cannot_do_what_admins_can() {
    let server = start("permissions").await;
    let mut admin = server.join("Root", Role::Admin).await;
    let mut ann = server.join("Ann", Role::Member).await;
    let (root_id, ann_id) = (admin.account_id, ann.account_id);
    assert!(!ann.capabilities.member_invites);
    for request in [
        AccountRequest::ListAccounts,
        AccountRequest::SetRole {
            account_id: ann_id,
            role: Role::Admin,
        },
        AccountRequest::SetDisabled {
            account_id: root_id,
            disabled: true,
        },
        create_invite(MEMBER),
        create_invite(ADMIN),
        create_invite(InviteKind::RecoverAccount {
            account_id: root_id,
        }),
    ] {
        let what = format!("{request:?}");
        let message = ann.refused(request).await;
        assert!(message.contains("Only admins"), "{what}: {message}");
    }
    ann.send(create_channel("Mine")).await;
    ann.until("a refusal", |message| {
        matches!(message, ControlMessage::ControlError { .. }).then_some(())
    })
    .await;

    // The only SuperUser can neither leave nor lock everybody out.
    let role = Role::Member;
    let account_id = root_id;
    let demote = AccountRequest::SetRole { account_id, role };
    let message = admin.refused(demote).await;
    assert!(message.contains("only SuperUser"), "{message}");
    let disabled = true;
    let disable = AccountRequest::SetDisabled {
        account_id,
        disabled,
    };
    let message = admin.refused(disable).await;
    assert!(message.contains("your own"), "{message}");

    // A member's invites are not another member's business.
    let token = token_from(&mut admin, MEMBER).await;
    let list = admin
        .event("the invites", |e| invites(e).filter(|i| !i.is_empty()))
        .await;
    assert_eq!(list[0].created_by, Some(root_id));
    ann.request(AccountRequest::ListInvites).await;
    assert!(ann.event("no invites", invites).await.is_empty());
    let invite_id = list[0].invite_id.clone();
    let revoke = AccountRequest::RevokeInvite { invite_id };
    assert!(ann.refused(revoke.clone()).await.contains("Unknown invite"));
    admin.request(revoke).await;
    admin
        .event("no invites", |e| invites(e).filter(Vec::is_empty))
        .await;
    let bo = IdentityKeypair::generate();
    let refused = server.sign_in(&bo, redeem(&token, "Bo")).await.err();
    assert_eq!(refused, Some(AuthErrorCode::InvalidInvite));
    drop((admin, ann));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn members_invite_members_where_the_server_allows_it() {
    let server = Server::start("member-invites", |cfg| cfg.allow_member_invites = true).await;
    let mut ann = server.join("Ann", Role::Member).await;
    let mut music = server.join("Music", Role::Bot).await;
    assert!(ann.capabilities.member_invites);
    let message = ann.refused(create_invite(ADMIN)).await;
    assert!(message.contains("only invite members"), "{message}");
    let bot = InviteKind::NewAccount { role: Role::Bot };
    ann.refused(create_invite(bot)).await;
    music.refused(create_invite(MEMBER)).await;

    let token = token_from(&mut ann, MEMBER).await;
    let bo = IdentityKeypair::generate();
    let bo = server.sign_in(&bo, redeem(&token, "Bo")).await;
    let bo = bo.expect("join");
    assert_eq!(bo.role, Role::Member);
    // The used invite leaves the list by itself.
    ann.event("no invites", |e| invites(e).filter(Vec::is_empty))
        .await;
    drop((ann, music, bo));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn names_and_roles_change_while_people_are_connected() {
    let server = start("live").await;
    let mut admin = server.join("Root", Role::Admin).await;
    let mut laptop = server.join("Ann", Role::Member).await;
    let phone = add_device(&server, &mut laptop).await;

    let display_name = "Ann K".to_string();
    laptop
        .request(AccountRequest::SetDisplayName { display_name })
        .await;
    // Both sessions of the account are renamed, in either order.
    let mut left = vec![laptop.session_id, phone.session_id];
    laptop
        .until("the new names", |message| {
            if let ControlMessage::PeerUpdated(peer) = message
                && peer.display_name == "Ann K"
            {
                assert_eq!(peer.username, "Ann");
                left.retain(|session| *session != peer.session_id);
            }
            left.is_empty().then_some(())
        })
        .await;

    let account_id = laptop.account_id;
    let role = Role::Admin;
    admin
        .request(AccountRequest::SetRole { account_id, role })
        .await;
    let own = laptop.session_id;
    laptop.peer(own, "being admin", |p| p.is_admin).await;
    // The new admin gets the lists of admins, and may do what admins do.
    laptop.event("the accounts", accounts).await;
    let bo = server.join("Bo", Role::Member).await;
    let (session_id, muted) = (bo.session_id, true);
    laptop
        .send(ControlMessage::ServerMutePeer { session_id, muted })
        .await;
    laptop
        .peer(session_id, "the mute", |p| p.server_muted)
        .await;
    drop((admin, laptop, phone, bo));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_running_server_follows_the_command_line() {
    let server = start("command-line").await;
    let mut ann = server.join("Ann", Role::Member).await;
    // Nobody is an admin yet, so everyone manages the channels.
    ann.send(create_channel("Everyone's")).await;
    ann.until("the channel", |message| match message {
        ControlMessage::ChannelCreated(channel) => Some(channel),
        _ => None,
    })
    .await;

    let mut bo = server.join("Bo", Role::Member).await;
    let dir = server.dir.clone();
    let token = tokio::task::spawn_blocking(move || {
        let cli = AccountAdmin::open(&dir).expect("open");
        cli.set_role("ann", Role::Admin).expect("set role");
        assert!(cli.set_role("ann", Role::Member).is_err(), "the last admin");
        let day = Some(Duration::from_secs(86_400));
        let made = cli.create_invite(Role::Member, Some("bo"), 1, day);
        made.expect("invite").1
    })
    .await
    .expect("command line");
    let own = ann.session_id;
    ann.peer(own, "being admin", |p| p.is_admin).await;
    bo.send(create_channel("Bo's")).await;
    bo.until("a refusal", |message| {
        matches!(message, ControlMessage::ControlError { .. }).then_some(())
    })
    .await;

    // The recovery invite lets a new device into Bo's account.
    let device = IdentityKeypair::generate();
    let recovered = server.sign_in(&device, redeem(&token, "whatever")).await;
    assert_eq!(recovered.expect("recover").account_id, bo.account_id);
    drop((ann, bo));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_admins_of_a_v8_server_stay_admins() {
    let key = IdentityKeypair::generate();
    let (id, fingerprint) = (key.public_key_bytes(), key.fingerprint());
    // Only made into a v8 database before the server starts.
    let dir = std::env::temp_dir().join(format!("mumina-server-v8-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    drop(ServerStore::open(&dir, 1 << 20, 1 << 24).expect("store"));
    {
        let conn = rusqlite::Connection::open(dir.join("mumina.db")).expect("raw");
        conn.execute_batch(
            "DROP TABLE invites; DROP TABLE account_devices; DROP TABLE accounts;
             CREATE TABLE known_peers (pubkey BLOB PRIMARY KEY, last_nickname TEXT NOT NULL,
                 first_seen_ms INTEGER NOT NULL, last_seen_ms INTEGER NOT NULL,
                 is_bot INTEGER NOT NULL DEFAULT 0);",
        )
        .expect("back to v8");
        conn.execute(
            "INSERT INTO known_peers VALUES (?1, 'Old Admin', 1, 2, 0)",
            [id],
        )
        .expect("known peer");
    }
    let server = Server::start("v8-admins", |cfg| {
        cfg.data_dir.clone_from(&dir);
        cfg.admin_pubkeys = vec![fingerprint];
    })
    .await;
    let admin = server.log_in(&key).await.expect("the old key still works");
    assert_eq!((admin.account_id, admin.role), (id, Role::Admin));
    assert_eq!(admin.peers[0].username, "old_admin");
    drop(admin);
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn stalled_voice_bind_and_bad_initial_stream_are_closed_promptly() {
    let server = start("preauth-deadlines").await;

    // 1. Opening any stream other than Control or VoiceBind first closes immediately.
    let (_ep1, bad_conn) = server.dial().await;
    let (mut bad_send, _bad_recv) = bad_conn.open_bi().await.expect("open_bi");
    mumina_net::write_stream_kind(&mut bad_send, StreamKind::Chat)
        .await
        .expect("write kind");
    tokio::time::timeout(Duration::from_secs(2), bad_conn.closed())
        .await
        .expect("bad initial stream closed promptly");

    // 2. Opening VoiceBind and stalling without sending the 18-byte token closes within ~2 s.
    let (_ep2, stalled_conn) = server.dial().await;
    let (mut vb_send, _vb_recv) = stalled_conn.open_bi().await.expect("open_bi");
    mumina_net::write_stream_kind(&mut vb_send, StreamKind::VoiceBind)
        .await
        .expect("write kind");
    tokio::time::timeout(Duration::from_secs(4), stalled_conn.closed())
        .await
        .expect("stalled VoiceBind closed promptly");

    clean_up(server).await;
}
