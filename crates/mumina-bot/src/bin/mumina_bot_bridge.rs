//! `mumina-bot-bridge`: connect one Mumina bot session and hand it to the parent process over
//! line-delimited JSON on stdin/stdout (see `mumina_bot::bridge` and `docs/BOTS.md`).
//!
//! One process is one connection. It exits when the parent sends `quit` or closes stdin (code 0),
//! when the connection drops (code 1, retry), or when connecting cannot succeed without a
//! configuration change (code 2: certificate pin, credentials, unknown channel).
//!
//! ```text
//! MUMINA_BOT_PASSWORD=secret mumina-bot-bridge --server 'mumina://host#sha256:...' \
//!     --nickname Butler --channel General
//! ```

use std::path::PathBuf;
use std::process::ExitCode;
use std::sync::Arc;
use std::time::Duration;

use clap::Parser;
use mumina_bot::bridge::{BridgeEvent, BridgeExit, run_bridge, write_event};
use mumina_bot::{Bot, BotConfig, BotError};
use mumina_client_core::ClientError;
use tracing::{error, info};

const EXIT_RETRY: u8 = 1;
const EXIT_FATAL: u8 = 2;
const CLOSE_GRACE: Duration = Duration::from_millis(250);

#[derive(Debug, Parser)]
#[command(
    name = "mumina-bot-bridge",
    version,
    about = "Drive a Mumina bot from another program over JSON lines on stdin/stdout"
)]
struct Cli {
    /// Server address: host[:port] or a mumina://host[:port]#sha256:... invite URI.
    #[arg(long)]
    server: String,
    /// Server password (prefer the MUMINA_BOT_PASSWORD environment variable).
    #[arg(long)]
    password: Option<String>,
    #[arg(long, default_value = "BridgeBot")]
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
    /// Voice channel to join (name or id). Defaults to the server's default channel.
    #[arg(long)]
    channel: Option<String>,
    /// Do not decode incoming voice (no `voice` events; saves CPU).
    #[arg(long)]
    deaf: bool,
    /// Opus bitrate of what the bot speaks, 16–128 kbps.
    #[arg(long, default_value_t = 64)]
    bitrate_kbps: u16,
    /// Log filter for stderr (error, warn, info, debug, trace).
    #[arg(long, default_value = "info")]
    log: String,
}

#[tokio::main]
async fn main() -> ExitCode {
    let cli = Cli::parse();
    // stdout carries the protocol: logs must go to stderr.
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_new(&cli.log)
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let mut stdout = tokio::io::stdout();
    let bot = match connect(&cli).await {
        Ok(bot) => Arc::new(bot),
        Err(err) => {
            let retryable = is_retryable(&err);
            error!("{err}");
            let failed = BridgeEvent::ConnectFailed {
                message: err.to_string(),
                retryable,
            };
            let _ = write_event(&mut stdout, &failed).await;
            return ExitCode::from(if retryable { EXIT_RETRY } else { EXIT_FATAL });
        }
    };

    let stdin = tokio::io::BufReader::new(tokio::io::stdin());
    let exit = run_bridge(Arc::clone(&bot), stdin, stdout).await;
    match Arc::try_unwrap(bot) {
        Ok(bot) => bot.disconnect().await,
        // An upload task still holds the bot: close the connection anyway.
        Err(bot) => bot.session().close(),
    }
    // `close` only queues QUIC's CONNECTION_CLOSE; give the runtime a moment to send it so the
    // server drops this session now instead of after its idle timeout.
    tokio::time::sleep(CLOSE_GRACE).await;
    match exit {
        Ok(BridgeExit::Quit | BridgeExit::InputClosed | BridgeExit::OutputClosed) => {
            info!("bridge closed by its parent");
            ExitCode::SUCCESS
        }
        Ok(BridgeExit::Disconnected(reason)) => {
            error!(%reason, "disconnected from server");
            ExitCode::from(EXIT_RETRY)
        }
        Err(err) => {
            error!("{err}");
            ExitCode::from(EXIT_RETRY)
        }
    }
}

async fn connect(cli: &Cli) -> Result<Bot, BotError> {
    let mut config = BotConfig::new(&cli.server, &cli.nickname, cli.data_dir.clone());
    config.password = cli
        .password
        .clone()
        .or_else(|| std::env::var("MUMINA_BOT_PASSWORD").ok());
    config.fingerprint.clone_from(&cli.fingerprint);
    config.trust_on_first_use = cli.trust_on_first_use;
    config.receive_voice = !cli.deaf;
    config.voice_bitrate_kbps = cli.bitrate_kbps.clamp(16, 128);

    let bot = Bot::connect(config).await?;
    let channel = match cli.channel.as_deref() {
        Some(name) => bot
            .find_channel(name)
            .await
            .ok_or_else(|| BotError::Config(format!("no channel named '{name}'")))?,
        None => {
            let channels = bot.channels().await;
            channels
                .iter()
                .find(|c| c.is_default)
                .or_else(|| channels.first())
                .cloned()
                .ok_or_else(|| BotError::Config("the server has no channels".into()))?
        }
    };
    bot.join_channel(Some(channel.id)).await?;
    info!(
        channel = %channel.name,
        identity = bot.identity_fingerprint(),
        "bridge bot joined its channel"
    );
    Ok(bot)
}

/// Whether trying again later (without changing configuration) can succeed.
const fn is_retryable(err: &BotError) -> bool {
    !matches!(
        err,
        BotError::UnknownFingerprint { .. }
            | BotError::FingerprintMismatch { .. }
            | BotError::Config(_)
            | BotError::Crypto(_)
            | BotError::Client(ClientError::AuthRejected(_))
    )
}
