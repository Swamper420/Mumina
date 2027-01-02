//! Accounts and their enrolled devices.
//!
//! The functions take a plain connection, because the command line (`crate::admin`) uses them on
//! the database of a running server. Writes that depend on what they read run in an immediate
//! transaction for the same reason.

use std::collections::HashMap;

use mumina_protocol::{
    AccountId, AccountInfo, AuthErrorCode, DeviceInfo, MAX_DEVICE_LABEL_CHARS,
    MAX_DISPLAY_NAME_CHARS, PublicKeyBytes, Role,
};
use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior, params};

use super::{ServerStore, unix_now_ms};
use crate::config::ServerError;

mod invites;
mod migrate;
#[cfg(test)]
mod tests;

pub(crate) use invites::{
    Redemption, create_invite, list_invites, redeem_invite, revoke_invite,
    revoke_invites_of_account,
};
pub(super) use migrate::migrate_v8;

const ROLE_MEMBER: i64 = 0;
const ROLE_ADMIN: i64 = 1;
const ROLE_BOT: i64 = 2;

pub(super) fn create_tables(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "CREATE TABLE IF NOT EXISTS accounts (
             account_id BLOB PRIMARY KEY,
             username TEXT NOT NULL UNIQUE COLLATE NOCASE,
             display_name TEXT NOT NULL,
             role INTEGER NOT NULL,
             created_at_ms INTEGER NOT NULL,
             disabled_at_ms INTEGER,
             muted_at_ms INTEGER,
             superuser INTEGER NOT NULL DEFAULT 0
         );
         CREATE TABLE IF NOT EXISTS account_devices (
             device_pubkey BLOB PRIMARY KEY,
             account_id BLOB NOT NULL REFERENCES accounts(account_id) ON DELETE CASCADE,
             device_label TEXT NOT NULL,
             created_at_ms INTEGER NOT NULL,
             last_seen_ms INTEGER NOT NULL,
             revoked_at_ms INTEGER
         );
         CREATE INDEX IF NOT EXISTS idx_account_devices_account ON account_devices (account_id);
         CREATE TABLE IF NOT EXISTS invites (
             invite_id TEXT PRIMARY KEY,
             token_sha256 BLOB NOT NULL UNIQUE,
             kind INTEGER NOT NULL,
             role INTEGER,
             target_account BLOB REFERENCES accounts(account_id) ON DELETE CASCADE,
             created_by BLOB REFERENCES accounts(account_id),
             max_uses INTEGER NOT NULL,
             uses INTEGER NOT NULL DEFAULT 0,
             expires_at_ms INTEGER,
             revoked_at_ms INTEGER,
             created_at_ms INTEGER NOT NULL
         );",
    )?;
    add_columns(conn)
}

/// Columns that older databases lack: `muted_at_ms` before v9.3, `superuser` before v10.3.
pub(crate) fn add_columns(conn: &Connection) -> rusqlite::Result<()> {
    for (name, kind) in [
        ("muted_at_ms", "INTEGER"),
        ("superuser", "INTEGER NOT NULL DEFAULT 0"),
    ] {
        let exists: bool = conn.query_row(
            "SELECT EXISTS(SELECT 1 FROM pragma_table_info('accounts') WHERE name = ?1)",
            [name],
            |r| r.get(0),
        )?;
        if !exists {
            conn.execute_batch(&format!("ALTER TABLE accounts ADD COLUMN {name} {kind};"))?;
        }
    }
    Ok(())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Account {
    pub(crate) id: AccountId,
    pub(crate) username: String,
    pub(crate) display_name: String,
    pub(crate) role: Role,
    pub(crate) disabled: bool,
    pub(crate) muted: bool,
    /// Runs the server itself. Always an admin too, so an older server treats it as one.
    pub(crate) superuser: bool,
}

/// A device that proved which account it belongs to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Login {
    pub(crate) account: Account,
    pub(crate) device_label: String,
    /// The device was enrolled just now, by an invite or a pairing code.
    pub(crate) enrolled_now: bool,
}

/// Why a device was not let in.
#[derive(Debug)]
pub(crate) enum AuthFailure {
    Refused {
        code: AuthErrorCode,
        reason: &'static str,
    },
    Store(ServerError),
}

impl AuthFailure {
    pub(crate) const fn refused(code: AuthErrorCode) -> Self {
        let reason = match code {
            AuthErrorCode::NotEnrolled => {
                "This device is not linked to an account on this server. Use an invite or a \
                 pairing code."
            }
            AuthErrorCode::InvalidInvite => "This invite is not valid.",
            AuthErrorCode::InvalidPairingCode => "This pairing code is not valid.",
            AuthErrorCode::UsernameTaken => "That username is taken.",
            AuthErrorCode::InvalidUsername => {
                "A username is 2 to 32 letters, digits, dots, dashes or underscores, and starts \
                 with a letter or digit."
            }
            AuthErrorCode::AccountDisabled => "This account is disabled.",
            AuthErrorCode::TooManyAttempts => "Too many attempts. Try again in a few minutes.",
            AuthErrorCode::ServerFull => "The server is full.",
            AuthErrorCode::Other => "The server refused the connection.",
        };
        Self::Refused { code, reason }
    }

    const BOTS: Self = Self::Refused {
        code: AuthErrorCode::Other,
        reason: "This server does not accept bots.",
    };
}

impl From<ServerError> for AuthFailure {
    fn from(err: ServerError) -> Self {
        Self::Store(err)
    }
}

impl From<rusqlite::Error> for AuthFailure {
    fn from(err: rusqlite::Error) -> Self {
        Self::Store(err.into())
    }
}

pub(crate) const fn role_to_db(role: Role) -> i64 {
    match role {
        Role::Member => ROLE_MEMBER,
        Role::Admin => ROLE_ADMIN,
        Role::Bot => ROLE_BOT,
    }
}

/// Unknown values get the fewest rights.
const fn role_from_db(role: i64) -> Role {
    match role {
        ROLE_ADMIN => Role::Admin,
        ROLE_BOT => Role::Bot,
        _ => Role::Member,
    }
}

fn millis(value: i64) -> u64 {
    u64::try_from(value).unwrap_or(0)
}

fn immediate(conn: &Connection) -> rusqlite::Result<Transaction<'_>> {
    Transaction::new_unchecked(conn, TransactionBehavior::Immediate)
}

/// Characters that hide, or reorder the text around them.
pub(crate) const fn is_deceptive(c: char) -> bool {
    // Not the joiners U+200C and U+200D: emoji and some scripts need them.
    matches!(c, '\u{200B}' | '\u{200E}' | '\u{200F}' | '\u{202A}'..='\u{202E}'
        | '\u{2060}'..='\u{2069}' | '\u{FEFF}')
}

fn clean_text(raw: &str, max_chars: usize) -> String {
    let kept: String = raw
        .chars()
        .filter(|&c| !c.is_control() && !is_deceptive(c))
        .collect();
    let cut: String = kept.trim().chars().take(max_chars).collect();
    cut.trim_end().to_string()
}

/// A display name fit to show, or `fallback` when nothing is left of it.
pub(crate) fn clean_display_name(raw: &str, fallback: &str) -> String {
    let name = clean_text(raw, MAX_DISPLAY_NAME_CHARS);
    if name.is_empty() {
        fallback.to_string()
    } else {
        name
    }
}

pub(crate) fn clean_device_label(raw: &str) -> String {
    let label = clean_text(raw, MAX_DEVICE_LABEL_CHARS);
    if label.is_empty() {
        "Device".to_string()
    } else {
        label
    }
}

const ACCOUNT_COLUMNS: &str =
    "account_id, username, display_name, role, disabled_at_ms, muted_at_ms, superuser";

fn read_account(row: &Row<'_>) -> rusqlite::Result<Account> {
    let role = role_from_db(row.get(3)?);
    Ok(Account {
        id: row.get(0)?,
        username: row.get(1)?,
        display_name: row.get(2)?,
        role,
        disabled: row.get::<_, Option<i64>>(4)?.is_some(),
        muted: row.get::<_, Option<i64>>(5)?.is_some(),
        // An older server may have changed the role without knowing about this.
        superuser: role == Role::Admin && row.get(6)?,
    })
}

pub(crate) fn account(conn: &Connection, id: &AccountId) -> rusqlite::Result<Option<Account>> {
    conn.query_row(
        &format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE account_id = ?1"),
        [id],
        read_account,
    )
    .optional()
}

pub(crate) fn account_by_username(
    conn: &Connection,
    username: &str,
) -> rusqlite::Result<Option<Account>> {
    conn.query_row(
        &format!("SELECT {ACCOUNT_COLUMNS} FROM accounts WHERE username = ?1"),
        [username],
        read_account,
    )
    .optional()
}

/// Whether any enabled account is an admin.
pub(crate) fn has_admin(conn: &Connection) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE role = ?1 AND disabled_at_ms IS NULL)",
        [ROLE_ADMIN],
        |r| r.get(0),
    )
}

/// The account a device key was last enrolled in, whether or not it still is.
fn device_owner(
    conn: &Connection,
    device: &PublicKeyBytes,
) -> rusqlite::Result<Option<(Account, String, bool)>> {
    let row = conn
        .query_row(
            "SELECT account_id, device_label, revoked_at_ms FROM account_devices
             WHERE device_pubkey = ?1",
            [device],
            |r| {
                Ok((
                    r.get::<_, AccountId>(0)?,
                    r.get::<_, String>(1)?,
                    r.get::<_, Option<i64>>(2)?.is_some(),
                ))
            },
        )
        .optional()?;
    let Some((id, label, revoked)) = row else {
        return Ok(None);
    };
    Ok(account(conn, &id)?.map(|account| (account, label, revoked)))
}

/// The account a device is enrolled in. A disabled account blocks each device it ever had, so a
/// banned device cannot come back with a new invite.
fn enrolled_account(
    conn: &Connection,
    device: &PublicKeyBytes,
) -> Result<Option<(Account, String)>, AuthFailure> {
    match device_owner(conn, device)? {
        Some((account, _, _)) if account.disabled => {
            Err(AuthFailure::refused(AuthErrorCode::AccountDisabled))
        }
        Some((account, label, false)) => Ok(Some((account, label))),
        _ => Ok(None),
    }
}

/// The account a connected session acts for, unless the device or the account has lost its access
/// since it connected.
pub(crate) fn acting_account(
    conn: &Connection,
    id: &AccountId,
    device: &PublicKeyBytes,
) -> Result<Account, ServerError> {
    match device_owner(conn, device)? {
        Some((account, _, false)) if account.id == *id && !account.disabled => Ok(account),
        _ => Err(ServerError::Store(
            "This device is no longer signed in.".into(),
        )),
    }
}

pub(crate) fn touch_device(
    conn: &Connection,
    device: &PublicKeyBytes,
    now_ms: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE account_devices SET last_seen_ms = ?2 WHERE device_pubkey = ?1",
        params![device, now_ms],
    )?;
    Ok(())
}

/// `label`, numbered when another device of the account already has it. Labels start out as the
/// system's name, so two of a kind are common, and people tell devices apart by them.
fn unique_label(
    conn: &Connection,
    account: &AccountId,
    device: &PublicKeyBytes,
    label: String,
) -> rusqlite::Result<String> {
    let mut taken = conn.prepare(
        "SELECT EXISTS(SELECT 1 FROM account_devices
         WHERE account_id = ?1 AND device_pubkey <> ?2 AND device_label = ?3
             AND revoked_at_ms IS NULL)",
    )?;
    let mut unique = label.clone();
    let mut number = 2;
    while taken.query_row(params![account, device, unique], |r| r.get::<_, bool>(0))? {
        let suffix = format!(" #{number}");
        let room = MAX_DEVICE_LABEL_CHARS - suffix.chars().count();
        let base: String = label.chars().take(room).collect();
        unique = format!("{}{suffix}", base.trim_end());
        number += 1;
    }
    Ok(unique)
}

/// Enrol `device` in `account`, moving it there if it belonged to another account. Returns the
/// label it got.
fn enroll(
    conn: &Connection,
    account: &AccountId,
    device: &PublicKeyBytes,
    label: &str,
    now_ms: i64,
) -> rusqlite::Result<String> {
    let label = unique_label(conn, account, device, clean_device_label(label))?;
    conn.execute(
        "INSERT INTO account_devices
             (device_pubkey, account_id, device_label, created_at_ms, last_seen_ms)
         VALUES (?1, ?2, ?3, ?4, ?4)
         ON CONFLICT(device_pubkey) DO UPDATE SET
             account_id = excluded.account_id, device_label = excluded.device_label,
             created_at_ms = excluded.created_at_ms, last_seen_ms = excluded.last_seen_ms,
             revoked_at_ms = NULL",
        params![device, account, label, now_ms],
    )?;
    Ok(label)
}

/// Let an enrolled device in.
pub(crate) fn log_in(
    conn: &Connection,
    device: &PublicKeyBytes,
    allow_bots: bool,
    now_ms: i64,
) -> Result<Login, AuthFailure> {
    let Some((account, device_label)) = enrolled_account(conn, device)? else {
        return Err(AuthFailure::refused(AuthErrorCode::NotEnrolled));
    };
    if account.role == Role::Bot && !allow_bots {
        return Err(AuthFailure::BOTS);
    }
    touch_device(conn, device, now_ms)?;
    Ok(Login {
        account,
        device_label,
        enrolled_now: false,
    })
}

/// Enrol a device in the account whose pairing code it showed.
pub(crate) fn pair_device(
    conn: &Connection,
    target: &AccountId,
    device: &PublicKeyBytes,
    label: &str,
    allow_bots: bool,
    now_ms: i64,
) -> Result<Login, AuthFailure> {
    let tx = immediate(conn)?;
    enrolled_account(&tx, device)?;
    let account =
        account(&tx, target)?.ok_or(AuthFailure::refused(AuthErrorCode::InvalidPairingCode))?;
    if account.disabled {
        return Err(AuthFailure::refused(AuthErrorCode::AccountDisabled));
    }
    if account.role == Role::Bot && !allow_bots {
        return Err(AuthFailure::BOTS);
    }
    let device_label = enroll(&tx, target, device, label, now_ms)?;
    tx.commit()?;
    Ok(Login {
        account,
        device_label,
        enrolled_now: true,
    })
}

/// Enrolled devices, oldest first. `online` and `current` are the caller's to fill in.
pub(crate) fn devices(conn: &Connection, account: &AccountId) -> rusqlite::Result<Vec<DeviceInfo>> {
    conn.prepare_cached(
        "SELECT device_pubkey, device_label, created_at_ms, last_seen_ms FROM account_devices
         WHERE account_id = ?1 AND revoked_at_ms IS NULL ORDER BY created_at_ms, device_pubkey",
    )?
    .query_map([account], |r| {
        Ok(DeviceInfo {
            pubkey: r.get(0)?,
            label: r.get(1)?,
            created_at_ms: millis(r.get(2)?),
            last_seen_ms: millis(r.get(3)?),
            online: false,
            current: false,
        })
    })?
    .collect()
}

fn found(changed: usize, what: &str) -> Result<(), ServerError> {
    if changed == 0 {
        return Err(ServerError::Store(format!("Unknown {what}.")));
    }
    Ok(())
}

pub(crate) fn rename_device(
    conn: &Connection,
    account: &AccountId,
    device: &PublicKeyBytes,
    label: &str,
) -> Result<(), ServerError> {
    let label = unique_label(conn, account, device, clean_device_label(label))?;
    let changed = conn.execute(
        "UPDATE account_devices SET device_label = ?3
         WHERE device_pubkey = ?1 AND account_id = ?2 AND revoked_at_ms IS NULL",
        params![device, account, label],
    )?;
    found(changed, "device")
}

pub(crate) fn revoke_device(
    conn: &Connection,
    account: &AccountId,
    device: &PublicKeyBytes,
    now_ms: i64,
) -> Result<(), ServerError> {
    let changed = conn.execute(
        "UPDATE account_devices SET revoked_at_ms = ?3
         WHERE device_pubkey = ?1 AND account_id = ?2 AND revoked_at_ms IS NULL",
        params![device, account, now_ms],
    )?;
    found(changed, "device")
}

pub(crate) fn set_display_name(
    conn: &Connection,
    id: &AccountId,
    display_name: &str,
) -> Result<(), ServerError> {
    let Some(account) = account(conn, id)? else {
        return found(0, "account");
    };
    conn.execute(
        "UPDATE accounts SET display_name = ?2 WHERE account_id = ?1",
        params![id, clean_display_name(display_name, &account.username)],
    )?;
    Ok(())
}

/// Every account, by username. `online` is the caller's to fill in.
pub(crate) fn list_accounts(conn: &Connection) -> rusqlite::Result<Vec<AccountInfo>> {
    conn.prepare_cached(
        "SELECT a.account_id, a.username, a.display_name, a.role, a.created_at_ms,
                a.disabled_at_ms,
                (SELECT COUNT(*) FROM account_devices d
                  WHERE d.account_id = a.account_id AND d.revoked_at_ms IS NULL),
                a.muted_at_ms,
                (SELECT MAX(last_seen_ms) FROM account_devices d
                  WHERE d.account_id = a.account_id),
                a.superuser
         FROM accounts a ORDER BY a.username",
    )?
    .query_map([], |r| {
        let role = role_from_db(r.get(3)?);
        Ok(AccountInfo {
            account_id: r.get(0)?,
            username: r.get(1)?,
            display_name: r.get(2)?,
            role,
            created_at_ms: millis(r.get(4)?),
            disabled: r.get::<_, Option<i64>>(5)?.is_some(),
            device_count: r.get(6)?,
            online: false,
            muted: r.get::<_, Option<i64>>(7)?.is_some(),
            last_seen_ms: millis(r.get::<_, Option<i64>>(8)?.unwrap_or(0)),
            superuser: role == Role::Admin && r.get(9)?,
        })
    })?
    .collect()
}

/// Refuse when `target` is the only enabled admin.
fn keep_an_admin(tx: &Transaction<'_>, target: &AccountId) -> Result<(), ServerError> {
    let (is_admin, others): (bool, bool) = tx.query_row(
        "SELECT EXISTS(SELECT 1 FROM accounts
                       WHERE role = ?2 AND disabled_at_ms IS NULL AND account_id = ?1),
                EXISTS(SELECT 1 FROM accounts
                       WHERE role = ?2 AND disabled_at_ms IS NULL AND account_id != ?1)",
        params![target, ROLE_ADMIN],
        |r| Ok((r.get(0)?, r.get(1)?)),
    )?;
    if is_admin && !others {
        return Err(ServerError::Store(
            "This is the only admin. Make someone else an admin first.".into(),
        ));
    }
    Ok(())
}

/// Change a role. An account that stops being an admin loses its open invites, which may be for
/// more than it could still hand out.
pub(crate) fn set_role(
    conn: &Connection,
    target: &AccountId,
    role: Role,
    now_ms: i64,
) -> Result<(), ServerError> {
    let tx = immediate(conn)?;
    let Some(before) = account(&tx, target)? else {
        return found(0, "account");
    };
    if role != Role::Admin {
        keep_an_admin(&tx, target)?;
    }
    tx.execute(
        "UPDATE accounts SET role = ?2, superuser = superuser AND ?2 = ?3 WHERE account_id = ?1",
        params![target, role_to_db(role), ROLE_ADMIN],
    )?;
    if before.role == Role::Admin && role != Role::Admin {
        revoke_invites_of_account(&tx, target, now_ms)?;
    }
    tx.commit()?;
    Ok(())
}

/// Let an account run the server, which makes it an admin too, or not anymore.
pub(crate) fn set_superuser(
    conn: &Connection,
    target: &AccountId,
    on: bool,
    now_ms: i64,
) -> Result<(), ServerError> {
    let refuse = |message: &str| Err(ServerError::Store(message.to_string()));
    let tx = immediate(conn)?;
    let Some(before) = account(&tx, target)? else {
        return found(0, "account");
    };
    if on && before.role == Role::Bot {
        return refuse("A bot cannot be a SuperUser.");
    }
    if on && before.disabled {
        return refuse("This account is banned.");
    }
    if on && !before.superuser {
        // Any admin could make these. Whoever holds one could still sign in as this account.
        tx.execute(
            "UPDATE invites SET revoked_at_ms = ?1
             WHERE target_account = ?2 AND revoked_at_ms IS NULL",
            params![now_ms, target],
        )?;
        tx.execute(
            "UPDATE accounts SET role = ?2 WHERE account_id = ?1",
            params![target, ROLE_ADMIN],
        )?;
    }
    tx.execute(
        "UPDATE accounts SET superuser = ?2 WHERE account_id = ?1",
        params![target, on],
    )?;
    tx.commit()?;
    Ok(())
}

/// Whether another enabled account than `target` is a SuperUser.
pub(crate) fn has_other_superuser(conn: &Connection, target: &AccountId) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM accounts WHERE superuser AND role = ?2
                       AND disabled_at_ms IS NULL AND account_id != ?1)",
        params![target, ROLE_ADMIN],
        |r| r.get(0),
    )
}

/// Disable an account and revoke the invites it made, or enable it again.
pub(crate) fn set_disabled(
    conn: &Connection,
    target: &AccountId,
    disabled: bool,
    now_ms: i64,
) -> Result<(), ServerError> {
    let tx = immediate(conn)?;
    if disabled {
        keep_an_admin(&tx, target)?;
        revoke_invites_of_account(&tx, target, now_ms)?;
    }
    let changed = tx.execute(
        "UPDATE accounts SET disabled_at_ms = CASE WHEN ?2 THEN COALESCE(disabled_at_ms, ?3) END
         WHERE account_id = ?1",
        params![target, disabled, now_ms],
    )?;
    found(changed, "account")?;
    tx.commit()?;
    Ok(())
}

/// Mute an account on all its devices, or let it be heard again.
pub(crate) fn set_muted(
    conn: &Connection,
    target: &AccountId,
    muted: bool,
    now_ms: i64,
) -> Result<(), ServerError> {
    let changed = conn.execute(
        "UPDATE accounts SET muted_at_ms = CASE WHEN ?2 THEN COALESCE(muted_at_ms, ?3) END
         WHERE account_id = ?1",
        params![target, muted, now_ms],
    )?;
    found(changed, "account")
}

/// Remove every device of an account and revoke the invites made with them. Returns how many
/// devices there were.
pub(crate) fn sign_out(
    conn: &Connection,
    target: &AccountId,
    now_ms: i64,
) -> Result<usize, ServerError> {
    let tx = immediate(conn)?;
    found(usize::from(account(&tx, target)?.is_some()), "account")?;
    let devices = tx.execute(
        "UPDATE account_devices SET revoked_at_ms = ?2
         WHERE account_id = ?1 AND revoked_at_ms IS NULL",
        params![target, now_ms],
    )?;
    revoke_invites_of_account(&tx, target, now_ms)?;
    tx.commit()?;
    Ok(devices)
}

/// Usernames of everyone who can be mentioned.
pub(super) fn usernames(conn: &Connection) -> rusqlite::Result<Vec<(AccountId, String)>> {
    conn.prepare_cached("SELECT account_id, username FROM accounts WHERE disabled_at_ms IS NULL")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

/// What the database says about everyone, to bring the connected sessions in line with it.
#[derive(Debug, Default)]
pub(crate) struct AccountSnapshot {
    pub(crate) accounts: HashMap<AccountId, Account>,
    /// Enrolled devices: account and label.
    pub(crate) devices: HashMap<PublicKeyBytes, (AccountId, String)>,
}

impl AccountSnapshot {
    pub(crate) fn has_admin(&self) -> bool {
        self.accounts
            .values()
            .any(|a| a.role == Role::Admin && !a.disabled)
    }
}

pub(crate) fn snapshot(conn: &Connection) -> rusqlite::Result<AccountSnapshot> {
    let accounts = conn
        .prepare_cached(&format!("SELECT {ACCOUNT_COLUMNS} FROM accounts"))?
        .query_map([], read_account)?
        .map(|row| row.map(|a| (a.id, a)))
        .collect::<rusqlite::Result<_>>()?;
    let devices = conn
        .prepare_cached(
            "SELECT device_pubkey, account_id, device_label FROM account_devices
             WHERE revoked_at_ms IS NULL",
        )?
        .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?))))?
        .collect::<rusqlite::Result<_>>()?;
    Ok(AccountSnapshot { accounts, devices })
}

/// Changes whenever another connection, i.e. the command line, has written to the database.
pub(crate) fn data_version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA data_version", [], |r| r.get(0))
}

impl ServerStore {
    /// Run `action` on the database, off the async threads. `now` is the time in unix
    /// milliseconds.
    pub(crate) async fn accounts_db<T, E>(
        &self,
        action: impl FnOnce(&Connection, i64) -> Result<T, E> + Send + 'static,
    ) -> Result<T, E>
    where
        T: Send + 'static,
        E: From<ServerError> + Send + 'static,
    {
        let inner = self.inner.clone();
        tokio::task::spawn_blocking(move || {
            let conn = inner
                .conn
                .lock()
                .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
            action(&conn, unix_now_ms())
        })
        .await
        .map_err(|e| ServerError::Store(format!("account task failed: {e}")))?
    }

    /// Number of accounts, whether one of them is an enabled admin, and whether one is a
    /// SuperUser. Blocking.
    pub(crate) fn account_overview_sync(&self) -> Result<(u32, bool, bool), ServerError> {
        let conn = self
            .inner
            .conn
            .lock()
            .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
        let count = conn.query_row("SELECT COUNT(*) FROM accounts", [], |r| r.get(0))?;
        let has_superuser = has_other_superuser(&conn, &[0; 32])?;
        Ok((count, has_admin(&conn)?, has_superuser))
    }

    /// Accounts that can sign in.
    pub(crate) async fn account_count(&self) -> Result<u32, ServerError> {
        self.accounts_db(|conn, _| {
            let sql = "SELECT COUNT(*) FROM accounts WHERE disabled_at_ms IS NULL";
            Ok(conn.query_row(sql, [], |r| r.get(0))?)
        })
        .await
    }
}
