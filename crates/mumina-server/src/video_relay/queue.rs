//! What waits to be sent to one watcher of one share.
//!
//! Every watcher has a queue for pictures and another for sound, each emptied by a task of its
//! own. A slow watcher only ever fills its own queues.

use std::collections::VecDeque;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use bytes::Bytes;
use mumina_protocol::{MAX_VIDEO_FRAME_BYTES, VIDEO_FRAME_HEADER_LEN};
use tokio::sync::Notify;
use tokio::time::Instant;

/// A picture that waited this long is not worth sending. QUIC itself holds some MiB per stream
/// before anything waits here, so a large keyframe alone never gets this far.
const MAX_PICTURE_AGE: Duration = Duration::from_millis(500);
/// Room for the largest keyframe and what follows it. Frames are shared between watchers.
const MAX_PICTURE_BYTES: usize = 2 * (MAX_VIDEO_FRAME_BYTES + VIDEO_FRAME_HEADER_LEN);
/// How often a watcher asks again while no keyframe comes.
const ASK_AGAIN: Duration = Duration::from_secs(1);
/// A watcher that keeps losing the picture waits longer each time before it asks for a keyframe,
/// because keyframes cost everybody quality. The encoder sends one now and then anyway.
const MAX_PENALTY: Duration = Duration::from_secs(8);
/// After this long without trouble the next request is immediate again.
const FORGIVE_AFTER: Duration = Duration::from_secs(10);

/// 480 ms of 40 ms packets.
const MAX_SOUND_PACKETS: usize = 12;
const MAX_SOUND_AGE: Duration = Duration::from_millis(500);

/// Frames that may wait at `fps`. Age is the limit that counts: this holds two seconds, so that a
/// burst after a stalled uplink passes, and only bounds the bookkeeping.
fn max_pictures(fps: u8) -> usize {
    (usize::from(fps) * 2).max(64)
}

/// How long a watcher in repeated trouble has to wait for its next keyframe request.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Penalty {
    last: Option<Instant>,
    wait: Duration,
}

impl Penalty {
    fn next(&mut self, now: Instant) -> Duration {
        let recent = self
            .last
            .is_some_and(|last| now.saturating_duration_since(last) < FORGIVE_AFTER);
        self.wait = if recent {
            (self.wait * 2).clamp(ASK_AGAIN, MAX_PENALTY)
        } else {
            Duration::ZERO
        };
        self.last = Some(now + self.wait);
        self.wait
    }
}

/// What the writer of a watcher does next.
#[derive(Debug, PartialEq, Eq)]
pub enum Next {
    Frame(Bytes),
    /// Nothing can be sent before the presenter makes a keyframe.
    WantKeyframe,
}

#[derive(Debug)]
struct Pictures {
    waiting: VecDeque<(Instant, Bytes)>,
    bytes: usize,
    max_frames: usize,
    /// Everything up to the next keyframe is useless to this watcher.
    gated: bool,
    /// When to ask for a keyframe, if one is needed.
    ask_at: Option<Instant>,
    penalty: Penalty,
    closed: bool,
}

impl Pictures {
    fn clear(&mut self) {
        self.waiting.clear();
        self.bytes = 0;
    }

    fn too_much(&self, now: Instant, more: usize) -> bool {
        self.waiting.len() >= self.max_frames
            || self.bytes + more > MAX_PICTURE_BYTES
            || self
                .waiting
                .front()
                .is_some_and(|(since, _)| now.saturating_duration_since(*since) > MAX_PICTURE_AGE)
    }

    fn ask(&mut self, now: Instant) {
        if self.ask_at.is_none() {
            self.ask_at = Some(now + self.penalty.next(now));
        }
    }
}

/// Pictures for one watcher. Starts gated: a decoder can only begin at a keyframe.
#[derive(Debug)]
pub struct PictureQueue {
    inner: Mutex<Pictures>,
    changed: Notify,
}

impl PictureQueue {
    pub(super) fn new(fps: u8, now: Instant, mut penalty: Penalty) -> Self {
        let ask_at = Some(now + penalty.next(now));
        Self {
            inner: Mutex::new(Pictures {
                waiting: VecDeque::new(),
                bytes: 0,
                max_frames: max_pictures(fps),
                gated: true,
                ask_at,
                penalty,
                closed: false,
            }),
            changed: Notify::new(),
        }
    }

    fn lock(&self) -> MutexGuard<'_, Pictures> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn penalty(&self) -> Penalty {
        self.lock().penalty
    }

    pub(super) fn set_fps(&self, fps: u8) {
        self.lock().max_frames = max_pictures(fps);
    }

    /// Queue `frame`, or drop the whole backlog and wait for a keyframe. Never blocks.
    pub(super) fn push(&self, now: Instant, frame: &Bytes, keyframe: bool) {
        let mut inner = self.lock();
        if inner.closed || (inner.gated && !keyframe) {
            return;
        }
        if inner.too_much(now, frame.len()) {
            inner.clear();
            if !keyframe {
                inner.gated = true;
                inner.ask(now);
                drop(inner);
                self.changed.notify_one();
                return;
            }
        }
        if keyframe {
            inner.gated = false;
            inner.ask_at = None;
        }
        inner.bytes += frame.len();
        inner.waiting.push_back((now, frame.clone()));
        drop(inner);
        self.changed.notify_one();
    }

    /// The presenter's own chain broke: what follows is useless until the next keyframe. What
    /// waits already is fine.
    pub(super) fn gate(&self, now: Instant) {
        let mut inner = self.lock();
        if !inner.gated {
            inner.gated = true;
            // Not this watcher's fault, so no penalty.
            inner.ask_at = Some(now);
            drop(inner);
            self.changed.notify_one();
        }
    }

    /// The watcher asks for a keyframe itself, but keeps getting what comes until then.
    pub(super) fn want_keyframe(&self, now: Instant) {
        self.lock().ask(now);
        self.changed.notify_one();
    }

    /// Come back to a [`Next::WantKeyframe`] at `at`, unless a keyframe arrives before.
    pub fn ask_again_at(&self, at: Instant) {
        let mut inner = self.lock();
        if inner.ask_at.is_some() {
            inner.ask_at = Some(at);
        }
    }

    pub(super) fn close(&self) {
        let mut inner = self.lock();
        inner.closed = true;
        inner.clear();
        drop(inner);
        self.changed.notify_one();
    }

    /// Done when the subscription is over, for the same task while it is busy writing.
    pub async fn closed(&self) {
        closed(&self.changed, || self.lock().closed).await;
    }

    /// For the one task that writes to the watcher. `None` once the subscription is over. Since
    /// it is not asked while it writes, a slow watcher causes no keyframes it cannot take.
    pub async fn next(&self) -> Option<Next> {
        loop {
            let ask_at = {
                let mut inner = self.lock();
                if inner.closed {
                    return None;
                }
                if let Some((_, frame)) = inner.waiting.pop_front() {
                    inner.bytes -= frame.len();
                    return Some(Next::Frame(frame));
                }
                let now = Instant::now();
                if inner.ask_at.is_some_and(|at| at <= now) {
                    inner.ask_at = Some(now + ASK_AGAIN);
                    return Some(Next::WantKeyframe);
                }
                inner.ask_at
            };
            // A change since the lock was released has left a permit.
            match ask_at {
                Some(at) => {
                    let _ = tokio::time::timeout_at(at, self.changed.notified()).await;
                }
                None => self.changed.notified().await,
            }
        }
    }
}

/// Wait until `is_closed`. May take the permit of another change, which does no harm because
/// `next` looks at the queue before it waits.
async fn closed(changed: &Notify, is_closed: impl Fn() -> bool) {
    while !is_closed() {
        changed.notified().await;
    }
}

#[derive(Debug, Default)]
struct Sounds {
    waiting: VecDeque<(Instant, Bytes)>,
    closed: bool,
}

/// Sound for one watcher. Each packet stands on its own, so a full queue loses the oldest.
#[derive(Debug, Default)]
pub struct SoundQueue {
    inner: Mutex<Sounds>,
    changed: Notify,
}

impl SoundQueue {
    fn lock(&self) -> MutexGuard<'_, Sounds> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub(super) fn push(&self, now: Instant, packet: &Bytes) {
        let mut inner = self.lock();
        if inner.closed {
            return;
        }
        while inner.waiting.len() >= MAX_SOUND_PACKETS
            || inner
                .waiting
                .front()
                .is_some_and(|(since, _)| now.saturating_duration_since(*since) > MAX_SOUND_AGE)
        {
            inner.waiting.pop_front();
        }
        inner.waiting.push_back((now, packet.clone()));
        drop(inner);
        self.changed.notify_one();
    }

    pub(super) fn close(&self) {
        let mut inner = self.lock();
        inner.closed = true;
        inner.waiting.clear();
        drop(inner);
        self.changed.notify_one();
    }

    /// Done when the subscription is over, for the same task while it is busy writing.
    pub async fn closed(&self) {
        closed(&self.changed, || self.lock().closed).await;
    }

    /// For the one task that writes to the watcher. `None` once the subscription is over.
    pub async fn next(&self) -> Option<Bytes> {
        loop {
            {
                let mut inner = self.lock();
                if inner.closed {
                    return None;
                }
                if let Some((_, packet)) = inner.waiting.pop_front() {
                    return Some(packet);
                }
            }
            self.changed.notified().await;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const DELTA: Bytes = Bytes::from_static(b"delta");
    const KEY: Bytes = Bytes::from_static(b"key");

    /// What the writer would do right now.
    async fn poll(queue: &PictureQueue) -> Option<Next> {
        tokio::time::timeout(Duration::from_millis(5), queue.next())
            .await
            .ok()
            .flatten()
    }

    fn waiting(queue: &PictureQueue) -> usize {
        queue.lock().waiting.len()
    }

    fn opened(fps: u8, now: Instant) -> PictureQueue {
        let queue = PictureQueue::new(fps, now, Penalty::default());
        queue.push(now, &KEY, true);
        queue
    }

    #[tokio::test]
    async fn a_new_watcher_asks_for_a_keyframe_and_begins_with_it() {
        let now = Instant::now();
        let queue = PictureQueue::new(30, now, Penalty::default());
        queue.push(now, &DELTA, false);
        assert_eq!(poll(&queue).await, Some(Next::WantKeyframe));
        assert_eq!(poll(&queue).await, None, "asks once");
        queue.push(now, &KEY, true);
        queue.push(now, &DELTA, false);
        assert_eq!(poll(&queue).await, Some(Next::Frame(KEY)));
        assert_eq!(poll(&queue).await, Some(Next::Frame(DELTA)));
        // On a still screen nothing else will come, so an unanswered request is repeated.
        queue.want_keyframe(now);
        queue.ask_again_at(Instant::now());
        assert_eq!(poll(&queue).await, Some(Next::WantKeyframe));
        queue.ask_again_at(Instant::now());
        assert_eq!(poll(&queue).await, Some(Next::WantKeyframe));
        queue.close();
        assert_eq!(queue.next().await, None);
    }

    #[test]
    fn motion_at_120_fps_and_the_largest_keyframes_fit() {
        let now = Instant::now();
        let queue = opened(120, now);
        // 4 MiB on its way, and half a second of frames behind it.
        let largest = Bytes::from(vec![0; MAX_VIDEO_FRAME_BYTES + VIDEO_FRAME_HEADER_LEN]);
        queue.push(now, &largest, true);
        for i in 1..=60u32 {
            queue.push(now + Duration::from_micros(8_333) * i, &DELTA, false);
        }
        assert_eq!(waiting(&queue), 62);
        assert!(!queue.lock().gated);
        // A burst: two seconds of frames at once.
        let queue = opened(120, now);
        for _ in 0..239 {
            queue.push(now, &DELTA, false);
        }
        assert_eq!(waiting(&queue), 240);
    }

    #[test]
    fn a_backlog_ends_at_age_bytes_or_count_and_resumes_at_a_keyframe() {
        let now = Instant::now();
        let late = now + MAX_PICTURE_AGE + Duration::from_millis(1);
        let half = Bytes::from(vec![0; MAX_PICTURE_BYTES / 2]);
        let old = opened(60, now);
        old.push(late, &DELTA, false);
        let large = opened(60, now);
        large.push(now, &half, false);
        assert_eq!(waiting(&large), 2);
        large.push(now, &half, false);
        let many = opened(15, now);
        for _ in 0..64 {
            many.push(now, &DELTA, false);
        }
        for queue in [&old, &large, &many] {
            assert!(queue.lock().gated);
            assert_eq!((waiting(queue), queue.lock().bytes), (0, 0));
            queue.push(late, &DELTA, false);
            assert_eq!(waiting(queue), 0, "useless without the lost frame");
            queue.push(late, &KEY, true);
            queue.push(late, &DELTA, false);
            assert_eq!(waiting(queue), 2);
            assert!(queue.lock().ask_at.is_none(), "the keyframe answered it");
        }
        // A keyframe that meets a stale backlog replaces it.
        let rescued = opened(60, now);
        rescued.push(late, &KEY, true);
        assert_eq!(waiting(&rescued), 1);
        assert!(!rescued.lock().gated);
    }

    #[test]
    fn a_watcher_in_constant_trouble_asks_ever_less() {
        let mut now = Instant::now();
        let mut penalty = Penalty::default();
        let mut waits = Vec::new();
        for _ in 0..6 {
            let wait = penalty.next(now);
            waits.push(wait.as_secs());
            now += wait + Duration::from_secs(1);
        }
        assert_eq!(waits, [0, 1, 2, 4, 8, 8]);
        assert_eq!(penalty.next(now + FORGIVE_AFTER), Duration::ZERO);
    }

    #[tokio::test]
    async fn sound_drops_the_oldest() {
        let now = Instant::now();
        let queue = SoundQueue::default();
        for i in 0..20u8 {
            queue.push(now, &Bytes::copy_from_slice(&[i]));
        }
        assert_eq!(queue.next().await.unwrap()[0], 8);
        let late = now + MAX_SOUND_AGE * 2;
        queue.push(late, &Bytes::from_static(b"x"));
        assert_eq!(queue.next().await.unwrap()[0], b'x');
        queue.close();
        assert_eq!(queue.next().await, None);
    }
}
