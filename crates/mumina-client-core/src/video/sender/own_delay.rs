//! How late pictures leave this computer because of the budget. The server measures delay from the
//! moment of capture, so this part has to be taken off before it says anything about the network.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The server compares with its best picture of about this long.
const BASELINE: Duration = Duration::from_secs(15);
/// Reports are about pictures of this long, a round trip included.
const RECENT: Duration = Duration::from_millis(600);

#[derive(Default)]
pub(super) struct OwnDelay {
    left: VecDeque<(Instant, u32)>,
    /// Smallest delay of the current and the previous [`BASELINE`].
    best: Option<(Instant, u32)>,
    best_before: Option<u32>,
}

impl OwnDelay {
    /// A picture was handed over completely, `waited` after its capture. The time that the
    /// connection did not take more is not in it.
    pub fn on_picture(&mut self, waited: Duration, now: Instant) {
        let ms = u32::try_from(waited.as_millis()).unwrap_or(u32::MAX);
        self.left.push_back((now, ms));
        while self
            .left
            .front()
            .is_some_and(|&(at, _)| now.saturating_duration_since(at) > RECENT)
        {
            self.left.pop_front();
        }
        match &mut self.best {
            Some((since, best)) if now.saturating_duration_since(*since) < BASELINE => {
                *best = ms.min(*best);
            }
            best => {
                self.best_before = best.map(|(_, before)| before);
                *best = Some((now, ms));
            }
        }
    }

    /// Delay on top of the best, as the server sees it.
    pub fn added_ms(&self) -> u32 {
        let Some((_, best)) = self.best else { return 0 };
        let best = self.best_before.map_or(best, |before| before.min(best));
        let mut recent: Vec<u32> = self.left.iter().map(|&(_, ms)| ms).collect();
        if recent.is_empty() {
            return 0;
        }
        recent.sort_unstable();
        recent[recent.len() / 2] - best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_what_the_budget_adds_and_forgets_it_again() {
        let start = Instant::now();
        let mut own = OwnDelay::default();
        let mut at = start;
        let mut send = |own: &mut OwnDelay, pictures: u32, ms: u64| {
            for _ in 0..pictures {
                at += Duration::from_millis(33);
                own.on_picture(Duration::from_millis(ms), at);
            }
        };
        assert_eq!(own.added_ms(), 0);
        send(&mut own, 20, 8);
        assert_eq!(own.added_ms(), 0);
        send(&mut own, 20, 90);
        assert_eq!(own.added_ms(), 82);
        // One large picture is not the rule.
        send(&mut own, 20, 8);
        send(&mut own, 1, 200);
        assert_eq!(own.added_ms(), 0);
    }
}
