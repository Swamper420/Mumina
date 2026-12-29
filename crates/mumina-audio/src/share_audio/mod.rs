//! Screen-share sound: capture of what the presenter hears (never Mumina's own voice playback)
//! plus the stereo Opus codec it travels in.
//!
//! - **Windows**: WASAPI process loopback of the whole system *excluding* Mumina's process tree
//!   (Windows 10 2004+, `csrc/mumina_loopback.cpp`).
//! - **Android 10+**: eligible app playback excluding Mumina via MediaProjection.
//! - **Linux**: native PipeWire links for one application or all foreign playback streams.
//!
//! Capture runs on a dedicated OS thread owned by the caller (never a `cpal` callback); Opus
//! encode/decode run on dedicated OS threads too.

use std::time::{Duration, Instant};

use opus2::{Application, Bitrate, Channels, Decoder, Encoder, Signal};
use serde::{Deserialize, Serialize};

use crate::AudioError;

#[cfg(any(test, target_os = "android"))]
pub mod android;
#[cfg(mumina_pipewire)]
mod linux;
#[cfg(all(target_os = "windows", mumina_loopback))]
mod windows;

/// Sample rate of captured and transmitted share audio.
pub const SHARE_AUDIO_RATE_HZ: u32 = 48_000;
/// Interleaved stereo.
pub const SHARE_AUDIO_CHANNELS: usize = 2;
/// 40 ms per Opus packet: half the packet rate of 20 ms for the same quality, and latency is
/// dominated by video anyway.
pub const SHARE_AUDIO_FRAME_SAMPLES: usize = 1920;
/// Interleaved samples in one packet.
pub const SHARE_AUDIO_FRAME_LEN: usize = SHARE_AUDIO_FRAME_SAMPLES * SHARE_AUDIO_CHANNELS;
/// Transparent stereo music quality.
pub const SHARE_AUDIO_BITRATE_KBPS: i32 = 128;
/// Longest Opus packet (120 ms) as interleaved stereo samples: decoder output bound.
pub const SHARE_AUDIO_MAX_DECODE_LEN: usize = 5760 * SHARE_AUDIO_CHANNELS;

/// How this platform captures share audio.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShareAudioMode {
    /// Everything the system plays except Mumina itself (Windows and Android).
    SystemExceptSelf,
    /// Native PipeWire supports all foreign output or a single application.
    SystemOrApplication,
}

/// Whether share audio can be captured here, shown next to the "Share audio" checkbox.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareAudioSupport {
    pub mode: ShareAudioMode,
    pub available: bool,
    /// Why it is unavailable (missing library, server or unsupported OS build).
    pub reason: Option<String>,
}

/// An application currently playing sound (Linux app picker).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ShareAudioApp {
    /// Stable key across stream restarts (process binary, else application name).
    pub id: String,
    pub name: String,
}

/// What to capture.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ShareAudioSource {
    SystemExceptSelf,
    Application {
        id: String,
    },
    /// Headless tests: a paced 440 Hz tone.
    Synthetic,
}

/// A running share-audio capture. Produces interleaved stereo `f32` at 48 kHz.
pub trait ShareAudioCapture: Send {
    /// Wait up to `timeout` for audio and append it to `out`. Returns the number of samples
    /// appended (0 when nothing arrived; silence is often not delivered at all).
    fn read(&mut self, out: &mut Vec<f32>, timeout: Duration) -> Result<usize, AudioError>;

    /// Human-readable description for logs.
    fn describe(&self) -> String;
}

#[must_use]
pub fn share_audio_support() -> ShareAudioSupport {
    #[cfg(mumina_pipewire)]
    {
        linux::options().0
    }
    #[cfg(all(target_os = "windows", mumina_loopback))]
    {
        ShareAudioSupport {
            mode: ShareAudioMode::SystemExceptSelf,
            available: true,
            reason: None,
        }
    }
    #[cfg(target_os = "android")]
    {
        android::support()
    }
    #[cfg(not(any(
        mumina_pipewire,
        target_os = "android",
        all(target_os = "windows", mumina_loopback)
    )))]
    {
        ShareAudioSupport {
            mode: ShareAudioMode::SystemExceptSelf,
            available: false,
            reason: Some("sharing sound is not supported on this platform".to_string()),
        }
    }
}

/// Probe support and enumerate apps in one bounded registry visit.
#[must_use]
pub fn share_audio_options() -> (ShareAudioSupport, Vec<ShareAudioApp>) {
    #[cfg(mumina_pipewire)]
    {
        linux::options()
    }
    #[cfg(not(mumina_pipewire))]
    {
        (share_audio_support(), Vec::new())
    }
}

/// Applications currently playing sound (empty where capture is not per-application).
#[must_use]
pub fn list_share_audio_apps() -> Vec<ShareAudioApp> {
    #[cfg(mumina_pipewire)]
    {
        linux::options().1
    }
    #[cfg(not(mumina_pipewire))]
    {
        Vec::new()
    }
}

/// Start capturing `source`. Blocking (connects to PipeWire or activates WASAPI): call it
/// off the async runtime.
pub fn open_share_audio(
    source: &ShareAudioSource,
) -> Result<Box<dyn ShareAudioCapture>, AudioError> {
    match source {
        #[cfg(target_os = "android")]
        ShareAudioSource::SystemExceptSelf => android::open(),
        ShareAudioSource::Synthetic => Ok(Box::new(SyntheticShareAudio::new())),
        #[cfg(mumina_pipewire)]
        ShareAudioSource::Application { id } if !id.trim().is_empty() => {
            linux::Capture::open(Some(id))
        }
        #[cfg(mumina_pipewire)]
        ShareAudioSource::SystemExceptSelf => linux::Capture::open(None),
        #[cfg(all(target_os = "windows", mumina_loopback))]
        ShareAudioSource::SystemExceptSelf => Ok(Box::new(windows::LoopbackCapture::open()?)),
        #[allow(unreachable_patterns)] // Justification: which arms exist depends on the target.
        other => Err(AudioError::Capture(format!(
            "{other:?} audio capture is not available on this platform"
        ))),
    }
}

/// Paced 440 Hz stereo tone, for headless end-to-end tests.
pub struct SyntheticShareAudio {
    started: Instant,
    produced: u64,
    phase: f32,
}

impl SyntheticShareAudio {
    #[must_use]
    pub fn new() -> Self {
        Self {
            started: Instant::now(),
            produced: 0,
            phase: 0.0,
        }
    }
}

impl Default for SyntheticShareAudio {
    fn default() -> Self {
        Self::new()
    }
}

impl ShareAudioCapture for SyntheticShareAudio {
    fn read(&mut self, out: &mut Vec<f32>, timeout: Duration) -> Result<usize, AudioError> {
        // Deliver in 10 ms chunks at real-time pace.
        let chunk = (SHARE_AUDIO_RATE_HZ / 100) as u64;
        let due = Duration::from_micros(
            (self.produced + chunk) * 1_000_000 / u64::from(SHARE_AUDIO_RATE_HZ),
        );
        let wait = due.saturating_sub(self.started.elapsed());
        if wait > timeout {
            std::thread::sleep(timeout);
            return Ok(0);
        }
        std::thread::sleep(wait);
        let step = 2.0 * std::f32::consts::PI * 440.0 / SHARE_AUDIO_RATE_HZ as f32;
        for _ in 0..chunk {
            let v = 0.25 * self.phase.sin();
            out.push(v);
            out.push(v);
            self.phase = (self.phase + step) % (2.0 * std::f32::consts::PI);
        }
        self.produced += chunk;
        Ok(chunk as usize * SHARE_AUDIO_CHANNELS)
    }

    fn describe(&self) -> String {
        "synthetic 440 Hz tone".to_string()
    }
}

/// 48 kHz stereo music-mode Opus encoder for share audio.
pub struct ShareAudioEncoder {
    inner: Encoder,
}

impl ShareAudioEncoder {
    pub fn new() -> Result<Self, AudioError> {
        let codec = |e: opus2::Error| AudioError::Codec(e.to_string());
        let mut inner = Encoder::new(SHARE_AUDIO_RATE_HZ, Channels::Stereo, Application::Audio)
            .map_err(codec)?;
        inner
            .set_bitrate(Bitrate::Bits(SHARE_AUDIO_BITRATE_KBPS * 1000))
            .map_err(codec)?;
        inner.set_vbr(true).map_err(codec)?;
        inner.set_signal(Signal::Music).map_err(codec)?;
        Ok(Self { inner })
    }

    /// Encode exactly [`SHARE_AUDIO_FRAME_LEN`] interleaved samples into `out`.
    pub fn encode(&mut self, pcm: &[f32], out: &mut [u8]) -> Result<usize, AudioError> {
        if pcm.len() != SHARE_AUDIO_FRAME_LEN {
            return Err(AudioError::InvalidFrameLength {
                got: pcm.len(),
                expected: SHARE_AUDIO_FRAME_LEN,
            });
        }
        self.inner
            .encode_float(pcm, out)
            .map_err(|e| AudioError::Codec(e.to_string()))
    }
}

/// 48 kHz stereo Opus decoder for received share audio.
pub struct ShareAudioDecoder {
    inner: Decoder,
}

impl ShareAudioDecoder {
    pub fn new() -> Result<Self, AudioError> {
        let inner = Decoder::new(SHARE_AUDIO_RATE_HZ, Channels::Stereo)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        Ok(Self { inner })
    }

    /// Decode one packet into `out` (at least [`SHARE_AUDIO_MAX_DECODE_LEN`] long). Returns
    /// the number of interleaved samples written.
    pub fn decode(&mut self, packet: &[u8], out: &mut [f32]) -> Result<usize, AudioError> {
        if out.len() < SHARE_AUDIO_MAX_DECODE_LEN {
            return Err(AudioError::InvalidFrameLength {
                got: out.len(),
                expected: SHARE_AUDIO_MAX_DECODE_LEN,
            });
        }
        let per_channel = self
            .inner
            .decode_float(packet, &mut out[..SHARE_AUDIO_MAX_DECODE_LEN], false)
            .map_err(|e| AudioError::Codec(e.to_string()))?;
        Ok(per_channel * SHARE_AUDIO_CHANNELS)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stereo_opus_round_trip_keeps_the_tone() {
        let mut src = SyntheticShareAudio::new();
        let mut pcm = Vec::new();
        while pcm.len() < SHARE_AUDIO_FRAME_LEN * 6 {
            src.read(&mut pcm, Duration::from_millis(50)).expect("read");
        }
        let mut enc = ShareAudioEncoder::new().expect("encoder");
        let mut dec = ShareAudioDecoder::new().expect("decoder");
        let mut packet = vec![0u8; 4000];
        let mut out = vec![0f32; SHARE_AUDIO_MAX_DECODE_LEN];
        let mut energy = 0f32;
        for frame in pcm.as_chunks::<SHARE_AUDIO_FRAME_LEN>().0.iter().take(6) {
            let n = enc.encode(frame, &mut packet).expect("encode");
            assert!(n > 0 && n < 1500, "packet {n} bytes");
            let got = dec.decode(&packet[..n], &mut out).expect("decode");
            assert_eq!(got, SHARE_AUDIO_FRAME_LEN);
            assert!(out[..got].iter().all(|s| s.is_finite()));
            energy = out[..got].iter().map(|s| s * s).sum::<f32>() / got as f32;
        }
        // 0.25 amplitude sine -> RMS^2 ~ 0.031.
        assert!(energy > 0.01, "decoded energy {energy}");
        assert!(enc.encode(&pcm[..10], &mut packet).is_err());
    }

    #[test]
    fn synthetic_source_is_paced_in_real_time() {
        let mut src = SyntheticShareAudio::new();
        let started = Instant::now();
        let mut pcm = Vec::new();
        while started.elapsed() < Duration::from_millis(200) {
            src.read(&mut pcm, Duration::from_millis(20)).expect("read");
        }
        let secs = pcm.len() as f32 / (SHARE_AUDIO_RATE_HZ as f32 * 2.0);
        assert!((0.15..0.3).contains(&secs), "{secs} s of audio in ~0.2 s");
    }
}
