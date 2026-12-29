//! Encoded pictures on their way from the encoder thread to the network task.

use std::collections::VecDeque;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use mumina_protocol::VideoFrame;
use tokio::sync::Notify;

pub(super) struct Outgoing {
    pub frame: VideoFrame,
    pub captured_at: Instant,
    /// Time the connection had held up writes in all, when this was queued.
    pub blocked_before: Duration,
}

#[derive(Default)]
struct State {
    waiting: VecDeque<Outgoing>,
    /// The picture that is being written, and how much of it is left.
    writing: Option<(Instant, u64)>,
    closed: bool,
}

/// What is not with the transport yet.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) struct Backlog {
    pub bytes: u64,
    pub age: Duration,
}

#[derive(Default)]
pub(super) struct SendQueue {
    state: Mutex<State>,
    changed: Notify,
}

impl SendQueue {
    fn lock(&self) -> std::sync::MutexGuard<'_, State> {
        self.state
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// `false` once the writer is gone.
    pub fn push(&self, item: Outgoing) -> bool {
        let mut state = self.lock();
        if state.closed {
            return false;
        }
        state.waiting.push_back(item);
        drop(state);
        self.changed.notify_one();
        true
    }

    /// Put a picture back that [`Self::next`] returned.
    pub fn push_back_first(&self, item: Outgoing) {
        let mut state = self.lock();
        state.writing = None;
        state.waiting.push_front(item);
    }

    pub fn close(&self) {
        self.lock().closed = true;
        self.changed.notify_one();
    }

    pub fn clear(&self) {
        self.lock().waiting.clear();
    }

    /// Next picture, or `None` when the encoder has ended.
    pub async fn next(&self) -> Option<Outgoing> {
        loop {
            {
                let mut state = self.lock();
                state.writing = None;
                if let Some(next) = state.waiting.pop_front() {
                    let bytes = next.frame.wire_len() as u64;
                    state.writing = Some((next.captured_at, bytes));
                    return Some(next);
                }
                if state.closed {
                    return None;
                }
            }
            self.changed.notified().await;
        }
    }

    pub fn wrote(&self, bytes: u64) {
        if let Some((_, left)) = &mut self.lock().writing {
            *left = left.saturating_sub(bytes);
        }
    }

    pub fn backlog(&self, now: Instant) -> Backlog {
        let state = self.lock();
        let (oldest, writing) = state
            .writing
            .map_or((None, 0), |(at, left)| (Some(at), left));
        let waiting: u64 = state
            .waiting
            .iter()
            .map(|o| o.frame.wire_len() as u64)
            .sum();
        let oldest = oldest.or_else(|| state.waiting.front().map(|o| o.captured_at));
        Backlog {
            bytes: writing + waiting,
            age: oldest.map_or(Duration::ZERO, |at| now.saturating_duration_since(at)),
        }
    }
}

#[cfg(test)]
mod tests {
    use bytes::Bytes;
    use mumina_protocol::{PROTOCOL_VERSION, VideoCodec, VideoFlags};

    use super::*;

    fn picture(captured_at: Instant, bytes: usize) -> Outgoing {
        Outgoing {
            frame: VideoFrame {
                version: PROTOCOL_VERSION,
                codec: VideoCodec::H264,
                flags: VideoFlags::NONE,
                channel_id: 1,
                sender_id: 1,
                generation: 1,
                format_rev: 0,
                seq: 0,
                width: 2,
                height: 2,
                timestamp_us: 0,
                payload: Bytes::from(vec![0; bytes]),
            },
            captured_at,
            blocked_before: Duration::ZERO,
        }
    }

    #[tokio::test]
    async fn the_backlog_covers_what_is_half_written() {
        let queue = SendQueue::default();
        let start = Instant::now();
        let later = start + Duration::from_millis(40);
        assert_eq!(queue.backlog(later), Backlog::default());
        assert!(queue.push(picture(start, 1_000)));
        assert!(queue.push(picture(start + Duration::from_millis(16), 500)));
        let header = mumina_protocol::VIDEO_FRAME_HEADER_LEN as u64;
        assert_eq!(queue.backlog(later).bytes, 1_500 + 2 * header);
        assert!(queue.next().await.is_some());
        queue.wrote(header + 600);
        let backlog = queue.backlog(later);
        assert_eq!(backlog.bytes, 900 + header);
        assert_eq!(backlog.age, Duration::from_millis(40));
        queue.clear();
        assert_eq!(queue.backlog(later).bytes, 400);
        queue.close();
        assert!(queue.next().await.is_none());
        assert_eq!(queue.backlog(later), Backlog::default());
        assert!(!queue.push(picture(start, 1)));
    }
}
