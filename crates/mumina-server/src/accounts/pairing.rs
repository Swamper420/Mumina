//! Device pairing codes, and the limit on how often an address may guess.
//!
//! Both live in memory only: a restart forgets them. A code has 40 random bits, so it is safe
//! only because it is short-lived and guesses are counted, here and per address.

use std::collections::HashMap;
use std::net::{IpAddr, Ipv6Addr};
use std::time::{Duration, Instant};

use mumina_crypto::random_bytes;
use mumina_protocol::{
    AccountId, PAIRING_ALPHABET, PAIRING_CODE_CHARS, PAIRING_TTL_SECS, normalize_pairing_code,
};
use sha2::{Digest, Sha256};

/// Wrong codes after which every code that was live for them stops working.
const MAX_CODE_FAILURES: u32 = 5;

/// Wrong invites and codes one address may try per window.
const MAX_ADDRESS_FAILURES: u32 = 10;
const ADDRESS_WINDOW: Duration = Duration::from_secs(5 * 60);

/// Addresses remembered at a time.
const MAX_ADDRESSES: usize = 4096;

struct Pairing {
    digest: [u8; 32],
    expires: Instant,
    failures: u32,
}

/// The pairing codes that work right now, at most one per account.
#[derive(Default)]
pub(super) struct Pairings {
    live: HashMap<AccountId, Pairing>,
}

impl Pairings {
    /// A new code for `account`, without its dash. An earlier one stops working.
    pub(super) fn create(&mut self, account: AccountId, now: Instant) -> String {
        self.live.retain(|_, p| p.expires > now);
        self.live.remove(&account);
        loop {
            let code = random_code();
            let digest = Sha256::digest(&code).into();
            if self.live.values().any(|p| ct_eq_32(&p.digest, &digest)) {
                continue;
            }
            self.live.insert(
                account,
                Pairing {
                    digest,
                    expires: now + Duration::from_secs(u64::from(PAIRING_TTL_SECS)),
                    failures: 0,
                },
            );
            return code;
        }
    }

    pub(super) fn cancel(&mut self, account: &AccountId) {
        self.live.remove(account);
    }

    /// Use up a typed code and return the account it belongs to. Nobody can tell whose code a
    /// wrong one was meant to be, so it counts against all of them.
    pub(super) fn redeem(&mut self, typed: &str, now: Instant) -> Option<AccountId> {
        self.live.retain(|_, p| p.expires > now);
        let digest: [u8; 32] = Sha256::digest(normalize_pairing_code(typed)?).into();
        let mut account = None;
        for (id, pairing) in &self.live {
            if ct_eq_32(&pairing.digest, &digest) {
                account = Some(*id);
            }
        }
        match account {
            Some(account) => {
                self.live.remove(&account);
            }
            None => self.live.retain(|_, p| {
                p.failures += 1;
                p.failures < MAX_CODE_FAILURES
            }),
        }
        account
    }
}

fn ct_eq_32(a: &[u8; 32], b: &[u8; 32]) -> bool {
    let mut diff = 0u8;
    for i in 0..32 {
        diff |= a[i] ^ b[i];
    }
    diff == 0
}

fn random_code() -> String {
    let mut bits = u64::from_le_bytes(random_bytes());
    (0..PAIRING_CODE_CHARS)
        .map(|_| {
            // 32 letters, so five bits pick one without bias.
            let letter = PAIRING_ALPHABET[(bits & 31) as usize];
            bits >>= 5;
            char::from(letter)
        })
        .collect()
}

struct Tries {
    since: Instant,
    count: u32,
}

/// Counts wrong invites and pairing codes per address.
#[derive(Default)]
pub(super) struct Attempts {
    by_address: HashMap<IpAddr, Tries>,
}

impl Attempts {
    /// Count a try, unless the address has used up its tries. Counting before the answer is known
    /// keeps parallel connections from getting extra ones; [`Self::forgive`] takes it back.
    pub(super) fn begin(&mut self, address: IpAddr, now: Instant) -> bool {
        self.by_address
            .retain(|_, t| now.saturating_duration_since(t.since) < ADDRESS_WINDOW);
        let address = client_network(address);
        if self.by_address.len() >= MAX_ADDRESSES
            && !self.by_address.contains_key(&address)
            && let Some(oldest) = self
                .by_address
                .iter()
                .min_by_key(|(_, t)| t.since)
                .map(|(address, _)| *address)
        {
            self.by_address.remove(&oldest);
        }
        let tries = self.by_address.entry(address).or_insert(Tries {
            since: now,
            count: 0,
        });
        if tries.count >= MAX_ADDRESS_FAILURES {
            return false;
        }
        tries.count += 1;
        true
    }

    /// The try was not a wrong guess.
    pub(super) fn forgive(&mut self, address: IpAddr) {
        if let Some(tries) = self.by_address.get_mut(&client_network(address)) {
            tries.count = tries.count.saturating_sub(1);
        }
    }
}

/// The part of an address that stands for one client: IPv6 users get a whole /64.
fn client_network(address: IpAddr) -> IpAddr {
    match address.to_canonical() {
        IpAddr::V6(v6) => IpAddr::V6(Ipv6Addr::from_bits(v6.to_bits() & (u128::MAX << 64))),
        v4 => v4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ANN: AccountId = [1; 32];
    const BO: AccountId = [2; 32];
    const TTL: Duration = Duration::from_secs(PAIRING_TTL_SECS as u64);

    /// A well-formed code that is not `code`.
    fn wrong(code: &str) -> String {
        let last = if code.ends_with('0') { '1' } else { '0' };
        format!("{}{last}", &code[..code.len() - 1])
    }

    #[test]
    fn a_code_works_once_however_it_is_typed() {
        let now = Instant::now();
        let mut pairings = Pairings::default();
        let code = pairings.create(ANN, now);
        assert_eq!(normalize_pairing_code(&code).as_ref(), Some(&code));
        let typed = mumina_protocol::format_pairing_code(&code).to_lowercase();
        assert_eq!(pairings.redeem(&typed, now), Some(ANN));
        assert_eq!(pairings.redeem(&code, now), None);
    }

    #[test]
    fn a_code_expires() {
        let now = Instant::now();
        let mut pairings = Pairings::default();
        let code = pairings.create(ANN, now);
        assert_eq!(pairings.redeem(&code, now + TTL), None);
        let code = pairings.create(ANN, now);
        let just_before = now + TTL - Duration::from_millis(1);
        assert_eq!(pairings.redeem(&code, just_before), Some(ANN));
    }

    #[test]
    fn a_new_code_replaces_the_old_one_and_can_be_cancelled() {
        let now = Instant::now();
        let mut pairings = Pairings::default();
        let old = pairings.create(ANN, now);
        let new = pairings.create(ANN, now);
        let other = pairings.create(BO, now);
        assert_eq!(pairings.redeem(&old, now), None);
        pairings.cancel(&ANN);
        assert_eq!(pairings.redeem(&new, now), None);
        assert_eq!(pairings.redeem(&other, now), Some(BO));
    }

    #[test]
    fn five_wrong_codes_end_every_live_code() {
        let now = Instant::now();
        let mut pairings = Pairings::default();
        let code = pairings.create(ANN, now);
        for _ in 0..MAX_CODE_FAILURES - 1 {
            assert_eq!(pairings.redeem(&wrong(&code), now), None);
        }
        // Text that cannot be a code is not a guess.
        assert_eq!(pairings.redeem("hello", now), None);
        assert_eq!(pairings.redeem(&code, now), Some(ANN), "four are forgiven");

        let code = pairings.create(ANN, now);
        for _ in 0..MAX_CODE_FAILURES {
            assert_eq!(pairings.redeem(&wrong(&code), now), None);
        }
        assert_eq!(pairings.redeem(&code, now), None);
    }

    #[test]
    fn an_address_runs_out_of_tries_until_the_window_ends() {
        let now = Instant::now();
        let mut attempts = Attempts::default();
        let ip: IpAddr = "192.0.2.7".parse().expect("ip");
        for _ in 0..MAX_ADDRESS_FAILURES * 3 {
            assert!(attempts.begin(ip, now));
            attempts.forgive(ip);
        }
        for _ in 0..MAX_ADDRESS_FAILURES {
            assert!(attempts.begin(ip, now));
        }
        assert!(!attempts.begin(ip, now));
        let mapped = "::ffff:192.0.2.7".parse().expect("ip");
        assert!(!attempts.begin(mapped, now), "the same address");
        assert!(attempts.begin("192.0.2.8".parse().expect("ip"), now));
        assert!(attempts.begin(ip, now + ADDRESS_WINDOW));
    }

    #[test]
    fn ipv6_clients_share_the_limit_of_their_network() {
        let now = Instant::now();
        let mut attempts = Attempts::default();
        for host in 0..MAX_ADDRESS_FAILURES {
            let ip = format!("2001:db8::{host:x}").parse().expect("ip");
            assert!(attempts.begin(ip, now));
        }
        assert!(!attempts.begin("2001:db8::ffff".parse().expect("ip"), now));
        assert!(attempts.begin("2001:db8:0:1::1".parse().expect("ip"), now));
    }

    #[test]
    fn remembered_addresses_are_bounded() {
        let now = Instant::now();
        let mut attempts = Attempts::default();
        for n in 0..MAX_ADDRESSES as u32 + 50 {
            assert!(attempts.begin(IpAddr::from(n.to_be_bytes()), now));
        }
        assert_eq!(attempts.by_address.len(), MAX_ADDRESSES);
    }
}
