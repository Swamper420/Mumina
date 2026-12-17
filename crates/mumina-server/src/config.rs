//! Server configuration, error types, certificate loading, and data-dir initialization.

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};

use mumina_crypto::{StorageKey, hash_password};
use mumina_net::{DEFAULT_PORT, generate_self_signed_cert};
use serde::{Deserialize, Serialize};
use thiserror::Error;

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
    #[error("protocol error: {0}")]
    Protocol(#[from] mumina_protocol::ProtocolError),
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    #[error("storage error: {0}")]
    Store(String),
    #[error("invalid server configuration: {0}")]
    InvalidConfig(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerConfig {
    pub server_name: String,
    pub listen_addr: SocketAddr,
    pub data_dir: PathBuf,
    /// Maximum concurrent users (`0` = unlimited).
    #[serde(default)]
    pub max_users: u16,
    pub max_upload_bytes: u64,
    pub max_media_storage_bytes: u64,
    pub server_password_hash: String,
    pub admin_pubkeys: Vec<String>,
    pub tls_cert_path: Option<PathBuf>,
    pub tls_key_path: Option<PathBuf>,
    /// Accept automated clients (`mumina-bot`). Bots count towards `max_users`.
    #[serde(default = "default_allow_bots")]
    pub allow_bots: bool,
}

/// Default maximum single upload size (5 GiB).
pub const DEFAULT_MAX_UPLOAD_BYTES: u64 = 5 * 1024 * 1024 * 1024;

/// Default total unique media storage quota on disk (100 GiB).
pub const DEFAULT_MAX_MEDIA_STORAGE_BYTES: u64 = 100 * 1024 * 1024 * 1024;

const fn default_allow_bots() -> bool {
    true
}

impl ServerConfig {
    #[must_use]
    pub fn default_with_data_dir(data_dir: PathBuf, password_hash: String) -> Self {
        Self {
            server_name: "Mumina Private Server".to_string(),
            listen_addr: SocketAddr::from(([0, 0, 0, 0], DEFAULT_PORT)),
            data_dir,
            max_users: 0,
            max_upload_bytes: DEFAULT_MAX_UPLOAD_BYTES,
            max_media_storage_bytes: DEFAULT_MAX_MEDIA_STORAGE_BYTES,
            server_password_hash: password_hash,
            admin_pubkeys: Vec::new(),
            tls_cert_path: None,
            tls_key_path: None,
            allow_bots: true,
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

/// Initialize a server data directory with config, self-signed TLS cert/key, and AEAD storage key.
pub fn init_data_dir(
    data_dir: &Path,
    password: &str,
    sans: Vec<String>,
) -> Result<String, ServerError> {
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

/// Load DER-encoded server TLS certificate and PKCS#8 private key according to `ServerConfig`.
pub fn load_cert_and_key(config: &ServerConfig) -> Result<(Vec<u8>, Vec<u8>), ServerError> {
    let (cert_path, key_path) = match (&config.tls_cert_path, &config.tls_key_path) {
        (Some(cert), Some(key)) => (cert.clone(), key.clone()),
        (None, None) => (
            config.data_dir.join("server.crt.der"),
            config.data_dir.join("server.key.der"),
        ),
        _ => {
            return Err(ServerError::InvalidConfig(
                "tls_cert_path and tls_key_path must both be set or both omitted".into(),
            ));
        }
    };

    let cert_der = fs::read(cert_path)?;
    let key_pkcs8_der = fs::read(key_path)?;
    Ok((cert_der, key_pkcs8_der))
}
