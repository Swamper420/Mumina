//! `mumina-music-bot`: stereo music bot powered by `yt-dlp` with persistent local song caching.
//!
//! Plays 48 kHz stereo Opus (`Application::Audio`, `Signal::Music`) into a Mumina voice channel,
//! saves every downloaded song locally so repeat requests play straight from disk, pre-fetches the
//! next queued song for gapless transitions, reconnects automatically on network drops, and keeps
//! its queue and volume across restarts.
//!
//! ```text
//! MUMINA_BOT_INVITE='mumina://host?invite=...#sha256:...' mumina-music-bot \
//!     --channel "Music"
//! ```
//!
//! The options are only what the bot starts with. A SuperUser can change most of them in the app,
//! and those changes are kept in `<data-dir>/music-settings.json` and count from then on.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use mumina_bot::music::manager::Manager;
use mumina_bot::music::{
    AsyncMusicCache, MAX_SONGS, MusicBotCore, MusicEngineConfig, YtDlpConfig, YtDlpResolver,
};
use mumina_bot::{Bot, BotConfig, BotError, BotEvent, ChannelId, invite_or_env};
use mumina_protocol::{MUSIC_BITRATE_KBPS, MusicBotSettings};
use tokio::sync::watch;
use tracing::{error, info, warn};

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

#[derive(Debug, Parser)]
#[command(
    name = "mumina-music-bot",
    version,
    about = "Mumina stereo music bot (yt-dlp + local song cache)"
)]
struct Cli {
    /// Server address: host[:port] or a mumina://host[:port]#sha256:... link. Not needed with an
    /// invite link.
    #[arg(long, default_value = "")]
    server: String,
    /// Bot invite link from an admin, needed only until the bot has its account (prefer the
    /// MUMINA_BOT_INVITE environment variable).
    #[arg(long)]
    invite: Option<String>,
    #[arg(long, default_value = "MusicBot")]
    nickname: String,
    /// Folder holding identity.key, known_servers.txt, and default music-cache/.
    #[arg(long, default_value = "mumina-music-bot-data")]
    data_dir: PathBuf,
    /// Directory for cached songs & cache.db (defaults to <data-dir>/music-cache).
    #[arg(long)]
    cache_dir: Option<PathBuf>,
    /// Maximum local song cache size in MiB (0 = unlimited).
    #[arg(long, default_value_t = 0)]
    max_cache_mb: u32,
    /// Expected server certificate fingerprint (sha256:...).
    #[arg(long)]
    fingerprint: Option<String>,
    /// Pin an unknown server certificate on first connect instead of refusing.
    #[arg(long)]
    trust_on_first_use: bool,
    /// Voice channel to sit in (name or id). Defaults to the server's default channel.
    #[arg(long)]
    channel: Option<String>,
    /// Chat command prefix.
    #[arg(long, default_value = "!")]
    prefix: String,
    /// Initial playback volume percentage (0–100) when no saved volume exists yet.
    #[arg(long, default_value_t = 50)]
    volume: u8,
    /// Stereo Opus music bitrate in kbps (32–256).
    #[arg(long, default_value_t = 192)]
    bitrate: u16,
    /// Path to the yt-dlp executable, used until the bot is told to download its own copy.
    #[arg(long, default_value = "yt-dlp")]
    yt_dlp: PathBuf,
    /// Optional Netscape cookies.txt passed to yt-dlp (--cookies).
    #[arg(long)]
    cookies: Option<PathBuf>,
    /// Read at most this many songs from one playlist link (all of them by default).
    #[arg(long)]
    max_playlist_items: Option<usize>,
    /// Disable attaching 512px yt-dlp thumbnails to Playing / !now chat messages.
    #[arg(long)]
    no_thumbnails: bool,
    /// Disable automatic per-track loudness normalization.
    #[arg(long)]
    no_normalize: bool,
    /// Keep playing even when all human listeners leave the voice channel.
    #[arg(long)]
    no_autostop: bool,
    /// Do not post a chat message when a song starts (the desktop player bar still shows it).
    #[arg(long)]
    no_chat_announce: bool,
    /// Message posted after joining the channel.
    #[arg(long)]
    greeting: Option<String>,
    /// Log filter (error, warn, info, debug, trace).
    #[arg(long, default_value = "info")]
    log: String,
}

impl Cli {
    /// The settings these options stand for. The channel is looked up on the server.
    fn settings(&self) -> MusicBotSettings {
        let most = self.max_playlist_items.unwrap_or(MAX_SONGS);
        MusicBotSettings {
            channel_id: None,
            nickname: self.nickname.clone(),
            prefix: self.prefix.clone(),
            bitrate_kbps: self
                .bitrate
                .clamp(*MUSIC_BITRATE_KBPS.start(), *MUSIC_BITRATE_KBPS.end()),
            cache_limit_mb: self.max_cache_mb,
            max_playlist_items: u32::try_from(most.clamp(1, MAX_SONGS)).unwrap_or(u32::MAX),
            normalize_loudness: !self.no_normalize,
            autostop_when_empty: !self.no_autostop,
            announce_tracks: !self.no_chat_announce,
            thumbnails: !self.no_thumbnails,
            update_ytdlp: false,
        }
    }
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_new(&cli.log)
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    // Release tarballs ship FFmpeg in `ffmpeg/` next to the binary.
    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    {
        mumina_video::set_ffmpeg_search_dirs(vec![exe_dir.join("ffmpeg"), exe_dir]);
    }

    let cache_dir = cli
        .cache_dir
        .clone()
        .unwrap_or_else(|| cli.data_dir.join("music-cache"));
    let manager = Arc::new(Manager::new(
        &cli.data_dir,
        cli.settings(),
        cli.yt_dlp.clone(),
        cli.cookies.clone(),
    ));
    let cache = match AsyncMusicCache::open(&cache_dir, manager.cache_limit_bytes()) {
        Ok(c) => c,
        Err(err) => {
            error!(error = %err, dir = %cache_dir.display(), "cannot open local song cache");
            return ExitCode::FAILURE;
        }
    };

    if let Ok(stats) = cache.stats().await {
        info!(
            dir = %cache_dir.display(),
            tracks = stats.track_count,
            mib = format_args!("{:.1}", stats.total_bytes as f64 / (1024.0 * 1024.0)),
            "opened local song cache"
        );
    }

    let ytdlp = Arc::new(YtDlpResolver::new(YtDlpConfig {
        binary: manager.tool(),
        cookies_file: manager.cookies(),
        ..YtDlpConfig::default()
    }));
    match ytdlp.check_version().await {
        Ok(ver) => info!(version = %ver, binary = %manager.tool().display(), "yt-dlp ready"),
        Err(err) => warn!(
            error = %err,
            "yt-dlp check failed; cached local tracks will still play, but remote URLs require yt-dlp"
        ),
    }

    let core = Arc::new(
        MusicBotCore::new(
            MusicEngineConfig {
                default_volume_pct: cli.volume.min(100),
                ..MusicEngineConfig::default()
            },
            cache,
            ytdlp,
        )
        .await
        .with_manager(Arc::clone(&manager)),
    );

    let mut shutdown = shutdown_signal();
    let mut backoff = Duration::from_secs(1);
    let mut first_run = true;
    loop {
        match run_session(&cli, &core, &manager, first_run, &mut shutdown).await {
            Ok(()) => return ExitCode::SUCCESS,
            Err(err) if err.is_fatal() => {
                error!("{err}");
                return ExitCode::FAILURE;
            }
            Err(err) if err.server_protocol_newer().is_some() => {
                error!("{err}; exiting so mumina-update can install a matching bot");
                return ExitCode::from(mumina_bot::EXIT_SERVER_NEWER);
            }
            Err(err) => {
                warn!(error = %err, retry_in = ?backoff, "music bot connection lost");
                tokio::select! {
                    () = tokio::time::sleep(backoff) => {}
                    _ = shutdown.wait_for(|stop| *stop) => return ExitCode::SUCCESS,
                }
                backoff = (backoff * 2).min(Duration::from_secs(15));
            }
        }
        first_run = false;
    }
}

/// Turns true on Ctrl+C, or when systemd stops the service.
fn shutdown_signal() -> watch::Receiver<bool> {
    let (stop, stopped) = watch::channel(false);
    tokio::spawn(async move {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{SignalKind, signal};
            match signal(SignalKind::terminate()) {
                Ok(mut terminate) => tokio::select! {
                    _ = tokio::signal::ctrl_c() => {}
                    _ = terminate.recv() => {}
                },
                Err(_) => {
                    let _ = tokio::signal::ctrl_c().await;
                }
            }
        }
        #[cfg(not(unix))]
        let _ = tokio::signal::ctrl_c().await;
        let _ = stop.send(true);
    });
    stopped
}

async fn run_session(
    cli: &Cli,
    core: &Arc<MusicBotCore>,
    manager: &Manager,
    first_run: bool,
    shutdown: &mut watch::Receiver<bool>,
) -> Result<(), BotError> {
    let settings = manager.settings();
    let mut config = BotConfig::new_music(&cli.server, &settings.nickname, cli.data_dir.clone());
    config.invite_uri = invite_or_env(cli.invite.as_deref());
    config.fingerprint.clone_from(&cli.fingerprint);
    config.trust_on_first_use = cli.trust_on_first_use;
    config.voice_bitrate_kbps = settings.bitrate_kbps;

    let bot = Arc::new(Bot::connect(config).await?);
    let channel = match (&cli.channel, settings.channel_id) {
        (Some(name), None) if !manager.has_saved() => {
            let channel = named_channel(&bot, name).await?;
            manager.found_channel(channel);
            channel
        }
        (_, wanted) => channel_or_default(&bot, wanted).await?,
    };
    bot.join_channel(Some(channel)).await?;
    info!(
        channel,
        bitrate_kbps = settings.bitrate_kbps,
        identity = bot.identity_fingerprint(),
        "stereo music bot joined its channel"
    );

    let engine = core.attach(Arc::clone(&bot), channel).await;

    if first_run && let Some(text) = &cli.greeting {
        bot.send_message(text.clone()).await?;
    }

    loop {
        tokio::select! {
            _ = shutdown.wait_for(|stop| *stop) => {
                info!("shutting down music bot");
                if let Err(err) = core.save_queue().await {
                    warn!(error = %err, "could not store the queue");
                }
                drop(engine);
                if let Ok(bot) = Arc::try_unwrap(bot) {
                    bot.disconnect().await;
                }
                return Ok(());
            }
            event = bot.next_event() => match event {
                Some(BotEvent::Disconnected { reason }) => {
                    return Err(BotError::Task(format!("disconnected: {reason}")));
                }
                None => return Err(BotError::Task("disconnected from server".into())),
                Some(event) => engine.handle_event(event).await,
            }
        }
    }
}

async fn named_channel(bot: &Bot, name: &str) -> Result<ChannelId, BotError> {
    bot.find_channel(name)
        .await
        .map(|c| c.id)
        .ok_or_else(|| BotError::Config(format!("no channel named '{name}'")))
}

/// `wanted` while it exists, otherwise the server's default channel.
async fn channel_or_default(bot: &Bot, wanted: Option<ChannelId>) -> Result<ChannelId, BotError> {
    let channels = bot.channels().await;
    if let Some(id) = wanted {
        if channels.iter().any(|c| c.id == id) {
            return Ok(id);
        }
        warn!(
            channel = id,
            "the chosen channel is gone; using the default channel"
        );
    }
    channels
        .iter()
        .find(|c| c.is_default)
        .or_else(|| channels.first())
        .map(|c| c.id)
        .ok_or_else(|| BotError::Config("the server has no channels".into()))
}
