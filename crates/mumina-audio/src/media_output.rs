//! Audio output for local media playback (chat video attachments).
//!
//! A separate `cpal` output stream (the OS mixes it with the voice output) fed from a pre-allocated
//! lock-free SPSC ring of interleaved stereo `f32`. The callback is real-time safe: no allocation,
//! no locks, no logging; it only pops samples and bumps atomics. The number of frames actually
//! played doubles as the A/V master clock for the video player.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};

use cpal::traits::{DeviceTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use ringbuf::traits::{Consumer, Observer, Producer, Split};
use ringbuf::{HeapCons, HeapProd, HeapRb};

use crate::AudioError;
use crate::devices::{DeviceChoice, Direction, select_device};
use crate::echo_reference::Tap;
use crate::engine::{is_fatal, pick_output_config};
use crate::thread_priority::{Urgency, raise};

/// Seconds of decoded audio the ring can hold ahead of the playhead.
const RING_SECONDS: usize = 2;

/// State shared between the playback controller and the real-time callback.
#[derive(Debug)]
pub struct MediaAudioShared {
    played_frames: AtomicU64,
    paused: AtomicBool,
    volume_bits: AtomicU32,
    failed: AtomicBool,
}

impl MediaAudioShared {
    fn new() -> Self {
        Self {
            played_frames: AtomicU64::new(0),
            paused: AtomicBool::new(true),
            volume_bits: AtomicU32::new(1.0f32.to_bits()),
            failed: AtomicBool::new(false),
        }
    }

    /// Stereo frames handed to the device since the stream opened (excludes silence fill).
    #[must_use]
    pub fn played_frames(&self) -> u64 {
        self.played_frames.load(Ordering::Acquire)
    }

    pub fn set_paused(&self, paused: bool) {
        self.paused.store(paused, Ordering::Release);
    }

    #[must_use]
    pub fn is_paused(&self) -> bool {
        self.paused.load(Ordering::Acquire)
    }

    /// Linear gain, clamped to `0.0..=2.0`.
    pub fn set_volume(&self, volume: f32) {
        let v = if volume.is_finite() {
            volume.clamp(0.0, 2.0)
        } else {
            1.0
        };
        self.volume_bits.store(v.to_bits(), Ordering::Release);
    }

    #[must_use]
    pub fn volume(&self) -> f32 {
        f32::from_bits(self.volume_bits.load(Ordering::Acquire))
    }

    /// The device reported a stream error (e.g. unplugged); playback should fall back to a
    /// wall clock.
    #[must_use]
    pub fn has_failed(&self) -> bool {
        self.failed.load(Ordering::Acquire)
    }
}

/// One open media output stream. Starts paused; create and drop it on the same thread
/// (`cpal::Stream` is not `Send` on every platform).
pub struct MediaAudioOutput {
    _stream: Stream,
    prod: HeapProd<f32>,
    shared: Arc<MediaAudioShared>,
    sample_rate: u32,
    device_name: String,
}

impl MediaAudioOutput {
    /// Open `choice` (or the default output device when `None` / not found).
    pub fn open(choice: Option<&DeviceChoice>, buffer_ms: u16) -> Result<Self, AudioError> {
        let (device, _) = select_device(Direction::Output, choice)?;
        let device_name = device
            .description()
            .map_or_else(|_| "output".to_string(), |d| d.name().to_string());
        let (cfg, format) = pick_output_config(&device, crate::INTERNAL_SAMPLE_RATE_HZ, buffer_ms)?;
        let sample_rate = cfg.sample_rate.max(8_000);
        let rb = HeapRb::<f32>::new(sample_rate as usize * 2 * RING_SECONDS);
        let (prod, cons) = rb.split();
        let shared = Arc::new(MediaAudioShared::new());
        let stream = build_stream(&device, &cfg, format, cons, Arc::clone(&shared))?;
        Ok(Self {
            _stream: stream,
            prod,
            shared,
            sample_rate,
            device_name,
        })
    }

    #[must_use]
    pub const fn sample_rate(&self) -> u32 {
        self.sample_rate
    }

    #[must_use]
    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    #[must_use]
    pub fn shared(&self) -> Arc<MediaAudioShared> {
        Arc::clone(&self.shared)
    }

    /// Queue interleaved stereo samples; returns how many samples (always whole frames) fit.
    pub fn push(&mut self, samples: &[f32]) -> usize {
        let fit = (self.prod.vacant_len() / 2).min(samples.len() / 2) * 2;
        self.prod.push_slice(&samples[..fit])
    }

    /// Stereo frames queued but not yet played.
    #[must_use]
    pub fn queued_frames(&self) -> usize {
        self.prod.occupied_len() / 2
    }
}

fn build_stream(
    device: &cpal::Device,
    cfg: &StreamConfig,
    format: SampleFormat,
    cons: HeapCons<f32>,
    shared: Arc<MediaAudioShared>,
) -> Result<Stream, AudioError> {
    let err_shared = Arc::clone(&shared);
    let err_cb = move |err: cpal::Error| {
        if is_fatal(&err) {
            err_shared.failed.store(true, Ordering::Release);
        }
    };
    let channels = usize::from(cfg.channels).max(1);
    let stream = match format {
        SampleFormat::F32 => {
            let mut fill = Filler::new(cons, shared, channels, Tap::open(cfg.sample_rate));
            device.build_output_stream(
                *cfg,
                move |d: &mut [f32], _| fill.run(d, |s| s),
                err_cb,
                None,
            )
        }
        SampleFormat::I16 => {
            let mut fill = Filler::new(cons, shared, channels, Tap::open(cfg.sample_rate));
            device.build_output_stream(
                *cfg,
                move |d: &mut [i16], _| fill.run(d, |s| (s.clamp(-1.0, 1.0) * 32_767.0) as i16),
                err_cb,
                None,
            )
        }
        SampleFormat::U16 => {
            let mut fill = Filler::new(cons, shared, channels, Tap::open(cfg.sample_rate));
            device.build_output_stream(
                *cfg,
                move |d: &mut [u16], _| {
                    fill.run(d, |s| (s.clamp(-1.0, 1.0) * 32_767.0 + 32_768.0) as u16);
                },
                err_cb,
                None,
            )
        }
        other => {
            return Err(AudioError::DeviceError(format!(
                "unsupported output sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::DeviceError(format!("build media output stream: {e}")))?;
    stream
        .play()
        .map_err(|e| AudioError::DeviceError(format!("start media output stream: {e}")))?;
    Ok(stream)
}

/// Real-time callback body. Allocation-free and lock-free.
struct Filler {
    cons: HeapCons<f32>,
    shared: Arc<MediaAudioShared>,
    channels: usize,
    echo_tap: Tap,
    raised: bool,
}

impl Filler {
    fn new(
        cons: HeapCons<f32>,
        shared: Arc<MediaAudioShared>,
        channels: usize,
        echo_tap: Tap,
    ) -> Self {
        Self {
            cons,
            shared,
            channels,
            echo_tap,
            raised: false,
        }
    }

    fn run<T: Copy>(&mut self, data: &mut [T], convert: impl Fn(f32) -> T) {
        if !std::mem::replace(&mut self.raised, true) {
            raise(Urgency::Callback);
        }
        let paused = self.shared.paused.load(Ordering::Acquire);
        let gain = f32::from_bits(self.shared.volume_bits.load(Ordering::Relaxed));
        let mut played = 0u64;
        for frame in data.chunks_exact_mut(self.channels) {
            let (l, r) = if !paused && self.cons.occupied_len() >= 2 {
                played += 1;
                (
                    self.cons.try_pop().unwrap_or(0.0) * gain,
                    self.cons.try_pop().unwrap_or(0.0) * gain,
                )
            } else {
                (0.0, 0.0)
            };
            self.echo_tap.play(l, r);
            write_frame(frame, l, r, &convert);
        }
        if played > 0 {
            self.shared
                .played_frames
                .fetch_add(played, Ordering::AcqRel);
        }
    }
}

fn write_frame<T: Copy>(frame: &mut [T], l: f32, r: f32, convert: &impl Fn(f32) -> T) {
    match frame.len() {
        0 => {}
        1 => frame[0] = convert((l + r) * 0.5),
        _ => {
            frame[0] = convert(l);
            frame[1] = convert(r);
            for extra in &mut frame[2..] {
                *extra = convert(0.0);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn filler(channels: usize) -> (HeapProd<f32>, Filler) {
        let (prod, cons) = HeapRb::<f32>::new(64).split();
        (
            prod,
            Filler::new(
                cons,
                Arc::new(MediaAudioShared::new()),
                channels,
                Tap::open(48_000),
            ),
        )
    }

    #[test]
    fn paused_output_is_silent_and_does_not_advance_clock() {
        let (mut prod, mut fill) = filler(2);
        prod.push_slice(&[0.5; 8]);
        let mut out = [1.0f32; 8];
        fill.run(&mut out, |s| s);
        assert!(out.iter().all(|&s| s == 0.0));
        assert_eq!(fill.shared.played_frames(), 0);
        assert_eq!(fill.cons.occupied_len(), 8);
    }

    #[test]
    fn plays_with_gain_counts_frames_and_fills_underrun_with_silence() {
        let (mut prod, mut fill) = filler(3);
        fill.shared.set_paused(false);
        fill.shared.set_volume(0.5);
        prod.push_slice(&[0.8, -0.4, 0.2, 0.6]);
        let mut out = [9.0f32; 9];
        fill.run(&mut out, |s| s);
        assert_eq!(out, [0.4, -0.2, 0.0, 0.1, 0.3, 0.0, 0.0, 0.0, 0.0]);
        assert_eq!(fill.shared.played_frames(), 2);
    }

    #[test]
    fn mono_devices_get_downmix() {
        let (mut prod, mut fill) = filler(1);
        fill.shared.set_paused(false);
        prod.push_slice(&[1.0, 0.0]);
        let mut out = [0i16; 1];
        fill.run(&mut out, |s| (s * 32_767.0) as i16);
        assert_eq!(out[0], 16_383);
    }

    #[test]
    fn volume_is_clamped_and_sanitised() {
        let shared = MediaAudioShared::new();
        shared.set_volume(5.0);
        assert_eq!(shared.volume(), 2.0);
        shared.set_volume(f32::NAN);
        assert_eq!(shared.volume(), 1.0);
    }
}
