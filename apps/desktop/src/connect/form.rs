//! What the Connect dialog makes of its fields: addresses, invite and pairing links, usernames,
//! and the next step after a server turned this device away. No UI, no secrets in messages.

use mumina_client_core::{ConnectCredential, InviteSecret, InviteUri, parse_invite_uri};
use mumina_protocol::{AuthErrorCode, is_valid_username, normalize_pairing_code};

use crate::ConnectKind;

pub const DEFAULT_PORT: u16 = 7474;
const SCHEME: &str = "mumina://";

/// `host`, `host:port`, `[v6]:port` as people type them (default port omitted).
pub fn format_address(host: &str, port: u16) -> String {
    if port == DEFAULT_PORT {
        host.to_string()
    } else if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

/// Accepts `host`, `host:port`, `[v6]:port`, a bare IPv6 address, or a `mumina://` link.
pub fn resolve_address(raw: &str) -> Result<InviteUri, String> {
    let text = raw.trim();
    if text.is_empty() {
        return Err("Enter a server address or invite link.".into());
    }
    if is_web_link(text) {
        return Err("That link is for a web browser. Open it there, or ask for the link that starts with mumina://.".into());
    }
    let rest = match text.get(..SCHEME.len()) {
        Some(scheme) if scheme.eq_ignore_ascii_case(SCHEME) => &text[SCHEME.len()..],
        _ => text,
    };
    parse_invite_uri(&format!("{SCHEME}{rest}")).map_err(|e| e.to_string())
}

fn is_web_link(text: &str) -> bool {
    ["https://", "http://"].iter().any(|scheme| {
        text.get(..scheme.len())
            .is_some_and(|s| s.eq_ignore_ascii_case(scheme))
    })
}

/// What the dialog asks for while `address` is in its field.
pub fn kind(address: &str) -> ConnectKind {
    match resolve_address(address).ok().and_then(|link| link.secret) {
        Some(InviteSecret::Invite(_)) => ConnectKind::Invite,
        Some(InviteSecret::Pair(_)) => ConnectKind::Pair,
        None => ConnectKind::Server,
    }
}

/// Why `name` cannot be a username; empty when it can.
pub fn username_problem(name: &str) -> &'static str {
    let name = name.trim();
    if name.is_empty() {
        "Pick a username."
    } else if !is_valid_username(name) {
        "Use 2 to 32 letters (a-z), digits, dots, dashes or underscores, starting with a letter or digit."
    } else {
        ""
    }
}

/// Why `code` cannot be a pairing code; empty when it can, or when nothing is typed yet.
pub fn code_problem(code: &str) -> &'static str {
    if code.trim().is_empty() || normalize_pairing_code(code).is_some() {
        ""
    } else {
        "A code has 8 letters and digits, like K7M9-P4X2."
    }
}

/// The dialog's fields when Connect is pressed.
#[derive(Default)]
pub struct Form {
    pub address: String,
    pub username: String,
    pub display_name: String,
    /// Empty when the code field is hidden.
    pub code: String,
    pub fingerprint: String,
}

/// A connection attempt, kept whole while the user looks at the server's certificate.
#[derive(Clone)]
pub struct Attempt {
    pub address: String,
    pub credential: ConnectCredential,
    pub label: Option<String>,
}

impl Form {
    /// The address, how to sign in, and the certificate fingerprint to expect.
    pub fn plan(&self) -> Result<(String, ConnectCredential, Option<String>), String> {
        let link = resolve_address(&self.address)?;
        let credential = match link.secret {
            Some(InviteSecret::Invite(token)) => {
                let username = self.username.trim();
                let problem = username_problem(username);
                if !problem.is_empty() {
                    return Err(problem.into());
                }
                let display_name = self.display_name.trim();
                ConnectCredential::Invite {
                    token,
                    username: username.to_string(),
                    display_name: if display_name.is_empty() {
                        username.to_string()
                    } else {
                        display_name.to_string()
                    },
                }
            }
            Some(InviteSecret::Pair(code)) => ConnectCredential::Pair { code },
            None if self.code.trim().is_empty() => ConnectCredential::Enrolled,
            None => ConnectCredential::Pair {
                code: normalize_pairing_code(&self.code)
                    .ok_or_else(|| code_problem(&self.code).to_string())?,
            },
        };
        let typed = self.fingerprint.trim();
        let expected = if typed.is_empty() {
            link.fingerprint
        } else {
            Some(typed.to_string())
        };
        Ok((link.address, credential, expected))
    }
}

/// Where the dialog shows what a rejected sign-in means.
#[derive(Debug, PartialEq, Eq)]
pub enum NextStep {
    /// This device is new here: explain, and offer the code field.
    Enroll(String),
    /// Under the username field; everything typed stays.
    Username(String),
    Error(String),
}

/// Plain words for an `AuthErrorCode`, and what to do about it.
pub fn next_step(code: AuthErrorCode, reason: &str, username: &str) -> NextStep {
    let text = |s: &str| NextStep::Error(s.to_string());
    match code {
        AuthErrorCode::NotEnrolled => NextStep::Enroll(
            "This server does not know this device. New here? Paste your invite link below. Already a member? Enter a code from a device you use there."
                .into(),
        ),
        AuthErrorCode::UsernameTaken => {
            NextStep::Username(format!("@{username} is already taken. Pick another username."))
        }
        AuthErrorCode::InvalidUsername => NextStep::Username(
            match username_problem(username) {
                "" => "The server does not accept this username. Pick another one.",
                problem => problem,
            }
            .into(),
        ),
        AuthErrorCode::InvalidInvite => text(
            "This invite does not work: it was used up, revoked or has expired. Ask for a new one.",
        ),
        AuthErrorCode::InvalidPairingCode => text(
            "This code does not work: it is mistyped, already used or older than 5 minutes. Make a new one on your other device.",
        ),
        AuthErrorCode::AccountDisabled => {
            text("Your account is banned on this server. Only its admins can change that.")
        }
        AuthErrorCode::TooManyAttempts => {
            text("Too many attempts. Wait a few minutes, then try again.")
        }
        AuthErrorCode::ServerFull => text("The server is full. Try again later."),
        AuthErrorCode::Other if reason.is_empty() => text("The server refused the connection."),
        AuthErrorCode::Other => NextStep::Error(format!("The server refused the connection: {reason}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const INVITE: &str = "mumina://example.org:9000?invite=c0ffee";

    fn form(address: &str) -> Form {
        Form {
            address: address.into(),
            ..Form::default()
        }
    }

    #[test]
    fn addresses() {
        assert_eq!(format_address("example.org", DEFAULT_PORT), "example.org");
        assert_eq!(format_address("example.org", 9000), "example.org:9000");
        assert_eq!(format_address("::1", 9000), "[::1]:9000");
        for (typed, want) in [
            (" example.org ", "example.org:7474"),
            ("example.org:9000", "example.org:9000"),
            ("fe80::1", "[fe80::1]:7474"),
            ("MUMINA://example.org", "example.org:7474"),
        ] {
            let link = resolve_address(typed).unwrap();
            assert_eq!(link.address, want);
            assert_eq!(link.secret, None);
        }
        assert!(resolve_address("").is_err());
        assert!(resolve_address("https://example.org/#invite=c0ffee").is_err());
    }

    #[test]
    fn links_choose_what_the_dialog_asks() {
        for (typed, want) in [
            ("", ConnectKind::Server),
            ("example.org", ConnectKind::Server),
            (INVITE, ConnectKind::Invite),
            ("mumina://example.org?pair=K7M9P4X2", ConnectKind::Pair),
            ("mumina://example.org?pair=K7M9", ConnectKind::Server),
        ] {
            assert_eq!(kind(typed), want, "{typed}");
        }
    }

    #[test]
    fn a_form_signs_in_with_what_was_filled_in() {
        let (address, credential, expected) = form("example.org").plan().unwrap();
        assert_eq!(address, "example.org:7474");
        assert!(credential == ConnectCredential::Enrolled);
        assert_eq!(expected, None);

        let mut code = form("example.org");
        code.code = "k7m9-p4x2".into();
        let want = ConnectCredential::Pair {
            code: "K7M9P4X2".into(),
        };
        assert!(code.plan().unwrap().1 == want);
        code.code = "k7m9".into();
        assert!(code.plan().is_err());

        let mut invite = form(INVITE);
        assert!(invite.plan().is_err(), "needs a username");
        invite.username = " nina ".into();
        invite.fingerprint = "sha256:typed".into();
        let (address, credential, expected) = invite.plan().unwrap();
        assert_eq!(address, "example.org:9000");
        assert_eq!(expected.as_deref(), Some("sha256:typed"));
        let want = ConnectCredential::Invite {
            token: "c0ffee".into(),
            username: "nina".into(),
            display_name: "nina".into(),
        };
        assert!(credential == want, "the username stands in for the name");
    }

    #[test]
    fn usernames_and_codes_are_checked_as_typed() {
        assert_eq!(username_problem("nina.k"), "");
        for bad in ["", "n", "two words", "pöllö"] {
            assert_ne!(username_problem(bad), "", "{bad}");
        }
        assert_eq!(code_problem(""), "");
        assert_eq!(code_problem("K7M9 P4X2"), "");
        assert_ne!(code_problem("K7M9"), "");
    }

    #[test]
    fn a_refusal_leads_somewhere() {
        let step = |code| next_step(code, "", "nina");
        assert!(matches!(
            step(AuthErrorCode::NotEnrolled),
            NextStep::Enroll(_)
        ));
        assert_eq!(
            step(AuthErrorCode::UsernameTaken),
            NextStep::Username("@nina is already taken. Pick another username.".into())
        );
        for code in [
            AuthErrorCode::Other,
            AuthErrorCode::InvalidInvite,
            AuthErrorCode::InvalidPairingCode,
            AuthErrorCode::AccountDisabled,
            AuthErrorCode::TooManyAttempts,
            AuthErrorCode::ServerFull,
        ] {
            assert!(matches!(step(code), NextStep::Error(_)), "{code:?}");
        }
    }
}
