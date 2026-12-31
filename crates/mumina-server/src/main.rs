//! Mumina self-hosted Linux VoIP & persistent messaging server binary.

#[global_allocator]
static GLOBAL: mimalloc::MiMalloc = mimalloc::MiMalloc;

mod restart;
mod storage;

use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use clap::{Args, Parser, Subcommand, ValueEnum};
use mumina_protocol::{InviteInfo, InviteKind, Role};
use mumina_server::admin::{AccountAdmin, invite_uri, server_fingerprint};
use mumina_server::{
    MuminaServer, ProblemLayer, ServerConfig, ServerError, Stopped, admin, init_data_dir,
    load_cert_and_key,
};
use tokio::sync::watch;
use tracing::info;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

/// Stands in a printed link when nobody said how the server is reached.
const UNKNOWN_HOST: &str = "<your-host-or-ip>";

#[derive(Debug, Parser)]
#[command(
    name = "mumina-server",
    version,
    about = "Private self-hosted Mumina VoIP server"
)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Set up a data directory and print the invite for the first admin.
    Init {
        #[arg(long, default_value = "./data")]
        data_dir: PathBuf,
        /// Host name or address people reach the server at. May be repeated.
        #[arg(long, default_value = "localhost")]
        san: Vec<String>,
    },
    /// Show media quota, staging and unlisted files without modifying the server.
    Storage(ConfigArg),
    /// Run the Mumina QUIC SFU server.
    Run {
        #[arg(long, default_value = "./data/mumina-server.toml")]
        config: PathBuf,
    },
    /// Create, list and revoke invites. The server may be running.
    #[command(subcommand)]
    Invite(InviteCommand),
    /// List accounts, change their roles, ban them or sign them out. The server may be running.
    #[command(subcommand)]
    Account(AccountCommand),
    /// Back up the database, the keys and the configuration, or restore them.
    #[command(subcommand)]
    Backup(BackupCommand),
    /// List, add and remove the games of the arcade. The server may be running.
    #[cfg(feature = "arcade")]
    #[command(subcommand)]
    Arcade(ArcadeCommand),
}

#[cfg(feature = "arcade")]
#[derive(Debug, Subcommand)]
enum ArcadeCommand {
    /// List the games in the arcade folder.
    List {
        #[command(flatten)]
        config: ConfigArg,
    },
    /// Add a game, or update it. The same as putting its file into the arcade folder.
    Add {
        #[command(flatten)]
        config: ConfigArg,
        /// An `.mgame` file.
        file: PathBuf,
    },
    /// Remove a game. What it saved is kept.
    Remove {
        #[command(flatten)]
        config: ConfigArg,
        /// The id that `arcade list` shows.
        id: String,
    },
}

#[derive(Debug, Subcommand)]
enum BackupCommand {
    /// Make a backup in `backups/` of the data directory. The server may be running. Uploaded
    /// files are not in it: copy `media/` yourself.
    Create {
        #[command(flatten)]
        config: ConfigArg,
    },
    /// List the backups, newest first.
    List {
        #[command(flatten)]
        config: ConfigArg,
    },
    /// Put the database of a backup back. Stop the server first. The current database is kept
    /// next to it.
    Restore {
        #[command(flatten)]
        config: ConfigArg,
        /// The name that `backup list` shows.
        name: String,
    },
}

#[derive(Debug, Args)]
struct ConfigArg {
    #[arg(long, default_value = "./data/mumina-server.toml")]
    config: PathBuf,
}

#[derive(Debug, Subcommand)]
enum InviteCommand {
    /// Create an invite and print its link. The link cannot be shown again.
    Create {
        #[command(flatten)]
        config: ConfigArg,
        /// Role of the accounts made with it.
        #[arg(long, value_enum, default_value_t = RoleArg::Member)]
        role: RoleArg,
        /// How many times it works. 0 is as often as you like until it expires.
        #[arg(long, default_value_t = 1)]
        max_uses: u32,
        /// How long it works, e.g. 30m, 24h, 7d or never.
        #[arg(long, default_value = "7d", value_parser = parse_lifetime)]
        expires: Lifetime,
        /// Instead of making an account, let this user, who lost all their devices, back in.
        #[arg(long, value_name = "USERNAME", conflicts_with_all = ["role", "max_uses"])]
        recover: Option<String>,
        /// Host name or address for the link. Default: `public_host` from the config.
        #[arg(long)]
        host: Option<String>,
    },
    /// List the invites that still work.
    List {
        #[command(flatten)]
        config: ConfigArg,
    },
    /// Make an invite stop working.
    Revoke {
        #[command(flatten)]
        config: ConfigArg,
        /// The ID that `invite list` shows.
        invite_id: String,
    },
}

#[derive(Debug, Subcommand)]
enum AccountCommand {
    /// List everyone who has an account.
    List {
        #[command(flatten)]
        config: ConfigArg,
    },
    /// Change what an account may do.
    SetRole {
        #[command(flatten)]
        config: ConfigArg,
        username: String,
        #[arg(value_enum)]
        role: RoleArg,
    },
    /// Let somebody run the whole server from the app: settings, updates, backups and other
    /// admins. Give it to yourself. An account that has it is an admin too.
    SetSuperuser {
        #[command(flatten)]
        config: ConfigArg,
        username: String,
        /// Take it away instead. The account stays an admin.
        #[arg(long)]
        remove: bool,
    },
    /// Disconnect an account and keep it out. Its messages stay.
    Ban {
        #[command(flatten)]
        config: ConfigArg,
        username: String,
    },
    /// Let a banned account back in.
    Unban {
        #[command(flatten)]
        config: ConfigArg,
        username: String,
    },
    /// Remove every device of an account, e.g. after one was stolen. `invite create --recover`
    /// lets them back in.
    SignOut {
        #[command(flatten)]
        config: ConfigArg,
        username: String,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, ValueEnum)]
enum RoleArg {
    Member,
    Admin,
    Bot,
}

impl From<RoleArg> for Role {
    fn from(role: RoleArg) -> Self {
        match role {
            RoleArg::Member => Self::Member,
            RoleArg::Admin => Self::Admin,
            RoleArg::Bot => Self::Bot,
        }
    }
}

/// `None` = never expires.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Lifetime(Option<Duration>);

fn parse_lifetime(text: &str) -> Result<Lifetime, String> {
    if text == "never" {
        return Ok(Lifetime(None));
    }
    let help = || "use a number and m, h or d, like 30m, 24h or 7d, or never".to_string();
    let unit = match text.chars().last() {
        Some('m') => 60,
        Some('h') => 60 * 60,
        Some('d') => 24 * 60 * 60,
        _ => return Err(help()),
    };
    let count: u64 = text[..text.len() - 1].parse().map_err(|_| help())?;
    match count.checked_mul(unit) {
        Some(secs) if secs > 0 => Ok(Lifetime(Some(Duration::from_secs(secs)))),
        _ => Err(help()),
    }
}

fn main() -> Result<(), ServerError> {
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with(tracing_subscriber::fmt::layer())
        .with(ProblemLayer)
        .init();

    let runtime = tokio::runtime::Runtime::new()?;
    let stopped = match Cli::parse().command {
        Command::Run { config } => runtime.block_on(run(&config))?,
        command => {
            manage(command)?;
            Stopped::Shutdown
        }
    };
    // Whatever still uses the database or a port has to end before the server starts again.
    runtime.shutdown_timeout(Duration::from_secs(10));
    match stopped {
        Stopped::Shutdown => Ok(()),
        Stopped::Restart => Err(restart::restart()),
    }
}

async fn run(config: &Path) -> Result<Stopped, ServerError> {
    let cfg = ServerConfig::load(config)?;
    let (cert_der, key_pkcs8_der) = load_cert_and_key(&cfg)?;
    let path = Some(config.to_path_buf());
    let server = MuminaServer::bind_with_file(cfg, path, cert_der, key_pkcs8_der)?;
    let (shutdown_tx, shutdown_rx) = watch::channel(false);

    tokio::spawn(async move {
        stop_signal().await;
        let _ = shutdown_tx.send(true);
    });

    server.run_until_stopped(shutdown_rx).await
}

/// Ctrl+C, or systemd or a container stopping the server.
async fn stop_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        if let Ok(mut terminate) = signal(SignalKind::terminate()) {
            tokio::select! {
                _ = tokio::signal::ctrl_c() => {}
                _ = terminate.recv() => {}
            }
            return;
        }
    }
    let _ = tokio::signal::ctrl_c().await;
}

/// Every command except `run`. Blocking.
#[cfg(feature = "arcade")]
fn manage_arcade(command: ArcadeCommand) -> Result<(), ServerError> {
    use mumina_server::arcade::{ARCADE_DIR, folder};
    let dir = |config: &ConfigArg| {
        ServerConfig::load(&config.config).map(|config| config.data_dir.join(ARCADE_DIR))
    };
    match command {
        ArcadeCommand::List { config } => {
            let dir = dir(&config)?;
            let games = folder::list(&dir);
            if games.is_empty() {
                println!("No games in {}.", dir.display());
            }
            for (path, on, game) in games {
                let off = if on { "" } else { " (off)" };
                match game {
                    Ok(game) => println!("{}  {} {}{off}", game.id, game.name, game.version),
                    Err(e) => println!("{}: {e}", path.display()),
                }
            }
        }
        ArcadeCommand::Add { config, file } => {
            let bytes = std::fs::read(&file)?;
            let game = folder::install(&dir(&config)?, &bytes).map_err(ServerError::Store)?;
            println!("Added {} {} ({}).", game.name, game.version, game.id);
        }
        ArcadeCommand::Remove { config, id } => {
            if folder::remove(&dir(&config)?, &id)? {
                println!("Removed {id}. What it saved is kept.");
            } else {
                println!("There is no game {id}.");
            }
        }
    }
    Ok(())
}

fn manage(command: Command) -> Result<(), ServerError> {
    match command {
        #[cfg(feature = "arcade")]
        Command::Arcade(command) => manage_arcade(command),
        Command::Run { .. } => Ok(()),
        Command::Storage(args) => storage::report(&ServerConfig::load(&args.config)?),
        Command::Init { data_dir, san } => init(&data_dir, san),
        Command::Invite(InviteCommand::Create {
            config,
            role,
            max_uses,
            expires,
            recover,
            host,
        }) => {
            let (cfg, admin) = open(&config)?;
            let (invite, token) =
                admin.create_invite(role.into(), recover.as_deref(), max_uses, expires.0)?;
            let host = host.or_else(|| cfg.public_host.clone());
            println!("Invite {}: {}", invite.invite_id, describe(&invite));
            print_link(
                host.as_deref(),
                cfg.listen_addr.port(),
                &token,
                &server_fingerprint(&cfg)?,
                cfg.effective_web_url().as_deref(),
            );
            Ok(())
        }
        Command::Invite(InviteCommand::List { config }) => {
            let (_, admin) = open(&config)?;
            let invites = admin.invites()?;
            if invites.is_empty() {
                println!("No open invites.");
            }
            for invite in invites {
                println!("{}  {}", invite.invite_id, describe(&invite));
            }
            Ok(())
        }
        Command::Invite(InviteCommand::Revoke { config, invite_id }) => {
            open(&config)?.1.revoke_invite(&invite_id)?;
            println!("Invite {invite_id} no longer works.");
            Ok(())
        }
        Command::Account(AccountCommand::List { config }) => {
            let (_, admin) = open(&config)?;
            let accounts = admin.accounts()?;
            if accounts.is_empty() {
                println!("Nobody has an account yet.");
            }
            for account in accounts {
                println!(
                    "{:<32}  {:<9}  {} device(s)  {}{}{}",
                    account.username,
                    if account.superuser {
                        "superuser"
                    } else {
                        role_name(account.role)
                    },
                    account.device_count,
                    account.display_name,
                    if account.disabled { "  (banned)" } else { "" },
                    if account.muted { "  (muted)" } else { "" },
                );
            }
            Ok(())
        }
        Command::Account(AccountCommand::SetRole {
            config,
            username,
            role,
        }) => {
            let role = Role::from(role);
            open(&config)?.1.set_role(&username, role)?;
            println!("The role of {username} is now {}.", role_name(role));
            Ok(())
        }
        Command::Account(AccountCommand::SetSuperuser {
            config,
            username,
            remove,
        }) => {
            open(&config)?.1.set_superuser(&username, !remove)?;
            if remove {
                println!("{username} is not a SuperUser anymore.");
            } else {
                println!("{username} is a SuperUser now and can run the server from the app.");
            }
            Ok(())
        }
        Command::Account(AccountCommand::Ban { config, username }) => {
            open(&config)?.1.set_banned(&username, true)?;
            println!("{username} is banned.");
            Ok(())
        }
        Command::Account(AccountCommand::Unban { config, username }) => {
            open(&config)?.1.set_banned(&username, false)?;
            println!("{username} can connect again.");
            Ok(())
        }
        Command::Account(AccountCommand::SignOut { config, username }) => {
            let devices = open(&config)?.1.sign_out(&username)?;
            println!("Removed {devices} device(s) of {username}.");
            Ok(())
        }
        Command::Backup(BackupCommand::Create { config }) => {
            let (cfg, _) = open(&config)?;
            let made = admin::create_backup(&cfg, &config.config)?;
            println!("Made backup {} ({}).", made.name, mebibytes(made.bytes));
            println!("The uploaded files are not in it. Copy the media/ folder yourself.");
            Ok(())
        }
        Command::Backup(BackupCommand::List { config }) => {
            let backups = admin::backups(&ServerConfig::load(&config.config)?)?;
            if backups.is_empty() {
                println!("No backups.");
            }
            for backup in backups {
                println!("{}  {}", backup.name, mebibytes(backup.bytes));
            }
            Ok(())
        }
        Command::Backup(BackupCommand::Restore { config, name }) => {
            let cfg = ServerConfig::load(&config.config)?;
            warn_if_not_owner(&cfg.data_dir);
            let replaced = admin::restore_backup(&cfg, &name)?;
            println!(
                "Restored {name}. The database before it is now {}.",
                replaced.display()
            );
            println!("Start the server again.");
            Ok(())
        }
    }
}

fn init(data_dir: &Path, san: Vec<String>) -> Result<(), ServerError> {
    let done = init_data_dir(data_dir, san)?;
    let cfg = ServerConfig::load(&data_dir.join("mumina-server.toml"))?;
    info!("Initialized Mumina server data directory");
    println!("Server TOFU fingerprint: {}", done.fingerprint);
    println!();
    println!("Start the server, then open this in Mumina to become its admin and SuperUser.");
    println!("It works once, within 7 days:");
    print_link(
        cfg.public_host.as_deref(),
        cfg.listen_addr.port(),
        &done.admin_invite_token,
        &done.fingerprint,
        cfg.effective_web_url().as_deref(),
    );
    Ok(())
}

fn print_link(
    host: Option<&str>,
    port: u16,
    token: &str,
    fingerprint: &str,
    web_url: Option<&str>,
) {
    let uri = invite_uri(host.unwrap_or(UNKNOWN_HOST), port, token, fingerprint);
    println!("  {uri}");
    if let Some(web) = web_url {
        println!("  {web}/#invite={token}");
    }
    if host.is_none() {
        println!("Replace {UNKNOWN_HOST} with the name or address people reach this server at.");
    }
}

fn open(config: &ConfigArg) -> Result<(ServerConfig, AccountAdmin), ServerError> {
    let cfg = ServerConfig::load(&config.config)?;
    warn_if_not_owner(&cfg.data_dir);
    let admin = AccountAdmin::open(&cfg.data_dir)?;
    Ok((cfg, admin))
}

/// SQLite may create files next to the database. The server could not write to them if they
/// belonged to somebody else.
#[cfg(target_os = "linux")]
fn warn_if_not_owner(data_dir: &Path) {
    use std::os::linux::fs::MetadataExt;
    let owner = |path: &Path| std::fs::metadata(path).ok().map(|m| m.st_uid());
    let me = owner(Path::new("/proc/self"));
    let server = owner(&data_dir.join("mumina.db"));
    if me.is_some() && server.is_some() && me != server {
        eprintln!(
            "Warning: the database belongs to another user. Run this as that user, e.g. with \
             `sudo -u mumina`, or the server may lose access to it."
        );
    }
}

#[cfg(not(target_os = "linux"))]
fn warn_if_not_owner(_data_dir: &Path) {}

fn mebibytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

const fn role_name(role: Role) -> &'static str {
    match role {
        Role::Member => "member",
        Role::Admin => "admin",
        Role::Bot => "bot",
    }
}

fn describe(invite: &InviteInfo) -> String {
    let what = match invite.kind {
        InviteKind::NewAccount { role } => format!("new {}", role_name(role)),
        InviteKind::RecoverAccount { .. } => "account recovery".to_string(),
    };
    let uses = match invite.max_uses {
        0 => format!("used {} times", invite.uses),
        max => format!("used {} of {max}", invite.uses),
    };
    format!("{what}, {uses}, {}", expiry(invite.expires_at_ms))
}

fn expiry(expires_at_ms: Option<u64>) -> String {
    let Some(at) = expires_at_ms else {
        return "never expires".to_string();
    };
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default();
    let minutes = Duration::from_millis(at).saturating_sub(now).as_secs() / 60;
    match minutes {
        0..60 => format!("expires in {minutes} min"),
        60..2880 => format!("expires in {} h", minutes / 60),
        _ => format!("expires in {} days", minutes / 1440),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use clap::CommandFactory;
    use mumina_net::DEFAULT_PORT;

    #[test]
    fn server_config_toml_round_trip() {
        let cfg = ServerConfig::default_with_data_dir(PathBuf::from("/var/lib/mumina"));
        let serialized = toml::to_string_pretty(&cfg).expect("serialize");
        let parsed: ServerConfig = toml::from_str(&serialized).expect("parse");
        assert_eq!(parsed.max_users, 0);
        assert_eq!(parsed.listen_addr.port(), DEFAULT_PORT);
    }

    #[test]
    fn the_command_line_is_consistent() {
        Cli::command().debug_assert();
        let parse = |line: &str| Cli::try_parse_from(line.split(' '));
        assert!(parse("mumina-server init --data-dir /tmp/x --san a.example").is_ok());
        assert!(parse("mumina-server init --password x").is_err());
        assert!(parse("mumina-server invite create --role bot --max-uses 3 --expires 24h").is_ok());
        assert!(parse("mumina-server invite create --recover ann").is_ok());
        assert!(parse("mumina-server invite create --recover ann --role admin").is_err());
        assert!(parse("mumina-server invite revoke 0a1b2c3d").is_ok());
        assert!(parse("mumina-server account set-role ann admin").is_ok());
        assert!(parse("mumina-server account set-role ann superuser").is_err());
        assert!(parse("mumina-server account set-superuser ann").is_ok());
        assert!(parse("mumina-server account set-superuser ann --remove").is_ok());
        assert!(parse("mumina-server account ban ann").is_ok());
        assert!(parse("mumina-server backup restore 20270101-120000").is_ok());
        assert!(parse("mumina-server account unban ann").is_ok());
        assert!(parse("mumina-server account sign-out ann").is_ok());
    }

    #[test]
    fn lifetimes() {
        let of = |text| parse_lifetime(text).map(|l| l.0.map(|d| d.as_secs()));
        assert_eq!(of("30m"), Ok(Some(1800)));
        assert_eq!(of("24h"), Ok(Some(86_400)));
        assert_eq!(of("7d"), Ok(Some(604_800)));
        assert_eq!(of("never"), Ok(None));
        for bad in [
            "",
            "7",
            "d",
            "0d",
            "-1d",
            "7w",
            "99999999999999999999d",
            "é",
        ] {
            assert!(of(bad).is_err(), "{bad}");
        }
    }
}
