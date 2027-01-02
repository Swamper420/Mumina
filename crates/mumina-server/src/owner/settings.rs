//! The settings of the running server, and changing them from a client.
//!
//! `mumina-server.toml` stays the place where settings live. A change rewrites only the lines it
//! is about, so comments and hand-made edits survive.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use mumina_protocol::{FixedSettings, MemorySettings, ServerSettings, SettingsReply, UpdateMode};
use toml_edit::{DocumentMut, Item, Table, Value, value};

use crate::config::{ServerConfig, ServerError};

const MIB: u64 = 1024 * 1024;
const MAX_NAME_CHARS: usize = 64;
const MAX_HOST_CHARS: usize = 253;

/// The configuration as it is now. Read it anew whenever it is needed.
pub(crate) struct LiveConfig {
    current: RwLock<Arc<ServerConfig>>,
    /// What the server started with, which is what the web client still uses.
    started_with: ServerConfig,
    path: Option<PathBuf>,
    /// Counts changes. Held while saving, so that changes happen one after another.
    revision: Mutex<u64>,
}

impl LiveConfig {
    pub(crate) fn new(config: ServerConfig, path: Option<PathBuf>) -> Self {
        Self {
            started_with: config.clone(),
            current: RwLock::new(Arc::new(config)),
            path,
            revision: Mutex::new(1),
        }
    }

    pub(crate) fn get(&self) -> Arc<ServerConfig> {
        Arc::clone(&self.current.read().unwrap_or_else(PoisonError::into_inner))
    }

    pub(crate) fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Something was saved that only counts after a restart.
    pub(crate) fn restart_needed(&self) -> bool {
        let now = self.get();
        now.web != self.started_with.web
    }

    pub(crate) fn reply(&self, fingerprint: String) -> SettingsReply {
        let config = self.get();
        SettingsReply {
            revision: *self.revision.lock().unwrap_or_else(PoisonError::into_inner),
            settings: from_config(&config),
            restart_needed: self.restart_needed(),
            fixed: FixedSettings {
                config_path: self.path.as_ref().map(|p| p.display().to_string()),
                data_dir: config.data_dir.display().to_string(),
                listen_addr: config.listen_addr.to_string(),
                web_listen_addr: config.web.listen_addr.to_string(),
                web_built: cfg!(feature = "web"),
                arcade_built: cfg!(feature = "arcade"),
                own_certificate: config.tls_cert_path.is_some(),
                fingerprint,
                read_only: self.read_only(),
            },
        }
    }

    fn read_only(&self) -> Option<String> {
        let Some(path) = &self.path else {
            return Some("The server runs without a configuration file.".into());
        };
        let writable = fs::OpenOptions::new().append(true).open(path);
        writable.err().map(|e| {
            format!(
                "The server may not write to {}: {e}. It has to belong to the user the server \
                 runs as.",
                path.display()
            )
        })
    }

    /// Check and save `wanted`. Returns what it was before and is now. Blocking.
    pub(crate) fn save(
        &self,
        revision: u64,
        wanted: &ServerSettings,
    ) -> Result<(ServerSettings, Arc<ServerConfig>), ServerError> {
        let refuse = |message: String| Err(ServerError::Store(message));
        let mut current = self.revision.lock().unwrap_or_else(PoisonError::into_inner);
        if *current != revision {
            return refuse(
                "Somebody else changed the settings meanwhile. Look at them again.".into(),
            );
        }
        if let Some(reason) = self.read_only() {
            return refuse(reason);
        }
        let path = self.path.as_ref().expect("checked by read_only");
        let old = self.get();
        let before = from_config(&old);
        let wanted = tidy(wanted);
        check(&wanted)?;
        let new = with_settings(&old, &wanted);
        new.validate()?;

        let text = fs::read_to_string(path)?;
        let edited = edit_toml(&text, &before, &wanted)?;
        // What the next start will read. A mistake here would keep the server from starting.
        let reread: ServerConfig = toml::from_str(&edited)?;
        reread.validate()?;
        replace_file(path, &text, &edited)?;

        let new = Arc::new(new);
        *self.current.write().unwrap_or_else(PoisonError::into_inner) = Arc::clone(&new);
        *current += 1;
        Ok((before, new))
    }
}

/// Write `new` in one step, and keep `old` next to it as `<name>.bak`.
fn replace_file(path: &Path, old: &str, new: &str) -> Result<(), ServerError> {
    use std::io::Write;
    // Through a symlink, the file it points to is the one to replace.
    let path = fs::canonicalize(path)?;
    let permissions = fs::metadata(&path)?.permissions();
    let beside = |suffix: &str| {
        let mut name = path.clone().into_os_string();
        name.push(suffix);
        PathBuf::from(name)
    };
    let open_with_mode = |dest: &Path| -> std::io::Result<fs::File> {
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create(true).truncate(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            opts.mode(permissions.mode() & 0o777);
        }
        opts.open(dest)
    };
    let bak = beside(".bak");
    open_with_mode(&bak)?.write_all(old.as_bytes())?;
    let staged = beside(".new");
    let mut staged_file = open_with_mode(&staged)?;
    staged_file.write_all(new.as_bytes())?;
    staged_file.sync_all()?;
    drop(staged_file);
    fs::set_permissions(&staged, permissions)?;
    fs::rename(&staged, &path)?;
    Ok(())
}

fn from_config(c: &ServerConfig) -> ServerSettings {
    ServerSettings {
        server_name: c.server_name.clone(),
        max_users: c.max_users,
        max_upload_bytes: c.max_upload_bytes,
        max_media_storage_bytes: c.max_media_storage_bytes,
        max_screen_share_bitrate_kbps: c.max_screen_share_bitrate_kbps,
        allow_bots: c.allow_bots,
        allow_member_invites: c.allow_member_invites,
        public_host: c.public_host.clone(),
        arcade: c.arcade_enabled(),
        web_enabled: c.web.enabled,
        web_public_url: c.web.public_url.clone(),
        memory: c.memory,
        backups: c.backups,
        update_mode: c.updates.mode,
    }
}

fn with_settings(old: &ServerConfig, s: &ServerSettings) -> ServerConfig {
    let mut c = old.clone();
    c.server_name.clone_from(&s.server_name);
    c.max_users = s.max_users;
    c.max_upload_bytes = s.max_upload_bytes;
    c.max_media_storage_bytes = s.max_media_storage_bytes;
    c.max_screen_share_bitrate_kbps = s.max_screen_share_bitrate_kbps;
    c.allow_bots = s.allow_bots;
    c.allow_member_invites = s.allow_member_invites;
    c.public_host.clone_from(&s.public_host);
    if s.arcade != old.arcade_enabled() {
        c.arcade.enabled = s.arcade;
        c.old_games.enabled = true;
    }
    c.web.enabled = s.web_enabled;
    c.web.public_url.clone_from(&s.web_public_url);
    c.memory = s.memory;
    c.backups = s.backups;
    c.updates.mode = s.update_mode;
    c
}

fn tidy(s: &ServerSettings) -> ServerSettings {
    let trimmed = |text: &Option<String>| {
        let text = text.as_deref().unwrap_or_default().trim();
        (!text.is_empty()).then(|| text.to_string())
    };
    ServerSettings {
        server_name: s.server_name.trim().to_string(),
        public_host: trimmed(&s.public_host),
        web_public_url: trimmed(&s.web_public_url),
        ..s.clone()
    }
}

fn check(s: &ServerSettings) -> Result<(), ServerError> {
    let refuse = |message: &str| Err(ServerError::Store(message.to_string()));
    let length = s.server_name.chars().count();
    if length == 0 || length > MAX_NAME_CHARS || s.server_name.chars().any(char::is_control) {
        return refuse("The server needs a name of 1 to 64 characters.");
    }
    if s.max_upload_bytes < MIB {
        return refuse("The upload limit has to be at least 1 MB.");
    }
    if s.max_media_storage_bytes < s.max_upload_bytes {
        return refuse("The storage limit has to be at least as large as the upload limit.");
    }
    // TOML numbers are signed.
    if i64::try_from(s.max_media_storage_bytes).is_err() {
        return refuse("The storage limit is too large.");
    }
    let odd = |text: &str| text.chars().any(|c| c.is_whitespace() || c.is_control());
    if s.public_host
        .as_deref()
        .is_some_and(|h| odd(h) || h.contains('/') || h.len() > MAX_HOST_CHARS)
    {
        return refuse(
            "The public address is only a name or an IP address, like chat.example.org.",
        );
    }
    if s.web_public_url
        .as_deref()
        .is_some_and(|u| odd(u) || !(u.starts_with("https://") || u.starts_with("http://")))
    {
        return refuse("The web address has to begin with https:// or http://.");
    }
    check_memory(&s.memory)?;
    if s.backups.keep == 0 || s.backups.keep > 365 || s.backups.every_days > 365 {
        return refuse("Keep 1 to 365 backups, made at most 365 days apart.");
    }
    Ok(())
}

fn check_memory(memory: &MemorySettings) -> Result<(), ServerError> {
    let total = u64::from(memory.total_mb);
    if total < u64::from(MemorySettings::MIN_TOTAL_MB) {
        return Err(ServerError::Store("The caches need at least 16 MB.".into()));
    }
    let sum: u64 = memory.limits_mb().iter().map(|mb| u64::from(*mb)).sum();
    if sum > total {
        return Err(ServerError::Store(
            "The single caches are larger than the whole budget.".into(),
        ));
    }
    let machine = super::system::memory().0 / MIB;
    if machine > 0 && total > machine * 3 / 4 {
        return Err(ServerError::Store(format!(
            "The caches can take at most {} MB, three quarters of this machine's memory.",
            machine * 3 / 4
        )));
    }
    Ok(())
}

/// `text` with the settings that differ between `old` and `new` changed.
fn edit_toml(
    text: &str,
    old: &ServerSettings,
    new: &ServerSettings,
) -> Result<String, ServerError> {
    let mut doc: DocumentMut = text
        .parse()
        .map_err(|e| ServerError::Store(format!("The configuration file cannot be read: {e}")))?;
    let mut set = |table: &str, key: &str, item: Option<Value>| set_key(&mut doc, table, key, item);
    // Checked above: none is larger than an i64.
    let int = |n: u64| Some(Value::from(i64::try_from(n).unwrap_or(i64::MAX)));
    let text = |s: &Option<String>| s.as_deref().map(Value::from);

    macro_rules! changed {
        ($($field:ident).+, $table:expr, $key:expr, $value:expr) => {
            if old.$($field).+ != new.$($field).+ {
                set($table, $key, $value)?;
            }
        };
    }
    changed!(
        server_name,
        "",
        "server_name",
        Some(new.server_name.as_str().into())
    );
    changed!(max_users, "", "max_users", int(new.max_users.into()));
    changed!(
        max_upload_bytes,
        "",
        "max_upload_bytes",
        int(new.max_upload_bytes)
    );
    changed!(
        max_media_storage_bytes,
        "",
        "max_media_storage_bytes",
        int(new.max_media_storage_bytes)
    );
    changed!(
        max_screen_share_bitrate_kbps,
        "",
        "max_screen_share_bitrate_kbps",
        new.max_screen_share_bitrate_kbps
            .and_then(|k| int(k.into()))
    );
    changed!(allow_bots, "", "allow_bots", Some(new.allow_bots.into()));
    changed!(
        allow_member_invites,
        "",
        "allow_member_invites",
        Some(new.allow_member_invites.into())
    );
    changed!(public_host, "", "public_host", text(&new.public_host));
    changed!(arcade, "arcade", "enabled", Some(new.arcade.into()));
    changed!(web_enabled, "web", "enabled", Some(new.web_enabled.into()));
    changed!(
        web_public_url,
        "web",
        "public_url",
        text(&new.web_public_url)
    );
    changed!(
        memory.total_mb,
        "memory",
        "total_mb",
        int(new.memory.total_mb.into())
    );
    let mb = |limit: Option<u32>| limit.and_then(|n| int(n.into()));
    changed!(
        memory.messages_mb,
        "memory",
        "messages_mb",
        mb(new.memory.messages_mb)
    );
    changed!(
        memory.files_mb,
        "memory",
        "files_mb",
        mb(new.memory.files_mb)
    );
    changed!(
        memory.thumbnails_mb,
        "memory",
        "thumbnails_mb",
        mb(new.memory.thumbnails_mb)
    );
    changed!(
        memory.database_mb,
        "memory",
        "database_mb",
        mb(new.memory.database_mb)
    );
    changed!(
        backups.every_days,
        "backups",
        "every_days",
        int(new.backups.every_days.into())
    );
    changed!(
        backups.keep,
        "backups",
        "keep",
        int(new.backups.keep.into())
    );
    changed!(
        backups.before_updates,
        "backups",
        "before_updates",
        Some(new.backups.before_updates.into())
    );
    let mode = match new.update_mode {
        UpdateMode::WhenIdle => "when_idle",
        UpdateMode::Manual => "manual",
    };
    changed!(update_mode, "updates", "mode", Some(mode.into()));
    if old.arcade != new.arcade {
        // Its old name, which would still count.
        doc.remove("games");
    }
    Ok(doc.to_string())
}

/// Set or (with `None`) remove one key of `table` (`""`: the top level).
fn set_key(
    doc: &mut DocumentMut,
    table: &str,
    key: &str,
    new: Option<Value>,
) -> Result<(), ServerError> {
    let table = if table.is_empty() {
        doc.as_table_mut()
    } else {
        doc.entry(table)
            .or_insert_with(|| Item::Table(Table::new()))
            .as_table_mut()
            .ok_or_else(|| {
                ServerError::Store(format!(
                    "[{table}] in the configuration file is not written as a section."
                ))
            })?
    };
    let Some(mut new) = new else {
        table.remove(key);
        return Ok(());
    };
    match table.get_mut(key).and_then(Item::as_value_mut) {
        Some(old) => {
            // Keeps a comment behind the value.
            *new.decor_mut() = old.decor().clone();
            *old = new;
        }
        None => {
            table.insert(key, value(new));
        }
    }
    Ok(())
}

/// What changed, for the change log. No values that say where people reach the server.
pub(crate) fn describe_changes(old: &ServerSettings, new: &ServerSettings) -> Vec<String> {
    let mut out = Vec::new();
    let on = |on: bool| if on { "on" } else { "off" };
    let limit = |mb: Option<u32>| mb.map_or("automatic".to_string(), |mb| format!("{mb} MB"));
    let size = |bytes: u64| match bytes / MIB {
        mb if mb >= 1024 && mb % 1024 == 0 => format!("{} GB", mb / 1024),
        mb => format!("{mb} MB"),
    };
    let mut note = |changed: bool, text: String| {
        if changed {
            out.push(text);
        }
    };
    note(
        old.server_name != new.server_name,
        format!("Server name: {}", new.server_name),
    );
    note(
        old.max_users != new.max_users,
        match new.max_users {
            0 => "User limit: none".into(),
            n => format!("User limit: {n}"),
        },
    );
    note(
        old.max_upload_bytes != new.max_upload_bytes,
        format!("Upload limit: {}", size(new.max_upload_bytes)),
    );
    note(
        old.max_media_storage_bytes != new.max_media_storage_bytes,
        format!("Storage limit: {}", size(new.max_media_storage_bytes)),
    );
    note(
        old.max_screen_share_bitrate_kbps != new.max_screen_share_bitrate_kbps,
        new.max_screen_share_bitrate_kbps.map_or_else(
            || "Screen share limit: none".into(),
            |kbps| format!("Screen share limit: {kbps} kbit/s"),
        ),
    );
    note(
        old.public_host != new.public_host,
        "Public address changed".into(),
    );
    note(
        old.web_public_url != new.web_public_url,
        "Web address changed".into(),
    );
    for (name, was, is) in [
        ("Bots", old.allow_bots, new.allow_bots),
        (
            "Invites by members",
            old.allow_member_invites,
            new.allow_member_invites,
        ),
        ("Arcade", old.arcade, new.arcade),
        ("Web client", old.web_enabled, new.web_enabled),
        (
            "Backup before updates",
            old.backups.before_updates,
            new.backups.before_updates,
        ),
    ] {
        note(was != is, format!("{name}: {}", on(is)));
    }
    note(
        old.memory.total_mb != new.memory.total_mb,
        format!("Memory budget: {} MB", new.memory.total_mb),
    );
    for (name, was, is) in [
        ("Message", old.memory.messages_mb, new.memory.messages_mb),
        ("File", old.memory.files_mb, new.memory.files_mb),
        (
            "Thumbnail",
            old.memory.thumbnails_mb,
            new.memory.thumbnails_mb,
        ),
        ("Database", old.memory.database_mb, new.memory.database_mb),
    ] {
        note(was != is, format!("{name} cache: {}", limit(is)));
    }
    note(
        old.backups.every_days != new.backups.every_days,
        match new.backups.every_days {
            0 => "Automatic backups: off".into(),
            1 => "Automatic backups: every day".into(),
            n => format!("Automatic backups: every {n} days"),
        },
    );
    note(
        old.backups.keep != new.backups.keep,
        format!("Automatic backups to keep: {}", new.backups.keep),
    );
    note(
        old.update_mode != new.update_mode,
        match new.update_mode {
            UpdateMode::WhenIdle => "Updates: when nobody is in voice".into(),
            UpdateMode::Manual => "Updates: only by hand".into(),
        },
    );
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn live(tag: &str) -> (PathBuf, LiveConfig) {
        let dir = std::env::temp_dir().join(format!("mumina-live-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join("mumina-server.toml");
        let text = include_str!("../../../../deploy/mumina-server.toml.example");
        fs::write(&path, text).unwrap();
        let config = ServerConfig::load(&path).unwrap();
        (dir, LiveConfig::new(config, Some(path)))
    }

    #[test]
    fn saving_changes_only_its_own_lines() {
        let (dir, live) = live("lines");
        let path = live.path().unwrap().to_path_buf();
        let before = fs::read_to_string(&path).unwrap();
        let read = live.reply(String::new());
        let mut wanted = read.settings.clone();
        wanted.server_name = "  Pöllö \"HQ\" ".into();
        wanted.max_screen_share_bitrate_kbps = Some(20_000);
        wanted.arcade = false;
        wanted.web_enabled = true;
        wanted.memory.files_mb = Some(64);
        wanted.update_mode = UpdateMode::Manual;
        live.save(read.revision, &wanted).expect("save");

        let after = fs::read_to_string(&path).unwrap();
        for comment in before.lines().filter(|l| l.starts_with('#')) {
            assert!(after.contains(comment), "lost: {comment}");
        }
        let loaded = ServerConfig::load(&path).expect("still a valid file");
        assert_eq!(loaded.server_name, "Pöllö \"HQ\"");
        assert_eq!(loaded.max_screen_share_bitrate_kbps, Some(20_000));
        assert_eq!(loaded.memory.files_mb, Some(64));
        assert_eq!(loaded.updates.mode, UpdateMode::Manual);
        assert!(!loaded.arcade_enabled());
        assert_eq!(from_config(&loaded), from_config(&live.get()));
        assert!(
            live.restart_needed(),
            "the web client changes with a restart"
        );
        let backup = path.with_file_name("mumina-server.toml.bak");
        assert_eq!(fs::read_to_string(backup).unwrap(), before);

        let again = live.reply(String::new());
        let mut unlimited = again.settings.clone();
        unlimited.max_screen_share_bitrate_kbps = None;
        live.save(again.revision, &unlimited)
            .expect("remove a line");
        let loaded = ServerConfig::load(&path).unwrap();
        assert_eq!(loaded.max_screen_share_bitrate_kbps, None);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn mistakes_and_old_forms_are_refused() {
        let (dir, live) = live("refuse");
        let path = live.path().unwrap().to_path_buf();
        let text = fs::read_to_string(&path).unwrap();
        let read = live.reply(String::new());
        type Mistake = fn(&mut ServerSettings);
        let mistakes: [Mistake; 8] = [
            |s| s.server_name = " ".into(),
            |s| s.max_upload_bytes = 5,
            |s| s.max_media_storage_bytes = s.max_upload_bytes - 1,
            |s| s.max_screen_share_bitrate_kbps = Some(3),
            |s| s.public_host = Some("https://a.example/x".into()),
            |s| s.memory.total_mb = 1,
            |s| s.memory.files_mb = Some(s.memory.total_mb + 1),
            |s| s.backups.keep = 0,
        ];
        for (i, mistake) in mistakes.iter().enumerate() {
            let mut wanted = read.settings.clone();
            mistake(&mut wanted);
            assert!(live.save(read.revision, &wanted).is_err(), "mistake {i}");
        }
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            text,
            "nothing was written"
        );
        let mut wanted = read.settings.clone();
        wanted.max_users = 9;
        live.save(read.revision, &wanted).expect("save");
        assert!(
            live.save(read.revision, &wanted).is_err(),
            "an old revision"
        );
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn the_change_log_names_what_changed() {
        let old = ServerSettings::default();
        let mut new = old.clone();
        new.max_upload_bytes = 2048 * MIB;
        new.allow_bots = true;
        new.public_host = Some("secret.example".into());
        assert_eq!(
            describe_changes(&old, &new),
            ["Upload limit: 2 GB", "Public address changed", "Bots: on"]
        );
        assert!(describe_changes(&old, &old).is_empty());
    }
}
