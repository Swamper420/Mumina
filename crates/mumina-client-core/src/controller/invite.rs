//! Server addresses, `mumina://` links, what a new device signs in with, and managing the
//! account afterwards.

use std::net::Ipv6Addr;

use mumina_crypto::{format_cert_fingerprint, parse_cert_fingerprint};
use mumina_net::DEFAULT_PORT;
use mumina_protocol::{AccountRequest, AuthCredential, AuthErrorCode, normalize_pairing_code};
use serde::{Deserialize, Serialize};

use super::{ClientController, lock_link};
use crate::ClientError;

const MAX_INVITE_TOKEN_CHARS: usize = 128;

/// How to sign in.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ConnectCredential {
    /// This device already belongs to an account on the server.
    Enrolled,
    /// Create an account, or get one back with a recovery invite (the names are ignored then).
    Invite {
        token: String,
        username: String,
        display_name: String,
    },
    /// Add this device to the account that shows `code`.
    Pair { code: String },
}

/// Never prints the invite token or pairing code.
impl std::fmt::Debug for ConnectCredential {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Enrolled => "Enrolled",
            Self::Invite { .. } => "Invite(..)",
            Self::Pair { .. } => "Pair(..)",
        })
    }
}

impl ConnectCredential {
    pub(super) fn into_auth(self, device_label: &str) -> Result<AuthCredential, ClientError> {
        let device_label = device_label.to_string();
        Ok(match self {
            Self::Enrolled => AuthCredential::EnrolledDevice,
            Self::Invite {
                token,
                username,
                display_name,
            } => AuthCredential::RedeemInvite {
                token: token.trim().to_string(),
                username: username.trim().to_string(),
                display_name: display_name.trim().to_string(),
                device_label,
            },
            Self::Pair { code } => AuthCredential::PairDevice {
                code: normalize_pairing_code(&code).ok_or_else(|| ClientError::Auth {
                    code: AuthErrorCode::InvalidPairingCode,
                    reason: "a pairing code has 8 letters and digits".into(),
                })?,
                device_label,
            },
        })
    }
}

impl ClientController {
    /// Manage our account, its devices, invites and (as an admin) everybody's accounts. Answers
    /// arrive as `ControllerEvent::Account`.
    pub async fn account_request(&self, request: AccountRequest) -> Result<(), ClientError> {
        let session = self.active_session().await;
        let session = session.ok_or(ClientError::NotConnected)?;
        session.account_request(request).await
    }

    /// A link to the current server that carries `secret`. `None` while not on a server.
    #[must_use]
    pub fn share_uri(&self, secret: InviteSecret) -> Option<String> {
        let link = lock_link(&self.server_link).clone()?;
        let link = InviteUri {
            secret: Some(secret),
            ..link
        };
        Some(link.to_uri())
    }
}

/// The one-time part of a link.
#[derive(Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum InviteSecret {
    /// Invite token.
    Invite(String),
    /// Pairing code, with or without its dash.
    Pair(String),
}

/// Never prints the invite token or pairing code.
impl std::fmt::Debug for InviteSecret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::Invite(_) => "Invite(..)",
            Self::Pair(_) => "Pair(..)",
        })
    }
}

/// A `mumina://host:port[?invite=<token>|?pair=<code>][#sha256:...]` link.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InviteUri {
    /// `host:port`, with an IPv6 host in brackets.
    pub address: String,
    pub fingerprint: Option<String>,
    pub secret: Option<InviteSecret>,
}

impl InviteUri {
    #[must_use]
    pub fn to_uri(&self) -> String {
        let mut uri = format!("mumina://{}", self.address);
        match &self.secret {
            Some(InviteSecret::Invite(token)) => {
                uri.push_str("?invite=");
                uri.push_str(token);
            }
            Some(InviteSecret::Pair(code)) => {
                uri.push_str("?pair=");
                uri.extend(code.chars().filter(|c| *c != '-'));
            }
            None => {}
        }
        if let Some(fingerprint) = &self.fingerprint {
            uri.push('#');
            uri.push_str(fingerprint);
        }
        uri
    }
}

/// Parse a `mumina://` link. Links from before v9 carry no secret.
pub fn parse_invite_uri(uri: &str) -> Result<InviteUri, ClientError> {
    let rest = uri
        .trim()
        .strip_prefix("mumina://")
        .ok_or_else(|| ClientError::InvalidAddress("URI must start with mumina://".into()))?;
    let (rest, fragment) = rest.split_once('#').unwrap_or((rest, ""));
    let (authority, query) = rest.split_once('?').unwrap_or((rest, ""));

    let (host, port) = split_address(authority.trim_end_matches('/'))?;
    let fingerprint = match fragment.trim() {
        "" => None,
        raw => Some(format_cert_fingerprint(&parse_cert_fingerprint(raw)?)),
    };
    let secret = query.split('&').find_map(|pair| {
        let (key, value) = pair.split_once('=')?;
        match key {
            "invite" => Some(parse_invite_token(value).map(InviteSecret::Invite)),
            "pair" => Some(
                normalize_pairing_code(value)
                    .map(InviteSecret::Pair)
                    .ok_or_else(|| bad_link("pairing code")),
            ),
            _ => None,
        }
    });
    Ok(InviteUri {
        address: join_address(&host, port),
        fingerprint,
        secret: secret.transpose()?,
    })
}

fn parse_invite_token(raw: &str) -> Result<String, ClientError> {
    let fine = !raw.is_empty()
        && raw.len() <= MAX_INVITE_TOKEN_CHARS
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_'));
    fine.then(|| raw.to_string())
        .ok_or_else(|| bad_link("invite"))
}

/// The value itself stays out of the message.
fn bad_link(part: &str) -> ClientError {
    ClientError::InvalidAddress(format!("the {part} in this link is damaged"))
}

/// Split `host`, `host:port`, `[v6]:port` or a bare IPv6 address. The port defaults to
/// [`DEFAULT_PORT`]; the host comes without brackets.
pub fn split_address(address: &str) -> Result<(String, u16), ClientError> {
    let invalid = |why: &str| ClientError::InvalidAddress(why.into());
    let address = address.trim();
    let (host, port) = if let Some(after_open) = address.strip_prefix('[') {
        let (host, tail) = after_open
            .split_once(']')
            .ok_or_else(|| invalid("unclosed IPv6 bracket"))?;
        match tail.strip_prefix(':') {
            Some(port) => (host, Some(port)),
            None if tail.is_empty() => (host, None),
            None => return Err(invalid("invalid characters after IPv6 host")),
        }
    } else if address.parse::<Ipv6Addr>().is_ok() {
        (address, None)
    } else {
        match address.rsplit_once(':') {
            Some((host, port)) => (host, Some(port)),
            None => (address, None),
        }
    };
    let host = host.trim_end_matches('.');
    if host.is_empty() {
        return Err(invalid("missing server host"));
    }
    if host.contains(|c: char| c.is_whitespace() || matches!(c, '/' | '?' | '#' | '@')) {
        return Err(invalid("invalid characters in the server host"));
    }
    let port = match port {
        Some(port) => port
            .parse::<u16>()
            .ok()
            .filter(|p| *p != 0)
            .ok_or_else(|| invalid("invalid port"))?,
        None => DEFAULT_PORT,
    };
    Ok((host.to_string(), port))
}

/// The opposite of [`split_address`].
#[must_use]
pub fn join_address(host: &str, port: u16) -> String {
    if host.contains(':') {
        format!("[{host}]:{port}")
    } else {
        format!("{host}:{port}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fingerprint() -> String {
        format!("sha256:{}", "a".repeat(64))
    }

    #[test]
    fn links_from_before_v9_still_parse() {
        let uri = format!("mumina://voice.example.org:7474#{}", fingerprint());
        let parsed = parse_invite_uri(&uri).expect("valid uri");
        assert_eq!(parsed.address, "voice.example.org:7474");
        assert_eq!(parsed.fingerprint, Some(fingerprint()));
        assert_eq!(parsed.secret, None);
        assert_eq!(parsed.to_uri(), uri);

        let v6 = parse_invite_uri("mumina://[::1]:8443/").expect("ipv6 uri");
        assert_eq!(v6.address, "[::1]:8443");
        assert_eq!(v6.fingerprint, None);
        let default_port = parse_invite_uri("mumina://10.0.0.5").expect("default port");
        assert_eq!(default_port.address, format!("10.0.0.5:{DEFAULT_PORT}"));

        for bad in [
            "https://example.com",
            "mumina://",
            "mumina://host:0",
            "mumina://host:port",
            "mumina://host#sha256:bad",
        ] {
            assert!(parse_invite_uri(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn links_carry_an_invite_or_a_pairing_code() {
        let uri = format!(
            "mumina://[2001:db8::1]:7474?invite=c0ffee#{}",
            fingerprint()
        );
        let parsed = parse_invite_uri(&uri).expect("invite link");
        assert_eq!(parsed.secret, Some(InviteSecret::Invite("c0ffee".into())));
        assert_eq!(parsed.to_uri(), uri);

        let parsed = parse_invite_uri("mumina://host/?x=1&pair=k7m9-p4x2").expect("pair link");
        assert_eq!(parsed.secret, Some(InviteSecret::Pair("K7M9P4X2".into())));
        assert_eq!(parsed.to_uri(), "mumina://host:7474?pair=K7M9P4X2");
        let shown = InviteUri {
            secret: Some(InviteSecret::Pair("K7M9-P4X2".into())),
            ..parsed.clone()
        };
        assert_eq!(shown.to_uri(), parsed.to_uri());

        for bad in ["?invite=", "?invite=a%20b", "?pair=K7M9", "?invite=a/b"] {
            assert!(parse_invite_uri(&format!("mumina://host{bad}")).is_err());
        }
    }

    #[test]
    fn addresses_split_and_join() {
        for (raw, host, port) in [
            ("example.org", "example.org", DEFAULT_PORT),
            (" example.org.:9000 ", "example.org", 9000),
            ("::1", "::1", DEFAULT_PORT),
            ("[::1]", "::1", DEFAULT_PORT),
            ("[::1]:9000", "::1", 9000),
        ] {
            let split = split_address(raw).expect(raw);
            assert_eq!(split, (host.to_string(), port), "{raw}");
            assert_eq!(
                split_address(&join_address(host, port)).expect("joined"),
                split
            );
        }
        for bad in ["", ":7474", "host:", "host:70000", "a b", "[::1", "[::1]x"] {
            assert!(split_address(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn secrets_stay_out_of_debug_output_and_errors() {
        let invite = ConnectCredential::Invite {
            token: "s3cret".into(),
            username: "aino".into(),
            display_name: "Aino".into(),
        };
        let uri = parse_invite_uri("mumina://host?invite=s3cret").expect("link");
        assert!(!format!("{invite:?} {uri:?}").contains("s3cret"));
        let err = parse_invite_uri("mumina://host?invite=s3cret!").expect_err("damaged");
        assert!(!err.to_string().contains("s3cret"));
        let err = ConnectCredential::Pair {
            code: "s3cret".into(),
        }
        .into_auth("PC")
        .expect_err("not a code");
        assert!(matches!(
            err,
            ClientError::Auth {
                code: AuthErrorCode::InvalidPairingCode,
                ..
            }
        ));
        assert!(!err.to_string().contains("s3cret"));
    }
}
