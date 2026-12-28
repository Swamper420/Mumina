//! Real-time safe client audio engine primitives for Mumina.
//!
//! Boundary invariant: ZERO networking (`quinn`) and ZERO GUI (Slint) dependencies.
//! Real-time invariant: NEVER allocate, lock, log, or do I/O inside `cpal` callbacks.

#[cfg(feature = "devices")]
pub mod clip;
#[cfg(feature = "devices")]
pub mod cue_player;
#[cfg(feature = "devices")]
pub mod cues;
#[cfg(feature = "devices")]
pub mod dpdfnet;
#[cfg(feature = "devices")]
pub mod engine;
pub mod jitter;
#[cfg(feature = "devices")]
pub mod media_output;
#[cfg(feature = "opus")]
pub mod mixer;
pub mod model_manifest;
pub mod normalizer;
#[cfg(feature = "opus")]
pub mod opus_codec;
#[cfg(feature = "opus")]
pub mod pipeline;
pub mod resampler;
#[cfg(feature = "devices")]
pub mod share_audio;
#[cfg(feature = "opus")]
mod splice;

use serde::{Deserialize, Serialize};
use thiserror::Error;

#[cfg(feature = "devices")]
pub use clip::{ClipRecorder, decode_clip, encode_clip};
#[cfg(feature = "devices")]
pub use cue_player::CuePlayer;
#[cfg(feature = "devices")]
pub use cues::{
    CueMixer, CueSound, CueSynth, PackClip, SOUND_GROUPS, SoundBank, SoundClip, SoundCue,
    SoundGroup, SoundOrigin,
};
#[cfg(feature = "devices")]
pub use dpdfnet::{DpdfNetConfig, DpdfNetDenoiser, VorbisStftProcessor, make_vorbis_window};
#[cfg(feature = "devices")]
pub use engine::{
    AudioCueHandle, AudioEngine, AudioEngineConfig, DenoiserEngineConfig, LiveAudioParams,
    play_cue_oneshot,
};
pub use jitter::{JitterBuffer, JitterBufferConfig, JitterPacket, JitterPop, JitterStats};
#[cfg(feature = "devices")]
pub use media_output::{MediaAudioOutput, MediaAudioShared};
#[cfg(feature = "opus")]
pub use mixer::{MAX_SENDER_GAIN, MixerTelemetry, VoiceMixer};
pub use model_manifest::{
    ModelManifest, ModelManifestEntry, compute_file_sha256, default_model_manifest, find_model,
    verify_model_sha256,
};
pub use normalizer::{NormalizerConfig, VoiceNormalizer};
#[cfg(feature = "opus")]
pub use opus_codec::{
    OpusConfig, OpusDecoder, OpusEncoder, OpusFrameDuration, OpusMusicConfig, StereoOpusDecoder,
    StereoOpusEncoder, opus_packet_channels,
};
#[cfg(feature = "opus")]
pub use pipeline::{
    CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame, SelfTestReport,
    run_dsp_loopback_self_test,
};
pub use resampler::{
    LinearCubicResampler, StereoResampler, interleaved_to_mono, mono_to_interleaved,
};
#[cfg(feature = "devices")]
pub use share_audio::{
    ShareAudioApp, ShareAudioCapture, ShareAudioDecoder, ShareAudioEncoder, ShareAudioMode,
    ShareAudioSource, ShareAudioSupport, list_share_audio_apps, open_share_audio,
    share_audio_support,
};

/// Internal DSP sample rate used across DPDFNet, VAD, Opus, and the mixer.
pub const INTERNAL_SAMPLE_RATE_HZ: u32 = 48_000;

/// Fixed 10 ms hop size at 48 kHz (matches DPDFNet streaming frame length).
pub const DPDFNET_HOP_SAMPLES: usize = 480;

/// Default DPDFNet model ID for fresh installs on this platform.
/// Android uses the lightweight 16 kHz baseline model (161 FFT bins vs 481) for battery & CPU.
#[cfg(target_os = "android")]
pub const DEFAULT_DPDFNET_MODEL: &str = "dpdfnet_baseline";

/// Default DPDFNet model ID for fresh installs on this platform.
#[cfg(not(target_os = "android"))]
pub const DEFAULT_DPDFNET_MODEL: &str = "dpdfnet2_48khz_hr";

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("invalid frame length: got {got}, expected {expected}")]
    InvalidFrameLength { got: usize, expected: usize },
    #[error("audio device enumeration failed: {0}")]
    DeviceError(String),
    #[error("denoiser error: {0}")]
    Denoiser(String),
    #[error("Opus codec error: {0}")]
    Codec(String),
    #[error("audio capture error: {0}")]
    Capture(String),
}

/// Explicit runtime state of noise suppression—never fake an active denoiser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DenoiserStatus {
    Bypassed,
    DpdfNetActive { model: String },
    ModelMissing { expected_path: String },
    LoadError { model: String, reason: String },
}

/// Pluggable noise suppression contract implemented by `BypassDenoiser` and `DpdfNetDenoiser`.
pub trait Denoiser: Send {
    /// Fixed processing frame size in samples at 48 kHz (480 samples = 10 ms for DPDFNet).
    fn frame_samples(&self) -> usize;

    /// Algorithmic lookahead/filter latency in milliseconds for telemetry.
    fn latency_ms(&self) -> f32;

    /// Denoise one 48 kHz mono PCM frame in-place (`f32` in `[-1.0, 1.0]`).
    fn process_frame(&mut self, frame: &mut [f32]) -> Result<(), AudioError>;

    /// Reset internal stateful buffers / RNN hidden states.
    fn reset(&mut self);

    /// Explicit status surfaced to telemetry and UI.
    fn status(&self) -> DenoiserStatus;

    /// Adjust attenuation limit in dB (`6..=100`, where 100 disables attenuation cap).
    fn set_attenuation_limit_db(&mut self, _limit_db: f32) {}

    /// Adjust wet/dry mix percentage (`0..=100`).
    fn set_wet_mix_pct(&mut self, _wet_mix_pct: u8) {}

    /// Smoothed per-hop inference time in milliseconds (0.0 for bypass).
    fn avg_inference_ms(&self) -> f32 {
        0.0
    }
}

/// Explicit no-op pass-through denoiser used when noise suppression is disabled or unconfigured.
#[derive(Debug, Default)]
pub struct BypassDenoiser;

impl Denoiser for BypassDenoiser {
    fn frame_samples(&self) -> usize {
        DPDFNET_HOP_SAMPLES
    }

    fn latency_ms(&self) -> f32 {
        0.0
    }

    fn process_frame(&mut self, frame: &mut [f32]) -> Result<(), AudioError> {
        if frame.len() != DPDFNET_HOP_SAMPLES {
            return Err(AudioError::InvalidFrameLength {
                got: frame.len(),
                expected: DPDFNET_HOP_SAMPLES,
            });
        }
        Ok(())
    }

    fn reset(&mut self) {}

    fn status(&self) -> DenoiserStatus {
        DenoiserStatus::Bypassed
    }
}

/// Hysteresis-based Voice Activity Detection gate with configurable release ramp
/// (allocation-free in `process_frame`).
#[derive(Debug, Clone)]
pub struct VadGate {
    open_threshold_db: f32,
    close_threshold_db: f32,
    hold_frames: u32,
    release_frames: u32,
    is_open: bool,
    remaining_hold: u32,
    remaining_release: u32,
}

impl VadGate {
    #[must_use]
    pub fn new(
        open_threshold_db: f32,
        close_threshold_db: f32,
        hold_ms: u32,
        frame_ms: u32,
    ) -> Self {
        Self::new_with_release(open_threshold_db, close_threshold_db, hold_ms, 0, frame_ms)
    }

    #[must_use]
    pub fn new_with_release(
        open_threshold_db: f32,
        close_threshold_db: f32,
        hold_ms: u32,
        release_ms: u32,
        frame_ms: u32,
    ) -> Self {
        let safe_frame_ms = frame_ms.max(1);
        let hold_frames = hold_ms.div_ceil(safe_frame_ms);
        let release_frames = release_ms.div_ceil(safe_frame_ms);
        Self {
            open_threshold_db,
            close_threshold_db: close_threshold_db.min(open_threshold_db),
            hold_frames,
            release_frames,
            is_open: false,
            remaining_hold: 0,
            remaining_release: 0,
        }
    }

    /// Update VAD thresholds and hold duration live without dropping current gate state.
    pub fn reconfigure(
        &mut self,
        open_threshold_db: f32,
        close_threshold_db: f32,
        hold_ms: u32,
        frame_ms: u32,
    ) {
        self.reconfigure_with_release(open_threshold_db, close_threshold_db, hold_ms, 0, frame_ms);
    }

    /// Update VAD thresholds, hold duration, and release ramp live.
    pub fn reconfigure_with_release(
        &mut self,
        open_threshold_db: f32,
        close_threshold_db: f32,
        hold_ms: u32,
        release_ms: u32,
        frame_ms: u32,
    ) {
        let safe_frame_ms = frame_ms.max(1);
        self.open_threshold_db = open_threshold_db;
        self.close_threshold_db = close_threshold_db.min(open_threshold_db);
        self.hold_frames = hold_ms.div_ceil(safe_frame_ms);
        self.release_frames = release_ms.div_ceil(safe_frame_ms);
        if self.remaining_hold > self.hold_frames {
            self.remaining_hold = self.hold_frames;
        }
        if self.remaining_release > self.release_frames {
            self.remaining_release = self.release_frames;
        }
    }

    /// Evaluate one PCM frame and return `(gate_open, rms_db)`.
    pub fn process_frame(&mut self, samples: &[f32]) -> (bool, f32) {
        let (open, rms_db, _) = self.process_frame_with_gain(samples);
        (open, rms_db)
    }

    /// Evaluate one PCM frame and return `(gate_open, rms_db, release_gain)` where
    /// `release_gain` ramps linearly from `1.0 -> 0.0` during the release tail.
    pub fn process_frame_with_gain(&mut self, samples: &[f32]) -> (bool, f32, f32) {
        let rms_db = compute_rms_db(samples);
        let mut gain = 1.0_f32;
        if self.is_open {
            if rms_db >= self.close_threshold_db {
                self.remaining_hold = self.hold_frames;
                self.remaining_release = self.release_frames;
            } else if self.remaining_hold > 0 {
                self.remaining_hold -= 1;
                self.remaining_release = self.release_frames;
            } else if self.remaining_release > 0 {
                gain = self.remaining_release as f32 / (self.release_frames as f32 + 1.0);
                self.remaining_release -= 1;
            } else {
                self.is_open = false;
                gain = 0.0;
            }
        } else if rms_db >= self.open_threshold_db {
            self.is_open = true;
            self.remaining_hold = self.hold_frames;
            self.remaining_release = self.release_frames;
        } else {
            gain = 0.0;
        }
        (self.is_open, rms_db, gain)
    }

    pub fn reset(&mut self) {
        self.is_open = false;
        self.remaining_hold = 0;
        self.remaining_release = 0;
    }
}

/// Compute RMS loudness in dBFS (clamped at -100 dBFS for silence).
#[must_use]
pub fn compute_rms_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -100.0;
    }
    let sum_sq: f32 = samples.iter().map(|&s| s * s).sum();
    let rms = (sum_sq / samples.len() as f32).sqrt();
    if rms <= 1e-5 {
        -100.0
    } else {
        20.0 * rms.log10()
    }
}

/// Compute peak amplitude in dBFS (clamped at -100 dBFS for silence).
#[must_use]
pub fn compute_peak_db(samples: &[f32]) -> f32 {
    if samples.is_empty() {
        return -100.0;
    }
    let peak = samples
        .iter()
        .copied()
        .map(f32::abs)
        .fold(0.0_f32, f32::max);
    if peak <= 1e-5 {
        -100.0
    } else {
        20.0 * peak.log10()
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceInfo {
    pub id: String,
    pub name: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct AudioDeviceInventory {
    pub inputs: Vec<AudioDeviceInfo>,
    pub outputs: Vec<AudioDeviceInfo>,
}

/// Enumerate available audio input and output devices via `cpal`.
/// Gracefully returns empty lists in headless environments without an audio daemon.
///
/// Android lists nothing, so only "System Default" is offered: Android routes audio to the
/// headset, Bluetooth or speaker itself. cpal's Oboe host names every built-in device after
/// the phone model, so they could not be told apart, and it decides whether a device is an
/// input or an output by asking `getMinBufferSize` over JNI for every sample rate, channel
/// count and format of every device, which took seconds and held up Settings.
#[must_use]
#[cfg(target_os = "android")]
#[cfg(feature = "devices")]
pub fn list_audio_devices() -> AudioDeviceInventory {
    AudioDeviceInventory::default()
}

/// Enumerate available audio input and output devices via `cpal`.
/// Gracefully returns empty lists in headless environments without an audio daemon.
#[must_use]
#[cfg(not(target_os = "android"))]
#[cfg(feature = "devices")]
pub fn list_audio_devices() -> AudioDeviceInventory {
    use cpal::traits::{DeviceTrait, HostTrait};
    let host = cpal::default_host();
    let device_name = |d: cpal::Device| d.description().ok().map(|desc| desc.name().to_string());
    let default_in = host.default_input_device().and_then(device_name);
    let default_out = host.default_output_device().and_then(device_name);

    let inputs = host
        .input_devices()
        .map(|devs| {
            devs.filter_map(device_name)
                .map(|name| AudioDeviceInfo {
                    is_default: default_in.as_deref() == Some(name.as_str()),
                    id: name.clone(),
                    name,
                })
                .collect()
        })
        .unwrap_or_default();

    let outputs = host
        .output_devices()
        .map(|devs| {
            devs.filter_map(device_name)
                .map(|name| AudioDeviceInfo {
                    is_default: default_out.as_deref() == Some(name.as_str()),
                    id: name.clone(),
                    name,
                })
                .collect()
        })
        .unwrap_or_default();

    AudioDeviceInventory { inputs, outputs }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bytes::Bytes;
    use mumina_protocol::VoiceFlags;
    use std::f32::consts::TAU;

    fn sine_frame(freq_hz: f32, amp: f32, start_sample: usize, len: usize) -> Vec<f32> {
        (0..len)
            .map(|i| {
                let t = (start_sample + i) as f32 / INTERNAL_SAMPLE_RATE_HZ as f32;
                amp * (TAU * freq_hz * t).sin()
            })
            .collect()
    }

    #[test]
    fn bypass_denoiser_validates_frame_size() {
        let mut denoiser = BypassDenoiser;
        let mut frame = vec![0.25_f32; DPDFNET_HOP_SAMPLES];
        denoiser.process_frame(&mut frame).expect("valid 10ms hop");
        assert_eq!(denoiser.status(), DenoiserStatus::Bypassed);

        let mut short = vec![0.0_f32; 10];
        assert!(denoiser.process_frame(&mut short).is_err());
    }

    #[test]
    fn vad_gate_hysteresis_and_hold() {
        let mut vad = VadGate::new(-30.0, -40.0, 20, 10);
        let silence = vec![0.0_f32; DPDFNET_HOP_SAMPLES];
        let loud = vec![0.25_f32; DPDFNET_HOP_SAMPLES]; // ~ -12 dBFS

        assert!(!vad.process_frame(&silence).0);
        assert!(vad.process_frame(&loud).0);
        // Remains open during 20ms hold (2 frames of 10ms)
        assert!(vad.process_frame(&silence).0);
        assert!(vad.process_frame(&silence).0);
        // Closes once hold expires
        assert!(!vad.process_frame(&silence).0);
    }

    #[test]
    fn vad_gate_release_ramp_tapers_before_closing() {
        let mut vad = VadGate::new_with_release(-30.0, -40.0, 10, 30, 10);
        let silence = vec![0.0_f32; DPDFNET_HOP_SAMPLES];
        let loud = vec![0.25_f32; DPDFNET_HOP_SAMPLES];

        assert_eq!(vad.process_frame_with_gain(&loud).2, 1.0);
        // 1 frame hold (10ms)
        let (open_hold, _, gain_hold) = vad.process_frame_with_gain(&silence);
        assert!(open_hold);
        assert_eq!(gain_hold, 1.0);
        // 3 release frames (30ms) tapering smoothly down
        let (o1, _, g1) = vad.process_frame_with_gain(&silence);
        let (o2, _, g2) = vad.process_frame_with_gain(&silence);
        let (o3, _, g3) = vad.process_frame_with_gain(&silence);
        assert!(o1 && o2 && o3);
        assert!(g1 < 1.0 && g1 > g2 && g2 > g3 && g3 > 0.0);
        // Closes on next frame
        let (o4, _, g4) = vad.process_frame_with_gain(&silence);
        assert!(!o4);
        assert_eq!(g4, 0.0);

        assert!(compute_peak_db(&silence) <= -100.0);
        assert!((compute_peak_db(&loud) - (-12.04)).abs() < 0.2);
    }

    #[cfg(feature = "opus")]
    #[test]
    fn opus_sine_wave_round_trip_preserves_energy() {
        let mut enc = OpusEncoder::new(OpusConfig::default()).expect("encoder");
        let mut dec = OpusDecoder::new(enc.frame_samples()).expect("decoder");
        let mut opus_buf = [0u8; 1500];
        let mut pcm_out = vec![0.0_f32; enc.frame_samples()];

        let mut last_rms = -100.0;
        for idx in 0..10 {
            let pcm_in = sine_frame(440.0, 0.4, idx * enc.frame_samples(), enc.frame_samples());
            let len = enc.encode_frame(&pcm_in, &mut opus_buf).expect("encode");
            assert!(len > 0);
            let decoded = dec
                .decode_frame(&opus_buf[..len], &mut pcm_out, false)
                .expect("decode");
            assert_eq!(decoded, enc.frame_samples());
            assert!(pcm_out.iter().all(|s| s.is_finite()));
            last_rms = compute_rms_db(&pcm_out);
        }
        assert!(last_rms > -20.0, "expected strong RMS, got {last_rms}");
    }

    #[test]
    fn jitter_buffer_reorders_plc_and_drains_eos() {
        let mut jb = JitterBuffer::new(JitterBufferConfig {
            min_delay_ms: 20,
            max_delay_ms: 160,
            frame_ms: 20,
        });

        // Push packet 0 and out-of-order packet 2 (leaving gap at 1).
        jb.push(
            JitterPacket {
                generation: 0,
                seq: 0,
                timestamp: 0,
                flags: VoiceFlags::NONE,
                payload: Bytes::from_static(&[1]),
            },
            0.0,
        );
        // Still buffering (40 ms until the connection is measured), so pop yields Silence.
        assert_eq!(jb.pop(0.0), JitterPop::Silence);

        jb.push(
            JitterPacket {
                generation: 0,
                seq: 2,
                timestamp: 1920,
                flags: VoiceFlags::END_OF_STREAM,
                payload: Bytes::from_static(&[3]),
            },
            20.0,
        );

        match jb.pop(20.0) {
            JitterPop::Packet(p) => assert_eq!(p.seq, 0),
            other => panic!("expected packet 0, got {other:?}"),
        }
        assert_eq!(jb.pop(20.0), JitterPop::Plc);
        match jb.pop(20.0) {
            JitterPop::Packet(p) => assert_eq!(p.seq, 2),
            other => panic!("expected packet 2, got {other:?}"),
        }
        // Clean EOS drain returns to Silence.
        assert_eq!(jb.pop(20.0), JitterPop::Silence);
        assert!(!jb.is_active());
    }

    #[cfg(feature = "opus")]
    #[test]
    fn mixer_sums_multiple_senders_with_soft_limiter() {
        let mut enc1 = OpusEncoder::new(OpusConfig::default()).expect("enc1");
        let mut enc2 = OpusEncoder::new(OpusConfig::default()).expect("enc2");
        let frame_samples = enc1.frame_samples();
        let mut mixer = VoiceMixer::new(frame_samples, JitterBufferConfig::default(), true);
        let mut buf1 = [0u8; 1500];
        let mut buf2 = [0u8; 1500];

        for idx in 0..5 {
            let s1 = sine_frame(440.0, 0.8, idx * frame_samples, frame_samples);
            let s2 = sine_frame(554.37, 0.8, idx * frame_samples, frame_samples);
            let n1 = enc1.encode_frame(&s1, &mut buf1).expect("encode 1");
            let n2 = enc2.encode_frame(&s2, &mut buf2).expect("encode 2");

            mixer
                .push_packet(
                    10,
                    JitterPacket {
                        generation: 0,
                        seq: idx as u32,
                        timestamp: (idx * frame_samples) as u32,
                        flags: VoiceFlags::NONE,
                        payload: Bytes::copy_from_slice(&buf1[..n1]),
                    },
                )
                .expect("push 1");
            mixer
                .push_packet(
                    20,
                    JitterPacket {
                        generation: 0,
                        seq: idx as u32,
                        timestamp: (idx * frame_samples) as u32,
                        flags: VoiceFlags::NONE,
                        payload: Bytes::copy_from_slice(&buf2[..n2]),
                    },
                )
                .expect("push 2");
        }

        let mut out = vec![0.0_f32; frame_samples];
        mixer.mix_frame(&mut out).expect("mix");
        mixer.mix_frame(&mut out).expect("mix 2");
        assert!(
            out.iter()
                .all(|&s| s.is_finite() && (-1.0..=1.0).contains(&s))
        );
        assert_eq!(mixer.speaking_senders(), vec![10, 20]);
    }

    #[cfg(feature = "opus")]
    #[test]
    fn capture_processor_emits_eos_on_speaking_to_silent() {
        let enc = OpusEncoder::new(OpusConfig::default()).expect("enc");
        let frame_samples = enc.frame_samples();
        let vad = VadGate::new(-30.0, -40.0, 0, 20);
        let mut proc = CaptureProcessor::new(Box::new(BypassDenoiser), vad, enc, 1.0);

        let loud = sine_frame(440.0, 0.4, 0, frame_samples);
        let silence = vec![0.0_f32; frame_samples];

        // Silent initially -> None.
        assert!(proc.process_frame(&silence, None).unwrap().is_none());

        // Loud -> active voice frame without EOS.
        let active = proc
            .process_frame(&loud, None)
            .unwrap()
            .expect("voice frame");
        assert!(!active.flags.contains(VoiceFlags::END_OF_STREAM));

        // Transition to silence -> emits EOS frame, then None thereafter.
        let eos = proc
            .process_frame(&silence, None)
            .unwrap()
            .expect("eos frame");
        assert!(eos.flags.contains(VoiceFlags::END_OF_STREAM));
        assert!(proc.process_frame(&silence, None).unwrap().is_none());
    }

    #[cfg(feature = "devices")]
    #[test]
    fn vorbis_stft_perfect_reconstruction_48khz() {
        let mut stft = VorbisStftProcessor::new(960);
        let hop = stft.hop();
        assert_eq!(hop, DPDFNET_HOP_SAMPLES);
        let mut spec = vec![0.0_f32; stft.freq_bins() * 2];
        let mut out_hop = vec![0.0_f32; hop];

        let mut max_err = 0.0_f32;
        let mut prev_in = vec![0.0_f32; hop];
        for frame_idx in 0..12 {
            let cur_in = sine_frame(440.0, 0.5, frame_idx * hop, hop);
            stft.analyze(&cur_in, &mut spec);
            stft.synthesize(&spec, &mut out_hop);
            if frame_idx >= 1 {
                for (&got, &expected) in out_hop.iter().zip(prev_in.iter()) {
                    max_err = max_err.max((got - expected).abs());
                }
            }
            prev_in = cur_in;
        }
        assert!(
            max_err < 1e-5,
            "Vorbis STFT/ISTFT reconstruction error too high: {max_err}"
        );
    }

    #[test]
    fn model_manifest_has_verified_entries_and_sha256_check() {
        let manifest = default_model_manifest();
        assert!(manifest.models.len() >= 2);
        let default_entry = find_model("dpdfnet2_48khz_hr").expect("default model in manifest");
        assert_eq!(default_entry.sample_rate_hz, 48_000);
        assert_eq!(default_entry.hop_samples, 480);
        assert!(default_entry.sha256.is_some());

        let tmp =
            std::env::temp_dir().join(format!("mumina-manifest-test-{}.bin", std::process::id()));
        std::fs::write(&tmp, b"hello mumina").expect("write temp file");
        let digest = compute_file_sha256(&tmp).expect("sha256");
        assert!(verify_model_sha256(&tmp, &digest).expect("verify match"));
        assert!(!verify_model_sha256(&tmp, &"0".repeat(64)).expect("verify mismatch"));
        let _ = std::fs::remove_file(&tmp);
    }

    #[cfg(feature = "devices")]
    #[test]
    fn dpdfnet_real_model_denoises_and_resets_cleanly() {
        let candidate = std::env::var_os("MUMINA_DPDFNET_MODEL_PATH")
            .map(std::path::PathBuf::from)
            .unwrap_or_else(|| {
                std::path::PathBuf::from("/tmp/mumina-dpdfnet/dpdfnet2_48khz_hr.onnx")
            });
        if !candidate.is_file() {
            // Skip gracefully when running in CI without downloaded weights.
            return;
        }

        let entry = find_model("dpdfnet2_48khz_hr").expect("manifest entry");
        if let Some(expected) = entry.sha256.as_deref() {
            assert!(
                verify_model_sha256(&candidate, expected).expect("sha256"),
                "model checksum mismatch at {}",
                candidate.display()
            );
        }

        let denoiser = DpdfNetDenoiser::load(DpdfNetConfig::new("dpdfnet2_48khz_hr", &candidate))
            .expect("load DpdfNetDenoiser");
        assert_eq!(denoiser.frame_samples(), DPDFNET_HOP_SAMPLES);
        assert_eq!(
            denoiser.status(),
            DenoiserStatus::DpdfNetActive {
                model: "dpdfnet2_48khz_hr".to_string()
            }
        );

        // Deterministic pseudo-white noise (deterministic LCG)
        let mut seed: u32 = 0x1234_5678;
        let mut next_noise = || -> f32 {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            let u = ((seed >> 8) as f32) / ((1u32 << 24) as f32);
            (u * 2.0 - 1.0) * 0.08
        };

        let mut noisy_pcm = Vec::with_capacity(DPDFNET_HOP_SAMPLES * 40);
        for _ in 0..(DPDFNET_HOP_SAMPLES * 40) {
            noisy_pcm.push(next_noise());
        }

        let report = run_dsp_loopback_self_test(Box::new(denoiser), &noisy_pcm)
            .expect("dsp loopback self test");
        assert!(report.all_finite);
        assert!(report.frames_processed >= 20);
        assert!(
            report.noise_reduction_db > 6.0,
            "expected >6 dB noise reduction on stationary noise, got {} dB",
            report.noise_reduction_db
        );

        // Verify reset() restores exact initial state determinism
        let mut dn2 = DpdfNetDenoiser::load(DpdfNetConfig::new("dpdfnet2_48khz_hr", &candidate))
            .expect("reload");
        let mut f1 = noisy_pcm[..DPDFNET_HOP_SAMPLES].to_vec();
        dn2.process_frame(&mut f1).expect("pass 1");
        dn2.reset();
        let mut f2 = noisy_pcm[..DPDFNET_HOP_SAMPLES].to_vec();
        dn2.process_frame(&mut f2).expect("pass 2");
        let diff: f32 = f1.iter().zip(f2.iter()).map(|(a, b)| (a - b).abs()).sum();
        assert!(diff < 1e-6, "reset() should be deterministic, diff={diff}");
    }
}
