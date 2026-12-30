//! Server configuration, error types, certificate loading, and data-dir initialization.

use std::fs;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mumina_crypto::StorageKey;
use mumina_net::{DEFAULT_PORT, generate_self_signed_cert};
use mumina_protocol::{BackupSettings, InviteKind, MemorySettings, Role, UpdateMode};
use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::store::ServerStore;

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
    /// The most one screen share may send, in kbit/s. Clients offer only what fits under it, and a
    /// share that keeps going over it is stopped. No limit when omitted.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max_screen_share_bitrate_kbps: Option<u32>,
    /// Fingerprints that were admins on a v8 server. Only read when its database is carried over
    /// to accounts; after that the role of an account decides.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub admin_pubkeys: Vec<String>,
    pub tls_cert_path: Option<PathBuf>,
    pub tls_key_path: Option<PathBuf>,
    /// Accept automated clients (`mumina-bot`). Bots count towards `max_users`.
    #[serde(default = "default_allow_bots")]
    pub allow_bots: bool,
    /// Let members, not only admins, invite new members.
    #[serde(default)]
    pub allow_member_invites: bool,
    /// Host name or address people reach this server at, for the links the command line prints.
    #[serde(default)]
    pub public_host: Option<String>,
    /// Which games the server offers.
    #[serde(default)]
    pub games: GamesConfig,
    /// Self-hosted Web / iOS PWA gateway (`feature = "web"`).
    #[serde(default)]
    pub web: WebConfig,
    /// How much RAM the caches may take.
    #[serde(default)]
    pub memory: MemorySettings,
    /// Automatic backups of the database and the keys.
    #[serde(default)]
    pub backups: BackupSettings,
    /// When new releases are installed (needs `mumina-update` on the same machine).
    #[serde(default)]
    pub updates: UpdatesConfig,
}

/// The `[updates]` section.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdatesConfig {
    pub mode: UpdateMode,
    /// Where `mumina-update` keeps its `status.json`.
    pub status_dir: PathBuf,
}

impl Default for UpdatesConfig {
    fn default() -> Self {
        Self {
            mode: UpdateMode::default(),
            status_dir: PathBuf::from("/var/lib/mumina-update"),
        }
    }
}

/// Default HTTPS / WebTransport port for the self-hosted Web / iOS PWA gateway.
pub const DEFAULT_WEB_PORT: u16 = 7443;

/// The `[web]` section: self-hosted Web / iOS PWA gateway. Parsed even when built without the
/// `web` feature so configs stay portable.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct WebConfig {
    /// Enable the self-hosted HTTPS/WebSocket/WebTransport web gateway.
    pub enabled: bool,
    /// Listen address for HTTPS/WebSocket (TCP) and WebTransport/HTTP3 (UDP).
    pub listen_addr: SocketAddr,
    /// Optional custom PEM or DER TLS certificate path (e.g. Let's Encrypt / Tailscale).
    /// When omitted, an auto-generated local Root CA (`mumina-ca.crt`) + leaf cert is used.
    pub tls_cert_path: Option<PathBuf>,
    /// Optional custom PEM or DER TLS private key path.
    pub tls_key_path: Option<PathBuf>,
    /// Public base URL (e.g. `https://chat.example.org:7443`) for invite and pairing links.
    /// When omitted and `public_host` is set, defaults to `https://<public_host>:<port>`.
    pub public_url: Option<String>,
    /// Serve plain HTTP (for deployments behind a TLS-terminating reverse proxy).
    pub behind_reverse_proxy: bool,
}

impl Default for WebConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            listen_addr: SocketAddr::from(([0, 0, 0, 0], DEFAULT_WEB_PORT)),
            tls_cert_path: None,
            tls_key_path: None,
            public_url: None,
            behind_reverse_proxy: false,
        }
    }
}

/// The `[games]` section: everything is offered unless switched off. A server built without the
/// `games` feature offers none of them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct GamesConfig {
    /// Master switch for all games.
    pub enabled: bool,
    /// Race lobbies and the shared circuit library.
    pub racing: bool,
    /// Draw & Guess and its word lists.
    pub draw: bool,
    /// Pet chickens. While they are off, no chicken can die of neglect.
    pub chickens: bool,
}

impl Default for GamesConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            racing: true,
            draw: true,
            chickens: true,
        }
    }
}

/// Default maximum single upload size (5 GiB).
pub const DEFAULT_MAX_UPLOAD_BYTES: u64 = 5 * 1024 * 1024 * 1024;

/// Default total unique media storage quota on disk (100 GiB).
pub const DEFAULT_MAX_MEDIA_STORAGE_BYTES: u64 = 100 * 1024 * 1024 * 1024;

/// Accepted for `max_screen_share_bitrate_kbps`. Below the lower end not even the smallest picture
/// with sound fits, which needs 632.5 kbit/s.
const SHARE_LIMIT_KBPS: std::ops::RangeInclusive<u32> = 633..=1_000_000;

const fn default_allow_bots() -> bool {
    true
}

impl ServerConfig {
    #[must_use]
    pub fn default_with_data_dir(data_dir: PathBuf) -> Self {
        Self {
            server_name: "Mumina Private Server".to_string(),
            listen_addr: SocketAddr::from(([0, 0, 0, 0], DEFAULT_PORT)),
            data_dir,
            max_users: 0,
            max_upload_bytes: DEFAULT_MAX_UPLOAD_BYTES,
            max_media_storage_bytes: DEFAULT_MAX_MEDIA_STORAGE_BYTES,
            max_screen_share_bitrate_kbps: None,
            admin_pubkeys: Vec::new(),
            tls_cert_path: None,
            tls_key_path: None,
            allow_bots: true,
            allow_member_invites: false,
            public_host: None,
            games: GamesConfig::default(),
            web: WebConfig::default(),
            memory: MemorySettings::default(),
            backups: BackupSettings::default(),
            updates: UpdatesConfig::default(),
        }
    }

    /// Public base URL of the hosted web client when the `web` feature is built and `[web].enabled`
    /// is true.
    #[must_use]
    pub fn effective_web_url(&self) -> Option<String> {
        if !cfg!(feature = "web") || !self.web.enabled {
            return None;
        }
        if let Some(url) = &self.web.public_url {
            let trimmed = url.trim().trim_end_matches('/');
            if !trimmed.is_empty() {
                return Some(trimmed.to_string());
            }
        }
        let host = self.public_host.as_deref()?.trim();
        if host.is_empty() {
            return None;
        }
        let port = self.web.listen_addr.port();
        let host_fmt = if host.contains(':') && !host.starts_with('[') {
            format!("[{host}]")
        } else {
            host.to_string()
        };
        if port == 443 {
            Some(format!("https://{host_fmt}"))
        } else {
            Some(format!("https://{host_fmt}:{port}"))
        }
    }

    pub fn load(path: &Path) -> Result<Self, ServerError> {
        let raw = fs::read_to_string(path)?;
        let config: Self = toml::from_str(&raw)?;
        config.validate()?;
        Ok(config)
    }

    /// Refuse settings that could only be a mistake.
    pub(crate) fn validate(&self) -> Result<(), ServerError> {
        match self.max_screen_share_bitrate_kbps {
            Some(kbps) if !SHARE_LIMIT_KBPS.contains(&kbps) => {
                Err(ServerError::InvalidConfig(format!(
                    "max_screen_share_bitrate_kbps is {kbps}, but must be from {} to {} (or left \
                     out for no limit)",
                    SHARE_LIMIT_KBPS.start(),
                    SHARE_LIMIT_KBPS.end()
                )))
            }
            _ => Ok(()),
        }
    }

    pub fn save(&self, path: &Path) -> Result<(), ServerError> {
        let rendered = toml::to_string_pretty(self)?;
        fs::write(path, rendered)?;
        Ok(())
    }
}

/// What [`init_data_dir`] set up.
pub struct InitOutcome {
    /// Certificate fingerprint as `sha256:<hex>`.
    pub fingerprint: String,
    /// Creates the first account, an admin. It works once and is stored nowhere else.
    pub admin_invite_token: String,
}

/// How long the first admin has to use the invite made by [`init_data_dir`].
const FIRST_INVITE_LIFETIME: Duration = Duration::from_secs(7 * 24 * 60 * 60);

/// Initialize a server data directory with config, self-signed TLS cert/key, AEAD storage key and
/// a database holding the invite for the first admin.
///
/// # Errors
/// The directory already has a config: replacing the certificate and storage key would lock
/// everybody out and lose the stored messages.
pub fn init_data_dir(data_dir: &Path, sans: Vec<String>) -> Result<InitOutcome, ServerError> {
    let config_path = data_dir.join("mumina-server.toml");
    if config_path.exists() {
        return Err(ServerError::InvalidConfig(format!(
            "{} already exists, so this server is set up. To invite people, use `mumina-server \
             invite create`",
            config_path.display()
        )));
    }
    fs::create_dir_all(data_dir)?;
    fs::create_dir_all(data_dir.join("media"))?;

    let _storage_key = StorageKey::load_or_create(&data_dir.join("storage.key"))?;
    let public_host = sans.iter().find(|name| *name != "localhost").cloned();
    let cert = generate_self_signed_cert(sans)?;

    fs::write(data_dir.join("server.crt.der"), &cert.cert_der)?;
    let key_path = data_dir.join("server.key.der");
    fs::write(&key_path, &cert.key_pkcs8_der)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&key_path, fs::Permissions::from_mode(0o600))?;
    }

    let mut cfg = ServerConfig::default_with_data_dir(data_dir.to_path_buf());
    cfg.public_host = public_host;
    let store = ServerStore::open(data_dir, cfg.max_upload_bytes, cfg.max_media_storage_bytes)?;
    let admin = InviteKind::NewAccount { role: Role::Admin };
    let (_, admin_invite_token) =
        store.create_invite_sync(&admin, None, 1, Some(FIRST_INVITE_LIFETIME))?;
    // Last, so that a failed attempt can be repeated.
    cfg.save(&config_path)?;
    Ok(InitOutcome {
        fingerprint: cert.fingerprint_display,
        admin_invite_token,
    })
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

#[cfg(test)]
mod tests {
    use super::*;

    fn parse_config(rest: &str) -> ServerConfig {
        let base = r#"
            server_name = "Test"
            listen_addr = "127.0.0.1:0"
            data_dir = "/tmp/mumina"
            max_upload_bytes = 1
            max_media_storage_bytes = 1
        "#;
        toml::from_str(&format!("{base}\n{rest}")).expect("parse")
    }

    fn parse(games: &str) -> GamesConfig {
        parse_config(games).games
    }

    #[test]
    fn v8_configs_still_load() {
        let cfg = parse_config("server_password_hash = \"hash\"\nadmin_pubkeys = [\"AB:CD\"]");
        assert_eq!(cfg.admin_pubkeys, ["AB:CD"]);
        assert!(cfg.allow_bots && !cfg.allow_member_invites);
        let saved = toml::to_string_pretty(&cfg).expect("serialize");
        assert!(!saved.contains("password"), "{saved}");
    }

    #[test]
    fn a_screen_share_limit_is_optional_and_checked() {
        assert_eq!(parse_config("").max_screen_share_bitrate_kbps, None);
        assert!(parse_config("").validate().is_ok());
        let limit = |kbps| parse_config(&format!("max_screen_share_bitrate_kbps = {kbps}"));
        assert_eq!(limit(20_000).max_screen_share_bitrate_kbps, Some(20_000));
        assert!(limit(633).validate().is_ok() && limit(20_000).validate().is_ok());
        for wrong in [0, 20, 2_000_000] {
            assert!(limit(wrong).validate().is_err(), "{wrong}");
        }
    }

    #[test]
    fn a_data_dir_is_set_up_only_once() {
        let dir = std::env::temp_dir().join(format!("mumina-init-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        let sans = vec!["localhost".to_string(), "chat.example.org".to_string()];
        let first = init_data_dir(&dir, sans.clone()).expect("init");
        assert!(first.fingerprint.starts_with("sha256:"));
        assert_eq!(first.admin_invite_token.len(), 64);
        let cfg = ServerConfig::load(&dir.join("mumina-server.toml")).expect("config");
        assert_eq!(cfg.public_host.as_deref(), Some("chat.example.org"));
        let cert = fs::read(dir.join("server.crt.der")).expect("cert");
        assert!(init_data_dir(&dir, sans).is_err());
        assert_eq!(fs::read(dir.join("server.crt.der")).expect("cert"), cert);
        for file in ["mumina-server.toml", "mumina.db"] {
            let bytes = fs::read(dir.join(file)).expect(file);
            let token = first.admin_invite_token.as_bytes();
            assert!(!bytes.windows(token.len()).any(|w| w == token), "{file}");
        }
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn games_are_on_unless_switched_off() {
        let all = GamesConfig::default();
        assert!(all.enabled && all.racing && all.draw && all.chickens);
        assert_eq!(parse(""), all, "configs from before the section");
        assert_eq!(parse("[games]"), all);
        assert_eq!(
            parse("[games]\nchickens = false"),
            GamesConfig {
                chickens: false,
                ..all
            }
        );
        assert_eq!(
            parse("[games]\nenabled = false"),
            GamesConfig {
                enabled: false,
                ..all
            }
        );
    }

    #[test]
    fn saved_configs_keep_the_games_section() {
        let mut cfg = ServerConfig::default_with_data_dir("/tmp/mumina".into());
        cfg.games.racing = false;
        let text = toml::to_string_pretty(&cfg).expect("serialize");
        let back: ServerConfig = toml::from_str(&text).expect("parse");
        assert_eq!(back.games, cfg.games);
    }
}
