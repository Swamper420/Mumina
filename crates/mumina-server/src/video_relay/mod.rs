//! Media-blind relay of screen shares. The server reads frame headers and never a payload.
//!
//! Each share has one [`ShareRelay`]. The tasks that receive the presenter's streams keep a handle
//! on it, so frames pass without the lock of the server state.

mod keyframes;
mod queue;
mod uplink;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use bytes::Bytes;
use mumina_protocol::{
    ChannelId, ControlMessage, ScreenShareInfo, SessionId, VideoCodec, VideoFlags, VideoFrameHeader,
};
use tokio::sync::mpsc;
use tokio::time::Instant;

use keyframes::KeyframeGate;
pub use mumina_protocol::VIDEO_STREAM_RESTART_CODE;
pub use queue::{Next, PictureQueue, SoundQueue};
use uplink::Uplink;

/// Limits of a picture side, for announcements and frames alike.
pub const PICTURE_SIDE: std::ops::RangeInclusive<u16> = 16..=7680;
/// More than any 40 ms Opus packet takes.
pub const MAX_SOUND_PACKET_BYTES: u32 = 4_000;

/// One subscription.
#[derive(Clone)]
struct Watcher {
    session: SessionId,
    pictures: Arc<PictureQueue>,
    sound: Arc<SoundQueue>,
}

/// Size and frame rate that belong to a `format_rev`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Format {
    rev: u16,
    width: u16,
    height: u16,
}

impl Format {
    /// Newer than `other`, across the wrap around.
    const fn is_after(&self, other: &Self) -> bool {
        let ahead = self.rev.wrapping_sub(other.rev);
        ahead != 0 && ahead < u16::MAX / 2
    }
}

struct Inner {
    watchers: Arc<[Watcher]>,
    fps: u8,
    has_audio: bool,
    /// As announced on the control stream, which may be ahead of the pictures or behind them.
    announced: Format,
    /// Of the newest keyframe.
    current: Option<Format>,
    /// The number that continues the chain of pictures. `None` when only a keyframe can.
    next_seq: Option<u32>,
    /// The streams that feed the share. Later streams have higher numbers.
    picture_stream: Option<u64>,
    sound_stream: Option<u64>,
}

/// One share of one presenter, from its start to its end. Another generation is another relay.
pub struct ShareRelay {
    presenter: SessionId,
    channel_id: ChannelId,
    generation: u32,
    codec: VideoCodec,
    closed: AtomicBool,
    inner: Mutex<Inner>,
    uplink: Mutex<Uplink>,
    gate: KeyframeGate,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ShareRelay {
    pub(crate) fn new(
        info: &ScreenShareInfo,
        presenter: mpsc::Sender<ControlMessage>,
        cap_kbps: Option<u32>,
    ) -> Self {
        Self {
            presenter: info.session_id,
            channel_id: info.channel_id,
            generation: info.generation,
            codec: info.codec,
            closed: AtomicBool::new(false),
            inner: Mutex::new(Inner {
                watchers: Arc::from([]),
                fps: info.fps,
                has_audio: info.has_audio,
                announced: Format {
                    rev: info.format_rev,
                    width: info.width,
                    height: info.height,
                },
                current: None,
                next_seq: None,
                picture_stream: None,
                sound_stream: None,
            }),
            uplink: Mutex::new(Uplink::new(Instant::now(), cap_kbps)),
            gate: KeyframeGate::new(presenter),
        }
    }

    pub(crate) const fn generation(&self) -> u32 {
        self.generation
    }

    /// The share is over. Its watchers' tasks end.
    pub(crate) fn close(&self) {
        self.closed.store(true, Ordering::Release);
        let watchers = std::mem::replace(&mut lock(&self.inner).watchers, Arc::from([]));
        for watcher in watchers.iter() {
            watcher.pictures.close();
            watcher.sound.close();
        }
    }

    pub(crate) fn is_closed(&self) -> bool {
        self.closed.load(Ordering::Acquire)
    }

    /// Take over a changed announcement of the same share. Watchers stay as they are.
    pub(crate) fn update(&self, info: &ScreenShareInfo) -> Result<(), &'static str> {
        let format = Format {
            rev: info.format_rev,
            width: info.width,
            height: info.height,
        };
        let mut inner = lock(&self.inner);
        if format != inner.announced && !format.is_after(&inner.announced) {
            return Err("a changed picture size needs a new format revision");
        }
        inner.announced = format;
        inner.has_audio = info.has_audio;
        inner.fps = info.fps;
        for watcher in inner.watchers.iter() {
            watcher.pictures.set_fps(info.fps);
        }
        Ok(())
    }

    /// Whether to take the payload behind `header`, which came on picture stream `stream`.
    pub(crate) fn admit_picture(&self, header: &VideoFrameHeader, stream: u64) -> bool {
        if self.is_closed()
            || header.codec != self.codec
            || header.generation != self.generation
            || header.channel_id != self.channel_id
            || header.payload_len == 0
            || !PICTURE_SIDE.contains(&header.width)
            || !PICTURE_SIDE.contains(&header.height)
        {
            return false;
        }
        let format = Format {
            rev: header.format_rev,
            width: header.width,
            height: header.height,
        };
        let mut inner = lock(&self.inner);
        let consistent = match &inner.current {
            // Every revision begins with a keyframe, and there is no way back.
            Some(current) if format.is_after(current) => {
                header.flags.contains(VideoFlags::KEYFRAME)
            }
            Some(current) => format == *current,
            None => true,
        };
        if inner.picture_stream.is_some_and(|newest| stream < newest)
            || !consistent
            || (format.rev == inner.announced.rev && format != inner.announced)
        {
            return false;
        }
        inner.picture_stream = Some(stream);
        drop(inner);
        lock(&self.uplink).picture_began(header.timestamp_us);
        true
    }

    /// Whether to take the payload behind `header`, which came on sound stream `stream`.
    pub(crate) fn admit_sound(&self, header: &VideoFrameHeader, stream: u64) -> bool {
        if self.is_closed()
            || !header.codec.is_audio()
            || header.generation != self.generation
            || header.channel_id != self.channel_id
            || !(1..=MAX_SOUND_PACKET_BYTES).contains(&header.payload_len)
            || !(1..=2).contains(&header.width)
            || header.height != 0
        {
            return false;
        }
        let mut inner = lock(&self.inner);
        if !inner.has_audio || inner.sound_stream.is_some_and(|newest| stream < newest) {
            return false;
        }
        inner.sound_stream = Some(stream);
        true
    }

    /// Bytes of this share came in, whether they turn out useful or not.
    pub(crate) fn arrived(&self, bytes: usize) {
        lock(&self.uplink).arrived(bytes);
    }

    /// Hand a complete picture to every watcher that can use it. Never blocks.
    pub(crate) fn forward_picture(&self, header: &VideoFrameHeader, stream: u64, frame: &Bytes) {
        let now = Instant::now();
        lock(&self.uplink).completed(now, header.timestamp_us, false);
        let keyframe = header.flags.contains(VideoFlags::KEYFRAME);
        let mut inner = lock(&self.inner);
        if inner.picture_stream != Some(stream) {
            return; // Replaced while this frame was coming in.
        }
        let continues = inner.next_seq == Some(header.seq);
        let usable = keyframe || continues;
        inner.next_seq = usable.then(|| header.seq.wrapping_add(1));
        if keyframe {
            inner.current = Some(Format {
                rev: header.format_rev,
                width: header.width,
                height: header.height,
            });
        }
        let watchers = Arc::clone(&inner.watchers);
        drop(inner);
        if keyframe {
            self.gate.answered();
        }
        for watcher in watchers.iter() {
            if usable {
                watcher.pictures.push(now, frame, keyframe);
            } else {
                // A frame before this one is missing, so nobody can decode it.
                watcher.pictures.gate(now);
            }
        }
    }

    /// Hand a sound packet to every watcher. Never blocks.
    pub(crate) fn forward_sound(&self, header: &VideoFrameHeader, packet: &Bytes) {
        let now = Instant::now();
        lock(&self.uplink).completed(now, header.timestamp_us, true);
        let watchers = Arc::clone(&lock(&self.inner).watchers);
        for watcher in watchers.iter() {
            watcher.sound.push(now, packet);
        }
    }

    /// Picture stream `stream` ended in the middle of a frame.
    pub(crate) fn broke_off(&self, stream: u64) {
        if self.is_fed_by(stream) {
            lock(&self.uplink).picture_broken();
        }
    }

    /// Whether the pictures come from `stream`, so that its end is the end of the share.
    pub(crate) fn is_fed_by(&self, stream: u64) -> bool {
        lock(&self.inner).picture_stream == Some(stream)
    }

    /// Add `session`, or begin anew for it. Returns the queues that its writers have to empty.
    pub(crate) fn watch(&self, session: SessionId) -> (Arc<PictureQueue>, Arc<SoundQueue>) {
        let mut inner = lock(&self.inner);
        let pictures = PictureQueue::new(inner.fps, Instant::now(), queue::Penalty::default());
        let watcher = Watcher {
            session,
            pictures: Arc::new(pictures),
            sound: Arc::default(),
        };
        let queues = (Arc::clone(&watcher.pictures), Arc::clone(&watcher.sound));
        remove(&mut inner, session);
        inner.watchers = inner.watchers.iter().cloned().chain([watcher]).collect();
        queues
    }

    /// Throw away the pictures waiting for `session` and continue at a keyframe. Its sound goes on
    /// as if nothing happened, and so does everybody else.
    pub(crate) fn resync(&self, session: SessionId) -> Option<Arc<PictureQueue>> {
        let mut inner = lock(&self.inner);
        let old = inner
            .watchers
            .iter()
            .find(|w| w.session == session)?
            .clone();
        let penalty = old.pictures.penalty();
        let pictures = Arc::new(PictureQueue::new(inner.fps, Instant::now(), penalty));
        inner.watchers = inner
            .watchers
            .iter()
            .map(|watcher| {
                let mut watcher = watcher.clone();
                if watcher.session == session {
                    watcher.pictures = Arc::clone(&pictures);
                }
                watcher
            })
            .collect();
        old.pictures.close();
        Some(pictures)
    }

    /// `false` when `session` was not watching.
    pub(crate) fn unwatch(&self, session: SessionId) -> bool {
        remove(&mut lock(&self.inner), session)
    }

    pub(crate) fn watcher_count(&self) -> u16 {
        u16::try_from(lock(&self.inner).watchers.len()).unwrap_or(u16::MAX)
    }

    /// `session` cannot continue without a keyframe, by its own account.
    pub(crate) fn keyframe_wanted_by(&self, session: SessionId) {
        let inner = lock(&self.inner);
        if let Some(watcher) = inner.watchers.iter().find(|w| w.session == session) {
            watcher.pictures.want_keyframe(Instant::now());
        }
    }

    /// What the writer of `pictures` does about [`Next::WantKeyframe`].
    pub(crate) fn request_keyframe_for(&self, pictures: &PictureQueue) {
        if let Err(later) = self.gate.request(Instant::now()) {
            pictures.ask_again_at(later);
        }
    }

    /// End a report interval: tell the presenter how it went, if anything arrived. `true` when the
    /// share is over the server's limit for good.
    pub(crate) fn report(&self) -> bool {
        let (sample, over_limit) = lock(&self.uplink).sample(Instant::now());
        if let Some(sample) = sample {
            self.gate.report(ControlMessage::VideoUplinkReport {
                generation: self.generation,
                queue_delay_ms: sample.queue_delay_ms,
                delivered_bytes: sample.delivered_bytes,
                sample_ms: sample.sample_ms,
            });
        }
        over_limit
    }

    pub(crate) const fn presenter(&self) -> SessionId {
        self.presenter
    }
}

fn remove(inner: &mut Inner, session: SessionId) -> bool {
    let Some(gone) = inner
        .watchers
        .iter()
        .find(|w| w.session == session)
        .cloned()
    else {
        return false;
    };
    gone.pictures.close();
    gone.sound.close();
    let rest = inner.watchers.iter().filter(|w| w.session != session);
    inner.watchers = rest.cloned().collect();
    true
}

#[cfg(test)]
mod tests;
