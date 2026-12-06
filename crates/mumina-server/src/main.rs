//! Mumina self-hosted Linux VoIP & persistent messaging server.
//!
//! Invariant: this crate is strictly audio-blind (pure SFU voice datagram router).

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand};
use mumina_crypto::{StorageKey, hash_password};
use mumina_net::{DEFAULT_PORT, generate_self_signed_cert};
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tracing::info;

#[derive(Debug, Error)]
pub enum ServerError {
    #[error("I/O error: {0}")]
    Io(#[from] std::io::Error),
    #[error("config serialization error: {0}")]
    TomlEncode(#[from] toml::ser::Error),
    #[error("config parse error: {0}")]
    TomlDecode(#[from] toml::de::Error),
    #[error("crypto error: {0}")]
    Crypto(#[from] mumina_crypto::CryptoError),
    #[error("network error: {0}")]
    Net(#[from] mumina_net::NetError),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub server_name: String,
    pub listen_addr: SocketAddr,
    pub data_dir: PathBuf,
    pub max_users: u16,
    pub max_upload_bytes: u64,
    pub max_media_storage_bytes: u64,
    pub server_password_hash: String,
    pub admin_pubkeys: Vec<String>,
    pub tls_cert_path: Option<PathBuf>,
    pub tls_key_path: Option<PathBuf>,
}

impl ServerConfig {
    #[must_use]
    pub fn default_with_data_dir(data_dir: PathBuf, password_hash: String) -> Self {
        Self {
            server_name: "Mumina Private Server".to_string(),
            listen_addr: SocketAddr::from(([0, 0, 0, 0], DEFAULT_PORT)),
            data_dir,
            max_users: 10,
            max_upload_bytes: 25 * 1024 * 1024,
            max_media_storage_bytes: 2 * 1024 * 1024 * 1024,
            server_password_hash: password_hash,
            admin_pubkeys: Vec::new(),
            tls_cert_path: None,
            tls_key_path: None,
        }
    }

    pub fn load(path: &Path) -> Result<Self, ServerError> {
        let raw = fs::read_to_string(path)?;
        Ok(toml::from_str(&raw)?)
    }

    pub fn save(&self, path: &Path) -> Result<(), ServerError> {
        let rendered = toml::to_string_pretty(self)?;
        fs::write(path, rendered)?;
        Ok(())
    }
}

#[derive(Debug, Parser)]
#[command(name = "mumina-server", about = "Private self-hosted Mumina VoIP server")]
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
    /// Run the Mumina QUIC server (SFU voice forwarding arrives in Milestone 1).
    Run {
        #[arg(long, default_value = "./data/mumina-server.toml")]
        config: PathBuf,
    },
}

fn init_data_dir(data_dir: &Path, password: &str, sans: Vec<String>) -> Result<String, ServerError> {
    fs::create_dir_all(data_dir)?;
    fs::create_dir_all(data_dir.join("media"))?;

    let password_hash = hash_password(password)?;
    let _storage_key = StorageKey::load_or_create(&data_dir.join("storage.key"))?;
    let cert = generate_self_signed_cert(sans)?;

    fs::write(data_dir.join("server.crt.der"), &cert.cert_der)?;
    let key_path = data_dir.join("server.key.der");
    fs::write(&key_path, &cert.key_pkcs8_der)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600))?;
    }

    let cfg = ServerConfig::default_with_data_dir(data_dir.to_path_buf(), password_hash);
    cfg.save(&data_dir.join("mumina-server.toml"))?;
    Ok(cert.fingerprint_display)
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
            info!(
                server_name = %cfg.server_name,
                listen_addr = %cfg.listen_addr,
                max_users = cfg.max_users,
                "Loaded server configuration (Milestone 1 will start the QUIC SFU listener)"
            );
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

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
