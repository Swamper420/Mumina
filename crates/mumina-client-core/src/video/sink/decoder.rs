//! The decoder thread of a watched share. Compressed pictures are decoded in order. When the
//! thread cannot keep up it leaves out everything up to the next keyframe, never single ones.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex, PoisonError, Weak};
use std::thread;
use std::time::{Duration, Instant};

use mumina_protocol::VideoFrame;
use mumina_video::{DecodeTarget, DecodedPicture, H264Decoder, VideoError};
use tracing::{debug, info, warn};

use super::VideoSink;

/// Room for a burst at 120 fps. Age is what really limits the queue.
const QUEUE_FRAMES: usize = 90;
/// Pictures that wait longer than this for the decoder are of no use.
const LONGEST_WAIT: Duration = Duration::from_millis(350);
/// Decoders that work on their own hand out pictures some time later.
const POLL_EVERY: Duration = Duration::from_millis(4);
const IDLE_WAIT: Duration = Duration::from_millis(500);
/// Consecutive hardware decode failures before falling back to software decoding.
const HW_FAILURES_BEFORE_SW: u32 = 3;
/// After this many in software, too, the stream cannot be played here.
const SW_FAILURES_BEFORE_END: u32 = 6;

struct Waiting {
    frame: VideoFrame,
    since: Instant,
}

pub(super) struct DecoderHandle {
    tx: SyncSender<Waiting>,
    target: Arc<Mutex<DecodeTarget>>,
    stop: Arc<AtomicBool>,
}

/// What became of a frame for the decoder.
pub(super) enum Fed {
    Queued,
    Full,
    Gone,
}

impl DecoderHandle {
    pub fn set_target(&self, target: DecodeTarget) {
        *self.target.lock().unwrap_or_else(PoisonError::into_inner) = target;
    }

    pub fn feed(&self, frame: VideoFrame) -> Fed {
        let since = Instant::now();
        match self.tx.try_send(Waiting { frame, since }) {
            Ok(()) => Fed::Queued,
            Err(TrySendError::Full(_)) => Fed::Full,
            Err(TrySendError::Disconnected(_)) => Fed::Gone,
        }
    }
}

impl Drop for DecoderHandle {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
    }
}

pub(super) fn spawn_decoder(
    sink: Weak<VideoSink>,
    target: DecodeTarget,
    prefer_hw: bool,
) -> DecoderHandle {
    let (tx, rx) = sync_channel(QUEUE_FRAMES);
    let target = Arc::new(Mutex::new(target));
    let stop = Arc::new(AtomicBool::new(false));
    let job = DecodeJob {
        sink,
        rx,
        target: Arc::clone(&target),
        stop: Arc::clone(&stop),
        use_hw: prefer_hw,
        decoder: None,
        failures: 0,
        refused: None,
    };
    let spawned = thread::Builder::new()
        .name("mumina-video-dec".to_string())
        .spawn(move || job.run());
    if let Err(err) = spawned {
        warn!(error = %err, "failed to spawn video decoder thread");
    }
    DecoderHandle { tx, target, stop }
}

struct DecodeJob {
    sink: Weak<VideoSink>,
    rx: Receiver<Waiting>,
    target: Arc<Mutex<DecodeTarget>>,
    stop: Arc<AtomicBool>,
    use_hw: bool,
    decoder: Option<H264Decoder>,
    failures: u32,
    /// The format that no decoder here can play.
    refused: Option<(u32, u16)>,
}

impl DecodeJob {
    fn run(mut self) {
        let mut skipping = false;
        while !self.stop.load(Ordering::Acquire) {
            let pending = self.decoder.as_ref().is_some_and(H264Decoder::has_pending);
            let wait = if pending { POLL_EVERY } else { IDLE_WAIT };
            let next = match self.rx.recv_timeout(wait) {
                Ok(next) => Some(next),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            let Some(sink) = self.sink.upgrade() else {
                break;
            };
            let Some(Waiting { frame, since }) = next else {
                if pending {
                    self.poll(&sink);
                }
                continue;
            };
            let late = since.elapsed() > LONGEST_WAIT;
            if late && !skipping {
                skipping = true;
                sink.on_decoder_behind();
            }
            if skipping {
                if late || !frame.is_keyframe() {
                    sink.on_skipped();
                    continue;
                }
                skipping = false;
            }
            let format = (frame.generation, frame.format_rev);
            if self.refused == Some(format) {
                continue;
            }
            match self.decode(&frame) {
                Ok(pictures) => {
                    self.failures = 0;
                    self.show(&sink, &frame, pictures);
                }
                Err(err) => self.on_error(&sink, format, &err),
            }
        }
    }

    fn target(&self) -> DecodeTarget {
        *self.target.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn decode(&mut self, frame: &VideoFrame) -> Result<Vec<DecodedPicture>, VideoError> {
        let target = self.target();
        let decoder = match &mut self.decoder {
            Some(open) => open,
            None => {
                let open = H264Decoder::open(self.use_hw)?;
                debug!(hw = ?open.hardware_name(), "opened H.264 decoder");
                self.decoder.insert(open)
            }
        };
        decoder.decode_at(&frame.payload, frame.timestamp_us, &target)
    }

    fn poll(&mut self, sink: &VideoSink) {
        let target = self.target();
        let Some(decoder) = &mut self.decoder else {
            return;
        };
        match decoder.poll(&target) {
            Ok(pictures) => {
                for picture in pictures {
                    self.show_one(sink, 0, 0, picture);
                }
            }
            Err(err) => {
                let format = sink.format();
                self.on_error(sink, format, &err);
            }
        }
    }

    fn show(&mut self, sink: &VideoSink, frame: &VideoFrame, pictures: Vec<DecodedPicture>) {
        for picture in pictures {
            self.show_one(sink, frame.seq, frame.timestamp_us, picture);
        }
    }

    fn show_one(&mut self, sink: &VideoSink, seq: u32, timestamp_us: u64, picture: DecodedPicture) {
        let Some(decoder) = &mut self.decoder else {
            return;
        };
        let name = decoder
            .hardware_name()
            .unwrap_or_else(|| "software".to_string());
        let timestamp_us = picture.timestamp_us.unwrap_or(timestamp_us);
        if let Some(unused) = sink.on_decoded(seq, timestamp_us, picture, &name) {
            decoder.recycle(unused);
        }
    }

    fn on_error(&mut self, sink: &VideoSink, format: (u32, u16), err: &VideoError) {
        self.failures += 1;
        debug!(error = %err, hardware = self.use_hw, "H.264 decode error");
        let hopeless = matches!(
            err,
            VideoError::Unsupported(_) | VideoError::CodecUnavailable(_)
        );
        if self.use_hw && (hopeless || self.failures >= HW_FAILURES_BEFORE_SW) {
            warn!(error = %err, "hardware H.264 decoding does not work, trying software");
            self.use_hw = false;
            self.decoder = None;
            self.failures = 0;
        } else if hopeless || self.failures >= SW_FAILURES_BEFORE_END {
            info!(error = %err, "this device cannot decode the screen share");
            self.refused = Some(format);
            self.decoder = None;
            self.failures = 0;
            sink.on_unsupported(err.to_string());
            return;
        } else if let Some(decoder) = &mut self.decoder {
            decoder.flush();
        }
        sink.on_decode_error();
    }
}
