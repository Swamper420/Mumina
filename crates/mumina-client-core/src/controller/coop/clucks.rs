//! Cache of other chickens' clucks, kept consistent with their `has_cluck` flags.
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use mumina_protocol::PublicKeyBytes;
use mumina_protocol::coop::Chicken;

#[derive(Default)]
pub(super) struct Clucks {
    /// `None` = the chicken has no cluck (cached too, so we never re-request in a loop).
    cached: HashMap<PublicKeyBytes, Option<Arc<[u8]>>>,
    /// Asked for with `GetCluck`, no answer yet.
    pending: HashSet<PublicKeyBytes>,
}

impl Clucks {
    /// The cached cluck, and whether a `GetCluck` should be sent for it. `has_cluck` is the
    /// chicken's flag when the chicken is known.
    pub(super) fn lookup(
        &self,
        pubkey: &PublicKeyBytes,
        has_cluck: Option<bool>,
    ) -> (Option<Arc<[u8]>>, bool) {
        // Cached entries are authoritative: `Cluck` broadcasts and `reconcile` keep them
        // current, and my own `SetCluck` shows before the server's `Me` confirms it.
        match self.cached.get(pubkey) {
            Some(cached) => (cached.clone(), false),
            None => (
                None,
                has_cluck != Some(false) && !self.pending.contains(pubkey),
            ),
        }
    }

    pub(super) fn requested(&mut self, pubkey: PublicKeyBytes) {
        self.pending.insert(pubkey);
    }

    /// A `Cluck` reply, or my own `SetCluck` (empty = none).
    pub(super) fn store(&mut self, pubkey: PublicKeyBytes, data: &[u8]) {
        self.pending.remove(&pubkey);
        self.cached
            .insert(pubkey, (!data.is_empty()).then(|| Arc::from(data)));
    }

    /// Drop an entry that no longer matches the chicken's `has_cluck`, so it is fetched again
    /// when next needed.
    pub(super) fn reconcile(&mut self, chicken: &Chicken) {
        if self
            .cached
            .get(&chicken.pubkey)
            .is_some_and(|c| c.is_some() != chicken.has_cluck)
        {
            self.cached.remove(&chicken.pubkey);
            self.pending.remove(&chicken.pubkey);
        }
    }
}
