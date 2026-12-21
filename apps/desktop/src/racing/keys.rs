//! Key states on their way to the simulation. A pit stop counts every press, so a tap that
//! starts and ends between two frames has to arrive even when the request queue is full.
use std::collections::VecDeque;

/// Older unsent states are dropped beyond this, for a connection that has stalled.
const LIMIT: usize = 64;

#[derive(Default)]
pub(super) struct Keys {
    sent: u8,
    pending: VecDeque<u8>,
}

impl Keys {
    /// Queue `held` if it changed, then hand over states in order until `send` refuses one.
    pub(super) fn flush(&mut self, held: u8, mut send: impl FnMut(u8) -> bool) {
        if self.pending.back().copied().unwrap_or(self.sent) != held {
            if self.pending.len() >= LIMIT {
                self.pending.pop_front();
            }
            self.pending.push_back(held);
        }
        while let Some(&keys) = self.pending.front() {
            if !send(keys) {
                break;
            }
            self.sent = keys;
            self.pending.pop_front();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn taps_survive_a_full_queue_in_order() {
        let mut keys = Keys::default();
        let mut got = Vec::new();
        for held in [1, 0, 4, 0, 0] {
            keys.flush(held, |_| false);
        }
        keys.flush(0, |k| {
            got.push(k);
            true
        });
        assert_eq!(got, [1, 0, 4, 0]);
        keys.flush(0, |_| panic!("nothing changed"));
    }
}
