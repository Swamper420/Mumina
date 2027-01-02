//! What admins can do to others, and that nobody else can.

use std::time::Duration;

use mumina_net::{recv_voice_datagram, send_voice_datagram};
use mumina_protocol::{
    AccountEvent, AccountInfo, AccountRequest, AuthCredential, AuthErrorCode, ControlMessage,
    InviteKind, Role, ServerCapabilities, VideoCodec,
};
use mumina_server::admin::AccountAdmin;

use crate::accounts::{add_device, clean_up, spoken, start};
use crate::support::{Client, redeem};

fn accounts(event: AccountEvent) -> Option<Vec<AccountInfo>> {
    match event {
        AccountEvent::Accounts(accounts) => Some(accounts),
        _ => None,
    }
}

async fn control_error(client: &mut Client) -> String {
    client
        .until("a refusal", |message| match message {
            ControlMessage::ControlError { message } => Some(message),
            _ => None,
        })
        .await
}

async fn join_voice(client: &mut Client) {
    let channel_id = Some(1);
    client
        .send(ControlMessage::JoinChannel { channel_id })
        .await;
    let own = client.session_id;
    client
        .peer(own, "being in voice", |p| p.channel_id == channel_id)
        .await;
}

/// Whether `listener` hears `speaker`, who talks for up to a second.
async fn hears(listener: &Client, speaker: &Client) -> bool {
    // What was said before does not count.
    while let Ok(old) = tokio::time::timeout(
        Duration::from_millis(100),
        recv_voice_datagram(&listener.conn),
    )
    .await
    {
        old.expect("voice");
    }
    let speak = async {
        for seq in 0..50 {
            send_voice_datagram(&speaker.conn, &spoken(1, seq)).expect("speak");
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    };
    tokio::select! {
        () = speak => false,
        heard = recv_voice_datagram(&listener.conn) => {
            assert_eq!(heard.expect("voice").sender_id, speaker.session_id);
            true
        }
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_mute_covers_every_device_and_survives_reconnecting() {
    let server = start("mute").await;
    let mut admin = server.join("Root", Role::Admin).await;
    let mut laptop = server.join("Ann", Role::Member).await;
    let mut phone = add_device(&server, &mut laptop).await;
    let account_id = laptop.account_id;
    join_voice(&mut admin).await;
    join_voice(&mut laptop).await;
    assert!(hears(&admin, &laptop).await);

    let session_id = laptop.session_id;
    let muted = true;
    admin
        .send(ControlMessage::ServerMutePeer { session_id, muted })
        .await;
    for device in [&mut laptop, &mut phone] {
        let own = device.session_id;
        device.peer(own, "the mute", |p| p.server_muted).await;
    }
    assert!(!hears(&admin, &laptop).await);
    admin
        .event("the accounts showing the mute", |event| {
            let listed = accounts(event)?;
            listed
                .iter()
                .any(|a| a.account_id == account_id && a.muted)
                .then_some(())
        })
        .await;

    // Coming back, and unmuting oneself, change nothing.
    let device = laptop.device;
    laptop.conn.close(0u32.into(), b"bye");
    let mut laptop = server.log_in(&device).await.expect("log in");
    let own = laptop.session_id;
    let me = |c: &Client| c.peers.iter().find(|p| p.session_id == own).cloned();
    assert!(me(&laptop).expect("own entry").server_muted);
    laptop
        .send(ControlMessage::VoiceStateUpdate {
            self_muted: false,
            self_deafened: false,
        })
        .await;
    join_voice(&mut laptop).await;
    assert!(!hears(&admin, &laptop).await);
    let muted = false;
    let refused = laptop
        .refused(AccountRequest::SetMuted { account_id, muted })
        .await;
    assert!(refused.contains("admin"), "{refused}");

    admin
        .request(AccountRequest::SetMuted { account_id, muted })
        .await;
    laptop.peer(own, "the unmute", |p| !p.server_muted).await;
    assert!(hears(&admin, &laptop).await);
    drop((admin, laptop, phone));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn an_admin_renames_people_and_signs_them_out_everywhere() {
    let server = start("sign-out").await;
    let mut admin = server.join("Root", Role::Admin).await;
    let mut laptop = server.join("Ann", Role::Member).await;
    let phone = add_device(&server, &mut laptop).await;
    let (account_id, own) = (laptop.account_id, laptop.session_id);

    let rename = |account_id, name: &str| AccountRequest::RenameAccount {
        account_id,
        display_name: name.to_string(),
    };
    admin.request(rename(account_id, "Ann from work")).await;
    laptop
        .peer(own, "the new name", |p| p.display_name == "Ann from work")
        .await;
    for request in [
        rename(admin.account_id, "Loser"),
        AccountRequest::SignOutAccount {
            account_id: admin.account_id,
        },
    ] {
        let refused = laptop.refused(request).await;
        assert!(refused.contains("admin"), "{refused}");
    }

    let own_account = AccountRequest::SignOutAccount {
        account_id: admin.account_id,
    };
    admin.refused(own_account).await;
    admin
        .request(AccountRequest::SignOutAccount { account_id })
        .await;
    for device in [laptop, phone] {
        let (key, _) = device.kicked().await;
        let refused = server.log_in(&key).await.err();
        assert_eq!(refused, Some(AuthErrorCode::NotEnrolled));
    }
    // A recovery link lets them back into the same account.
    admin
        .request(AccountRequest::CreateInvite {
            kind: InviteKind::RecoverAccount { account_id },
            max_uses: 1,
            expires_in_secs: Some(3600),
        })
        .await;
    let token = admin
        .event("the link", |event| match event {
            AccountEvent::InviteCreated { token, .. } => Some(token),
            _ => None,
        })
        .await;
    let device = mumina_crypto::IdentityKeypair::generate();
    let back = server.sign_in(&device, redeem(&token, "ignored")).await;
    assert_eq!(back.expect("recover").account_id, account_id);
    drop(admin);
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn admins_stop_screen_shares_and_members_do_not() {
    let server = start("stop-share").await;
    let mut admin = server.join("Root", Role::Admin).await;
    let mut ann = server.join("Ann", Role::Member).await;
    let mut bo = server.join("Bo", Role::Member).await;
    join_voice(&mut ann).await;
    ann.send(ControlMessage::StartScreenShare {
        generation: 1,
        format_rev: 0,
        width: 640,
        height: 480,
        fps: 10,
        codec: VideoCodec::H264,
        source_name: "Screen".into(),
        encoder_name: String::new(),
        bitrate_kbps: 0,
        has_audio: false,
        codec_profile: None,
    })
    .await;
    let session_id = ann.session_id;
    ann.peer(session_id, "sharing", |p| p.screen_sharing).await;

    bo.send(ControlMessage::StopPeerScreenShare { session_id })
        .await;
    assert!(control_error(&mut bo).await.contains("admin"));
    admin
        .send(ControlMessage::StopPeerScreenShare { session_id })
        .await;
    ann.until("the end of the share", |message| {
        matches!(message, ControlMessage::ScreenShareStopped { session_id: s, .. } if s == session_id)
            .then_some(())
    })
    .await;
    admin
        .send(ControlMessage::StopPeerScreenShare { session_id })
        .await;
    assert!(control_error(&mut admin).await.contains("not sharing"));
    drop((admin, ann, bo));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn clients_learn_whether_everyone_may_manage_channels() {
    let server = start("open-channels").await;
    let mut ann = server.join("Ann", Role::Member).await;
    assert!(ann.capabilities.open_channels, "nobody is an admin yet");

    let admin = server.join("Root", Role::Admin).await;
    assert!(!admin.capabilities.open_channels);
    let updated = |message| match message {
        ControlMessage::CapabilitiesUpdated(caps) => Some(caps),
        _ => None,
    };
    let caps: ServerCapabilities = ann.until("the first admin", updated).await;
    assert!(!caps.open_channels);
    assert_eq!(caps, admin.capabilities, "nothing else changed");
    drop((admin, ann));
    clean_up(server).await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_command_line_bans_and_signs_out() {
    let server = start("command-line-ban").await;
    let admin = server.join("Root", Role::Admin).await;
    let ann = server.join("Ann", Role::Member).await;
    let bo = server.join("Bo", Role::Member).await;
    let dir = server.dir.clone();
    let cli = move |action: fn(&AccountAdmin)| {
        let dir = dir.clone();
        tokio::task::spawn_blocking(move || action(&AccountAdmin::open(&dir).expect("open")))
    };
    cli(|cli| {
        cli.set_banned("ann", true).expect("ban");
        assert!(cli.set_banned("root", true).is_err(), "the only admin");
        assert_eq!(cli.sign_out("bo").expect("sign out"), 1);
        assert!(cli.sign_out("nobody").is_err());
    })
    .await
    .expect("command line");

    let (ann, _) = ann.kicked().await;
    let (bo, _) = bo.kicked().await;
    let refused = server.log_in(&ann).await.err();
    assert_eq!(refused, Some(AuthErrorCode::AccountDisabled));
    let refused = server.log_in(&bo).await.err();
    assert_eq!(refused, Some(AuthErrorCode::NotEnrolled));
    cli(|cli| cli.set_banned("ann", false).expect("unban"))
        .await
        .expect("command line");
    let back = server.sign_in(&ann, AuthCredential::EnrolledDevice).await;
    assert!(back.is_ok());
    drop(back);
    drop(admin);
    clean_up(server).await;
}
