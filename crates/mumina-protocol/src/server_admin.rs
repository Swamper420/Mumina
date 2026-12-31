//! Running the server from a client (`StreamKind::ServerAdmin`), for SuperUsers only.
//!
//! Each request has its own stream: one [`AdminRequest`], one [`AdminReply`]. A server that does
//! not know a request closes the stream without an answer. Clients look at
//! `ServerCapabilities::server_admin` before they ask at all.

use serde::{Deserialize, Serialize};

/// Most entries in one [`AdminReply::Changes`].
pub const MAX_CHANGES_PAGE: usize = 200;
/// Most files in one [`AdminReply::Unlisted`], and in one [`AdminRequest::DeleteUnlisted`].
pub const MAX_UNLISTED_PAGE: usize = 500;
/// Longest restart countdown, in seconds.
pub const MAX_RESTART_DELAY_SECS: u32 = 3600;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdminRequest {
    /// How the server is doing right now.
    Overview,
    Settings,
    /// `revision` is the one the settings were read at. The server refuses an older one, so that
    /// two people do not undo each other's changes.
    SaveSettings {
        revision: u64,
        settings: Box<ServerSettings>,
    },
    /// Usage of the last `days` days. Days begin at midnight `utc_offset_mins` from UTC.
    Statistics {
        days: u16,
        utc_offset_mins: i32,
    },
    /// Tell everyone, count down, and restart.
    Restart {
        delay_secs: u32,
    },
    CancelRestart,
    Backups,
    CreateBackup,
    DeleteBackup {
        name: String,
    },
    /// Uploads that nothing shows anymore, largest first.
    Unlisted,
    DeleteUnlisted {
        media_ids: Vec<String>,
    },
    /// Who changed what, newest first, older than entry `before`.
    Changes {
        before: Option<i64>,
    },
    CheckForUpdates,
    /// Install the newest release now, whoever is in voice.
    InstallUpdates,
    /// What is in the arcade.
    Arcade,
    /// Add a game, or update it. Its file follows on the stream: this many bytes, as they are.
    InstallGame {
        bytes: u64,
    },
    SwitchGame {
        id: String,
        on: bool,
    },
    /// Delete a game's file. What it saved stays, in case it comes back.
    RemoveGame {
        id: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AdminReply {
    Overview(Box<ServerOverview>),
    Settings(Box<SettingsReply>),
    Statistics(Statistics),
    Backups(Vec<BackupInfo>),
    Unlisted(UnlistedFiles),
    Changes(Vec<ChangeEntry>),
    Arcade(Vec<ArcadeGame>),
    Done { message: String },
    Failed { message: String },
}

/// What a SuperUser can change. The address, the data folder and the certificates are left out on
/// purpose: a mistake there locks everybody out ([`FixedSettings`] shows them).
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerSettings {
    pub server_name: String,
    /// `0` = unlimited.
    pub max_users: u16,
    pub max_upload_bytes: u64,
    pub max_media_storage_bytes: u64,
    pub max_screen_share_bitrate_kbps: Option<u32>,
    pub allow_bots: bool,
    pub allow_member_invites: bool,
    pub public_host: Option<String>,
    /// Players can open the arcade. The name on the wire is from before there was one.
    #[serde(rename = "games")]
    pub arcade: bool,
    /// Changes with the next restart, like the web address.
    pub web_enabled: bool,
    pub web_public_url: Option<String>,
    pub memory: MemorySettings,
    pub backups: BackupSettings,
    pub update_mode: UpdateMode,
}

/// How much RAM the server's caches may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct MemorySettings {
    pub total_mb: u32,
    /// Limits of single caches. The caches without one share what is left of the total.
    pub messages_mb: Option<u32>,
    pub files_mb: Option<u32>,
    pub thumbnails_mb: Option<u32>,
    pub database_mb: Option<u32>,
}

impl MemorySettings {
    pub const MIN_TOTAL_MB: u32 = 16;
    pub const DEFAULT_TOTAL_MB: u32 = 128;

    /// The limit of each cache in MiB, in the order of [`CacheKind::ALL`].
    #[must_use]
    pub fn limits_mb(&self) -> [u32; 4] {
        // Files gain the most from room, so they get half of it.
        const SHARES: [u32; 4] = [15, 50, 10, 25];
        let own = [
            self.messages_mb,
            self.files_mb,
            self.thumbnails_mb,
            self.database_mb,
        ];
        let taken = own
            .iter()
            .flatten()
            .fold(0u32, |sum, mb| sum.saturating_add(*mb));
        let left = u64::from(self.total_mb.saturating_sub(taken));
        let open: u32 = (0..4)
            .filter(|i| own[*i].is_none())
            .map(|i| SHARES[i])
            .sum();
        std::array::from_fn(|i| {
            own[i].unwrap_or_else(|| {
                u32::try_from(left * u64::from(SHARES[i]) / u64::from(open.max(1)))
                    .unwrap_or(u32::MAX)
            })
        })
    }
}

impl Default for MemorySettings {
    fn default() -> Self {
        Self {
            total_mb: Self::DEFAULT_TOTAL_MB,
            messages_mb: None,
            files_mb: None,
            thumbnails_mb: None,
            database_mb: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct BackupSettings {
    /// Days between automatic backups. `0` = none.
    pub every_days: u16,
    /// How many automatic backups to keep. Those made by hand stay until they are deleted.
    pub keep: u16,
    pub before_updates: bool,
}

impl Default for BackupSettings {
    fn default() -> Self {
        Self {
            every_days: 1,
            keep: 5,
            before_updates: true,
        }
    }
}

/// When new releases are installed.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UpdateMode {
    /// As soon as nobody is in a voice channel.
    #[default]
    WhenIdle,
    /// Only when a SuperUser asks for it.
    Manual,
}

/// A file in the server's arcade folder.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ArcadeGame {
    pub file: String,
    /// The rest is empty when the file could not be read.
    pub id: String,
    pub name: String,
    pub version: String,
    pub author: String,
    /// Offered to players.
    pub on: bool,
    /// People who play right now.
    pub players: u32,
    pub saved_bytes: u64,
    /// Why it can't be played.
    pub problem: Option<String>,
}

/// Settings that are only changed on the server itself.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct FixedSettings {
    pub config_path: Option<String>,
    pub data_dir: String,
    pub listen_addr: String,
    pub web_listen_addr: String,
    /// The server was built with the web client.
    pub web_built: bool,
    pub arcade_built: bool,
    pub own_certificate: bool,
    pub fingerprint: String,
    /// Why settings cannot be saved, if they cannot.
    pub read_only: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct SettingsReply {
    pub revision: u64,
    pub settings: ServerSettings,
    pub fixed: FixedSettings,
    /// Something saved here only counts after a restart.
    pub restart_needed: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerOverview {
    pub version: String,
    pub uptime_secs: u64,
    /// Connected people, without bots. Somebody on two devices counts once.
    pub people_online: u32,
    pub people_in_voice: u32,
    pub bots_online: u32,
    pub accounts: u32,
    /// Tenths of a percent of the whole machine.
    pub cpu_permille: u32,
    pub cpu_cores: u32,
    pub memory_used: u64,
    pub system_memory_total: u64,
    pub system_memory_available: u64,
    pub disk_free: u64,
    pub disk_total: u64,
    pub bytes_in_per_sec: u64,
    pub bytes_out_per_sec: u64,
    pub database_bytes: u64,
    pub media_bytes: u64,
    pub media_limit_bytes: u64,
    pub caches: Vec<CacheStats>,
    /// The most serious first.
    pub problems: Vec<Problem>,
    /// Seconds until a restart somebody asked for.
    pub restart_in_secs: Option<u32>,
    pub restart_needed: bool,
    pub update: UpdateStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum CacheKind {
    /// Decrypted messages, for the search and the chat.
    Messages,
    /// Decrypted pieces of downloads.
    Files,
    Thumbnails,
    Database,
}

impl CacheKind {
    pub const ALL: [Self; 4] = [
        Self::Messages,
        Self::Files,
        Self::Thumbnails,
        Self::Database,
    ];
}

/// `hits` and `misses` count since the server started.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CacheStats {
    pub kind: CacheKind,
    pub used_bytes: u64,
    pub limit_bytes: u64,
    pub hits: u64,
    pub misses: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Severity {
    Error,
    Warning,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Problem {
    pub severity: Severity,
    pub text: String,
    /// When it last happened. `None` for something that is so right now.
    pub at_ms: Option<u64>,
    pub count: u32,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct UpdateStatus {
    /// `mumina-update` runs on this machine.
    pub updater_found: bool,
    pub last_check_ms: Option<u64>,
    pub latest: Option<String>,
    pub server_version: Option<String>,
    /// The bots of this machine, if they are installed from a release.
    pub bot_version: Option<String>,
    pub update_available: bool,
    /// `latest` did not start before and was rolled back, so it is not tried again by itself.
    pub rolled_back: bool,
    /// Asked for and not finished yet.
    pub in_progress: bool,
    pub last_error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Statistics {
    /// One entry per day, oldest first, without gaps.
    pub days: Vec<DayUsage>,
    /// Largest first.
    pub storage_by_person: Vec<StorageShare>,
    pub storage_by_type: Vec<StorageShare>,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DayUsage {
    pub start_ms: u64,
    pub bytes_in: u64,
    pub bytes_out: u64,
    pub messages: u32,
    /// The time of everyone together.
    pub voice_minutes: u32,
    pub peak_people: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StorageShare {
    pub name: String,
    pub bytes: u64,
    pub files: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BackupInfo {
    pub name: String,
    pub created_at_ms: u64,
    pub bytes: u64,
    pub automatic: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnlistedFiles {
    /// At most [`MAX_UNLISTED_PAGE`].
    pub files: Vec<UnlistedFile>,
    pub total_files: u32,
    /// What deleting all of them would free.
    pub freeable_bytes: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnlistedFile {
    pub media_id: String,
    pub filename: String,
    pub byte_len: u64,
    pub uploader: String,
    pub created_at_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChangeEntry {
    pub id: i64,
    pub at_ms: u64,
    /// Display name at the time, or what did it by itself.
    pub who: String,
    pub what: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn caches_share_what_is_left_of_the_total() {
        let mut memory = MemorySettings {
            total_mb: 1000,
            ..MemorySettings::default()
        };
        assert_eq!(memory.limits_mb(), [150, 500, 100, 250]);
        memory.files_mb = Some(800);
        assert_eq!(memory.limits_mb(), [60, 800, 40, 100]);
        memory.database_mb = Some(900);
        assert_eq!(memory.limits_mb(), [0, 800, 0, 900], "nothing is left");
    }

    #[test]
    fn settings_from_an_older_server_still_decode() {
        #[derive(Serialize)]
        struct Old {
            server_name: &'static str,
        }
        let mut bytes = Vec::new();
        ciborium::into_writer(&Old { server_name: "A" }, &mut bytes).unwrap();
        let new: ServerSettings = ciborium::from_reader(bytes.as_slice()).unwrap();
        assert_eq!(new.server_name, "A");
        assert_eq!(new.memory, MemorySettings::default());
    }
}
