//! Carries the identities of a v8 database over to accounts.
//!
//! In v8 a person was one public key. Everything they own is stored under that key, and encrypted
//! data is bound to it, so the key becomes their account ID and nothing else has to change.

use std::collections::{HashMap, HashSet};

use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::{MAX_USERNAME_CHARS, PublicKeyBytes, Role, suggest_username};
use rusqlite::{Connection, OptionalExtension, params};
use tracing::info;

use super::{clean_display_name, immediate, role_to_db};
use crate::config::ServerError;

/// Label of the device a v8 identity came with.
const DEVICE_LABEL: &str = "First device";

/// Columns that hold an identity which owns something. Tables of games that never ran are absent.
const OWNER_COLUMNS: [(&str, &str); 11] = [
    ("messages", "sender_pubkey"),
    ("attachments", "uploader_pubkey"),
    ("avatars", "owner"),
    ("server_emojis", "owner"),
    ("reactions", "pubkey"),
    ("channel_reads", "pubkey"),
    ("mentions", "pubkey"),
    ("chat_receipts", "sender"),
    ("chickens", "pubkey"),
    ("race_tracks", "owner"),
    ("draw_word_lists", "owner"),
];

struct Identity {
    key: PublicKeyBytes,
    nickname: String,
    first_seen_ms: i64,
    last_seen_ms: i64,
    is_bot: bool,
}

fn has_table(conn: &Connection, table: &str) -> rusqlite::Result<bool> {
    conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
        [table],
        |r| r.get(0),
    )
}

fn has_bot_column(conn: &Connection) -> rusqlite::Result<bool> {
    let mut stmt = conn.prepare("PRAGMA table_info(known_peers)")?;
    let mut names = stmt.query_map([], |r| r.get::<_, String>(1))?;
    Ok(names.any(|name| name.is_ok_and(|name| name == "is_bot")))
}

fn known_peers(conn: &Connection) -> rusqlite::Result<Vec<Identity>> {
    let is_bot = if has_bot_column(conn)? { "is_bot" } else { "0" };
    conn.prepare(&format!(
        "SELECT pubkey, last_nickname, first_seen_ms, last_seen_ms, {is_bot} FROM known_peers
         WHERE length(pubkey) = 32 ORDER BY first_seen_ms, pubkey"
    ))?
    .query_map([], |r| {
        Ok(Identity {
            key: r.get(0)?,
            nickname: r.get(1)?,
            first_seen_ms: r.get(2)?,
            last_seen_ms: r.get(3)?,
            is_bot: r.get::<_, i64>(4)? != 0,
        })
    })?
    .collect()
}

/// Identities that own stored data but are not in `known_peers`.
fn forgotten_owners(
    conn: &Connection,
    known: &HashSet<PublicKeyBytes>,
    now_ms: i64,
) -> rusqlite::Result<Vec<Identity>> {
    let mut found = HashSet::new();
    for (table, column) in OWNER_COLUMNS {
        if !has_table(conn, table)? {
            continue;
        }
        let mut stmt = conn.prepare(&format!(
            "SELECT DISTINCT {column} FROM {table}
             WHERE typeof({column}) = 'blob' AND length({column}) = 32"
        ))?;
        for key in stmt.query_map([], |r| r.get::<_, PublicKeyBytes>(0))? {
            let key = key?;
            if !known.contains(&key) {
                found.insert(key);
            }
        }
    }
    let mut keys: Vec<_> = found.into_iter().collect();
    keys.sort_unstable();
    keys.into_iter()
        .map(|key| {
            let written: Option<(String, i64, i64)> = conn
                .query_row(
                    "SELECT sender_nickname, (SELECT MIN(created_at_ms) FROM messages
                                              WHERE sender_pubkey = ?1), created_at_ms
                     FROM messages WHERE sender_pubkey = ?1 ORDER BY id DESC LIMIT 1",
                    [key],
                    |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)),
                )
                .optional()?;
            let (nickname, first_seen_ms, last_seen_ms) = match written {
                Some(written) => written,
                None => {
                    let mentioned = conn
                        .query_row(
                            "SELECT nickname FROM mentions WHERE pubkey = ?1
                             ORDER BY message_id DESC LIMIT 1",
                            [key],
                            |r| r.get(0),
                        )
                        .optional()?;
                    (
                        mentioned.unwrap_or_else(|| "Member".to_string()),
                        now_ms,
                        now_ms,
                    )
                }
            };
            Ok(Identity {
                key,
                nickname,
                first_seen_ms,
                last_seen_ms,
                is_bot: false,
            })
        })
        .collect()
}

/// The suggested username, or the first free one with a number behind it. `next` remembers where
/// to continue for each suggestion.
fn free_username(
    nickname: &str,
    taken: &mut HashSet<String>,
    next: &mut HashMap<String, u32>,
) -> String {
    let base = suggest_username(nickname);
    let mut name = base.clone();
    let counter = next.entry(base.clone()).or_insert(2);
    while !taken.insert(name.to_ascii_lowercase()) {
        let suffix = counter.to_string();
        *counter += 1;
        // Usernames are ASCII, so any cut is a character boundary.
        let keep = base.len().min(MAX_USERNAME_CHARS - suffix.len());
        name = format!("{}{suffix}", &base[..keep]);
    }
    name
}

/// Turn every identity of a v8 database into an account whose ID is its public key, with that key
/// as its first device. Each import archives the table as `known_peers_v8`. A rollback to v8
/// creates a fresh `known_peers` table, so the import may run again.
///
/// `admin_fingerprints` is the old `admin_pubkeys` setting.
pub(crate) fn migrate_v8(
    conn: &Connection,
    admin_fingerprints: &[String],
    now_ms: i64,
) -> Result<(), ServerError> {
    if !has_table(conn, "known_peers")? {
        return Ok(());
    }
    let tx = immediate(conn)?;
    let mut identities = known_peers(&tx)?;
    let known = identities.iter().map(|i| i.key).collect();
    identities.extend(forgotten_owners(&tx, &known, now_ms)?);

    let mut existing = HashSet::new();
    let mut taken = HashSet::new();
    for row in tx
        .prepare("SELECT account_id, username FROM accounts")?
        .query_map([], |r| {
            Ok((r.get::<_, PublicKeyBytes>(0)?, r.get::<_, String>(1)?))
        })?
    {
        let (id, username) = row?;
        existing.insert(id);
        taken.insert(username.to_ascii_lowercase());
    }

    // A v8 rollback can write a paired device key into known_peers or an ownership
    // column. It already belongs to an account even if revoked or disabled. Never
    // turn it into another account (possibly an admin) on a subsequent upgrade.
    for key in tx
        .prepare("SELECT device_pubkey FROM account_devices")?
        .query_map([], |r| r.get::<_, PublicKeyBytes>(0))?
    {
        existing.insert(key?);
    }

    let mut next = HashMap::new();
    let mut added = 0u32;
    for identity in identities {
        // Only after going back to v8 and upgrading again.
        if existing.contains(&identity.key) {
            continue;
        }
        let fingerprint = format_pubkey_fingerprint(&identity.key);
        let role = if admin_fingerprints.iter().any(|f| f.trim() == fingerprint) {
            Role::Admin
        } else if identity.is_bot {
            Role::Bot
        } else {
            Role::Member
        };
        let username = free_username(&identity.nickname, &mut taken, &mut next);
        tx.execute(
            "INSERT INTO accounts (account_id, username, display_name, role, created_at_ms)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                identity.key,
                username,
                clean_display_name(&identity.nickname, &username),
                role_to_db(role),
                identity.first_seen_ms
            ],
        )?;
        tx.execute(
            "INSERT INTO account_devices
                 (device_pubkey, account_id, device_label, created_at_ms, last_seen_ms)
             VALUES (?1, ?1, ?2, ?3, ?4)",
            params![
                identity.key,
                DEVICE_LABEL,
                identity.first_seen_ms,
                identity.last_seen_ms
            ],
        )?;
        added += 1;
    }
    tx.execute_batch(
        "DROP TABLE IF EXISTS known_peers_v8;
         ALTER TABLE known_peers RENAME TO known_peers_v8;",
    )?;
    tx.commit()?;
    info!(
        accounts = added,
        "carried the members of a v8 server over to accounts"
    );
    Ok(())
}
