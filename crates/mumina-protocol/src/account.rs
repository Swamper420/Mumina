//! Accounts, enrolled devices, invites and device pairing (protocol v9).
//!
//! An account is a random 32-byte [`AccountId`] on the server. Each of its devices has its own
//! Ed25519 key, which never leaves the device. There are no passwords.

use serde::{Deserialize, Serialize};

use crate::PublicKeyBytes;

/// Stable account identifier. Random for accounts made by v9; accounts carried over from a v8
/// server keep their old public key as the ID, so everything stored under it stays theirs.
pub type AccountId = [u8; 32];

pub const MIN_USERNAME_CHARS: usize = 2;
pub const MAX_USERNAME_CHARS: usize = 32;
pub const MAX_DISPLAY_NAME_CHARS: usize = 32;
pub const MAX_DEVICE_LABEL_CHARS: usize = 40;

/// Lifetime of a device pairing code.
pub const PAIRING_TTL_SECS: u32 = 300;
/// Characters of a pairing code without its dash (8 × 5 bits = 40 bits).
pub const PAIRING_CODE_CHARS: usize = 8;
/// Crockford Base32: no I, L, O or U.
pub const PAIRING_ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Role {
    Member,
    Admin,
    Bot,
}

/// How a device proves which account it belongs to. The device key itself is always proven by
/// the challenge signature next to it in `ClientAuth`.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthCredential {
    /// The device key is already enrolled.
    EnrolledDevice,
    /// First device of a new account, or a new device for the account a recovery invite names
    /// (`username` and `display_name` are ignored then).
    RedeemInvite {
        token: String,
        username: String,
        display_name: String,
        device_label: String,
    },
    /// Add this device to the account that showed the code.
    PairDevice { code: String, device_label: String },
}

/// Never prints the invite token or pairing code.
impl std::fmt::Debug for AuthCredential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::EnrolledDevice => "EnrolledDevice",
            Self::RedeemInvite { .. } => "RedeemInvite(..)",
            Self::PairDevice { .. } => "PairDevice(..)",
        })
    }
}

/// Machine-readable reason of an `AuthErr`, so a client can show the right next step.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum AuthErrorCode {
    #[default]
    Other,
    /// The device key is unknown (or was revoked): an invite or a pairing code is needed.
    NotEnrolled,
    /// Unknown, used up, expired or revoked. Deliberately not told apart.
    InvalidInvite,
    /// Unknown, used or expired. Deliberately not told apart.
    InvalidPairingCode,
    UsernameTaken,
    InvalidUsername,
    AccountDisabled,
    TooManyAttempts,
    ServerFull,
}

/// What this server offers, sent in `AuthOk`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerCapabilities {
    /// The server has an arcade (`StreamKind::Arcade`), even if no game is in it.
    pub arcade: bool,
    /// Members may create member invites.
    pub member_invites: bool,
    /// Base URL of the web client, when the server hosts one.
    pub web_url: Option<String>,
    /// No account is an admin, so everyone may manage channels.
    pub open_channels: bool,
    /// The most a screen share may send, in kbit/s, when the server sets a limit.
    pub max_screen_share_bitrate_kbps: Option<u32>,
    /// The largest upload right now. `ServerHello` names the one at sign-in.
    pub max_upload_bytes: Option<u64>,
    /// SuperUsers can run the server from here (`StreamKind::ServerAdmin`,
    /// [`AccountRequest::SetSuperUser`]).
    pub server_admin: bool,
    /// Something everyone should know now.
    pub notice: Option<ServerNotice>,
}

/// E.g. that the server is about to restart.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerNotice {
    pub text: String,
    /// Seconds left when this was sent, if it is known when it happens.
    pub restart_in_secs: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceInfo {
    pub pubkey: PublicKeyBytes,
    pub label: String,
    pub created_at_ms: u64,
    pub last_seen_ms: u64,
    pub online: bool,
    /// The device that asked.
    pub current: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AccountInfo {
    pub account_id: AccountId,
    pub username: String,
    pub display_name: String,
    pub role: Role,
    pub created_at_ms: u64,
    pub disabled: bool,
    pub device_count: u32,
    pub online: bool,
    /// Muted by an admin, on every device and until an admin undoes it.
    #[serde(default)]
    pub muted: bool,
    /// When one of its devices last came or went. `0` when it has none.
    #[serde(default)]
    pub last_seen_ms: u64,
    /// Runs the server itself. The role is `Admin` then.
    #[serde(default)]
    pub superuser: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InviteKind {
    NewAccount { role: Role },
    RecoverAccount { account_id: AccountId },
}

/// An invite as listed. The token is only ever sent once, in [`AccountEvent::InviteCreated`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteInfo {
    pub invite_id: String,
    pub kind: InviteKind,
    /// `None` when made with the server's command line.
    pub created_by: Option<AccountId>,
    /// `0` = unlimited until it expires.
    pub max_uses: u32,
    pub uses: u32,
    pub created_at_ms: u64,
    pub expires_at_ms: Option<u64>,
}

/// Client -> server, on the control stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountRequest {
    SetDisplayName {
        display_name: String,
    },
    ListDevices,
    RenameDevice {
        device: PublicKeyBytes,
        label: String,
    },
    /// Remove one of your own devices and disconnect it.
    RevokeDevice {
        device: PublicKeyBytes,
    },
    /// Replaces an earlier, unused code of the same account.
    CreateDevicePairing,
    CancelDevicePairing,
    ListInvites,
    CreateInvite {
        kind: InviteKind,
        /// `0` = unlimited, which needs an expiry.
        max_uses: u32,
        expires_in_secs: Option<u64>,
    },
    RevokeInvite {
        invite_id: String,
    },
    /// Admin only, like everything below.
    ListAccounts,
    SetRole {
        account_id: AccountId,
        role: Role,
    },
    SetDisabled {
        account_id: AccountId,
        disabled: bool,
    },
    /// Mute or unmute an account at the SFU, online or not.
    SetMuted {
        account_id: AccountId,
        muted: bool,
    },
    /// Change the display name of somebody else.
    RenameAccount {
        account_id: AccountId,
        display_name: String,
    },
    /// Remove every device of somebody else, e.g. after a phone was stolen. A recovery invite
    /// lets them back in.
    SignOutAccount {
        account_id: AccountId,
    },
    /// SuperUser only: let an account run the server, or not anymore. Only for servers with
    /// `ServerCapabilities::server_admin`: others do not know this request.
    SetSuperUser {
        account_id: AccountId,
        on: bool,
    },
}

/// Server -> client, on the control stream. Lists are sent on request and again on change to
/// every session that may see them.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum AccountEvent {
    Devices(Vec<DeviceInfo>),
    /// `code` is formatted `XXXX-XXXX`.
    PairingCreated {
        code: String,
        expires_in_secs: u32,
    },
    Invites(Vec<InviteInfo>),
    InviteCreated {
        invite: InviteInfo,
        token: String,
    },
    Accounts(Vec<AccountInfo>),
    Error {
        message: String,
    },
}

/// Never prints an invite token or pairing code.
impl std::fmt::Debug for AccountEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Devices(list) => f.debug_tuple("Devices").field(list).finish(),
            Self::PairingCreated { .. } => f.write_str("PairingCreated(..)"),
            Self::Invites(list) => f.debug_tuple("Invites").field(list).finish(),
            Self::InviteCreated { invite, .. } => f
                .debug_struct("InviteCreated")
                .field("invite", invite)
                .finish_non_exhaustive(),
            Self::Accounts(list) => f.debug_tuple("Accounts").field(list).finish(),
            Self::Error { message } => f.debug_tuple("Error").field(message).finish(),
        }
    }
}

/// A username is 2–32 ASCII letters, digits, `_`, `-` or `.`, starting with a letter or digit.
/// Servers compare usernames without regard to case.
#[must_use]
pub fn is_valid_username(name: &str) -> bool {
    (MIN_USERNAME_CHARS..=MAX_USERNAME_CHARS).contains(&name.len())
        && name.as_bytes()[0].is_ascii_alphanumeric()
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}

/// A valid username close to a display name, for prefilling the invite dialog and for accounts
/// carried over from v8. The caller still has to make it unique.
#[must_use]
pub fn suggest_username(display_name: &str) -> String {
    let mut out = String::new();
    for c in display_name.chars() {
        let c = match c {
            c if c.is_ascii_alphanumeric() => c.to_ascii_lowercase(),
            'ä' | 'Ä' | 'å' | 'Å' | 'á' | 'à' | 'â' => 'a',
            'ö' | 'Ö' | 'ó' | 'ò' | 'ô' | 'õ' | 'ø' | 'Ø' => 'o',
            'é' | 'è' | 'ê' | 'ë' | 'É' => 'e',
            'ü' | 'Ü' | 'ú' | 'ù' | 'û' => 'u',
            ' ' | '_' | '-' | '.' if !out.is_empty() && !out.ends_with('_') => '_',
            _ => continue,
        };
        if out.len() == MAX_USERNAME_CHARS {
            break;
        }
        out.push(c);
    }
    let trimmed = out.trim_end_matches('_');
    if trimmed.len() < MIN_USERNAME_CHARS {
        "user".to_string()
    } else {
        trimmed.to_string()
    }
}

/// Canonical form of a typed pairing code: upper case, no dash or spaces, with the look-alikes
/// Crockford defines (`O` = 0, `I` and `L` = 1). `None` if it cannot be a code.
#[must_use]
pub fn normalize_pairing_code(input: &str) -> Option<String> {
    let mut out = String::with_capacity(PAIRING_CODE_CHARS);
    for c in input.chars() {
        let c = match c.to_ascii_uppercase() {
            '-' | ' ' => continue,
            'O' => '0',
            'I' | 'L' => '1',
            c => c,
        };
        if !c.is_ascii() || !PAIRING_ALPHABET.contains(&(c as u8)) {
            return None;
        }
        out.push(c);
    }
    (out.len() == PAIRING_CODE_CHARS).then_some(out)
}

/// `XXXXXXXX` as shown to people: `XXXX-XXXX`.
#[must_use]
pub fn format_pairing_code(code: &str) -> String {
    match (code.get(..4), code.get(4..)) {
        (Some(a), Some(b)) if !b.is_empty() => format!("{a}-{b}"),
        _ => code.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn usernames() {
        for ok in ["terry", "Al", "a.b-c_9", "7up", &"x".repeat(32)] {
            assert!(is_valid_username(ok), "{ok}");
        }
        for bad in [
            "",
            "a",
            "_x",
            ".x",
            "two words",
            "pöllö",
            "a@b",
            &"x".repeat(33),
        ] {
            assert!(!is_valid_username(bad), "{bad}");
        }
    }

    #[test]
    fn suggested_usernames_are_valid() {
        for (name, want) in [
            ("Terry", "terry"),
            ("Iso Pöllö", "iso_pollo"),
            ("  --Mr. X--  ", "mr_x"),
            ("日本", "user"),
            ("é", "user"),
            ("", "user"),
        ] {
            assert_eq!(suggest_username(name), want, "{name:?}");
        }
        for name in ["_____", "a ".repeat(40).as_str(), &"ä".repeat(50)] {
            assert!(is_valid_username(&suggest_username(name)), "{name:?}");
        }
    }

    #[test]
    fn pairing_codes_forgive_typing() {
        for typed in ["K7M9-P4X0", "k7m9p4x0", " k7m9 p4xo "] {
            assert_eq!(normalize_pairing_code(typed).as_deref(), Some("K7M9P4X0"));
        }
        assert_eq!(
            normalize_pairing_code("il00-0000").as_deref(),
            Some("11000000")
        );
        for bad in ["", "K7M9-P4X", "K7M9-P4X22", "K7M9-P4XU", "K7M9-P4Xé"] {
            assert_eq!(normalize_pairing_code(bad), None, "{bad}");
        }
        assert_eq!(format_pairing_code("K7M9P4X2"), "K7M9-P4X2");
    }

    #[test]
    fn secrets_stay_out_of_debug_output() {
        let auth = AuthCredential::RedeemInvite {
            token: "s3cret".into(),
            username: "terry".into(),
            display_name: "Terry".into(),
            device_label: "PC".into(),
        };
        let code = AccountEvent::PairingCreated {
            code: "K7M9-P4X2".into(),
            expires_in_secs: PAIRING_TTL_SECS,
        };
        assert!(!format!("{auth:?}").contains("s3cret"));
        assert!(!format!("{code:?}").contains("K7M9"));
    }
}
