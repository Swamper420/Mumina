//! Short microphone recordings (pet chicken clucks) captured to 48 kHz mono PCM.
//!
//! The `cpal` callback (shared with `AudioEngine` via `build_capture_stream`) only downmixes
//! each frame and pushes it into a pre-allocated lock-free ring, dropping samples on overflow.
//! A dedicated OS thread drains the ring, resamples to 48 kHz, keeps at most `max` of audio
//! and publishes a live level.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::{self, JoinHandle};
use std::time::Duration;

use ringbuf::HeapRb;
use ringbuf::traits::{Consumer, Split};

use crate::devices::{DeviceChoice, Direction, select_device};
use crate::engine::{StreamHealth, build_capture_stream, pick_input_config};
use crate::resampler::LinearCubicResampler;
use crate::{AudioError, INTERNAL_SAMPLE_RATE_HZ, compute_rms_db};

/// Hint for the input stream's buffer size.
const CAPTURE_BUFFER_MS: u16 = 20;
/// How often the recorder thread drains the ring.
const DRAIN_INTERVAL: Duration = Duration::from_millis(10);
/// Samples popped from the ring per drain step.
const DRAIN_CHUNK: usize = 2048;
/// Upper bound on the up-front PCM reservation (longer recordings grow the Vec as needed).
const MAX_PREALLOC_SAMPLES: usize = INTERNAL_SAMPLE_RATE_HZ as usize * 10;
const SILENCE_DB: f32 = -100.0;

struct Shared {
    stop: AtomicBool,
    /// Live level in dBFS, stored as `f32` bits.
    level_db_bits: AtomicU32,
    /// Recorded 48 kHz samples so far.
    recorded: AtomicU64,
}

/// Records one short clip from a microphone. Stops when finished or dropped.
pub struct ClipRecorder {
    shared: Arc<Shared>,
    thread: Option<JoinHandle<Vec<f32>>>,
}

impl ClipRecorder {
    /// Open `input_device` (or the default input) and start recording up to `max` of audio.
    pub fn start(input_device: Option<&DeviceChoice>, max: Duration) -> Result<Self, AudioError> {
        let shared = Arc::new(Shared {
            stop: AtomicBool::new(false),
            level_db_bits: AtomicU32::new(SILENCE_DB.to_bits()),
            recorded: AtomicU64::new(0),
        });
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // clamped, non-negative
        let max_samples =
            (max.as_secs_f64() * f64::from(INTERNAL_SAMPLE_RATE_HZ)).min(u32::MAX.into()) as usize;
        let choice = input_device.cloned();
        let (ready_tx, ready_rx) = mpsc::sync_channel::<Result<(), AudioError>>(1);
        let thread_shared = Arc::clone(&shared);
        let thread = thread::Builder::new()
            .name("mumina-clip-recorder".to_string())
            .spawn(move || run_recorder(choice, max_samples, &thread_shared, &ready_tx))
            .map_err(|e| AudioError::Capture(format!("spawn clip recorder thread: {e}")))?;
        let ready = ready_rx.recv().unwrap_or_else(|_| {
            Err(AudioError::Capture(
                "clip recorder thread exited during init".to_string(),
            ))
        });
        if let Err(err) = ready {
            let _ = thread.join();
            return Err(err);
        }
        Ok(Self {
            shared,
            thread: Some(thread),
        })
    }

    /// Live input level of the most recent audio, in dBFS (−100 for silence).
    #[must_use]
    pub fn level_db(&self) -> f32 {
        f32::from_bits(self.shared.level_db_bits.load(Ordering::Relaxed))
    }

    /// Length of the audio recorded so far.
    #[must_use]
    pub fn elapsed(&self) -> Duration {
        let samples = self.shared.recorded.load(Ordering::Relaxed);
        Duration::from_micros(samples * 1_000_000 / u64::from(INTERNAL_SAMPLE_RATE_HZ))
    }

    /// Stop recording and return the clip as 48 kHz mono PCM.
    #[must_use]
    pub fn finish(mut self) -> Vec<f32> {
        self.stop_and_join().unwrap_or_default()
    }

    fn stop_and_join(&mut self) -> Option<Vec<f32>> {
        self.shared.stop.store(true, Ordering::Release);
        self.thread.take()?.join().ok()
    }
}

impl Drop for ClipRecorder {
    fn drop(&mut self) {
        let _ = self.stop_and_join();
    }
}

fn run_recorder(
    choice: Option<DeviceChoice>,
    max_samples: usize,
    shared: &Shared,
    ready_tx: &mpsc::SyncSender<Result<(), AudioError>>,
) -> Vec<f32> {
    let health = Arc::new(StreamHealth::default());
    // The stream is built and dropped on this thread (`cpal::Stream` is not `Send` everywhere).
    let setup = (|| {
        let (device, _) = select_device(Direction::Input, choice.as_ref())?;
        let (stream_cfg, sample_format) =
            pick_input_config(&device, INTERNAL_SAMPLE_RATE_HZ, CAPTURE_BUFFER_MS)?;
        let device_rate = stream_cfg.sample_rate.max(8_000);
        // One second of headroom; the callback drops samples if this thread falls behind.
        let (prod, cons) = HeapRb::<f32>::new(device_rate as usize).split();
        let stream = build_capture_stream(&device, &stream_cfg, sample_format, prod, &health)?;
        Ok((stream, device_rate, cons))
    })();
    let (stream, device_rate, mut cons) = match setup {
        Ok(parts) => {
            let _ = ready_tx.send(Ok(()));
            parts
        }
        Err(err) => {
            let _ = ready_tx.send(Err(err));
            return Vec::new();
        }
    };

    let mut resampler = LinearCubicResampler::new(device_rate, INTERNAL_SAMPLE_RATE_HZ);
    let mut raw = vec![0.0_f32; DRAIN_CHUNK];
    let mut resampled = Vec::<f32>::with_capacity(DRAIN_CHUNK * 2);
    let mut pcm = Vec::<f32>::with_capacity(max_samples.min(MAX_PREALLOC_SAMPLES));
    loop {
        // What was recorded before the microphone was unplugged is kept.
        let stopping = shared.stop.load(Ordering::Acquire) || health.is_lost();
        resampled.clear();
        loop {
            let n = cons.pop_slice(&mut raw);
            if n == 0 {
                break;
            }
            resampler.process(&raw[..n], &mut resampled);
        }
        if !resampled.is_empty() {
            shared
                .level_db_bits
                .store(compute_rms_db(&resampled).to_bits(), Ordering::Relaxed);
            let room = max_samples.saturating_sub(pcm.len());
            pcm.extend_from_slice(&resampled[..resampled.len().min(room)]);
            shared.recorded.store(pcm.len() as u64, Ordering::Relaxed);
        }
        if stopping {
            break;
        }
        thread::sleep(DRAIN_INTERVAL);
    }
    drop(stream);
    pcm
}
