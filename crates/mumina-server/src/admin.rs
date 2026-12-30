//! Invites and accounts from the command line, on the database of a server that may be running.
//!
//! Only the database is opened, never a whole `ServerStore`: that would also tidy up the uploads
//! the running server is receiving. The server notices the changes by itself.

use std::path::{Path, PathBuf};
use std::time::Duration;

use mumina_crypto::{cert_fingerprint_sha256, format_cert_fingerprint};
use mumina_protocol::{AccountInfo, BackupInfo, InviteInfo, InviteKind, Role};
use rusqlite::{Connection, OpenFlags};

use crate::config::{ServerConfig, ServerError, load_cert_and_key};
use crate::owner::backup;
use crate::store::accounts as db;
use crate::store::{BUSY_TIMEOUT, unix_now_ms};

/// The accounts of one server. All calls block.
pub struct AccountAdmin {
    conn: Connection,
}

impl AccountAdmin {
    /// Open the database in `data_dir`.
    ///
    /// # Errors
    /// There is none, or it is still from a v8 server.
    pub fn open(data_dir: &Path) -> Result<Self, ServerError> {
        let path = data_dir.join("mumina.db");
        if !path.exists() {
            return Err(ServerError::InvalidConfig(format!(
                "{} does not exist. Set the server up with `mumina-server init` first",
                path.display()
            )));
        }
        let conn = Connection::open_with_flags(&path, OpenFlags::SQLITE_OPEN_READ_WRITE)?;
        conn.busy_timeout(BUSY_TIMEOUT)?;
        conn.pragma_update(None, "foreign_keys", true)?;
        let has_accounts: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'accounts')",
            [],
            |r| r.get(0),
        )?;
        if !has_accounts {
            return Err(ServerError::InvalidConfig(
                "this database has no accounts yet. Start this version of the server once first"
                    .into(),
            ));
        }
        db::add_columns(&conn)?;
        Ok(Self { conn })
    }

    /// Create an invite and return it with its token, which cannot be shown again.
    ///
    /// # Errors
    /// `recover` names nobody, the limits don't fit together, or database failure.
    pub fn create_invite(
        &self,
        role: Role,
        recover: Option<&str>,
        max_uses: u32,
        expires_in: Option<Duration>,
    ) -> Result<(InviteInfo, String), ServerError> {
        let kind = match recover {
            Some(username) => InviteKind::RecoverAccount {
                account_id: self.find(username)?.id,
            },
            None => InviteKind::NewAccount { role },
        };
        db::create_invite(&self.conn, &kind, None, max_uses, expires_in, unix_now_ms())
    }

    /// Invites that still work, newest first.
    ///
    /// # Errors
    /// Database failure.
    pub fn invites(&self) -> Result<Vec<InviteInfo>, ServerError> {
        Ok(db::list_invites(&self.conn, None, unix_now_ms())?)
    }

    /// # Errors
    /// No such open invite, or database failure.
    pub fn revoke_invite(&self, invite_id: &str) -> Result<(), ServerError> {
        db::revoke_invite(&self.conn, invite_id, None, unix_now_ms())
    }

    /// Every account, by username. Who is online is not known here.
    ///
    /// # Errors
    /// Database failure.
    pub fn accounts(&self) -> Result<Vec<AccountInfo>, ServerError> {
        Ok(db::list_accounts(&self.conn)?)
    }

    /// # Errors
    /// No such account, it is the only admin, or database failure.
    pub fn set_role(&self, username: &str, role: Role) -> Result<(), ServerError> {
        let account = self.find(username)?;
        db::set_role(&self.conn, &account.id, role, unix_now_ms())
    }

    /// Let an account run the server from a client, or not anymore.
    ///
    /// # Errors
    /// No such account, it is a bot or banned, or database failure.
    pub fn set_superuser(&self, username: &str, on: bool) -> Result<(), ServerError> {
        let account = self.find(username)?;
        db::set_superuser(&self.conn, &account.id, on, unix_now_ms())
    }

    /// Ban an account, or let it back in.
    ///
    /// # Errors
    /// No such account, it is the only admin, or database failure.
    pub fn set_banned(&self, username: &str, banned: bool) -> Result<(), ServerError> {
        let account = self.find(username)?;
        db::set_disabled(&self.conn, &account.id, banned, unix_now_ms())
    }

    /// Remove every device of an account. Returns how many there were.
    ///
    /// # Errors
    /// No such account, or database failure.
    pub fn sign_out(&self, username: &str) -> Result<usize, ServerError> {
        let account = self.find(username)?;
        db::sign_out(&self.conn, &account.id, unix_now_ms())
    }

    fn find(&self, username: &str) -> Result<db::Account, ServerError> {
        db::account_by_username(&self.conn, username)?
            .ok_or_else(|| ServerError::Store(format!("nobody has the username \"{username}\"")))
    }
}

/// Back up the database, the keys and the configuration of a server that may be running.
///
/// # Errors
/// There is no database, the disk is full, or it cannot be written to.
pub fn create_backup(config: &ServerConfig, path: &Path) -> Result<BackupInfo, ServerError> {
    backup::create(&config.data_dir, Some(path), false)
}

/// Newest first.
///
/// # Errors
/// The backups cannot be read.
pub fn backups(config: &ServerConfig) -> Result<Vec<BackupInfo>, ServerError> {
    backup::list(&config.data_dir)
}

/// Put the database of a backup back while the server is stopped. Returns where the database it
/// replaced is now.
///
/// # Errors
/// The server is running, there is no such backup, or it belongs to other keys.
pub fn restore_backup(config: &ServerConfig, name: &str) -> Result<PathBuf, ServerError> {
    backup::restore(config, name)
}

/// The link that opens a client with `token` filled in, for a server reached at `host`.
#[must_use]
pub fn invite_uri(host: &str, port: u16, token: &str, fingerprint: &str) -> String {
    let host = host.trim();
    if host.contains(':') && !host.starts_with('[') {
        format!("mumina://[{host}]:{port}?invite={token}#{fingerprint}")
    } else {
        format!("mumina://{host}:{port}?invite={token}#{fingerprint}")
    }
}

/// Fingerprint of the certificate `config` uses, as `sha256:<hex>`.
///
/// # Errors
/// The certificate cannot be read.
pub fn server_fingerprint(config: &ServerConfig) -> Result<String, ServerError> {
    let (cert, _) = load_cert_and_key(config)?;
    Ok(format_cert_fingerprint(&cert_fingerprint_sha256(&cert)))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::store::ServerStore;

    #[test]
    fn links_have_a_host_a_port_and_a_fingerprint() {
        assert_eq!(
            invite_uri("chat.example.org", 7474, "ab", "sha256:cd"),
            "mumina://chat.example.org:7474?invite=ab#sha256:cd"
        );
        assert_eq!(
            invite_uri("2001:db8::1", 1, "ab", "sha256:cd"),
            "mumina://[2001:db8::1]:1?invite=ab#sha256:cd"
        );
    }

    #[test]
    fn works_beside_an_open_server_database() {
        let dir = std::env::temp_dir().join(format!("mumina-admin-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        assert!(AccountAdmin::open(&dir).is_err(), "no database");
        let server = ServerStore::open(&dir, 1024, 1024).expect("store");
        let admin = AccountAdmin::open(&dir).expect("open");
        let day = Some(Duration::from_secs(86_400));
        let (invite, _) = admin
            .create_invite(Role::Bot, None, 2, day)
            .expect("create");
        assert_eq!(invite.created_by, None);
        assert_eq!(
            admin.invites().expect("list"),
            std::slice::from_ref(&invite)
        );
        admin.revoke_invite(&invite.invite_id).expect("revoke");
        assert!(admin.revoke_invite(&invite.invite_id).is_err(), "only once");
        assert!(admin.invites().expect("list").is_empty());
        assert!(admin.set_role("nobody", Role::Admin).is_err());
        assert!(
            admin
                .create_invite(Role::Member, Some("nobody"), 1, day)
                .is_err()
        );
        assert!(admin.accounts().expect("accounts").is_empty());
        drop((server, admin));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
