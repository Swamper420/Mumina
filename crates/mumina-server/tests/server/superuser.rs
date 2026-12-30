//! SuperUsers run the server from a client. Admins cannot, and have no power over them.

use mumina_net::{read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{
    AccountEvent, AccountRequest, AdminReply, AdminRequest, ControlMessage, InviteKind, Role,
    ServerCapabilities, ServerNotice, SettingsReply, StreamKind,
};
use mumina_server::admin::AccountAdmin;
use mumina_server::{ServerConfig, Stopped};

use crate::accounts::{clean_up, start};
use crate::support::Client;

/// Ask on a stream of its own. `None` when the server closes it without an answer.
pub async fn ask(client: &Client, request: AdminRequest) -> Option<AdminReply> {
    let (mut send, mut recv) = client.conn.open_bi().await.expect("stream");
    write_stream_kind(&mut send, StreamKind::ServerAdmin)
        .await
        .expect("stream kind");
    write_cbor_frame(&mut send, &request).await.expect("ask");
    read_cbor_frame(&mut recv).await.ok().flatten()
}

async fn done(client: &Client, request: AdminRequest) -> String {
    match ask(client, request).await {
        Some(AdminReply::Done { message }) => message,
        other => panic!("expected it to be done, got {other:?}"),
    }
}

async fn failed(client: &Client, request: AdminRequest) -> String {
    match ask(client, request).await {
        Some(AdminReply::Failed { message }) => message,
        other => panic!("expected a refusal, got {other:?}"),
    }
}

async fn settings(client: &Client) -> SettingsReply {
    match ask(client, AdminRequest::Settings).await {
        Some(AdminReply::Settings(settings)) => *settings,
        other => panic!("expected the settings, got {other:?}"),
    }
}

async fn capabilities(client: &mut Client) -> ServerCapabilities {
    client
        .until("new capabilities", |message| match message {
            ControlMessage::CapabilitiesUpdated(capabilities) => Some(capabilities),
            _ => None,
        })
        .await
}

#[tokio::test(flavor = "multi_thread")]
async fn admins_have_no_power_over_a_superuser() {
    let server = start("superuser-power").await;
    let mut owner = server.join("Root", Role::Admin).await;
    let mut admin = server.join("Ann", Role::Admin).await;
    assert!(owner.capabilities.server_admin);
    let of = |client: &Client| {
        let own = client.session_id;
        let peer = client.peers.iter().find(|p| p.session_id == own);
        peer.map(|p| (p.is_admin, p.is_superuser))
    };
    assert_eq!(of(&owner), Some((true, true)), "whoever sets the server up");
    assert_eq!(of(&admin), Some((true, false)));

    let account_id = owner.account_id;
    for request in [
        AccountRequest::SetRole {
            account_id,
            role: Role::Member,
        },
        AccountRequest::SetDisabled {
            account_id,
            disabled: true,
        },
        AccountRequest::SetMuted {
            account_id,
            muted: true,
        },
        AccountRequest::RenameAccount {
            account_id,
            display_name: "Fool".into(),
        },
        AccountRequest::SignOutAccount { account_id },
        // It would let the admin sign in as the SuperUser.
        AccountRequest::CreateInvite {
            kind: InviteKind::RecoverAccount { account_id },
            max_uses: 1,
            expires_in_secs: Some(60),
        },
        AccountRequest::SetSuperUser {
            account_id: admin.account_id,
            on: true,
        },
    ] {
        let what = format!("{request:?}");
        let message = admin.refused(request).await;
        assert!(message.contains("Only a SuperUser"), "{what}: {message}");
    }
    admin
        .send(ControlMessage::KickPeer {
            session_id: owner.session_id,
            reason: None,
        })
        .await;
    let message = admin
        .until("a refusal", |message| match message {
            ControlMessage::ControlError { message } => Some(message),
            _ => None,
        })
        .await;
    assert!(message.contains("Only a SuperUser"), "{message}");

    for request in [
        AdminRequest::Overview,
        AdminRequest::Settings,
        AdminRequest::Restart { delay_secs: 0 },
    ] {
        let message = failed(&admin, request).await;
        assert!(message.contains("Only a SuperUser"), "{message}");
    }

    // One SuperUser makes another, who can do all of it from then on.
    let promote = |on| AccountRequest::SetSuperUser {
        account_id: admin.account_id,
        on,
    };
    let (promote, demote) = (promote(true), promote(false));
    owner.request(promote).await;
    let own = admin.session_id;
    admin.peer(own, "being SuperUser", |p| p.is_superuser).await;
    settings(&admin).await;
    owner.request(demote).await;
    admin.peer(own, "being admin", |p| !p.is_superuser).await;
    failed(&admin, AdminRequest::Settings).await;
    let step_down = AccountRequest::SetSuperUser {
        account_id,
        on: false,
    };
    let message = owner.refused(step_down).await;
    assert!(message.contains("only SuperUser"), "{message}");

    let Some(AdminReply::Changes(log)) = ask(&owner, AdminRequest::Changes { before: None }).await
    else {
        panic!("no change log");
    };
    assert_eq!(log[0].what, "Ann is not a SuperUser now");
    assert_eq!((log.len(), log[1].who.as_str()), (2, "Root"));
    drop((owner, admin));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn becoming_a_superuser_ends_the_recovery_invites_of_others() {
    let server = start("superuser-invites").await;
    let mut admin = server.join("Root", Role::Admin).await;
    let ann = server.join("Ann", Role::Member).await;
    let kind = InviteKind::RecoverAccount {
        account_id: ann.account_id,
    };
    let create = AccountRequest::CreateInvite {
        kind,
        max_uses: 1,
        expires_in_secs: Some(3600),
    };
    admin.request(create).await;
    admin
        .event("the invite", |event| match event {
            AccountEvent::InviteCreated { .. } => Some(()),
            _ => None,
        })
        .await;
    let dir = server.dir.clone();
    let left = tokio::task::spawn_blocking(move || {
        let cli = AccountAdmin::open(&dir).expect("open");
        cli.set_superuser("ann", true).expect("promote");
        cli.invites().expect("invites").len()
    })
    .await
    .expect("command line");
    assert_eq!(left, 0);
    // The running server notices.
    admin
        .peer(ann.session_id, "being SuperUser", |p| {
            p.is_superuser && p.is_admin
        })
        .await;
    settings(&ann).await;
    drop((admin, ann));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn settings_change_while_the_server_runs() {
    let server = start("superuser-settings").await;
    let owner = server.join("Root", Role::Admin).await;
    let mut ann = server.join("Ann", Role::Member).await;
    assert!(!ann.capabilities.member_invites);
    let before = settings(&owner).await;
    assert_eq!(before.fixed.read_only, None);

    let mut wanted = before.settings.clone();
    wanted.server_name = "New name".into();
    wanted.allow_member_invites = true;
    wanted.memory.total_mb = 64;
    let save = |revision, settings| AdminRequest::SaveSettings {
        revision,
        settings: Box::new(settings),
    };
    let reply = ask(&owner, save(before.revision, wanted.clone())).await;
    let Some(AdminReply::Settings(after)) = reply else {
        panic!("not saved: {reply:?}");
    };
    assert_eq!(after.settings, wanted);
    assert!(!after.restart_needed);
    assert!(capabilities(&mut ann).await.member_invites);
    let message = failed(&owner, save(before.revision, before.settings.clone())).await;
    assert!(message.contains("Somebody else"), "{message}");
    wanted.server_name = String::new();
    failed(&owner, save(after.revision, wanted)).await;

    let Some(AdminReply::Overview(overview)) = ask(&owner, AdminRequest::Overview).await else {
        panic!("no overview");
    };
    assert_eq!((overview.people_online, overview.accounts), (2, 2));
    let limits: u64 = overview.caches.iter().map(|c| c.limit_bytes).sum();
    assert!(limits <= 64 << 20 && limits > 60 << 20, "{limits}");
    assert_eq!(settings(&owner).await.settings.server_name, "New name");

    drop((owner, ann));
    let dir = server.stop().await;
    let saved = ServerConfig::load(&dir.join("mumina-server.toml")).expect("config");
    assert_eq!(saved.server_name, "New name");
    assert_eq!(saved.memory.total_mb, 64);
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn everyone_is_warned_before_a_restart() {
    let server = start("superuser-restart").await;
    let owner = server.join("Root", Role::Admin).await;
    let mut ann = server.join("Ann", Role::Member).await;
    done(&owner, AdminRequest::Restart { delay_secs: 60 }).await;
    let notice = capabilities(&mut ann).await.notice.expect("a warning");
    assert!((50..=60).contains(&notice.restart_in_secs.expect("a countdown")));
    // Whoever comes later learns of it too.
    let bo = server.join("Bo", Role::Member).await;
    assert!(matches!(
        bo.capabilities.notice,
        Some(ServerNotice {
            restart_in_secs: Some(_),
            ..
        })
    ));
    done(&owner, AdminRequest::CancelRestart).await;
    assert_eq!(capabilities(&mut ann).await.notice, None);

    done(&owner, AdminRequest::Restart { delay_secs: 0 }).await;
    let (dir, stopped) = server.stopped().await;
    assert_eq!(stopped, Stopped::Restart);
    drop((owner, ann, bo));
    let _ = std::fs::remove_dir_all(dir);
}

#[tokio::test(flavor = "multi_thread")]
async fn backups_statistics_and_cleaning_up() {
    let server = start("superuser-chores").await;
    let owner = server.join("Root", Role::Admin).await;
    done(&owner, AdminRequest::CreateBackup).await;
    let list = async || match ask(&owner, AdminRequest::Backups).await {
        Some(AdminReply::Backups(list)) => list,
        other => panic!("no backups: {other:?}"),
    };
    let backups = list().await;
    assert_eq!(backups.len(), 1);
    assert!(!backups[0].automatic && backups[0].bytes > 0);
    let delete = |name: &str| AdminRequest::DeleteBackup { name: name.into() };
    failed(&owner, delete("../media")).await;
    done(&owner, delete(&backups[0].name)).await;
    assert!(list().await.is_empty());

    let ask_days = AdminRequest::Statistics {
        days: 7,
        utc_offset_mins: 120,
    };
    let Some(AdminReply::Statistics(statistics)) = ask(&owner, ask_days).await else {
        panic!("no statistics");
    };
    assert_eq!(statistics.days.len(), 7);
    assert!(statistics.storage_by_person.is_empty());
    let Some(AdminReply::Unlisted(files)) = ask(&owner, AdminRequest::Unlisted).await else {
        panic!("no list");
    };
    assert_eq!(files.total_files, 0);
    // There is no updater next to a test server.
    let message = failed(&owner, AdminRequest::InstallUpdates).await;
    assert!(message.contains("not set up"), "{message}");
    drop(owner);
    clean_up(server).await;
}
