//! Client-side voice capture DSP pipeline: Gain -> Denoiser (10 ms hops) -> VAD/PTT -> Opus.

use std::time::Instant;

use bytes::Bytes;
use mumina_protocol::VoiceFlags;

use crate::opus_codec::{OpusConfig, OpusDecoder, OpusEncoder};
use crate::{
    AudioError, DPDFNET_HOP_SAMPLES, Denoiser, DenoiserStatus, VadGate, compute_peak_db,
    compute_rms_db,
};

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
    pub peak_db: f32,
    pub pre_denoise_rms_db: f32,
    pub denoiser_inference_ms: f32,
    pub speaking: bool,
}

/// Summary of an offline/headless DSP + Opus loopback self-test.
#[derive(Debug, Clone, PartialEq)]
pub struct SelfTestReport {
    pub denoiser_status: DenoiserStatus,
    pub frames_processed: usize,
    pub pre_denoise_rms_db: f32,
    pub post_denoise_rms_db: f32,
    pub noise_reduction_db: f32,
    pub decoded_rms_db: f32,
    pub all_finite: bool,
    pub mean_inference_ms: f32,
    pub p95_inference_ms: f32,
    pub rtf: f32,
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

    pub fn update_vad_with_release(
        &mut self,
        open_db: f32,
        close_db: f32,
        hold_ms: u32,
        release_ms: u32,
    ) {
        self.vad.reconfigure_with_release(
            open_db,
            close_db,
            hold_ms,
            release_ms,
            self.encoder.frame_ms(),
        );
    }

    pub fn set_denoiser_params(&mut self, attenuation_limit_db: f32, wet_mix_pct: u8) {
        self.denoiser.set_attenuation_limit_db(attenuation_limit_db);
        self.denoiser.set_wet_mix_pct(wet_mix_pct);
    }

    #[must_use]
    pub fn denoiser_status(&self) -> DenoiserStatus {
        self.denoiser.status()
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
        let pre_denoise_rms_db = compute_rms_db(&self.scratch_pcm);

        let hop = self.denoiser.frame_samples().max(DPDFNET_HOP_SAMPLES);
        for chunk in self.scratch_pcm.chunks_exact_mut(hop) {
            self.denoiser.process_frame(chunk)?;
        }
        let denoiser_inference_ms = self.denoiser.avg_inference_ms();
        let peak_db = compute_peak_db(&self.scratch_pcm);

        let (speaking, rms_db) = match ptt_active {
            Some(active) => {
                if !active {
                    self.vad.reset();
                }
                (active, compute_rms_db(&self.scratch_pcm))
            }
            None => {
                let (open, rms_db, release_gain) =
                    self.vad.process_frame_with_gain(&self.scratch_pcm);
                if open && release_gain < 1.0 {
                    for s in &mut self.scratch_pcm {
                        *s *= release_gain;
                    }
                }
                (open, rms_db)
            }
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
                peak_db,
                pre_denoise_rms_db,
                denoiser_inference_ms,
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
                peak_db,
                pre_denoise_rms_db,
                denoiser_inference_ms,
                speaking: false,
            })
        } else {
            Ok(CaptureFrameOutcome {
                encoded: None,
                rms_db,
                peak_db,
                pre_denoise_rms_db,
                denoiser_inference_ms,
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

/// Run a headless Capture -> Denoiser -> Opus Encode -> Opus Decode loopback self-test
/// on 48 kHz mono PCM samples.
pub fn run_dsp_loopback_self_test(
    denoiser: Box<dyn Denoiser>,
    noisy_pcm: &[f32],
) -> Result<SelfTestReport, AudioError> {
    let encoder = OpusEncoder::new(OpusConfig::default())?;
    let frame_samples = encoder.frame_samples();
    let mut decoder = OpusDecoder::new(frame_samples)?;
    let denoiser_status = denoiser.status();
    let hop_samples = denoiser.frame_samples().max(DPDFNET_HOP_SAMPLES);
    let hops_per_frame = (frame_samples / hop_samples).max(1);

    let vad = VadGate::new(-80.0, -90.0, 0, encoder.frame_ms());
    let mut processor = CaptureProcessor::new(denoiser, vad, encoder, 1.0);

    let mut pre_sq_sum = 0.0_f64;
    let mut post_sq_sum = 0.0_f64;
    let mut decoded_sq_sum = 0.0_f64;
    let mut total_samples = 0usize;
    let mut decoded_samples = 0usize;
    let mut all_finite = true;
    let mut frame_ms_samples = Vec::new();
    let mut decoded_pcm = vec![0.0_f32; frame_samples];

    for chunk in noisy_pcm.chunks_exact(frame_samples) {
        for &s in chunk {
            pre_sq_sum += f64::from(s) * f64::from(s);
        }
        total_samples += chunk.len();

        let t0 = Instant::now();
        let outcome = processor.process_frame_with_metrics(chunk, Some(true))?;
        let elapsed_ms = t0.elapsed().as_secs_f32() * 1000.0;
        frame_ms_samples.push(elapsed_ms / hops_per_frame as f32);

        let post_linear = if outcome.rms_db <= -99.9 {
            0.0_f64
        } else {
            10.0_f64.powf(f64::from(outcome.rms_db) / 20.0)
        };
        post_sq_sum += post_linear * post_linear * chunk.len() as f64;

        if let Some(encoded) = outcome.encoded {
            let n = decoder.decode_frame(&encoded.opus_payload, &mut decoded_pcm, false)?;
            for &s in &decoded_pcm[..n] {
                if !s.is_finite() {
                    all_finite = false;
                }
                decoded_sq_sum += f64::from(s) * f64::from(s);
            }
            decoded_samples += n;
        }
    }

    let frames_processed = frame_ms_samples.len();
    let pre_rms = if total_samples > 0 {
        (pre_sq_sum / total_samples as f64).sqrt()
    } else {
        0.0
    };
    let post_rms = if total_samples > 0 {
        (post_sq_sum / total_samples as f64).sqrt()
    } else {
        0.0
    };
    let dec_rms = if decoded_samples > 0 {
        (decoded_sq_sum / decoded_samples as f64).sqrt()
    } else {
        0.0
    };

    let to_db = |rms: f64| -> f32 {
        if rms <= 1e-5 {
            -100.0
        } else {
            (20.0 * rms.log10()) as f32
        }
    };
    let pre_denoise_rms_db = to_db(pre_rms);
    let post_denoise_rms_db = to_db(post_rms);
    let decoded_rms_db = to_db(dec_rms);
    let noise_reduction_db = pre_denoise_rms_db - post_denoise_rms_db;

    let mean_inference_ms = if frames_processed > 0 {
        frame_ms_samples.iter().sum::<f32>() / frames_processed as f32
    } else {
        0.0
    };
    frame_ms_samples.sort_by(|a, b| a.total_cmp(b));
    let p95_inference_ms = if frame_ms_samples.is_empty() {
        0.0
    } else {
        let idx = ((frame_ms_samples.len() as f32) * 0.95).ceil() as usize;
        frame_ms_samples[idx.min(frame_ms_samples.len()) - 1]
    };
    let hop_ms = (hop_samples as f32 / crate::INTERNAL_SAMPLE_RATE_HZ as f32) * 1000.0;
    let rtf = if hop_ms > 0.0 {
        mean_inference_ms / hop_ms
    } else {
        0.0
    };

    Ok(SelfTestReport {
        denoiser_status,
        frames_processed,
        pre_denoise_rms_db,
        post_denoise_rms_db,
        noise_reduction_db,
        decoded_rms_db,
        all_finite,
        mean_inference_ms,
        p95_inference_ms,
        rtf,
    })
}
