//! Backups of everything but the uploaded files: the database, the keys and the configuration.
//!
//! Each is a folder in `<data_dir>/backups`. The media files are left out because of their size;
//! they never change once written, so `media/` can be copied at any time.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

use mumina_protocol::BackupInfo;
use rusqlite::{Connection, OpenFlags};

use crate::config::{ServerConfig, ServerError};
use crate::store::BUSY_TIMEOUT;

const DATABASE: &str = "mumina.db";
const CONFIG: &str = "mumina-server.toml";
/// Without these, the database cannot be read and clients do not trust the server.
const KEYS: [&str; 3] = ["storage.key", "server.crt.der", "server.key.der"];
const AUTOMATIC: &str = "-auto";
const PARTIAL: &str = ".partial";
/// Room that has to stay free on the disk.
const SPARE_BYTES: u64 = 256 * 1024 * 1024;

fn refuse<T>(message: impl Into<String>) -> Result<T, ServerError> {
    Err(ServerError::Store(message.into()))
}

fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join("backups")
}

/// The folder of backup `name`. Names come from clients, so only ones made here are accepted.
fn find(data_dir: &Path, name: &str) -> Result<PathBuf, ServerError> {
    let plain = !name.is_empty()
        && name
            .bytes()
            .all(|b| b.is_ascii_digit() || b.is_ascii_lowercase() || b == b'-');
    let path = folder(data_dir).join(name);
    if plain && path.join(DATABASE).is_file() {
        Ok(path)
    } else {
        refuse("There is no such backup.")
    }
}

fn private_dir(path: &Path) -> std::io::Result<()> {
    fs::create_dir_all(path)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(path, fs::Permissions::from_mode(0o700))?;
    }
    Ok(())
}

/// Back up the server in `data_dir`, which may be running. Blocking.
pub(crate) fn create(
    data_dir: &Path,
    config: Option<&Path>,
    automatic: bool,
) -> Result<BackupInfo, ServerError> {
    let source = data_dir.join(DATABASE);
    let conn = Connection::open_with_flags(&source, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
    conn.busy_timeout(BUSY_TIMEOUT)?;

    let root = folder(data_dir);
    private_dir(&root)?;
    remove_partial(&root);
    let needed = fs::metadata(&source)?.len().saturating_add(SPARE_BYTES);
    let (free, total) = super::system::disk(&root);
    if total > 0 && free < needed {
        return refuse(format!(
            "There is too little room on the disk for a backup: {} MB are free, {} MB are needed.",
            free >> 20,
            needed >> 20
        ));
    }

    let stamp: String =
        conn.query_row("SELECT strftime('%Y%m%d-%H%M%S', 'now')", [], |r| r.get(0))?;
    let suffix = if automatic { AUTOMATIC } else { "" };
    // Two in one second get different names.
    let name = (1..100)
        .map(|n| match n {
            1 => format!("{stamp}{suffix}"),
            n => format!("{stamp}-{n}{suffix}"),
        })
        .find(|name| !root.join(name).exists())
        .ok_or_else(|| ServerError::Store("There are too many backups.".into()))?;
    let staging = root.join(format!("{name}{PARTIAL}"));
    private_dir(&staging)?;
    let filled = fill(&conn, data_dir, config, &staging);
    if let Err(error) = filled {
        let _ = fs::remove_dir_all(&staging);
        return Err(error);
    }
    let done = root.join(&name);
    fs::rename(&staging, &done)?;
    read_info(&done, &name)
}

fn fill(
    conn: &Connection,
    data_dir: &Path,
    config: Option<&Path>,
    to: &Path,
) -> Result<(), ServerError> {
    let database = to.join(DATABASE);
    let Some(target) = database.to_str() else {
        return refuse("The data folder has a name that is not valid UTF-8.");
    };
    // A consistent copy, also while the server writes.
    conn.execute("VACUUM INTO ?1", [target])?;
    fs::File::open(&database)?.sync_all()?;
    for name in KEYS {
        let key = data_dir.join(name);
        // The certificate may be somewhere else (`tls_cert_path`).
        if key.exists() {
            // Keeps the permissions.
            fs::copy(&key, to.join(name))?;
        }
    }
    if let Some(config) = config {
        fs::copy(config, to.join(CONFIG))?;
    }
    Ok(())
}

/// What a backup left behind that was cut short.
fn remove_partial(root: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        if entry.file_name().to_string_lossy().ends_with(PARTIAL) {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

fn read_info(path: &Path, name: &str) -> Result<BackupInfo, ServerError> {
    let mut bytes = 0;
    for entry in fs::read_dir(path)? {
        bytes += entry?.metadata()?.len();
    }
    let written = fs::metadata(path.join(DATABASE))?.modified()?;
    let age = written.duration_since(UNIX_EPOCH).unwrap_or_default();
    Ok(BackupInfo {
        name: name.to_string(),
        created_at_ms: u64::try_from(age.as_millis()).unwrap_or(0),
        bytes,
        automatic: name.ends_with(AUTOMATIC),
    })
}

/// Newest first. Blocking.
pub(crate) fn list(data_dir: &Path) -> Result<Vec<BackupInfo>, ServerError> {
    let entries = match fs::read_dir(folder(data_dir)) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e.into()),
    };
    let mut out = Vec::new();
    for entry in entries {
        let name = entry?.file_name().to_string_lossy().into_owned();
        if let Ok(path) = find(data_dir, &name) {
            out.push(read_info(&path, &name)?);
        }
    }
    // The names begin with the time.
    out.sort_by(|a, b| b.name.cmp(&a.name));
    Ok(out)
}

/// Blocking.
pub(crate) fn delete(data_dir: &Path, name: &str) -> Result<(), ServerError> {
    fs::remove_dir_all(find(data_dir, name)?)?;
    Ok(())
}

/// Delete all but the newest `keep` automatic backups. Blocking.
pub(crate) fn prune(data_dir: &Path, keep: u16) -> Result<(), ServerError> {
    let automatic = list(data_dir)?.into_iter().filter(|b| b.automatic);
    for old in automatic.skip(usize::from(keep)) {
        delete(data_dir, &old.name)?;
    }
    Ok(())
}

/// Put the database of backup `name` back. The server must not be running. The database it
/// replaces stays next to it; its new name is returned. Blocking.
pub(crate) fn restore(config: &ServerConfig, name: &str) -> Result<PathBuf, ServerError> {
    // The running server holds this port, and would write to the database that is moved away.
    if let Err(e) = std::net::UdpSocket::bind(config.listen_addr) {
        return refuse(if e.kind() == std::io::ErrorKind::AddrInUse {
            "Stop the server first.".to_string()
        } else {
            format!("Cannot tell whether the server is running: {e}")
        });
    }
    let data_dir = &config.data_dir;
    let backup = find(data_dir, name)?;
    let key = data_dir.join("storage.key");
    let saved_key = fs::read(backup.join("storage.key"))?;
    match fs::read(&key) {
        Ok(current) if current == saved_key => {}
        Ok(_) => {
            return refuse(
                "This backup belongs to another storage.key, so its messages could not be read.",
            );
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            fs::copy(backup.join("storage.key"), &key)?;
        }
        Err(e) => return Err(e.into()),
    }
    let staged = data_dir.join("mumina.db.restoring");
    fs::copy(backup.join(DATABASE), &staged)?;
    fs::File::open(&staged)?.sync_all()?;
    let aside = (1..1000)
        .map(|n| data_dir.join(format!("mumina.db.replaced-{n}")))
        .find(|p| !p.exists())
        .ok_or_else(|| ServerError::Store("Remove old mumina.db.replaced files first.".into()))?;
    let with = |path: &Path, suffix: &str| {
        let mut name = path.as_os_str().to_os_string();
        name.push(suffix);
        PathBuf::from(name)
    };
    let current = data_dir.join(DATABASE);
    // The write-ahead log belongs to the old database and must not be applied to the new one.
    for suffix in ["-wal", "-shm", ""] {
        match fs::rename(with(&current, suffix), with(&aside, suffix)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()),
            _ => {}
        }
    }
    fs::rename(&staged, &current)?;
    Ok(aside)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ServerStore;
    use std::net::SocketAddr;

    fn data_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("mumina-backup-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        dir
    }

    #[tokio::test]
    async fn a_backup_of_a_running_server_brings_messages_back() {
        let dir = data_dir("restore");
        let store = ServerStore::open(&dir, 1 << 20, 1 << 20).unwrap();
        let say = |text: &str| store.insert_message(1, [1; 32], "Ann".into(), text.into(), None);
        say("before").await.unwrap();
        let backup = create(&dir, None, false).expect("backup");
        assert!(!backup.automatic && backup.bytes > 0);
        assert!(folder(&dir).join(&backup.name).join("storage.key").exists());
        say("after").await.unwrap();
        drop(store);

        let mut config = ServerConfig::default_with_data_dir(dir.clone());
        config.listen_addr = SocketAddr::from(([127, 0, 0, 1], 0));
        let held = std::net::UdpSocket::bind(config.listen_addr).unwrap();
        config.listen_addr = held.local_addr().unwrap();
        assert!(restore(&config, &backup.name).is_err(), "still running");
        drop(held);
        let replaced = restore(&config, &backup.name).expect("restore");
        assert!(replaced.exists());

        let store = ServerStore::open(&dir, 1 << 20, 1 << 20).unwrap();
        let (messages, _) = store.fetch_history(1, None, 10).await.unwrap();
        let bodies: Vec<_> = messages.iter().map(|m| m.body.as_str()).collect();
        assert_eq!(bodies, ["before"]);
        let _ = fs::remove_dir_all(dir);
    }

    #[test]
    fn only_automatic_backups_are_pruned_and_names_are_checked() {
        let dir = data_dir("prune");
        drop(ServerStore::open(&dir, 1 << 20, 1 << 20).unwrap());
        let by_hand = create(&dir, None, false).unwrap();
        let automatic: Vec<_> = (0..3)
            .map(|_| create(&dir, None, true).unwrap().name)
            .collect();
        prune(&dir, 1).unwrap();
        let left: Vec<_> = list(&dir).unwrap().into_iter().map(|b| b.name).collect();
        assert_eq!(left.len(), 2);
        assert!(left.contains(&by_hand.name));
        assert!(automatic.iter().any(|name| left.contains(name)));

        for name in ["", "..", "../media", "/etc", "nothing", "a/b"] {
            assert!(delete(&dir, name).is_err(), "{name:?}");
        }
        assert!(dir.join("mumina.db").exists());
        delete(&dir, &by_hand.name).unwrap();
        assert_eq!(list(&dir).unwrap().len(), 1);
        let _ = fs::remove_dir_all(dir);
    }
}
