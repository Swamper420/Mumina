//! Accounts, devices and invites, with the clock injected. Pairing codes are tested in
//! `crate::accounts::pairing`, and the whole over a connection in `tests/accounts.rs`.

use std::time::Duration;

use mumina_protocol::{InviteInfo, InviteKind};

use super::*;

const DAY: Duration = Duration::from_secs(24 * 60 * 60);
const DAY_MS: i64 = 24 * 60 * 60 * 1000;
const NOW: i64 = 1_800_000_000_000;

const MEMBER: InviteKind = InviteKind::NewAccount { role: Role::Member };
const ADMIN: InviteKind = InviteKind::NewAccount { role: Role::Admin };
const BOT: InviteKind = InviteKind::NewAccount { role: Role::Bot };

impl ServerStore {
    /// An account with a fixed ID and one device, whose key is the ID.
    pub(crate) async fn add_test_account(&self, id: AccountId, name: &str, role: Role) {
        let name = name.to_string();
        self.accounts_db(move |conn, now| {
            conn.execute(
                "INSERT INTO accounts (account_id, username, display_name, role, created_at_ms)
                 VALUES (?1, ?2, ?2, ?3, ?4)",
                params![id, name, role_to_db(role), now],
            )?;
            Ok::<_, ServerError>(enroll(conn, &id, &id, "Test device", now)?)
        })
        .await
        .expect("add account");
    }
}

fn database() -> Connection {
    let conn = Connection::open_in_memory().expect("open");
    conn.execute_batch("PRAGMA foreign_keys = ON;")
        .expect("foreign keys");
    create_tables(&conn).expect("tables");
    conn
}

fn invite(conn: &Connection, kind: &InviteKind, max_uses: u32) -> (InviteInfo, String) {
    create_invite(conn, kind, None, max_uses, Some(DAY), NOW).expect("invite")
}

fn redeem(
    conn: &Connection,
    token: &str,
    device: u8,
    username: &str,
    now: i64,
) -> Result<Login, AuthFailure> {
    let request = Redemption {
        token: token.to_string(),
        device: [device; 32],
        username: username.to_string(),
        display_name: String::new(),
        device_label: format!("Device {device}"),
    };
    redeem_invite(conn, &request, true, now)
}

/// A new account with one device.
fn join(conn: &Connection, kind: &InviteKind, device: u8, username: &str) -> Account {
    let (_, token) = invite(conn, kind, 1);
    redeem(conn, &token, device, username, NOW)
        .expect("join")
        .account
}

#[track_caller]
fn assert_refused(result: Result<Login, AuthFailure>, want: AuthErrorCode) {
    match result {
        Err(AuthFailure::Refused { code, .. }) => assert_eq!(code, want),
        other => panic!("expected {want:?}, got {other:?}"),
    }
}

fn uses(conn: &Connection) -> Vec<u32> {
    let mut stmt = conn
        .prepare("SELECT uses FROM invites ORDER BY rowid")
        .expect("prepare");
    let rows = stmt.query_map([], |r| r.get(0)).expect("query");
    rows.map(|r| r.expect("row")).collect()
}

#[test]
fn an_invite_makes_an_account_with_its_role_and_first_device() {
    let conn = database();
    let (info, token) = invite(&conn, &ADMIN, 1);
    assert_eq!(token.len(), 64);
    assert!(!token.contains(&info.invite_id));
    let pasted = format!(" {}\n", token.to_uppercase());
    let login = redeem(&conn, &pasted, 1, "Terry", NOW).expect("redeem");
    assert!(login.enrolled_now);
    assert_eq!(login.account.role, Role::Admin);
    assert_eq!(login.account.display_name, "Terry", "falls back");
    assert_ne!(login.account.id, [1; 32], "not the device key");
    assert_eq!(login.device_label, "Device 1");

    let again = log_in(&conn, &[1; 32], true, NOW + 5).expect("log in");
    assert_eq!(again.account, login.account);
    assert!(!again.enrolled_now);
    let list = devices(&conn, &login.account.id).expect("devices");
    assert_eq!(list.len(), 1);
    assert_eq!(list[0].last_seen_ms, (NOW + 5) as u64);
    assert_refused(
        log_in(&conn, &[2; 32], true, NOW),
        AuthErrorCode::NotEnrolled,
    );
}

#[test]
fn only_the_hash_of_a_token_is_stored() {
    let conn = database();
    let (_, token) = invite(&conn, &MEMBER, 1);
    let stored: Vec<u8> = conn
        .query_row("SELECT token_sha256 FROM invites", [], |r| r.get(0))
        .expect("row");
    assert_eq!(stored.len(), 32);
    assert_ne!(hex::encode(&stored), token);
    assert_refused(
        redeem(&conn, &hex::encode(stored), 1, "eve", NOW),
        AuthErrorCode::InvalidInvite,
    );
}

#[test]
fn used_expired_revoked_and_unknown_invites_look_the_same() {
    let conn = database();
    let (_, used) = invite(&conn, &MEMBER, 1);
    redeem(&conn, &used, 1, "ann", NOW).expect("first use");
    let (_, expired) = invite(&conn, &MEMBER, 1);
    let (info, revoked) = invite(&conn, &MEMBER, 1);
    revoke_invite(&conn, &info.invite_id, None, NOW).expect("revoke");
    for (token, now) in [
        (used.as_str(), NOW),
        (expired.as_str(), NOW + DAY_MS),
        (revoked.as_str(), NOW),
        ("0".repeat(64).as_str(), NOW),
        ("", NOW),
        ("not a token", NOW),
    ] {
        assert_refused(
            redeem(&conn, token, 9, "bo", now),
            AuthErrorCode::InvalidInvite,
        );
    }
    redeem(&conn, &expired, 9, "bo", NOW + DAY_MS - 1).expect("still valid");
}

#[test]
fn a_refused_name_leaves_the_invite_unused() {
    let conn = database();
    join(&conn, &MEMBER, 1, "Ann");
    let (_, token) = invite(&conn, &MEMBER, 1);
    assert_refused(
        redeem(&conn, &token, 2, "aNN", NOW),
        AuthErrorCode::UsernameTaken,
    );
    assert_refused(
        redeem(&conn, &token, 2, "two words", NOW),
        AuthErrorCode::InvalidUsername,
    );
    assert_eq!(uses(&conn), [1, 0]);
    assert_eq!(list_accounts(&conn).expect("accounts").len(), 1);
    assert_refused(
        log_in(&conn, &[2; 32], true, NOW),
        AuthErrorCode::NotEnrolled,
    );
    redeem(&conn, &token, 2, "bo", NOW).expect("another name");
}

#[test]
fn an_invite_works_as_often_as_it_says() {
    let conn = database();
    let (_, twice) = invite(&conn, &MEMBER, 2);
    let (_, unlimited) = invite(&conn, &MEMBER, 0);
    redeem(&conn, &twice, 1, "u1", NOW).expect("one");
    redeem(&conn, &twice, 2, "u2", NOW).expect("two");
    assert_refused(
        redeem(&conn, &twice, 3, "u3", NOW),
        AuthErrorCode::InvalidInvite,
    );
    for device in 3..8 {
        redeem(&conn, &unlimited, device, &format!("u{device}"), NOW).expect("unlimited");
    }
    assert_eq!(uses(&conn), [2, 5]);
}

#[test]
fn an_enrolled_device_is_logged_in_without_using_an_invite() {
    let conn = database();
    let (_, first) = invite(&conn, &MEMBER, 1);
    let ann = redeem(&conn, &first, 1, "ann", NOW).expect("join").account;
    // The answer got lost, so the client tries again with the same, now used, invite.
    let retry = redeem(&conn, &first, 1, "ann", NOW).expect("retry");
    assert_eq!(retry.account, ann);
    assert!(!retry.enrolled_now);
    let (_, second) = invite(&conn, &ADMIN, 1);
    let login = redeem(&conn, &second, 1, "other", NOW).expect("log in");
    assert_eq!(login.account, ann, "no second account, no new role");
    assert_eq!(uses(&conn), [1, 0]);
}

#[test]
fn invites_are_limited_and_listed_while_they_work() {
    let conn = database();
    let make = |by: Option<&AccountId>, max_uses, expires| {
        create_invite(&conn, &MEMBER, by, max_uses, expires, NOW)
    };
    assert!(make(None, 0, None).is_err(), "unlimited needs an expiry");
    assert!(make(None, 1, Some(Duration::ZERO)).is_err());
    assert!(make(None, 1, Some(DAY * 400)).is_err());
    let ann = join(&conn, &MEMBER, 1, "ann").id;
    for _ in 0..50 {
        make(Some(&ann), 1, Some(DAY)).expect("within the limit");
    }
    assert!(make(Some(&ann), 1, Some(DAY)).is_err(), "too many");
    let (forever, _) = make(None, 1, None).expect("the command line has no limit");

    let ids = |by, now| -> Vec<String> {
        let list = list_invites(&conn, by, now).expect("list");
        list.into_iter().map(|i| i.invite_id).collect()
    };
    assert_eq!(ids(None, NOW).len(), 51, "the used one is gone");
    let own = ids(Some(&ann), NOW);
    assert_eq!(own.len(), 50);
    assert_eq!(
        ids(None, NOW + DAY_MS),
        std::slice::from_ref(&forever.invite_id)
    );

    let revoke = |id: &str, by| revoke_invite(&conn, id, by, NOW);
    assert!(revoke(&forever.invite_id, Some(&ann)).is_err(), "not hers");
    revoke(&own[0], Some(&ann)).expect("her own");
    assert!(revoke(&own[0], Some(&ann)).is_err(), "already revoked");
    make(Some(&ann), 1, Some(DAY)).expect("room again");
}

#[test]
fn a_recovery_invite_adds_a_device_to_its_account() {
    let conn = database();
    let ann = join(&conn, &MEMBER, 1, "ann");
    let bo = join(&conn, &MEMBER, 2, "bo");
    let recover = InviteKind::RecoverAccount { account_id: ann.id };
    let (_, token) = invite(&conn, &recover, 1);
    let login = redeem(&conn, &token, 3, "ignored name", NOW).expect("recover");
    assert_eq!(login.account, ann);
    assert_eq!(devices(&conn, &ann.id).expect("devices").len(), 2);

    // Bo's device moves to Ann, because that is what the invite says.
    let (_, token) = invite(&conn, &recover, 1);
    let login = redeem(&conn, &token, 2, "", NOW).expect("move");
    assert_eq!(login.account, ann);
    assert!(devices(&conn, &bo.id).expect("devices").is_empty());

    let nobody = InviteKind::RecoverAccount {
        account_id: [9; 32],
    };
    assert!(create_invite(&conn, &nobody, None, 1, Some(DAY), NOW).is_err());
    assert!(create_invite(&conn, &recover, None, 2, Some(DAY), NOW).is_err());
}

#[test]
fn devices_of_an_account_have_different_labels() {
    let conn = database();
    let terry = join(&conn, &MEMBER, 1, "terry");
    let pair = |device: u8, label: &str| {
        pair_device(&conn, &terry.id, &[device; 32], label, true, NOW)
            .expect("pair")
            .device_label
    };
    assert_eq!(pair(2, "Windows 11"), "Windows 11");
    assert_eq!(pair(3, "Windows 11"), "Windows 11 #2");
    assert_eq!(pair(4, "Windows 11"), "Windows 11 #3");
    let long = "y".repeat(MAX_DEVICE_LABEL_CHARS);
    assert_eq!(pair(5, &long), long);
    let second = pair(6, &long);
    assert!(second.ends_with("y #2") && second.len() == MAX_DEVICE_LABEL_CHARS);

    let label = |device: u8| {
        let list = devices(&conn, &terry.id).expect("devices");
        let found = list.into_iter().find(|d| d.pubkey == [device; 32]);
        found.expect("enrolled").label
    };
    let rename = |device: u8, to| rename_device(&conn, &terry.id, &[device; 32], to);
    rename(2, "Windows 11").expect("its own label is not taken");
    assert_eq!(label(2), "Windows 11");
    rename(3, "Laptop").expect("rename");
    assert_eq!(pair(7, "Windows 11"), "Windows 11 #2", "free again");

    // Someone else's devices don't count.
    let ann = join(&conn, &MEMBER, 8, "ann");
    let login = pair_device(&conn, &ann.id, &[9; 32], "Laptop", true, NOW).expect("pair");
    assert_eq!(login.device_label, "Laptop");
}

#[test]
fn bots_need_the_servers_permission() {
    let conn = database();
    let (_, token) = invite(&conn, &BOT, 1);
    let request = |token: &str| Redemption {
        token: token.to_string(),
        device: [1; 32],
        username: "music".into(),
        display_name: "Music".into(),
        device_label: String::new(),
    };
    assert_refused(
        redeem_invite(&conn, &request(&token), false, NOW),
        AuthErrorCode::Other,
    );
    assert_eq!(uses(&conn), [0]);
    let login = redeem_invite(&conn, &request(&token), true, NOW).expect("bot");
    assert_eq!(login.account.role, Role::Bot);
    assert_eq!(login.device_label, "Device");
    assert_refused(log_in(&conn, &[1; 32], false, NOW), AuthErrorCode::Other);
    log_in(&conn, &[1; 32], true, NOW).expect("allowed again");
}

#[test]
fn a_revoked_device_needs_an_invite_or_a_code_again() {
    let conn = database();
    let ann = join(&conn, &MEMBER, 1, "ann").id;
    let bo = join(&conn, &MEMBER, 2, "bo").id;
    pair_device(&conn, &ann, &[3; 32], "Phone", true, NOW).expect("pair");
    assert!(
        revoke_device(&conn, &bo, &[3; 32], NOW).is_err(),
        "not Bo's"
    );
    assert!(rename_device(&conn, &bo, &[3; 32], "Mine").is_err());
    rename_device(&conn, &ann, &[3; 32], "  Old\u{202E}phone\n").expect("rename");
    let labels: Vec<_> = devices(&conn, &ann)
        .expect("devices")
        .into_iter()
        .map(|d| d.label)
        .collect();
    assert_eq!(labels, ["Device 1", "Oldphone"]);

    acting_account(&conn, &ann, &[3; 32]).expect("signed in");
    revoke_device(&conn, &ann, &[3; 32], NOW).expect("revoke");
    assert!(acting_account(&conn, &ann, &[3; 32]).is_err());
    assert!(revoke_device(&conn, &ann, &[3; 32], NOW).is_err(), "gone");
    assert_refused(
        log_in(&conn, &[3; 32], true, NOW),
        AuthErrorCode::NotEnrolled,
    );
    assert!(
        !snapshot(&conn)
            .expect("snapshot")
            .devices
            .contains_key(&[3; 32])
    );
    let back = pair_device(&conn, &ann, &[3; 32], "Phone", true, NOW).expect("again");
    assert_eq!(back.account.id, ann);
}

#[test]
fn a_disabled_account_keeps_its_devices_out() {
    let conn = database();
    join(&conn, &ADMIN, 1, "root");
    let ann = join(&conn, &MEMBER, 2, "ann").id;
    pair_device(&conn, &ann, &[3; 32], "Phone", true, NOW).expect("pair");
    revoke_device(&conn, &ann, &[3; 32], NOW).expect("revoke");
    set_disabled(&conn, &ann, true, NOW).expect("disable");
    assert_refused(
        log_in(&conn, &[2; 32], true, NOW),
        AuthErrorCode::AccountDisabled,
    );
    let (_, token) = invite(&conn, &MEMBER, 1);
    for device in [2, 3] {
        assert_refused(
            redeem(&conn, &token, device, "ann2", NOW),
            AuthErrorCode::AccountDisabled,
        );
    }
    let (_, recovery) = invite(&conn, &InviteKind::RecoverAccount { account_id: ann }, 1);
    assert_refused(
        redeem(&conn, &recovery, 4, "", NOW),
        AuthErrorCode::AccountDisabled,
    );
    assert_refused(
        pair_device(&conn, &ann, &[4; 32], "", true, NOW),
        AuthErrorCode::AccountDisabled,
    );
    assert!(acting_account(&conn, &ann, &[2; 32]).is_err());
    set_disabled(&conn, &ann, false, NOW).expect("enable");
    log_in(&conn, &[2; 32], true, NOW).expect("back");
}

#[test]
fn the_last_enabled_admin_stays() {
    let conn = database();
    let ann = join(&conn, &ADMIN, 1, "ann").id;
    let bo = join(&conn, &ADMIN, 2, "bo").id;
    set_disabled(&conn, &bo, true, NOW).expect("Ann is left");
    assert!(set_disabled(&conn, &ann, true, NOW).is_err());
    assert!(set_role(&conn, &ann, Role::Member, NOW).is_err());
    assert!(set_role(&conn, &ann, Role::Bot, NOW).is_err());
    set_role(&conn, &ann, Role::Admin, NOW).expect("no change");
    assert!(has_admin(&conn).expect("query"));
    set_role(&conn, &bo, Role::Member, NOW).expect("a disabled admin does not count");
    set_disabled(&conn, &bo, false, NOW).expect("enable");
    set_role(&conn, &bo, Role::Admin, NOW).expect("promote");
    set_role(&conn, &ann, Role::Member, NOW).expect("Bo is left");
    assert!(set_role(&conn, &[9; 32], Role::Admin, NOW).is_err());
    assert!(set_disabled(&conn, &[9; 32], true, NOW).is_err());
}

#[test]
fn losing_rights_revokes_the_invites_made_with_them() {
    let conn = database();
    join(&conn, &ADMIN, 1, "root");
    for (device, name) in [(2, "ann"), (3, "bo")] {
        let id = join(&conn, &ADMIN, device, name).id;
        let made = create_invite(&conn, &ADMIN, Some(&id), 1, Some(DAY), NOW);
        let (_, token) = made.expect("invite");
        if device == 2 {
            set_role(&conn, &id, Role::Member, NOW).expect("demote");
        } else {
            set_disabled(&conn, &id, true, NOW).expect("disable");
        }
        assert_refused(
            redeem(&conn, &token, 9, "sneaky", NOW),
            AuthErrorCode::InvalidInvite,
        );
    }
}

#[test]
fn names_are_cleaned() {
    let conn = database();
    let ann = join(&conn, &MEMBER, 1, "ann").id;
    let name = |raw: &str| {
        set_display_name(&conn, &ann, raw).expect("rename");
        account(&conn, &ann)
            .expect("read")
            .expect("account")
            .display_name
    };
    assert_eq!(name("  Ännä 👩‍🚀 \n"), "Ännä 👩‍🚀");
    assert_eq!(name("a\u{202E}b\u{200B}c\u{7}"), "abc");
    assert_eq!(name(&"x".repeat(99)), "x".repeat(MAX_DISPLAY_NAME_CHARS));
    assert_eq!(name(" \u{FEFF} "), "ann", "never empty");
    assert_eq!(
        clean_device_label(&"y".repeat(99)).len(),
        MAX_DEVICE_LABEL_CHARS
    );
}

/// What a v8 server's database looks like where it matters: people, and things they own.
const V8: &str = "
    CREATE TABLE known_peers (pubkey BLOB PRIMARY KEY, last_nickname TEXT NOT NULL,
        first_seen_ms INTEGER NOT NULL, last_seen_ms INTEGER NOT NULL,
        is_bot INTEGER NOT NULL DEFAULT 0);
    CREATE TABLE messages (id INTEGER PRIMARY KEY, sender_pubkey BLOB NOT NULL,
        sender_nickname TEXT NOT NULL, created_at_ms INTEGER NOT NULL);
    CREATE TABLE mentions (message_id INTEGER NOT NULL, pubkey BLOB NOT NULL,
        nickname TEXT NOT NULL);
    CREATE TABLE avatars (owner BLOB PRIMARY KEY);
    CREATE TABLE chickens (pubkey BLOB PRIMARY KEY);";

fn known_peer(conn: &Connection, key: u8, name: &str, first_seen: i64, is_bot: bool) {
    conn.execute(
        "INSERT INTO known_peers VALUES (?1, ?2, ?3, ?3 + 1, ?4)",
        params![[key; 32], name, first_seen, is_bot],
    )
    .expect("known peer");
}

#[test]
fn v8_identities_become_accounts_under_their_old_key() {
    let conn = database();
    conn.execute_batch(V8).expect("v8 tables");
    let long = "N".repeat(32);
    known_peer(&conn, 1, "Terry", 100, false);
    known_peer(&conn, 2, "terry", 200, false);
    known_peer(&conn, 3, "Music", 300, true);
    known_peer(&conn, 4, "日本", 400, false);
    known_peer(&conn, 5, &long, 500, false);
    known_peer(&conn, 6, &long, 600, false);
    // These own something, but were never written to `known_peers`.
    for (id, name) in [(1, "Old name"), (2, "Left Friend")] {
        conn.execute(
            "INSERT INTO messages VALUES (?1, ?2, ?3, ?1)",
            params![id, [7u8; 32], name],
        )
        .expect("message");
    }
    conn.execute(
        "INSERT INTO mentions VALUES (1, ?1, 'Mentioned')",
        [[8u8; 32]],
    )
    .expect("mention");
    conn.execute("INSERT INTO chickens VALUES (?1)", [[9u8; 32]])
        .expect("chicken");
    conn.execute("INSERT INTO avatars VALUES (x'0102')", [])
        .expect("not a key");

    let admins = [format!(
        " {} ",
        mumina_crypto::format_pubkey_fingerprint(&[2; 32])
    )];
    migrate_v8(&conn, &admins, NOW).expect("migrate");

    let get = |key: u8| {
        account(&conn, &[key; 32])
            .expect("read")
            .expect("carried over")
    };
    let names: Vec<_> = (1..=9).map(|key| get(key).username).collect();
    let shortened = format!("{}2", "n".repeat(31));
    assert_eq!(
        names,
        [
            "terry",
            "terry2",
            "music",
            "user",
            "n".repeat(32).as_str(),
            shortened.as_str(),
            "left_friend",
            "mentioned",
            "member",
        ]
    );
    assert_eq!(get(1).display_name, "Terry");
    assert_eq!(get(4).display_name, "日本");
    assert_eq!(get(7).display_name, "Left Friend");
    let roles: Vec<_> = (1..=4).map(|key| get(key).role).collect();
    assert_eq!(roles, [Role::Member, Role::Admin, Role::Bot, Role::Member]);
    for key in 1..=9 {
        let login = log_in(&conn, &[key; 32], true, NOW).expect("the old key still works");
        assert_eq!(login.account.id, [key; 32]);
    }
    assert_eq!(list_accounts(&conn).expect("accounts").len(), 9);

    // Starting again changes nothing, whatever the config says by now.
    let everyone: Vec<_> = (1..=9)
        .map(|key| mumina_crypto::format_pubkey_fingerprint(&[key; 32]))
        .collect();
    set_display_name(&conn, &[1; 32], "New name").expect("rename");
    migrate_v8(&conn, &everyone, NOW).expect("again");
    assert_eq!(get(1).display_name, "New name");
    assert_eq!(get(1).role, Role::Member);
}

#[test]
fn a_database_that_went_back_to_v8_keeps_its_accounts() {
    let conn = database();
    conn.execute_batch(V8).expect("v8 tables");
    known_peer(&conn, 1, "Ann", 100, false);
    migrate_v8(&conn, &[], NOW).expect("first");
    set_display_name(&conn, &[1; 32], "Ann K").expect("rename");
    // The old server made its table again and met somebody new.
    let table = V8.split(';').next().expect("known_peers");
    conn.execute_batch(table).expect("v8 again");
    known_peer(&conn, 1, "Ann", 100, false);
    known_peer(&conn, 2, "ANN", 200, false);
    migrate_v8(&conn, &[], NOW).expect("second");
    let names: Vec<_> = list_accounts(&conn)
        .expect("accounts")
        .into_iter()
        .map(|a| (a.username, a.display_name))
        .collect();
    assert_eq!(
        names,
        [
            ("ann".to_string(), "Ann K".to_string()),
            ("ann2".to_string(), "ANN".to_string())
        ]
    );
}

#[test]
fn reupgrade_respects_revoked_devices_and_disabled_accounts() {
    let conn = database();
    conn.execute_batch(V8).unwrap();
    known_peer(&conn, 1, "Ann", 100, false);
    migrate_v8(&conn, &[], NOW).unwrap();
    pair_device(&conn, &[1; 32], &[2; 32], "Phone", true, NOW).unwrap();
    revoke_device(&conn, &[1; 32], &[2; 32], NOW).unwrap();
    let bob = join(&conn, &MEMBER, 3, "bob").id;
    set_disabled(&conn, &bob, true, NOW).unwrap();

    conn.execute_batch(V8.split(';').next().unwrap()).unwrap();
    known_peer(&conn, 2, "Old phone", 200, false);
    conn.execute("INSERT INTO avatars VALUES (?1)", [[3u8; 32]])
        .unwrap();
    known_peer(&conn, 4, "New user", 300, false);
    let admins = [2, 3].map(|key| mumina_crypto::format_pubkey_fingerprint(&[key; 32]));
    migrate_v8(&conn, &admins, NOW).unwrap();

    let accounts = list_accounts(&conn).unwrap();
    assert_eq!(accounts.len(), 3);
    assert!(accounts.iter().all(|a| a.role != Role::Admin));
    assert_refused(
        log_in(&conn, &[2; 32], true, NOW),
        AuthErrorCode::NotEnrolled,
    );
    assert_refused(
        log_in(&conn, &[3; 32], true, NOW),
        AuthErrorCode::AccountDisabled,
    );
    for key in [1, 4] {
        assert_eq!(
            log_in(&conn, &[key; 32], true, NOW).unwrap().account.id,
            [key; 32]
        );
    }
}

/// A real store, turned back into what v8 left behind.
#[tokio::test]
async fn a_v8_store_opens_with_its_messages_and_owners() {
    let dir = std::env::temp_dir().join(format!("mumina-accounts-v8-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = ServerStore::open(&dir, 1 << 20, 1 << 24).expect("open");
    let ann = [0x11u8; 32];
    let sent = store
        .insert_message(1, ann, "Ann".into(), "from before".into(), None)
        .await
        .expect("message");
    drop(store);
    {
        let conn = Connection::open(dir.join("mumina.db")).expect("raw");
        // Before bots: without the `is_bot` column.
        conn.execute_batch(
            "DROP TABLE invites; DROP TABLE account_devices; DROP TABLE accounts;
             CREATE TABLE known_peers (pubkey BLOB PRIMARY KEY, last_nickname TEXT NOT NULL,
                 first_seen_ms INTEGER NOT NULL, last_seen_ms INTEGER NOT NULL);",
        )
        .expect("back to v8");
        conn.execute(
            "INSERT INTO known_peers VALUES (?1, 'Ann', 100, 200)",
            [ann],
        )
        .expect("known peer");
    }
    let admins = [mumina_crypto::format_pubkey_fingerprint(&ann)];
    let store = ServerStore::open_with_v8_admins(&dir, 1 << 20, 1 << 24, &admins).expect("upgrade");
    assert_eq!(
        store.account_overview_sync().expect("overview"),
        (1, true, false)
    );
    let edited = store
        .edit_message(sent.id, ann, "still mine".into())
        .await
        .expect("the owner can still decrypt and edit it");
    assert_eq!(edited.sender_pubkey, ann);
    let history = store.edit_history(sent.id).await.expect("history");
    assert_eq!(history[0].body, "from before");
    drop(store);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_mute_and_a_sign_out_reach_the_whole_account() {
    let conn = database();
    join(&conn, &ADMIN, 1, "root");
    let ann = join(&conn, &MEMBER, 2, "ann").id;
    pair_device(&conn, &ann, &[3; 32], "Phone", true, NOW + 7).expect("pair");
    set_muted(&conn, &ann, true, NOW).expect("mute");
    assert!(
        log_in(&conn, &[3; 32], true, NOW + 7)
            .expect("log in")
            .account
            .muted
    );
    let listed = list_accounts(&conn).expect("list");
    assert_eq!(
        (listed[0].muted, listed[0].last_seen_ms),
        (true, (NOW + 7) as u64)
    );
    assert!(!listed[1].muted);
    set_muted(&conn, &ann, false, NOW).expect("unmute");
    assert!(
        !log_in(&conn, &[2; 32], true, NOW)
            .expect("log in")
            .account
            .muted
    );
    assert!(set_muted(&conn, &[9; 32], true, NOW).is_err());

    let (_, token) = create_invite(&conn, &MEMBER, Some(&ann), 1, Some(DAY), NOW).expect("invite");
    assert_eq!(sign_out(&conn, &ann, NOW).expect("sign out"), 2);
    assert_eq!(sign_out(&conn, &ann, NOW).expect("again"), 0);
    assert!(sign_out(&conn, &[9; 32], NOW).is_err());
    for device in [2, 3] {
        assert_refused(
            log_in(&conn, &[device; 32], true, NOW),
            AuthErrorCode::NotEnrolled,
        );
    }
    assert_refused(
        redeem(&conn, &token, 9, "thief", NOW),
        AuthErrorCode::InvalidInvite,
    );
}

#[test]
fn a_database_from_before_mutes_gets_the_column() {
    let conn = database();
    let ann = join(&conn, &MEMBER, 1, "ann").id;
    conn.execute_batch("ALTER TABLE accounts DROP COLUMN muted_at_ms;")
        .expect("back to v9.2");
    for _ in 0..2 {
        create_tables(&conn).expect("upgrade");
    }
    assert!(!account(&conn, &ann).expect("read").expect("account").muted);
}
