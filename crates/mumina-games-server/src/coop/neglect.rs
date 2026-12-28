//! Neglect: a chicken whose owner stays away for `NEGLECT_SECS` dies.
//!
//! The clock runs only for identities with a chicken. `last_seen` (wall-clock unix seconds) is
//! written when the egg is given, when the owner's first session connects, every `TOUCH_EVERY`
//! while it stays connected and when its last session leaves. On arrival the gap is checked: too long and the chicken is replaced by a fresh egg, and the owner's next
//! stream gets a `CoopEvent::Obituary` right after its first `Me`.

use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use mumina_chicken::wire::{Career, Chicken, CoopEvent, NEGLECT_SECS, Obituary};
use mumina_protocol::PublicKeyBytes;
use tracing::warn;

use super::Hub;

/// How often connected owners' `last_seen` is written.
pub(super) const TOUCH_EVERY: Duration = Duration::from_secs(5 * 60);
const DAY_SECS: u64 = 24 * 3600;

/// The wall clock (unix seconds). Tests swap in their own.
pub(super) type Clock = Box<dyn Fn() -> u64 + Send + Sync>;

pub(super) fn system_clock() -> Clock {
    Box::new(|| {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    })
}

/// What a brand-new chicken (and a neglected one's replacement) looks like.
pub(super) fn new_egg(pubkey: PublicKeyBytes) -> Chicken {
    Chicken {
        pubkey,
        name: "Chick".into(),
        color: 0xF2_E8_D5,
        career: Some(Career::default()),
        ..Chicken::default()
    }
}

impl Hub {
    pub(super) fn wall_now(&self) -> u64 {
        (self.clock)()
    }

    /// The first session of `pubkey` connected (its chicken is loaded): bury it if it was
    /// neglected, then mark the owner as seen.
    pub(super) async fn arrive(&mut self, pubkey: PublicKeyBytes) {
        let wall = self.wall_now();
        let seen = match self.last_seen.get(&pubkey) {
            Some(&seen) => Some(seen),
            None => self
                .store
                .load_last_seen(pubkey)
                .await
                .unwrap_or_else(|err| {
                    warn!(error = %err, "could not load when a chicken owner was last seen");
                    None
                }),
        };
        if let Some(seen) = seen {
            let away = wall.saturating_sub(seen);
            if away >= NEGLECT_SECS {
                self.bury(pubkey, away).await;
            }
        }
        self.seen(vec![pubkey], wall).await;
    }

    /// The last session of `pubkey` left.
    pub(super) async fn leave(&mut self, pubkey: PublicKeyBytes) {
        if !self.chickens.contains_key(&pubkey) {
            return;
        }
        let wall = self.wall_now();
        self.seen(vec![pubkey], wall).await;
    }

    /// Every `TOUCH_EVERY`, mark all connected chicken owners as seen.
    pub(super) async fn touch_online(&mut self, now: Instant) {
        if now.saturating_duration_since(self.last_touch) < TOUCH_EVERY {
            return;
        }
        self.last_touch = now;
        let wall = self.wall_now();
        let online = self
            .online
            .keys()
            .filter(|pubkey| self.chickens.contains_key(*pubkey))
            .copied()
            .collect();
        self.seen(online, wall).await;
    }

    pub(super) async fn seen(&mut self, pubkeys: Vec<PublicKeyBytes>, wall: u64) {
        for pubkey in &pubkeys {
            self.last_seen.insert(*pubkey, wall);
        }
        if let Err(err) = self.store.touch_chickens(pubkeys, wall).await {
            warn!(error = %err, "could not record when chicken owners were seen");
        }
    }

    /// Replace the chicken of `pubkey` with a fresh egg and queue its obituary.
    async fn bury(&mut self, pubkey: PublicKeyBytes, away: u64) {
        let Some(old) = self.chickens.get(&pubkey).cloned() else {
            return;
        };
        self.obituaries.insert(
            pubkey,
            Obituary {
                name: old.name.clone(),
                level: old.level(),
                wins: old.wins,
                losses: old.losses,
                days_away: u32::try_from(away / DAY_SECS).unwrap_or(u32::MAX),
            },
        );
        self.commit(new_egg(pubkey)).await;
        if old.has_cluck {
            if let Err(err) = self.store.save_cluck(pubkey, None).await {
                warn!(error = %err, "could not remove a dead chicken's cluck");
            }
            // Cached copies of the old cluck go stale.
            let event = CoopEvent::Cluck {
                pubkey,
                data: Vec::new(),
            };
            for stream in self.streams.values() {
                stream.link.send(event.clone());
            }
        }
    }

    /// The obituary waiting for `pubkey`'s first stream, if its chicken died.
    pub(super) fn take_obituary(&mut self, pubkey: PublicKeyBytes) -> Option<CoopEvent> {
        self.obituaries.remove(&pubkey).map(CoopEvent::Obituary)
    }
}
