//! Who may test their upload right now.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use mumina_protocol::{AccountId, MAX_PROBE_DURATION_MS, ProbeRefusal};
use tokio::time::Instant;

/// Tests at the same time on the whole server. They would measure each other.
const MAX_ACTIVE: usize = 2;
/// Pause of one account after each test.
const COOLDOWN: Duration = Duration::from_secs(3);

#[derive(Debug, Default)]
pub(crate) struct ProbeSlots {
    inner: Mutex<Inner>,
}

#[derive(Debug, Default)]
struct Inner {
    /// When each running test ends at the latest.
    active: HashMap<AccountId, Instant>,
    /// When accounts that tested a moment ago may do so again.
    resting: HashMap<AccountId, Instant>,
}

impl ProbeSlots {
    fn lock(&self) -> MutexGuard<'_, Inner> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Take a place until the returned guard is dropped, or say why not and when to try again.
    pub(super) fn acquire(
        self: &Arc<Self>,
        account: AccountId,
        now: Instant,
    ) -> Result<ProbeSlot, (ProbeRefusal, Duration)> {
        let mut inner = self.lock();
        inner.resting.retain(|_, until| *until > now);
        let left = |until: &Instant| until.saturating_duration_since(now);
        if let Some(end) = inner.active.get(&account) {
            return Err((ProbeRefusal::AlreadyRunning, left(end) + COOLDOWN));
        }
        if let Some(until) = inner.resting.get(&account) {
            return Err((ProbeRefusal::Cooldown, left(until)));
        }
        if inner.active.len() >= MAX_ACTIVE {
            let first = inner.active.values().min().map(left).unwrap_or_default();
            return Err((ProbeRefusal::ServerBusy, first));
        }
        let end = now + Duration::from_millis(MAX_PROBE_DURATION_MS);
        inner.active.insert(account, end);
        Ok(ProbeSlot {
            slots: Arc::clone(self),
            account,
        })
    }
}

/// A place taken by one test.
#[derive(Debug)]
pub(super) struct ProbeSlot {
    slots: Arc<ProbeSlots>,
    account: AccountId,
}

impl Drop for ProbeSlot {
    fn drop(&mut self) {
        let mut inner = self.slots.lock();
        inner.active.remove(&self.account);
        inner
            .resting
            .insert(self.account, Instant::now() + COOLDOWN);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn places_are_limited_and_come_back() {
        let account = |n: u8| [n; 32];
        let now = Instant::now();
        let slots = Arc::new(ProbeSlots::default());
        let why = |n: u8, now| slots.acquire(account(n), now).err();
        let limit = Duration::from_millis(MAX_PROBE_DURATION_MS);
        let first = slots.acquire(account(1), now).expect("free");
        let second = slots.acquire(account(2), now).expect("free");
        assert_eq!(why(1, now).unwrap().0, ProbeRefusal::AlreadyRunning);
        assert_eq!(why(3, now), Some((ProbeRefusal::ServerBusy, limit)));

        drop(first);
        let (reason, wait) = why(1, now).unwrap();
        assert_eq!(reason, ProbeRefusal::Cooldown);
        assert!(wait >= COOLDOWN && wait < COOLDOWN * 2, "{wait:?}");
        assert_eq!(why(3, now), None, "its place is free for others");
        assert_eq!(why(1, now + COOLDOWN * 2), None);
        drop(second);
    }
}
