//! `mumina-bot`: a ready-to-run party bot built on the `mumina_bot` SDK.
//!
//! It joins a voice channel and answers chat commands: hosts watch parties from a local media
//! folder or from videos posted in chat, controls them (pause / resume / seek / stop), plays
//! sound files into voice, and can echo back what people say. It reconnects on its own.
//!
//! ```text
//! MUMINA_BOT_PASSWORD=secret mumina-bot --server 'mumina://host#sha256:...' \
//!     --channel "Movie night" --media-dir ~/Videos/party
//! ```

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use mumina_bot::commands::{BotCommand, HELP_TEXT, WatchTarget, format_timestamp, parse_command};
use mumina_bot::{
    AttachmentMetaDto, BOT_SAMPLE_RATE_HZ, Bot, BotConfig, BotError, BotEvent, ChannelId,
    ChatMessageDto, SessionId, WatchPartyAction,
};
use mumina_client_core::guess_mime_from_filename;
use mumina_protocol::is_watch_party_mime;
use tracing::{error, info, warn};

/// Longest utterance the echo mode repeats.
const MAX_ECHO_SECONDS: usize = 15;

#[derive(Debug, Parser)]
#[command(
    name = "mumina-bot",
    version,
    about = "Mumina party bot: voice, chat and watch parties"
)]
struct Cli {
    /// Server address: host[:port] or a mumina://host[:port]#sha256:... invite URI.
    #[arg(long)]
    server: String,
    /// Server password (prefer the MUMINA_BOT_PASSWORD environment variable).
    #[arg(long)]
    password: Option<String>,
    #[arg(long, default_value = "PartyBot")]
    nickname: String,
    /// Folder holding the bot identity (identity.key) and pinned servers (known_servers.txt).
    #[arg(long, default_value = "mumina-bot-data")]
    data_dir: PathBuf,
    /// Expected server certificate fingerprint (sha256:...).
    #[arg(long)]
    fingerprint: Option<String>,
    /// Pin an unknown server certificate on first connect instead of refusing.
    #[arg(long)]
    trust_on_first_use: bool,
    /// Voice channel to sit in (name or id). Defaults to the server's default channel.
    #[arg(long)]
    channel: Option<String>,
    /// Folder of videos / sounds the bot may play (`!videos`, `!watch 2`, `!say 1`).
    #[arg(long)]
    media_dir: Option<PathBuf>,
    /// Chat command prefix.
    #[arg(long, default_value = "!")]
    prefix: String,
    /// Start a watch party with this file as soon as the bot has joined.
    #[arg(long)]
    play: Option<PathBuf>,
    /// Message posted after joining.
    #[arg(long)]
    greeting: Option<String>,
    /// Do not decode incoming voice (disables `!echo`, saves CPU).
    #[arg(long)]
    deaf: bool,
    /// Log filter (error, warn, info, debug, trace).
    #[arg(long, default_value = "info")]
    log: String,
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

    // Release tarballs ship FFmpeg (non-WAV sound, video probing) in `ffmpeg/` next to the binary.
    if let Some(exe_dir) = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
    {
        mumina_client_core::set_ffmpeg_search_dirs(vec![exe_dir.join("ffmpeg"), exe_dir]);
    }

    let mut backoff = Duration::from_secs(1);
    let mut first_run = true;
    loop {
        match run_session(&cli, first_run).await {
            Ok(()) => return ExitCode::SUCCESS,
            Err(
                err @ (BotError::UnknownFingerprint { .. }
                | BotError::FingerprintMismatch { .. }
                | BotError::Config(_)
                | BotError::Crypto(_)
                | BotError::Client(mumina_client_core::ClientError::AuthRejected(_))),
            ) => {
                error!("{err}");
                return ExitCode::FAILURE;
            }
            Err(err) if err.server_protocol_newer().is_some() => {
                error!("{err}; exiting so mumina-update can install a matching bot");
                return ExitCode::from(mumina_bot::EXIT_SERVER_NEWER);
            }
            Err(err) => {
                warn!(error = %err, retry_in = ?backoff, "bot connection lost");
                tokio::select! {
                    () = tokio::time::sleep(backoff) => {}
                    _ = tokio::signal::ctrl_c() => return ExitCode::SUCCESS,
                }
                backoff = (backoff * 2).min(Duration::from_secs(15));
            }
        }
        first_run = false;
    }
}

/// One connection: returns `Ok` on Ctrl-C, `Err` when the connection drops.
async fn run_session(cli: &Cli, first_run: bool) -> Result<(), BotError> {
    let mut config = BotConfig::new(&cli.server, &cli.nickname, cli.data_dir.clone());
    config.password = cli
        .password
        .clone()
        .or_else(|| std::env::var("MUMINA_BOT_PASSWORD").ok());
    config.fingerprint.clone_from(&cli.fingerprint);
    config.trust_on_first_use = cli.trust_on_first_use;
    config.receive_voice = !cli.deaf;

    let bot = Arc::new(Bot::connect(config).await?);
    let channel = pick_channel(&bot, cli.channel.as_deref()).await?;
    bot.join_channel(Some(channel)).await?;
    info!(
        channel,
        identity = bot.identity_fingerprint(),
        "bot joined its channel"
    );

    let mut party_bot = PartyBot {
        bot: Arc::clone(&bot),
        prefix: cli.prefix.clone(),
        media_dir: cli.media_dir.clone(),
        echo: false,
        last_attachment: HashMap::new(),
        echo_buffers: HashMap::new(),
    };
    party_bot.seed_last_attachment(channel).await;

    if let Some(text) = &cli.greeting {
        bot.send_message(text.clone()).await?;
    }
    if first_run && let Some(path) = &cli.play {
        let caption = format!("Watch party: {}", display_name(path));
        bot.host_watch_party(path, caption).await?;
    }

    loop {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {
                info!("shutting down");
                drop(party_bot);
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
                Some(event) => party_bot.handle(event).await,
            }
        }
    }
}

async fn pick_channel(bot: &Bot, wanted: Option<&str>) -> Result<ChannelId, BotError> {
    if let Some(name) = wanted {
        return bot
            .find_channel(name)
            .await
            .map(|c| c.id)
            .ok_or_else(|| BotError::Config(format!("no channel named '{name}'")));
    }
    let channels = bot.channels().await;
    channels
        .iter()
        .find(|c| c.is_default)
        .or_else(|| channels.first())
        .map(|c| c.id)
        .ok_or_else(|| BotError::Config("the server has no channels".into()))
}

fn display_name(path: &Path) -> String {
    path.file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("video")
        .to_string()
}

struct PartyBot {
    bot: Arc<Bot>,
    prefix: String,
    media_dir: Option<PathBuf>,
    echo: bool,
    last_attachment: HashMap<ChannelId, AttachmentMetaDto>,
    echo_buffers: HashMap<SessionId, Vec<f32>>,
}

impl PartyBot {
    async fn seed_last_attachment(&mut self, channel_id: ChannelId) {
        if let Ok(page) = self.bot.history(channel_id, None, 50).await {
            for msg in page.messages.iter().rev() {
                self.remember_attachment(msg);
            }
        }
    }

    fn remember_attachment(&mut self, msg: &ChatMessageDto) {
        if msg.deleted_at_unix_ms.is_none()
            && let Some(att) = msg.attachments.first()
            && is_watch_party_mime(&att.mime_type)
        {
            self.last_attachment.insert(msg.channel_id, att.clone());
        }
    }

    async fn handle(&mut self, event: BotEvent) {
        match event {
            BotEvent::Chat(msg) => {
                self.remember_attachment(&msg);
                if msg.sender_pubkey == self.bot.public_key() {
                    return; // never react to our own messages
                }
                match parse_command(&self.prefix, &msg.body) {
                    Some(Ok(cmd)) => self.run(cmd, &msg).await,
                    Some(Err(usage)) => self.reply(msg.channel_id, usage).await,
                    None => {}
                }
            }
            BotEvent::Voice(chunk) if self.echo => {
                let buf = self.echo_buffers.entry(chunk.session_id).or_default();
                if buf.len() < MAX_ECHO_SECONDS * BOT_SAMPLE_RATE_HZ as usize {
                    buf.extend_from_slice(&chunk.samples);
                }
            }
            BotEvent::VoiceEnded { session_id } => {
                if let Some(buf) = self.echo_buffers.remove(&session_id)
                    && self.echo
                    && !buf.is_empty()
                {
                    self.bot.speak(buf);
                }
            }
            BotEvent::PeerLeft { session_id } => {
                self.echo_buffers.remove(&session_id);
            }
            BotEvent::Error(message) => warn!(%message, "server refused a bot request"),
            _ => {}
        }
    }

    async fn reply(&self, channel_id: ChannelId, text: impl Into<String>) {
        if let Err(err) = self.bot.send_message_to(channel_id, text).await {
            warn!(error = %err, "could not send reply");
        }
    }

    async fn run(&mut self, cmd: BotCommand, msg: &ChatMessageDto) {
        let ch = msg.channel_id;
        let result: Result<Option<String>, BotError> = match cmd {
            BotCommand::Help => Ok(Some(HELP_TEXT.replace("{p}", &self.prefix))),
            BotCommand::Ping => Ok(Some("pong".into())),
            BotCommand::Videos => self.list_media().await.map(|files| {
                Some(if files.is_empty() {
                    "No media folder files. Post a video and use watch last.".into()
                } else {
                    files
                        .iter()
                        .enumerate()
                        .map(|(i, p)| format!("{}. {}", i + 1, display_name(p)))
                        .collect::<Vec<_>>()
                        .join("\n")
                })
            }),
            BotCommand::Watch(target) => self.start_party(target, ch).await,
            BotCommand::Pause => self
                .bot
                .control_watch_party(WatchPartyAction::Pause)
                .await
                .map(|()| None),
            BotCommand::Resume => self
                .bot
                .control_watch_party(WatchPartyAction::Play)
                .await
                .map(|()| None),
            BotCommand::Seek(target) => match self.bot.watch_party().await {
                Some(party) => {
                    let position_ms = target.resolve(party.position_ms);
                    self.bot
                        .control_watch_party(WatchPartyAction::Seek { position_ms })
                        .await
                        .map(|()| Some(format!("Seeking to {}", format_timestamp(position_ms))))
                }
                None => Ok(Some("There is no watch party right now.".into())),
            },
            BotCommand::Stop => self.bot.stop_watch_party().await.map(|()| None),
            BotCommand::Say(name) => match self.resolve_local(&name).await {
                Ok(path) => {
                    let bot = Arc::clone(&self.bot);
                    tokio::spawn(async move {
                        if let Err(err) = bot.play_audio_file(&path).await {
                            let _ = bot
                                .send_message_to(ch, format!("Cannot play that: {err}"))
                                .await;
                        }
                    });
                    Ok(None)
                }
                Err(err) => Err(err),
            },
            BotCommand::Hush => {
                self.bot.stop_speaking();
                Ok(None)
            }
            BotCommand::Echo(on) => {
                self.echo = on;
                self.echo_buffers.clear();
                Ok(Some(if on {
                    "Echo on: I will repeat what you say.".into()
                } else {
                    "Echo off.".into()
                }))
            }
            BotCommand::Who => {
                let here = self.bot.current_channel().await;
                let names: Vec<String> = self
                    .bot
                    .peers()
                    .await
                    .into_iter()
                    .filter(|p| p.channel_id.is_some() && p.channel_id == here)
                    .map(|p| {
                        if p.is_bot {
                            format!("{} [bot]", p.nickname)
                        } else {
                            p.nickname
                        }
                    })
                    .collect();
                Ok(Some(format!("In this channel: {}", names.join(", "))))
            }
        };
        match result {
            Ok(Some(text)) => self.reply(ch, text).await,
            Ok(None) => {}
            Err(err) => self.reply(ch, format!("Sorry: {err}")).await,
        }
    }

    async fn start_party(
        &self,
        target: WatchTarget,
        reply_channel: ChannelId,
    ) -> Result<Option<String>, BotError> {
        match target {
            WatchTarget::LastAttachment => {
                let here = self
                    .bot
                    .current_channel()
                    .await
                    .ok_or(BotError::NotInChannel)?;
                let Some(att) = self
                    .last_attachment
                    .get(&here)
                    .or_else(|| self.last_attachment.get(&reply_channel))
                    .cloned()
                else {
                    return Ok(Some("No video has been posted here yet.".into()));
                };
                let bot = Arc::clone(&self.bot);
                tokio::spawn(async move {
                    if let Err(err) = bot.start_watch_party(&att.media_id, true).await {
                        let _ = bot
                            .send_message_to(reply_channel, format!("Cannot start: {err}"))
                            .await;
                    }
                });
                Ok(None)
            }
            WatchTarget::Local(name) => {
                let path = self.resolve_local(&name).await?;
                let bot = Arc::clone(&self.bot);
                tokio::spawn(async move {
                    let caption = format!("Watch party: {}", display_name(&path));
                    if let Err(err) = bot.host_watch_party(&path, caption).await {
                        let _ = bot
                            .send_message_to(reply_channel, format!("Cannot start: {err}"))
                            .await;
                    }
                });
                Ok(Some(format!("Uploading {name}...")))
            }
        }
    }

    async fn list_media(&self) -> Result<Vec<PathBuf>, BotError> {
        let Some(dir) = self.media_dir.clone() else {
            return Ok(Vec::new());
        };
        tokio::task::spawn_blocking(move || {
            let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)?
                .filter_map(Result::ok)
                .map(|e| e.path())
                .filter(|p| {
                    p.is_file() && is_watch_party_mime(&guess_mime_from_filename(&display_name(p)))
                })
                .collect();
            files.sort();
            Ok(files)
        })
        .await
        .map_err(|e| BotError::Task(e.to_string()))?
    }

    /// A media-folder file by 1-based list number or (case-insensitive) name prefix. Only files
    /// actually listed in the folder can be chosen, so chat cannot reach other paths.
    async fn resolve_local(&self, name: &str) -> Result<PathBuf, BotError> {
        let files = self.list_media().await?;
        if files.is_empty() {
            return Err(BotError::Config("the bot has no media folder files".into()));
        }
        if let Ok(n) = name.parse::<usize>()
            && (1..=files.len()).contains(&n)
        {
            return Ok(files[n - 1].clone());
        }
        let wanted = name.to_lowercase();
        files
            .iter()
            .find(|p| display_name(p).to_lowercase() == wanted)
            .or_else(|| {
                files
                    .iter()
                    .find(|p| display_name(p).to_lowercase().starts_with(&wanted))
            })
            .cloned()
            .ok_or_else(|| BotError::Config(format!("no media file matches '{name}'")))
    }
}
