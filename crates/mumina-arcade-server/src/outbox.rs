//! What waits to be sent to one player.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};

use bytes::Bytes;
use tokio::sync::Notify;

/// A player who is this far behind is taken out of the game.
const MAX_WAITING_BYTES: usize = 16 * 1024 * 1024;

#[derive(Default)]
struct Queue {
    mail: VecDeque<Mail>,
    bytes: usize,
    end: Option<String>,
}

struct Mail {
    frame: Bytes,
    latest: bool,
}

#[derive(Default)]
pub(crate) struct Outbox {
    queue: Mutex<Queue>,
    ready: Notify,
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Frame(Bytes),
    /// Nothing follows. Says why the game is over.
    End(String),
}

impl Outbox {
    fn queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Add a message. With `latest` it takes the place of an older one that was added like this
    /// and still waits.
    pub(crate) fn push(&self, frame: Bytes, latest: bool) {
        let mut queue = self.queue();
        if queue.end.is_some() {
            return;
        }
        if latest && let Some(old) = queue.mail.iter().rposition(|m| m.latest) {
            let old = queue.mail.remove(old).map_or(0, |m| m.frame.len());
            queue.bytes -= old;
        }
        queue.bytes += frame.len();
        queue.mail.push_back(Mail { frame, latest });
        if queue.bytes > MAX_WAITING_BYTES {
            queue.mail.clear();
            queue.bytes = 0;
            queue.end = Some("Your connection is too slow for this game.".into());
        }
        drop(queue);
        self.ready.notify_one();
    }

    /// The game is over for this player, after what already waits.
    pub(crate) fn end(&self, reason: String) {
        self.queue().end.get_or_insert(reason);
        self.ready.notify_one();
    }

    pub(crate) async fn next(&self) -> Next {
        loop {
            {
                let mut queue = self.queue();
                if let Some(mail) = queue.mail.pop_front() {
                    queue.bytes -= mail.frame.len();
                    return Next::Frame(mail.frame);
                }
                if let Some(reason) = &queue.end {
                    return Next::End(reason.clone());
                }
            }
            self.ready.notified().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn only_the_newest_position_waits_and_order_stays() {
        let outbox = Outbox::default();
        for (frame, latest) in [("a", false), ("p1", true), ("b", false), ("p2", true)] {
            outbox.push(Bytes::from(frame), latest);
        }
        outbox.end("over".into());
        outbox.push(Bytes::from("late"), false);
        for frame in ["a", "b", "p2"] {
            assert_eq!(outbox.next().await, Next::Frame(Bytes::from(frame)));
        }
        assert_eq!(outbox.next().await, Next::End("over".into()));
    }

    #[tokio::test]
    async fn who_falls_too_far_behind_is_out() {
        let outbox = Outbox::default();
        for _ in 0..=MAX_WAITING_BYTES / 1_000_000 {
            outbox.push(Bytes::from(vec![0; 1_000_000]), false);
        }
        assert!(matches!(outbox.next().await, Next::End(_)));
    }
}
