//! A SuperUser changes the bot from a client, and has it replace its `yt-dlp`.

use mumina_bot::music::manager::Manager;
use mumina_bot::music::tool_update::ToolUpdater;
use mumina_bot::music::{YtDlpConfig, YtDlpResolver};
use mumina_protocol::{MusicBotSettings, MusicSettingsReply, MusicSettingsRequest};
use sha2::{Digest, Sha256};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

use super::*;

const VERSION: &str = "2026.12.12";
const PROGRAM: &str = "#!/bin/sh\necho 2026.12.12\n";

/// The part of the release page an update uses, with one release for every kind of computer.
async fn serve_releases() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let base = format!("http://{}/releases", listener.local_addr().expect("addr"));
    let page = base.clone();
    tokio::spawn(async move {
        while let Ok((mut stream, _)) = listener.accept().await {
            let page = page.clone();
            tokio::spawn(async move {
                let mut request = vec![0; 4096];
                let n = stream.read(&mut request).await.unwrap_or(0);
                let request = String::from_utf8_lossy(&request[..n]).into_owned();
                let path = request.split(' ').nth(1).unwrap_or_default();
                let (head, body) = if path.ends_with("/latest") {
                    let to = format!("302 Found\r\nLocation: {page}/tag/{VERSION}");
                    (to, String::new())
                } else if path.ends_with("/SHA2-256SUMS") {
                    let sum = hex::encode(Sha256::digest(PROGRAM));
                    let names = ["linux", "linux_aarch64", "musllinux", "musllinux_aarch64"];
                    let sums = names.map(|name| format!("{sum}  yt-dlp_{name}\n"));
                    ("200 OK".to_owned(), sums.concat())
                } else if path.contains("/download/") {
                    ("200 OK".to_owned(), PROGRAM.to_owned())
                } else {
                    ("200 OK".to_owned(), "release page".to_owned())
                };
                let length = body.len();
                let answer = format!(
                    "HTTP/1.1 {head}\r\nContent-Length: {length}\r\nConnection: close\r\n\r\n{body}"
                );
                let _ = stream.write_all(answer.as_bytes()).await;
            });
        }
    });
    base
}

async fn ask(
    person: &BotPanels,
    bot: SessionId,
    request: MusicSettingsRequest,
) -> Result<MusicSettingsReply, String> {
    let wait = Duration::from_secs(20);
    let request = BotPanelRequest::Settings(request);
    match person.request(bot, request, wait).await {
        Ok(BotPanelResponse::Settings(reply)) => Ok(*reply),
        Err(ClientError::BotPanel(message)) => Err(message),
        other => panic!("unexpected answer {other:?}"),
    }
}

async fn eventually<F: Future<Output = bool>>(what: &str, check: impl Fn() -> F) {
    for _ in 0..200 {
        if check().await {
            return;
        }
        tokio::time::sleep(Duration::from_millis(25)).await;
    }
    panic!("timed out waiting until {what}");
}

fn manager(dir: &Path, releases: &str) -> Arc<Manager> {
    let defaults = MusicBotSettings::default();
    let manager = Manager::new(dir, defaults, "/nowhere/yt-dlp".into(), None);
    Arc::new(manager.with_updater(ToolUpdater::from_releases(dir, releases)))
}

#[tokio::test(flavor = "multi_thread")]
async fn a_superuser_changes_the_bot_and_its_yt_dlp() {
    let server = TestServer::start("manage-srv").await;
    let (owner, owner_dir) = connect_admin(&server, "manage-owner", "Owner").await;
    let (admin, admin_dir) = connect_admin(&server, "manage-admin", "Admin").await;
    let bot_dir = temp_dir("manage-bot");
    let releases = serve_releases().await;

    let manager_of_bot = manager(&bot_dir, &releases);
    let cache = AsyncMusicCache::open(&bot_dir.join("music-cache"), None).expect("open cache");
    let resolver = Arc::new(YtDlpResolver::new(YtDlpConfig::default()));
    let core = MusicBotCore::new(MusicEngineConfig::default(), cache, resolver as _).await;
    let core = Arc::new(core.with_manager(Arc::clone(&manager_of_bot)));
    let mut config = BotConfig::new_music("", "MusicBot", bot_dir.clone());
    config.invite_uri = Some(server.bot_invite().await);
    let bot = Arc::new(Bot::connect(config).await.expect("bot connect"));
    bot.join_channel(Some(1)).await.expect("bot join");
    let bot_id = bot.session_id();
    let engine = core.attach(Arc::clone(&bot), 1).await;
    let pump = tokio::spawn({
        let bot = Arc::clone(&bot);
        async move {
            while let Some(event) = bot.next_event().await {
                engine.handle_event(event).await;
            }
        }
    });

    let owners = owner.open_bot_panels().await.expect("panels");
    let admins = admin.open_bot_panels().await.expect("panels");
    let settings_shown = || async {
        [&owners, &admins].iter().all(|p| {
            p.panel(bot_id)
                .is_some_and(|live| matches!(live.panel, BotPanel::Music(m) if m.settings))
        })
    };
    eventually("the bot offers its settings", settings_shown).await;

    for request in [
        MusicSettingsRequest::Get,
        MusicSettingsRequest::SetCookies(None),
        MusicSettingsRequest::UpdateYtDlp,
    ] {
        let refused = ask(&admins, bot_id, request).await.expect_err("an admin");
        assert!(refused.contains("SuperUser"), "{refused}");
    }

    let before = ask(&owners, bot_id, MusicSettingsRequest::Get).await;
    let before = before.expect("the settings");
    assert_eq!(before.settings, MusicBotSettings::default());
    assert_eq!(before.ytdlp.version, None, "there is none yet");
    assert!(!before.ytdlp.managed);

    // A second channel for it to go to.
    let elsewhere = {
        let made = owner.create_channel("Music".into(), String::new()).await;
        made.expect("ask for a channel");
        eventually("there is a channel", || async {
            bot.find_channel("Music").await.is_some()
        })
        .await;
        bot.find_channel("Music").await.expect("the channel").id
    };
    let wanted = MusicBotSettings {
        channel_id: Some(elsewhere),
        nickname: "DJ".into(),
        prefix: "?".into(),
        bitrate_kbps: 96,
        cache_limit_mb: 500,
        ..MusicBotSettings::default()
    };
    let save = |settings: MusicBotSettings| {
        ask(
            &owners,
            bot_id,
            MusicSettingsRequest::Save(Box::new(settings)),
        )
    };
    let broken = MusicBotSettings {
        prefix: "a b".into(),
        ..wanted.clone()
    };
    assert!(save(broken).await.is_err());
    let after = save(wanted.clone()).await.expect("saved");
    assert_eq!(after.settings, wanted);
    let followed = || async {
        let peer = owner.peer(bot_id).await.expect("the bot");
        let panel = owners.panel(bot_id).map(|live| live.panel);
        let Some(BotPanel::Music(panel)) = panel else {
            return false;
        };
        peer.display_name == "DJ"
            && peer.channel_id == Some(elsewhere)
            && panel.command_prefix == "?"
            && panel.library_limit_bytes == Some(500 * 1024 * 1024)
    };
    eventually("the bot follows its settings", followed).await;
    assert_eq!(manager(&bot_dir, &releases).settings(), wanted, "kept");

    let cookies = "# Netscape HTTP Cookie File\n.youtube.com\tTRUE\t/\tTRUE\t0\tA\tb\n";
    let set = |c: Option<&str>| {
        ask(
            &owners,
            bot_id,
            MusicSettingsRequest::SetCookies(c.map(str::to_owned)),
        )
    };
    assert!(set(Some("<html>")).await.is_err());
    assert!(set(Some(cookies)).await.expect("taken").has_cookies);
    assert!(!set(None).await.expect("removed").has_cookies);

    let checked = ask(&owners, bot_id, MusicSettingsRequest::CheckYtDlp).await;
    assert_eq!(
        checked.expect("checked").ytdlp.latest.as_deref(),
        Some(VERSION)
    );
    let updated = ask(&owners, bot_id, MusicSettingsRequest::UpdateYtDlp).await;
    let updated = updated.expect("updated").ytdlp;
    assert_eq!(updated.version.as_deref(), Some(VERSION));
    assert!(updated.managed);
    assert_eq!(updated.error, None);
    assert!(manager_of_bot.tool().starts_with(&bot_dir), "its own copy");

    pump.abort();
    drop((owners, admins));
    owner.close();
    admin.close();
    drop(bot);
    server.stop().await;
    for dir in [owner_dir, admin_dir, bot_dir] {
        let _ = std::fs::remove_dir_all(dir);
    }
}
