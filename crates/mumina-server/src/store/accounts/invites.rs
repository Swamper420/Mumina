//! Invites: tokens that create an account, or add a device to one that lost all of its own.
//!
//! Only the SHA-256 of a token is stored. Tokens are 256 random bits, so a plain hash is enough.

use std::time::Duration;

use mumina_crypto::random_bytes;
use mumina_protocol::{
    AccountId, AuthErrorCode, InviteInfo, InviteKind, PublicKeyBytes, Role, is_valid_username,
};
use rusqlite::{Connection, OptionalExtension, Row, params};
use sha2::{Digest, Sha256};

use super::super::{ServerStore, unix_now_ms};
use super::{
    Account, AuthFailure, Login, account, account_by_username, clean_display_name, enroll,
    enrolled_account, found, immediate, millis, role_from_db, role_to_db, touch_device,
};
use crate::config::ServerError;

const KIND_NEW_ACCOUNT: i64 = 0;
const KIND_RECOVER: i64 = 1;

const TOKEN_BYTES: usize = 32;

/// Longest lifetime of an invite that expires.
const MAX_LIFETIME: Duration = Duration::from_secs(366 * 24 * 60 * 60);

/// Open invites one account may have at a time.
const MAX_OPEN_PER_ACCOUNT: u32 = 50;

/// Invites that can no longer be used are deleted after this long.
const KEEP_DEAD_MS: i64 = 30 * 24 * 60 * 60 * 1000;

/// An invite that still works, at `?1` = now.
const OPEN: &str = "revoked_at_ms IS NULL AND (expires_at_ms IS NULL OR expires_at_ms > ?1)
     AND (max_uses = 0 OR uses < max_uses)";

const INVITE_COLUMNS: &str = "invite_id, kind, role, target_account, created_by, max_uses, uses,
     created_at_ms, expires_at_ms";

fn random_hex<const N: usize>() -> String {
    hex::encode(random_bytes::<N>())
}

/// Digest of a typed or pasted token, `None` if it cannot be one.
fn token_digest(token: &str) -> Option<[u8; 32]> {
    let raw: [u8; TOKEN_BYTES] = hex::decode(token.trim()).ok()?.try_into().ok()?;
    Some(Sha256::digest(hex::encode(raw)).into())
}

fn read_invite(row: &Row<'_>) -> rusqlite::Result<InviteInfo> {
    let kind = if row.get::<_, i64>(1)? == KIND_RECOVER {
        InviteKind::RecoverAccount {
            account_id: row.get(3)?,
        }
    } else {
        InviteKind::NewAccount {
            role: role_from_db(row.get::<_, Option<i64>>(2)?.unwrap_or_default()),
        }
    };
    Ok(InviteInfo {
        invite_id: row.get(0)?,
        kind,
        created_by: row.get(4)?,
        max_uses: row.get(5)?,
        uses: row.get(6)?,
        created_at_ms: millis(row.get(7)?),
        expires_at_ms: row.get::<_, Option<i64>>(8)?.map(millis),
    })
}

/// Create an invite and return it with its token, which is not stored and cannot be shown again.
/// The caller has checked that `created_by` may do this.
pub(crate) fn create_invite(
    conn: &Connection,
    kind: &InviteKind,
    created_by: Option<&AccountId>,
    max_uses: u32,
    expires_in: Option<Duration>,
    now_ms: i64,
) -> Result<(InviteInfo, String), ServerError> {
    let refuse = |message: &str| Err(ServerError::Store(message.to_string()));
    if max_uses == 0 && expires_in.is_none() {
        return refuse("An invite without a use limit needs an expiry.");
    }
    if expires_in.is_some_and(|d| d < Duration::from_secs(1) || d > MAX_LIFETIME) {
        return refuse("An invite can last from a second to a year.");
    }
    let tx = immediate(conn)?;
    let (kind_db, role, target) = match kind {
        InviteKind::NewAccount { role } => (KIND_NEW_ACCOUNT, Some(role_to_db(*role)), None),
        InviteKind::RecoverAccount { account_id } => {
            if account(&tx, account_id)?.is_none() {
                return refuse("Unknown account.");
            }
            if max_uses != 1 {
                return refuse("A recovery invite works once.");
            }
            (KIND_RECOVER, None, Some(account_id))
        }
    };
    tx.execute(
        "DELETE FROM invites WHERE COALESCE(revoked_at_ms, expires_at_ms) < ?1
            OR (max_uses > 0 AND uses >= max_uses AND created_at_ms < ?1)",
        [now_ms - KEEP_DEAD_MS],
    )?;
    if let Some(creator) = created_by {
        let open: u32 = tx.query_row(
            &format!("SELECT COUNT(*) FROM invites WHERE {OPEN} AND created_by = ?2"),
            params![now_ms, creator],
            |r| r.get(0),
        )?;
        if open >= MAX_OPEN_PER_ACCOUNT {
            return refuse("You have too many open invites. Revoke some first.");
        }
    }
    let token = random_hex::<TOKEN_BYTES>();
    let digest = token_digest(&token)
        .ok_or_else(|| ServerError::Store("could not create an invite token".into()))?;
    let invite_id = random_hex::<4>();
    let expires_at_ms =
        expires_in.map(|d| now_ms.saturating_add(i64::try_from(d.as_millis()).unwrap_or(i64::MAX)));
    tx.execute(
        "INSERT INTO invites (invite_id, token_sha256, kind, role, target_account, created_by,
                              max_uses, expires_at_ms, created_at_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
        params![
            invite_id,
            digest,
            kind_db,
            role,
            target,
            created_by,
            max_uses,
            expires_at_ms,
            now_ms
        ],
    )?;
    tx.commit()?;
    let info = InviteInfo {
        invite_id,
        kind: kind.clone(),
        created_by: created_by.copied(),
        max_uses,
        uses: 0,
        created_at_ms: millis(now_ms),
        expires_at_ms: expires_at_ms.map(millis),
    };
    Ok((info, token))
}

/// Open invites, newest first: everyone's, or only those `created_by` made.
pub(crate) fn list_invites(
    conn: &Connection,
    created_by: Option<&AccountId>,
    now_ms: i64,
) -> rusqlite::Result<Vec<InviteInfo>> {
    conn.prepare_cached(&format!(
        "SELECT {INVITE_COLUMNS} FROM invites
         WHERE {OPEN} AND (?2 IS NULL OR created_by = ?2) ORDER BY created_at_ms DESC, invite_id"
    ))?
    .query_map(params![now_ms, created_by], read_invite)?
    .collect()
}

/// Revoke an open invite: anyone's, or only one that `created_by` made.
pub(crate) fn revoke_invite(
    conn: &Connection,
    invite_id: &str,
    created_by: Option<&AccountId>,
    now_ms: i64,
) -> Result<(), ServerError> {
    let changed = conn.execute(
        &format!(
            "UPDATE invites SET revoked_at_ms = ?1
             WHERE {OPEN} AND invite_id = ?2 AND (?3 IS NULL OR created_by = ?3)"
        ),
        params![now_ms, invite_id, created_by],
    )?;
    found(changed, "invite")
}

pub(crate) fn revoke_invites_of_account(
    conn: &Connection,
    created_by: &AccountId,
    now_ms: i64,
) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE invites SET revoked_at_ms = ?1 WHERE created_by = ?2 AND revoked_at_ms IS NULL",
        params![now_ms, created_by],
    )?;
    Ok(())
}

/// What a device sends to use an invite.
pub(crate) struct Redemption {
    pub(crate) token: String,
    pub(crate) device: PublicKeyBytes,
    pub(crate) username: String,
    pub(crate) display_name: String,
    pub(crate) device_label: String,
}

/// Use an invite. Counting the use, making the account and enrolling the device happen together
/// or not at all, so a refused username leaves the invite as it was.
///
/// A device that already has an account here is logged in to it instead of making a second one:
/// it may be repeating a request whose answer got lost.
pub(crate) fn redeem_invite(
    conn: &Connection,
    request: &Redemption,
    allow_bots: bool,
    now_ms: i64,
) -> Result<Login, AuthFailure> {
    let tx = immediate(conn)?;
    let enrolled = enrolled_account(&tx, &request.device)?;
    let invite = match token_digest(&request.token) {
        Some(digest) => tx
            .query_row(
                &format!("SELECT {INVITE_COLUMNS} FROM invites WHERE {OPEN} AND token_sha256 = ?2"),
                params![now_ms, digest],
                read_invite,
            )
            .optional()?,
        None => None,
    };
    let account = match (invite.as_ref().map(|i| &i.kind), enrolled) {
        (None, None) => return Err(AuthFailure::refused(AuthErrorCode::InvalidInvite)),
        (None | Some(InviteKind::NewAccount { .. }), Some((account, device_label))) => {
            if account.role == Role::Bot && !allow_bots {
                return Err(AuthFailure::BOTS);
            }
            touch_device(&tx, &request.device, now_ms)?;
            tx.commit()?;
            return Ok(Login {
                account,
                device_label,
                enrolled_now: false,
            });
        }
        (Some(InviteKind::RecoverAccount { account_id }), _) => {
            let account = account(&tx, account_id)?
                .ok_or(AuthFailure::refused(AuthErrorCode::InvalidInvite))?;
            if account.disabled {
                return Err(AuthFailure::refused(AuthErrorCode::AccountDisabled));
            }
            account
        }
        (Some(InviteKind::NewAccount { role }), None) => {
            let username = request.username.trim();
            if !is_valid_username(username) {
                return Err(AuthFailure::refused(AuthErrorCode::InvalidUsername));
            }
            if account_by_username(&tx, username)?.is_some() {
                return Err(AuthFailure::refused(AuthErrorCode::UsernameTaken));
            }
            // The invite that `mumina-server init` prints is for whoever sets the server up.
            let first: bool =
                tx.query_row("SELECT NOT EXISTS(SELECT 1 FROM accounts)", [], |r| {
                    r.get(0)
                })?;
            let by_command_line = invite.as_ref().is_some_and(|i| i.created_by.is_none());
            let id = random_bytes();
            let account = Account {
                id,
                username: username.to_string(),
                display_name: clean_display_name(&request.display_name, username),
                role: *role,
                disabled: false,
                muted: false,
                superuser: first && by_command_line && *role == Role::Admin,
            };
            tx.execute(
                "INSERT INTO accounts
                     (account_id, username, display_name, role, created_at_ms, superuser)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    account.id,
                    account.username,
                    account.display_name,
                    role_to_db(account.role),
                    now_ms,
                    account.superuser
                ],
            )?;
            account
        }
    };
    if account.role == Role::Bot && !allow_bots {
        return Err(AuthFailure::BOTS);
    }
    let device_label = enroll(
        &tx,
        &account.id,
        &request.device,
        &request.device_label,
        now_ms,
    )?;
    if let Some(invite) = &invite {
        tx.execute(
            "UPDATE invites SET uses = uses + 1 WHERE invite_id = ?1",
            [&invite.invite_id],
        )?;
    }
    tx.commit()?;
    Ok(Login {
        account,
        device_label,
        enrolled_now: true,
    })
}

impl ServerStore {
    /// Create an invite and return it with its token. The token is shown only here: the database
    /// keeps its hash.
    ///
    /// # Errors
    /// An unlimited invite without an expiry, an unknown account to recover, or database failure.
    pub async fn create_invite(
        &self,
        kind: InviteKind,
        created_by: Option<AccountId>,
        max_uses: u32,
        expires_in: Option<Duration>,
    ) -> Result<(InviteInfo, String), ServerError> {
        self.accounts_db(move |conn, now| {
            create_invite(conn, &kind, created_by.as_ref(), max_uses, expires_in, now)
        })
        .await
    }

    /// [`Self::create_invite`] for callers outside the async runtime. Blocking.
    pub(crate) fn create_invite_sync(
        &self,
        kind: &InviteKind,
        created_by: Option<&AccountId>,
        max_uses: u32,
        expires_in: Option<Duration>,
    ) -> Result<(InviteInfo, String), ServerError> {
        let conn = self
            .inner
            .conn
            .lock()
            .map_err(|_| ServerError::Store("sqlite mutex poisoned".into()))?;
        create_invite(&conn, kind, created_by, max_uses, expires_in, unix_now_ms())
    }
}
