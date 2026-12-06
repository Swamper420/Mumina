//! Client-side voice capture DSP pipeline: Gain -> Denoiser (10 ms hops) -> VAD/PTT -> Opus.

use bytes::Bytes;
use mumina_protocol::VoiceFlags;

use crate::opus_codec::OpusEncoder;
use crate::{AudioError, DPDFNET_HOP_SAMPLES, Denoiser, VadGate, compute_rms_db};

/// Encoded Opus packet produced by `CaptureProcessor` ready for QUIC datagram transmission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedVoiceFrame {
    pub flags: VoiceFlags,
    pub seq: u32,
    pub timestamp: u32,
    pub opus_payload: Bytes,
}

/// Output of processing one capture frame including live telemetry metrics.
#[derive(Debug, Clone, PartialEq)]
pub struct CaptureFrameOutcome {
    pub encoded: Option<EncodedVoiceFrame>,
    pub rms_db: f32,
    pub speaking: bool,
}

/// Stateful capture DSP chain operating at 48 kHz mono.
pub struct CaptureProcessor {
    denoiser: Box<dyn Denoiser>,
    vad: VadGate,
    encoder: OpusEncoder,
    input_gain: f32,
    was_speaking: bool,
    seq: u32,
    timestamp: u32,
    scratch_pcm: Vec<f32>,
    scratch_opus: Vec<u8>,
}

impl CaptureProcessor {
    #[must_use]
    pub fn new(
        denoiser: Box<dyn Denoiser>,
        vad: VadGate,
        encoder: OpusEncoder,
        input_gain: f32,
    ) -> Self {
        let frame_samples = encoder.frame_samples();
        Self {
            denoiser,
            vad,
            encoder,
            input_gain: input_gain.clamp(0.0, 4.0),
            was_speaking: false,
            seq: 0,
            timestamp: 0,
            scratch_pcm: vec![0.0; frame_samples],
            scratch_opus: vec![0u8; 1500],
        }
    }

    #[must_use]
    pub fn frame_samples(&self) -> usize {
        self.encoder.frame_samples()
    }

    pub fn set_input_gain(&mut self, gain: f32) {
        self.input_gain = gain.clamp(0.0, 4.0);
    }

    pub fn update_vad(&mut self, open_db: f32, close_db: f32, hold_ms: u32) {
        self.vad
            .reconfigure(open_db, close_db, hold_ms, self.encoder.frame_ms());
    }

    /// Process one 48 kHz mono PCM frame (`frame_samples()` long).
    ///
    /// - Pass `ptt_active = Some(true/false)` in Push-to-Talk mode.
    /// - Pass `ptt_active = None` in Voice Activity (VAD) mode.
    pub fn process_frame(
        &mut self,
        pcm_48k_mono: &[f32],
        ptt_active: Option<bool>,
    ) -> Result<Option<EncodedVoiceFrame>, AudioError> {
        Ok(self
            .process_frame_with_metrics(pcm_48k_mono, ptt_active)?
            .encoded)
    }

    /// Process one 48 kHz mono PCM frame and return encoded frame + live RMS dB & speaking gate state.
    pub fn process_frame_with_metrics(
        &mut self,
        pcm_48k_mono: &[f32],
        ptt_active: Option<bool>,
    ) -> Result<CaptureFrameOutcome, AudioError> {
        let frame_samples = self.encoder.frame_samples();
        if pcm_48k_mono.len() != frame_samples {
            return Err(AudioError::InvalidFrameLength {
                got: pcm_48k_mono.len(),
                expected: frame_samples,
            });
        }

        let gain = self.input_gain;
        for (dst, &src) in self.scratch_pcm.iter_mut().zip(pcm_48k_mono.iter()) {
            *dst = src * gain;
        }

        let hop = self.denoiser.frame_samples().max(DPDFNET_HOP_SAMPLES);
        for chunk in self.scratch_pcm.chunks_exact_mut(hop) {
            self.denoiser.process_frame(chunk)?;
        }

        let (speaking, rms_db) = match ptt_active {
            Some(active) => {
                if !active {
                    self.vad.reset();
                }
                (active, compute_rms_db(&self.scratch_pcm))
            }
            None => self.vad.process_frame(&self.scratch_pcm),
        };

        let timestamp = self.timestamp;
        self.timestamp = self.timestamp.wrapping_add(frame_samples as u32);

        if speaking {
            let encoded_len = self
                .encoder
                .encode_frame(&self.scratch_pcm, &mut self.scratch_opus)?;
            let seq = self.seq;
            self.seq = self.seq.wrapping_add(1);
            self.was_speaking = true;

            Ok(CaptureFrameOutcome {
                encoded: Some(EncodedVoiceFrame {
                    flags: VoiceFlags::NONE,
                    seq,
                    timestamp,
                    opus_payload: Bytes::copy_from_slice(&self.scratch_opus[..encoded_len]),
                }),
                rms_db,
                speaking: true,
            })
        } else if self.was_speaking {
            let encoded_len = self
                .encoder
                .encode_frame(&self.scratch_pcm, &mut self.scratch_opus)?;
            let seq = self.seq;
            self.seq = self.seq.wrapping_add(1);
            self.was_speaking = false;

            Ok(CaptureFrameOutcome {
                encoded: Some(EncodedVoiceFrame {
                    flags: VoiceFlags::END_OF_STREAM,
                    seq,
                    timestamp,
                    opus_payload: Bytes::copy_from_slice(&self.scratch_opus[..encoded_len]),
                }),
                rms_db,
                speaking: false,
            })
        } else {
            Ok(CaptureFrameOutcome {
                encoded: None,
                rms_db,
                speaking: false,
            })
        }
    }

    pub fn reset(&mut self) -> Result<(), AudioError> {
        self.denoiser.reset();
        self.vad.reset();
        self.encoder.reset()?;
        self.was_speaking = false;
        Ok(())
    }
}
