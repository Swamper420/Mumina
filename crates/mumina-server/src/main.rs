//! Mumina self-hosted Linux VoIP & persistent messaging server binary.

use std::path::PathBuf;

use clap::{Parser, Subcommand};
use mumina_crypto::hash_password;
use mumina_server::{MuminaServer, ServerConfig, ServerError, init_data_dir, load_cert_and_key};
use tokio::sync::watch;
use tracing::info;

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
    /// Initialize a data directory with config, TLS certificate, and storage AEAD key.
    Init {
        #[arg(long, default_value = "./data")]
        data_dir: PathBuf,
        #[arg(long)]
        password: String,
        #[arg(long, default_value = "localhost")]
        san: Vec<String>,
    },
    /// Generate an Argon2id password hash for `mumina-server.toml`.
    HashPassword {
        #[arg(long)]
        password: String,
    },
    /// Run the Mumina QUIC SFU server.
    Run {
        #[arg(long, default_value = "./data/mumina-server.toml")]
        config: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<(), ServerError> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    match cli.command {
        Command::Init {
            data_dir,
            password,
            san,
        } => {
            let fp = tokio::task::spawn_blocking(move || init_data_dir(&data_dir, &password, san))
                .await
                .expect("init task panicked")?;
            info!("Initialized Mumina server data directory");
            println!("Server TOFU fingerprint: {fp}");
        }
        Command::HashPassword { password } => {
            let hash = tokio::task::spawn_blocking(move || hash_password(&password))
                .await
                .expect("hash task panicked")?;
            println!("{hash}");
        }
        Command::Run { config } => {
            let cfg = ServerConfig::load(&config)?;
            let (cert_der, key_pkcs8_der) = load_cert_and_key(&cfg)?;
            let server = MuminaServer::bind(cfg, cert_der, key_pkcs8_der)?;
            let (shutdown_tx, shutdown_rx) = watch::channel(false);

            tokio::spawn(async move {
                if tokio::signal::ctrl_c().await.is_ok() {
                    let _ = shutdown_tx.send(true);
                }
            });

            server.run(shutdown_rx).await?;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_net::DEFAULT_PORT;

    #[test]
    fn server_config_toml_round_trip() {
        let cfg = ServerConfig::default_with_data_dir(
            PathBuf::from("/var/lib/mumina"),
            "$argon2id$stub".to_string(),
        );
        let serialized = toml::to_string_pretty(&cfg).expect("serialize");
        let parsed: ServerConfig = toml::from_str(&serialized).expect("parse");
        assert_eq!(parsed.max_users, 10);
        assert_eq!(parsed.listen_addr.port(), DEFAULT_PORT);
    }
}
