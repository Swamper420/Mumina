//! Real-time safe client audio engine primitives for Mumina.
//!
//! Boundary invariant: ZERO networking (`quinn`) and ZERO Tauri dependencies.
//! Real-time invariant: NEVER allocate, lock, log, or do I/O inside `cpal` callbacks.

use cpal::traits::{DeviceTrait, HostTrait};
use serde::{Deserialize, Serialize};
use thiserror::Error;

/// Internal DSP sample rate used across DPDFNet, VAD, Opus, and the mixer.
pub const INTERNAL_SAMPLE_RATE_HZ: u32 = 48_000;

/// Fixed 10 ms hop size at 48 kHz (matches DPDFNet streaming frame length).
pub const DPDFNET_HOP_SAMPLES: usize = 480;

#[derive(Debug, Error)]
pub enum AudioError {
    #[error("invalid frame length: got {got}, expected {expected}")]
    InvalidFrameLength { got: usize, expected: usize },
    #[error("audio device enumeration failed: {0}")]
    DeviceError(String),
    #[error("denoiser error: {0}")]
    Denoiser(String),
}

/// Explicit runtime state of noise suppression—never fake an active denoiser.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum DenoiserStatus {
    Bypassed,
    DpdfNetActive { model: String },
    ModelMissing { expected_path: String },
}

/// Pluggable noise suppression contract implemented by `BypassDenoiser` and future `DpdfNetDenoiser`.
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

/// Hysteresis-based Voice Activity Detection gate (allocation-free in `process_frame`).
#[derive(Debug, Clone)]
pub struct VadGate {
    open_threshold_db: f32,
    close_threshold_db: f32,
    hold_frames: u32,
    is_open: bool,
    remaining_hold: u32,
}

impl VadGate {
    #[must_use]
    pub fn new(
        open_threshold_db: f32,
        close_threshold_db: f32,
        hold_ms: u32,
        frame_ms: u32,
    ) -> Self {
        let safe_frame_ms = frame_ms.max(1);
        let hold_frames = hold_ms.div_ceil(safe_frame_ms);
        Self {
            open_threshold_db,
            close_threshold_db: close_threshold_db.min(open_threshold_db),
            hold_frames,
            is_open: false,
            remaining_hold: 0,
        }
    }

    /// Evaluate one PCM frame and return `(gate_open, rms_db)`.
    pub fn process_frame(&mut self, samples: &[f32]) -> (bool, f32) {
        let rms_db = compute_rms_db(samples);
        if self.is_open {
            if rms_db >= self.close_threshold_db {
                self.remaining_hold = self.hold_frames;
            } else if self.remaining_hold > 0 {
                self.remaining_hold -= 1;
            } else {
                self.is_open = false;
            }
        } else if rms_db >= self.open_threshold_db {
            self.is_open = true;
            self.remaining_hold = self.hold_frames;
        }
        (self.is_open, rms_db)
    }

    pub fn reset(&mut self) {
        self.is_open = false;
        self.remaining_hold = 0;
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
#[must_use]
pub fn list_audio_devices() -> AudioDeviceInventory {
    let host = cpal::default_host();
    let default_in = host.default_input_device().and_then(|d| d.name().ok());
    let default_out = host.default_output_device().and_then(|d| d.name().ok());

    let inputs = host
        .input_devices()
        .map(|devs| {
            devs.filter_map(|d| d.name().ok())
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
            devs.filter_map(|d| d.name().ok())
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
}
