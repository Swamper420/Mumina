//! Bot connection settings, server address parsing and the TOFU known-servers file.

use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

use mumina_client_core::{InviteSecret, InviteUri, parse_invite_uri, split_address};
use mumina_crypto::{format_cert_fingerprint, parse_cert_fingerprint};

use crate::BotError;

/// Audio encoding profile used when the bot transmits into a voice channel.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BotAudioMode {
    /// 48 kHz mono VoIP Opus (16–128 kbps). Best for speech and soundboard bots.
    #[default]
    VoiceMono,
    /// 48 kHz stereo Music Opus (`Application::Audio`, `Signal::Music`, 32–256 kbps).
    /// Best for music playback; upgraded clients hear full stereo while older mono clients
    /// cleanly downmix to mono.
    MusicStereo,
}

/// Environment variable with the bot's invite link, so it stays out of the process list.
pub const INVITE_ENV: &str = "MUMINA_BOT_INVITE";

/// How to reach a server and sign in to it.
#[derive(Clone)]
pub struct BotConfig {
    /// `host[:port]` or a `mumina://host[:port]#sha256:...` link. May be empty when `invite_uri`
    /// is set.
    pub server: String,
    /// Bot invite link from an admin. It is used once, when the server does not know the bot's
    /// identity yet; later starts sign in with the identity alone.
    pub invite_uri: Option<String>,
    /// Shown to everyone. The bot's username is derived from it when its account is created.
    pub nickname: String,
    /// Holds `identity.key` (the bot's stable Ed25519 identity) and `known_servers.txt`.
    pub data_dir: PathBuf,
    /// Expected server certificate fingerprint (overrides the invite URI and known servers).
    pub fingerprint: Option<String>,
    /// Pin an unknown server's certificate on first connect (SSH-style), instead of refusing.
    pub trust_on_first_use: bool,
    /// Decode incoming voice into [`crate::BotEvent::Voice`] events. Turn off for bots that never
    /// listen, to save CPU.
    pub receive_voice: bool,
    /// Opus encoding mode (mono voice or stereo music).
    pub audio_mode: BotAudioMode,
    /// Opus bitrate of what the bot speaks (16–128 kbps in mono voice mode, 32–256 kbps in stereo
    /// music mode).
    pub voice_bitrate_kbps: u16,
}

impl BotConfig {
    #[must_use]
    pub fn new(server: impl Into<String>, nickname: impl Into<String>, data_dir: PathBuf) -> Self {
        Self {
            server: server.into(),
            invite_uri: None,
            nickname: nickname.into(),
            data_dir,
            fingerprint: None,
            trust_on_first_use: false,
            receive_voice: true,
            audio_mode: BotAudioMode::VoiceMono,
            voice_bitrate_kbps: 96,
        }
    }

    /// Convenience constructor for a stereo music bot (48 kHz stereo Opus at 192 kbps, deaf to
    /// incoming voice to save CPU).
    #[must_use]
    pub fn new_music(
        server: impl Into<String>,
        nickname: impl Into<String>,
        data_dir: PathBuf,
    ) -> Self {
        Self {
            receive_voice: false,
            audio_mode: BotAudioMode::MusicStereo,
            voice_bitrate_kbps: 192,
            ..Self::new(server, nickname, data_dir)
        }
    }

    #[must_use]
    pub fn identity_path(&self) -> PathBuf {
        self.data_dir.join("identity.key")
    }

    #[must_use]
    pub fn known_servers_path(&self) -> PathBuf {
        self.data_dir.join("known_servers.txt")
    }

    /// Where to connect, and the invite token if the configuration has one.
    pub(crate) fn resolve(&self) -> Result<(ServerTarget, Option<String>), BotError> {
        let invite = self.invite_uri.as_deref().map(parse_link).transpose()?;
        let server = match self.server.trim() {
            "" => None,
            server => Some(parse_link(server)?),
        };
        let mut target = match (&server, &invite) {
            (Some(link), _) | (None, Some(link)) => ServerTarget::from_link(link)?,
            (None, None) => {
                return Err(BotError::Config(
                    "no server address: pass --server or --invite".into(),
                ));
            }
        };
        if let (None, Some(invite)) = (target.fingerprint, &invite) {
            target.fingerprint = ServerTarget::from_link(invite)?.fingerprint;
        }
        let token = match invite.or(server).and_then(|link| link.secret) {
            Some(InviteSecret::Invite(token)) => Some(token),
            Some(InviteSecret::Pair(_)) => {
                return Err(BotError::Config(
                    "a bot signs in with an invite link, not with a pairing link".into(),
                ));
            }
            None if self.invite_uri.is_some() => {
                return Err(BotError::Config(
                    "the invite link has no invite in it".into(),
                ));
            }
            None => None,
        };
        Ok((target, token))
    }
}

/// Leaves out the addresses, because they may carry an invite.
impl std::fmt::Debug for BotConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("BotConfig")
            .field("nickname", &self.nickname)
            .field("data_dir", &self.data_dir)
            .finish_non_exhaustive()
    }
}

/// The invite link given on the command line, or else in [`INVITE_ENV`].
#[must_use]
pub fn invite_or_env(flag: Option<&str>) -> Option<String> {
    flag.map(str::to_string)
        .or_else(|| std::env::var(INVITE_ENV).ok())
        .filter(|link| !link.trim().is_empty())
}

/// Parse `host`, `host:port`, `[v6]:port` or a full `mumina://` link.
fn parse_link(server: &str) -> Result<InviteUri, BotError> {
    let trimmed = server.trim();
    let parsed = if trimmed.starts_with("mumina://") {
        parse_invite_uri(trimmed)
    } else {
        parse_invite_uri(&format!("mumina://{trimmed}"))
    };
    parsed.map_err(|e| BotError::Config(e.to_string()))
}

/// Parsed server address.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ServerTarget {
    pub host: String,
    pub port: u16,
    pub fingerprint: Option<[u8; 32]>,
}

impl ServerTarget {
    /// Parse `host`, `host:port`, `[v6]:port` or a full `mumina://` link.
    pub fn parse(server: &str) -> Result<Self, BotError> {
        Self::from_link(&parse_link(server)?)
    }

    fn from_link(link: &InviteUri) -> Result<Self, BotError> {
        let (host, port) =
            split_address(&link.address).map_err(|e| BotError::Config(e.to_string()))?;
        let fingerprint = link
            .fingerprint
            .as_deref()
            .map(parse_cert_fingerprint)
            .transpose()?;
        Ok(Self {
            host,
            port,
            fingerprint,
        })
    }

    /// `host:port` key used in `known_servers.txt`.
    #[must_use]
    pub fn key(&self) -> String {
        format!("{}:{}", self.host, self.port)
    }
}

/// `known_servers.txt`: one `host:port sha256:...` pin per line (TOFU, like SSH known_hosts).
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct KnownServers {
    pins: BTreeMap<String, [u8; 32]>,
}

impl KnownServers {
    /// Load the file; a missing file is an empty list.
    pub fn load(path: &Path) -> Result<Self, BotError> {
        let raw = match fs::read_to_string(path) {
            Ok(raw) => raw,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(err) => return Err(err.into()),
        };
        let mut pins = BTreeMap::new();
        for line in raw.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            let Some((key, fp)) = line.split_once(char::is_whitespace) else {
                return Err(BotError::Config(format!(
                    "malformed line in {}: {line}",
                    path.display()
                )));
            };
            pins.insert(key.to_string(), parse_cert_fingerprint(fp.trim())?);
        }
        Ok(Self { pins })
    }

    pub fn save(&self, path: &Path) -> Result<(), BotError> {
        let mut out =
            String::from("# Mumina bot pinned server certificates (host:port fingerprint)\n");
        for (key, fp) in &self.pins {
            out.push_str(&format!("{key} {}\n", format_cert_fingerprint(fp)));
        }
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(path, out)?;
        Ok(())
    }

    #[must_use]
    pub fn get(&self, key: &str) -> Option<[u8; 32]> {
        self.pins.get(key).copied()
    }

    pub fn insert(&mut self, key: String, fingerprint: [u8; 32]) {
        self.pins.insert(key, fingerprint);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_plain_hosts_and_invites() {
        let t = ServerTarget::parse("example.org").expect("host");
        assert_eq!(
            (t.host.as_str(), t.port, t.fingerprint),
            ("example.org", 7474, None)
        );
        let t = ServerTarget::parse("10.0.0.2:9000").expect("host:port");
        assert_eq!((t.host.as_str(), t.port), ("10.0.0.2", 9000));
        let fp = format_cert_fingerprint(&[7u8; 32]);
        let t = ServerTarget::parse(&format!("mumina://[::1]:7475#{fp}")).expect("invite");
        assert_eq!((t.host.as_str(), t.port), ("::1", 7475));
        assert_eq!(t.fingerprint, Some([7u8; 32]));
        assert_eq!(t.key(), "::1:7475");
        assert!(ServerTarget::parse("host:notaport").is_err());
    }

    #[test]
    fn an_invite_link_is_enough_to_find_the_server() {
        let fp = format_cert_fingerprint(&[7u8; 32]);
        let config = |server: &str, invite: Option<String>| BotConfig {
            invite_uri: invite,
            ..BotConfig::new(server, "Bot", PathBuf::new())
        };
        let link = format!("mumina://example.org?invite=abc123#{fp}");

        let (target, token) = config("", Some(link.clone())).resolve().expect("invite");
        assert_eq!((target.host.as_str(), target.port), ("example.org", 7474));
        assert_eq!(target.fingerprint, Some([7u8; 32]));
        assert_eq!(token.as_deref(), Some("abc123"));

        // An explicit address wins, but the server is still the one the invite pins.
        let (target, token) = config("10.0.0.2", Some(link.clone()))
            .resolve()
            .expect("both");
        assert_eq!(target.host, "10.0.0.2");
        assert_eq!(target.fingerprint, Some([7u8; 32]));
        assert!(token.is_some());

        let (_, token) = config(&link, None).resolve().expect("invite as server");
        assert!(token.is_some());
        let (_, token) = config("example.org", None).resolve().expect("no invite");
        assert_eq!(token, None);

        assert!(config("", None).resolve().is_err());
        let no_invite = Some("mumina://example.org".to_string());
        assert!(config("", no_invite).resolve().is_err());
        let pairing = Some("mumina://example.org?pair=K7M9P4X2".to_string());
        assert!(config("", pairing).resolve().is_err());

        let shown = format!("{:?}", config(&link, Some(link.clone())));
        assert!(!shown.contains("abc123"), "{shown}");
    }

    #[test]
    fn known_servers_round_trip() {
        let dir = std::env::temp_dir().join(format!("mumina-bot-known-{}", std::process::id()));
        let path = dir.join("known_servers.txt");
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(
            KnownServers::load(&path).expect("missing ok"),
            KnownServers::default()
        );
        let mut known = KnownServers::default();
        known.insert("a:1".into(), [1u8; 32]);
        known.insert("b:2".into(), [2u8; 32]);
        known.save(&path).expect("save");
        let loaded = KnownServers::load(&path).expect("load");
        assert_eq!(loaded, known);
        assert_eq!(loaded.get("b:2"), Some([2u8; 32]));
        let _ = fs::remove_dir_all(&dir);
    }
}
