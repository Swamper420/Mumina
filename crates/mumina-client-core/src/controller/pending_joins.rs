//! Telling the server's answers to our own channel changes from moves by an admin.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use mumina_protocol::ChannelId;

/// The server says nothing about a join it refuses, so an answer this late won't come.
const ANSWER_LIMIT: Duration = Duration::from_secs(5);

/// Channel changes requested here and not yet answered, oldest first. The server answers them in
/// order, but every other news about us in between still names the channel from before.
#[derive(Debug, Default)]
pub(super) struct PendingJoins(VecDeque<(Option<ChannelId>, Instant)>);

impl PendingJoins {
    pub fn requested(&mut self, channel: Option<ChannelId>, now: Instant) {
        self.0.push_back((channel, now));
    }

    /// The server says we are in `reported`. Returns whether that is where we have to be, rather
    /// than old news about to be overtaken by a request of our own.
    pub fn settled_by(&mut self, reported: Option<ChannelId>, now: Instant) -> bool {
        while let Some(&(_, at)) = self.0.front()
            && now.saturating_duration_since(at) > ANSWER_LIMIT
        {
            self.0.pop_front();
        }
        if self.0.front().is_some_and(|&(want, _)| want == reported) {
            self.0.pop_front();
        }
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn old_news_is_not_mistaken_for_a_move() {
        let now = Instant::now();
        let mut joins = PendingJoins::default();
        // Leave and come back, with a mute change on its way: only the last answer counts.
        joins.requested(None, now);
        joins.requested(Some(1), now);
        assert!(!joins.settled_by(Some(1), now), "still about the mute");
        assert!(!joins.settled_by(None, now));
        assert!(joins.settled_by(Some(1), now));
        // Nothing of ours is open: an admin did this.
        assert!(joins.settled_by(Some(2), now));
    }

    #[test]
    fn a_move_after_our_join_is_followed_and_a_refused_join_is_given_up() {
        let now = Instant::now();
        let mut joins = PendingJoins::default();
        joins.requested(Some(1), now);
        assert!(!joins.settled_by(Some(2), now), "overtaken by our join");
        assert!(joins.settled_by(Some(1), now));
        assert!(joins.settled_by(Some(3), now));

        joins.requested(Some(9), now);
        assert!(!joins.settled_by(Some(3), now));
        assert!(joins.settled_by(Some(3), now + ANSWER_LIMIT + Duration::from_secs(1)));
    }
}
