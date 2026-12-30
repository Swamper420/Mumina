//! Words and rows for the Account & Devices and Members & Invites tabs. Pure, so it is tested
//! without a window.

use mumina_protocol::{
    AccountId, AccountInfo, AccountRequest, DeviceInfo, InviteInfo, InviteKind, PublicKeyBytes,
    Role,
};

use crate::chat::format_time;
use crate::{AccountRow, DeviceRow, InviteRow};

const HOUR: u64 = 3600;
const DAY: u64 = 24 * HOUR;

/// How often a new invite works (`0` = without limit).
pub const USES: [(&str, u32); 5] = [
    ("Once", 1),
    ("5 times", 5),
    ("10 times", 10),
    ("25 times", 25),
    ("Without limit", 0),
];

pub const EXPIRIES: [(&str, Option<u64>); 5] = [
    ("1 hour", Some(HOUR)),
    ("1 day", Some(DAY)),
    ("7 days", Some(7 * DAY)),
    ("30 days", Some(30 * DAY)),
    ("Never", None),
];

pub const ROLES: [(&str, Role); 3] = [
    ("Member", Role::Member),
    ("Admin", Role::Admin),
    ("Bot", Role::Bot),
];

/// The invite the form describes, or why the server would not make it.
pub fn new_invite(role: i32, uses: i32, expiry: i32) -> Result<AccountRequest, &'static str> {
    fn pick<T: Copy>(list: &[(&str, T)], index: i32) -> Result<T, &'static str> {
        usize::try_from(index)
            .ok()
            .and_then(|i| list.get(i))
            .map(|(_, value)| *value)
            .ok_or("Choose what the invite allows.")
    }
    let role = pick(&ROLES, role)?;
    let max_uses = pick(&USES, uses)?;
    let expires_in_secs = pick(&EXPIRIES, expiry)?;
    if max_uses == 0 && expires_in_secs.is_none() {
        return Err("An invite without a use limit needs an expiry.");
    }
    Ok(AccountRequest::CreateInvite {
        kind: InviteKind::NewAccount { role },
        max_uses,
        expires_in_secs,
    })
}

/// A name for a list row: the key in hex.
pub fn row_id(id: &[u8; 32]) -> String {
    id.iter().map(|b| format!("{b:02x}")).collect()
}

/// `text` without surrounding space, cut to what the server takes.
pub fn clip(text: &str, max_chars: usize) -> String {
    let cut: String = text.trim().chars().take(max_chars).collect();
    cut.trim_end().to_string()
}

/// `<web_url>/#invite=...` or `#pair=...`: the part after `#` never reaches a web server's log.
pub fn web_link(base: &str, key: &str, secret: &str) -> String {
    format!("{}/#{key}={secret}", base.trim_end_matches('/'))
}

fn time(ms: u64) -> String {
    format_time(i64::try_from(ms).unwrap_or(i64::MAX))
}

pub fn device_row(d: &DeviceInfo) -> DeviceRow {
    let detail = if d.online {
        format!("Online now · linked {}", time(d.created_at_ms))
    } else {
        format!(
            "Last seen {} · linked {}",
            time(d.last_seen_ms),
            time(d.created_at_ms)
        )
    };
    DeviceRow {
        id: row_id(&d.pubkey).into(),
        label: device_name(d).into(),
        detail: detail.into(),
        online: d.online,
        current: d.current,
    }
}

pub fn device_name(d: &DeviceInfo) -> String {
    if d.label.trim().is_empty() {
        "Unnamed device".into()
    } else {
        d.label.clone()
    }
}

/// Whether an invite can still be used at `now_ms`.
pub fn is_open(invite: &InviteInfo, now_ms: u64) -> bool {
    (invite.max_uses == 0 || invite.uses < invite.max_uses)
        && invite.expires_at_ms.is_none_or(|at| at > now_ms)
}

fn username(accounts: &[AccountInfo], id: &AccountId) -> Option<String> {
    accounts
        .iter()
        .find(|a| a.account_id == *id)
        .map(|a| format!("@{}", a.username))
}

pub fn invite_title(invite: &InviteInfo, accounts: &[AccountInfo]) -> String {
    match &invite.kind {
        InviteKind::NewAccount { role: Role::Member } => "Member invite".into(),
        InviteKind::NewAccount { role: Role::Admin } => "Admin invite".into(),
        InviteKind::NewAccount { role: Role::Bot } => "Bot invite".into(),
        InviteKind::RecoverAccount { account_id } => match username(accounts, account_id) {
            Some(name) => format!("Recovery link for {name}"),
            None => "Recovery link".into(),
        },
    }
}

pub fn invite_row(invite: &InviteInfo, accounts: &[AccountInfo]) -> InviteRow {
    let uses = match (invite.max_uses, invite.uses) {
        (0, n) => format!("Used {n}×, no limit"),
        (1, _) => "Works once".into(),
        (max, n) => format!("Used {n} of {max}"),
    };
    let expiry = match invite.expires_at_ms {
        Some(at) => format!("expires {}", time(at)),
        None => "never expires".into(),
    };
    let maker = match &invite.created_by {
        Some(id) => username(accounts, id).map(|name| format!(" · by {name}")),
        None => Some(" · made on the server".into()),
    };
    InviteRow {
        id: invite.invite_id.clone().into(),
        title: invite_title(invite, accounts).into(),
        detail: format!("{uses} · {expiry}{}", maker.unwrap_or_default()).into(),
    }
}

/// Banned accounts last, then SuperUsers and admins first, then by name.
pub fn sort_accounts(accounts: &mut [AccountInfo]) {
    accounts.sort_by_cached_key(|a| {
        (
            a.disabled,
            !a.superuser,
            a.role != Role::Admin,
            a.display_name.to_lowercase(),
            a.account_id,
        )
    });
}

/// `superuser`: the reader is one.
pub fn account_row(a: &AccountInfo, own: Option<&AccountId>, superuser: bool) -> AccountRow {
    let devices = match a.device_count {
        1 => "1 device".to_string(),
        n => format!("{n} devices"),
    };
    let presence = match (a.online, a.last_seen_ms) {
        (true, _) => "online".to_string(),
        (false, 0) => "offline".to_string(),
        (false, at) => format!("last seen {}", time(at)),
    };
    AccountRow {
        id: row_id(&a.account_id).into(),
        name: a.display_name.clone().into(),
        username: a.username.clone().into(),
        detail: format!("{devices} · {presence}").into(),
        admin: a.role == Role::Admin,
        superuser: a.superuser,
        out_of_reach: a.superuser && !superuser,
        bot: a.role == Role::Bot,
        disabled: a.disabled,
        online: a.online,
        muted: a.muted,
        is_self: own == Some(&a.account_id),
    }
}

/// Something that takes a second look before it is sent.
#[derive(Clone)]
pub enum Action {
    RevokeDevice {
        device: PublicKeyBytes,
        label: String,
    },
    RevokeInvite {
        invite_id: String,
        title: String,
    },
    SetAdmin {
        account_id: AccountId,
        username: String,
        admin: bool,
    },
    SetSuperUser {
        account_id: AccountId,
        username: String,
        on: bool,
    },
    SetDisabled {
        account_id: AccountId,
        username: String,
        disabled: bool,
    },
    Recover {
        account_id: AccountId,
        username: String,
    },
    SignOut {
        account_id: AccountId,
        username: String,
    },
}

pub struct Question {
    pub title: &'static str,
    pub body: String,
    pub confirm: &'static str,
    pub danger: bool,
}

impl Action {
    pub fn question(&self) -> Question {
        let ask = |title, body, confirm, danger| Question {
            title,
            body,
            confirm,
            danger,
        };
        match self {
            Self::RevokeDevice { label, .. } => ask(
                "Revoke Device",
                format!(
                    "{label} is signed out at once and needs a new code to come back. Your messages and files stay."
                ),
                "Revoke",
                true,
            ),
            Self::RevokeInvite { title, .. } => ask(
                "Revoke Invite",
                format!("{title}: the link stops working. People who already joined with it stay."),
                "Revoke",
                true,
            ),
            Self::SetAdmin {
                username,
                admin: true,
                ..
            } => ask(
                "Make Admin",
                format!(
                    "@{username} will be able to invite, ban, mute and move everyone, and to make other admins."
                ),
                "Make Admin",
                false,
            ),
            Self::SetAdmin { username, .. } => ask(
                "Remove Admin",
                format!("@{username} becomes a regular member."),
                "Remove Admin",
                true,
            ),
            Self::SetSuperUser {
                username, on: true, ..
            } => ask(
                "Make SuperUser",
                format!(
                    "@{username} will be able to change every setting of the server, install updates, delete backups and files, and make and remove other SuperUsers, also you."
                ),
                "Make SuperUser",
                true,
            ),
            Self::SetSuperUser { username, .. } => ask(
                "Remove SuperUser",
                format!("@{username} stays an admin, but cannot run the server anymore."),
                "Remove",
                true,
            ),
            Self::SetDisabled {
                username,
                disabled: true,
                ..
            } => ask(
                "Ban Account",
                format!(
                    "@{username} is disconnected on every device and cannot come back until an admin unbans them. Their messages stay."
                ),
                "Ban",
                true,
            ),
            Self::SetDisabled { username, .. } => ask(
                "Unban Account",
                format!("@{username} can connect again."),
                "Unban",
                false,
            ),
            Self::SignOut { username, .. } => ask(
                "Sign Out Member",
                format!(
                    "Every device of @{username} is removed and disconnected at once, and invites they made stop working. They need a link from Recover to come back. Their messages stay."
                ),
                "Sign Out",
                true,
            ),
            Self::Recover { username, .. } => ask(
                "Recover Account",
                format!(
                    "This makes a link that signs a new device in as @{username}. It works once, for a day. Send it only to them: whoever opens it gets the account."
                ),
                "Create Link",
                false,
            ),
        }
    }

    pub fn into_request(self) -> AccountRequest {
        match self {
            Self::RevokeDevice { device, .. } => AccountRequest::RevokeDevice { device },
            Self::RevokeInvite { invite_id, .. } => AccountRequest::RevokeInvite { invite_id },
            Self::SetAdmin {
                account_id, admin, ..
            } => AccountRequest::SetRole {
                account_id,
                role: if admin { Role::Admin } else { Role::Member },
            },
            Self::SetSuperUser { account_id, on, .. } => {
                AccountRequest::SetSuperUser { account_id, on }
            }
            Self::SetDisabled {
                account_id,
                disabled,
                ..
            } => AccountRequest::SetDisabled {
                account_id,
                disabled,
            },
            Self::SignOut { account_id, .. } => AccountRequest::SignOutAccount { account_id },
            Self::Recover { account_id, .. } => AccountRequest::CreateInvite {
                kind: InviteKind::RecoverAccount { account_id },
                max_uses: 1,
                expires_in_secs: Some(DAY),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn account(id: u8, name: &str, role: Role) -> AccountInfo {
        AccountInfo {
            account_id: [id; 32],
            username: name.to_lowercase(),
            display_name: name.into(),
            role,
            superuser: false,
            created_at_ms: 0,
            disabled: false,
            device_count: 1,
            online: false,
            muted: false,
            last_seen_ms: 0,
        }
    }

    fn invite(max_uses: u32, uses: u32, expires_at_ms: Option<u64>) -> InviteInfo {
        InviteInfo {
            invite_id: "i1".into(),
            kind: InviteKind::NewAccount { role: Role::Member },
            created_by: Some([1; 32]),
            max_uses,
            uses,
            created_at_ms: 0,
            expires_at_ms,
        }
    }

    #[test]
    fn unlimited_invites_need_an_expiry() {
        assert!(new_invite(0, 4, 4).is_err());
        assert!(new_invite(0, 9, 0).is_err());
        assert_eq!(
            new_invite(2, 0, 4),
            Ok(AccountRequest::CreateInvite {
                kind: InviteKind::NewAccount { role: Role::Bot },
                max_uses: 1,
                expires_in_secs: None,
            })
        );
    }

    #[test]
    fn invites_close_when_used_up_or_expired() {
        assert!(is_open(&invite(1, 0, None), 5));
        assert!(!is_open(&invite(1, 1, None), 5));
        assert!(is_open(&invite(0, 99, Some(6)), 5));
        assert!(!is_open(&invite(0, 0, Some(5)), 5));
    }

    #[test]
    fn rows_name_people_by_username() {
        let mut accounts = vec![
            account(3, "Zed", Role::Member),
            account(1, "Terry", Role::Admin),
            account(2, "Anna", Role::Member),
        ];
        accounts.push(AccountInfo {
            disabled: true,
            ..account(4, "Aaron", Role::Admin)
        });
        sort_accounts(&mut accounts);
        let names: Vec<_> = accounts.iter().map(|a| a.display_name.as_str()).collect();
        assert_eq!(names, ["Terry", "Anna", "Zed", "Aaron"]);

        let row = invite_row(&invite(5, 2, None), &accounts);
        assert_eq!(row.detail, "Used 2 of 5 · never expires · by @terry");
        let recovery = InviteInfo {
            kind: InviteKind::RecoverAccount {
                account_id: [2; 32],
            },
            ..invite(1, 0, None)
        };
        assert_eq!(
            invite_title(&recovery, &accounts),
            "Recovery link for @anna"
        );
        assert!(account_row(&accounts[0], Some(&[1; 32]), false).is_self);
        assert_eq!(
            account_row(&accounts[1], None, false).detail,
            "1 device · offline"
        );
        accounts[1].last_seen_ms = 1_800_000_000_000;
        accounts[1].muted = true;
        let row = account_row(&accounts[1], None, false);
        assert!(row.detail.contains("last seen 20"), "{}", row.detail);
        assert!(row.muted && !row.is_self);

        accounts[2].superuser = true;
        accounts[2].role = Role::Admin;
        assert!(account_row(&accounts[2], None, false).out_of_reach);
        assert!(!account_row(&accounts[2], None, true).out_of_reach);
        sort_accounts(&mut accounts);
        assert_eq!(accounts[0].display_name, "Zed", "SuperUsers come first");
    }

    #[test]
    fn links_for_browsers_keep_the_secret_after_the_hash() {
        assert_eq!(
            web_link("https://a.example/", "invite", "to-ken"),
            "https://a.example/#invite=to-ken"
        );
        assert_eq!(
            web_link("https://a.example:7443", "pair", "K7M9P4X2"),
            "https://a.example:7443/#pair=K7M9P4X2"
        );
    }

    #[test]
    fn names_are_cut_to_the_limit() {
        assert_eq!(clip("  Öljy  ", 32), "Öljy");
        assert_eq!(clip("ab cd", 3), "ab");
    }
}
