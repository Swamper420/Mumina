//! Bookkeeping for a small set of reusable GPU textures.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

/// A fixed number of slots, each free or taken. Never waits: if all are taken, the caller skips
/// the picture and tries again with the next.
#[derive(Debug, Clone)]
pub struct Slots(Arc<[AtomicBool]>);

/// A taken slot. Free again once dropped, on whatever thread that happens.
#[derive(Debug)]
pub struct Slot {
    slots: Slots,
    index: usize,
}

impl Slots {
    #[must_use]
    pub fn new(count: usize) -> Self {
        Self((0..count).map(|_| AtomicBool::new(false)).collect())
    }

    #[must_use]
    pub fn take(&self) -> Option<Slot> {
        // Acquire pairs with the release in `drop`: the last user is done with the texture.
        let index = self
            .0
            .iter()
            .position(|taken| !taken.swap(true, Ordering::Acquire))?;
        Some(Slot {
            slots: self.clone(),
            index,
        })
    }
}

impl Slot {
    #[must_use]
    pub const fn index(&self) -> usize {
        self.index
    }
}

impl Drop for Slot {
    fn drop(&mut self) {
        self.slots.0[self.index].store(false, Ordering::Release);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_dry_pool_says_no_and_recovers() {
        let slots = Slots::new(3);
        let mut taken: Vec<Slot> = (0..3).map(|_| slots.take().expect("free slot")).collect();
        let mut indices: Vec<usize> = taken.iter().map(Slot::index).collect();
        indices.sort_unstable();
        assert_eq!(indices, [0, 1, 2]);
        assert!(slots.take().is_none());
        let freed = taken.remove(1).index();
        assert_eq!(slots.take().map(|s| s.index()), Some(freed));
    }

    #[test]
    fn slots_may_outlive_the_pool_and_move_between_threads() {
        let slots = Slots::new(1);
        let slot = slots.take().expect("free slot");
        let watch = slots.clone();
        drop(slots);
        std::thread::spawn(move || drop(slot)).join().expect("join");
        assert!(watch.take().is_some());
    }

    #[test]
    fn a_slot_is_never_handed_out_twice() {
        let slots = Slots::new(2);
        let used: Arc<[AtomicBool]> = (0..2).map(|_| AtomicBool::new(false)).collect();
        std::thread::scope(|scope| {
            for _ in 0..4 {
                scope.spawn(|| {
                    for _ in 0..20_000 {
                        if let Some(slot) = slots.take() {
                            assert!(!used[slot.index()].swap(true, Ordering::Relaxed));
                            used[slot.index()].store(false, Ordering::Relaxed);
                        }
                    }
                });
            }
        });
    }
}
