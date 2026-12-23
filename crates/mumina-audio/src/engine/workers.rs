//! Dedicated OS worker threads for audio capture DSP and playback mixing.

use std::sync::Arc;
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::thread;
use std::time::{Duration, Instant};

use cpal::Stream;

use ringbuf::HeapRb;
use ringbuf::traits::{Consumer, Observer, Producer, Split};

use crate::cues::{CueMixer, CueSound};
use crate::dpdfnet::{DpdfNetConfig, DpdfNetDenoiser};
use crate::jitter::JitterPacket;
use crate::mixer::VoiceMixer;
use crate::model_manifest::verify_model_sha256;
use crate::opus_codec::OpusEncoder;
use crate::pipeline::{CaptureProcessor, EncodedVoiceFrame};
use crate::resampler::{LinearCubicResampler, StereoResampler};
use crate::{
    AudioError, BypassDenoiser, Denoiser, DenoiserStatus, INTERNAL_SAMPLE_RATE_HZ, VadGate,
};

use super::config::{AudioEngineConfig, DenoiserEngineConfig, PlaybackCommand, SharedAudioState};
use super::cpal_io::{
    build_capture_stream, build_playback_stream, pick_input_config, pick_output_config,
    select_input_device, select_output_device,
};

/// First-order 48 kHz IIR high-pass filter (DC + rumble removal).
struct OnePoleHpf {
    cutoff_hz: u16,
    alpha: f32,
    prev_x: f32,
    prev_y: f32,
}

impl OnePoleHpf {
    fn new(cutoff_hz: u16) -> Self {
        let mut hpf = Self {
            cutoff_hz: 0,
            alpha: 1.0,
            prev_x: 0.0,
            prev_y: 0.0,
        };
        hpf.set_cutoff(cutoff_hz);
        hpf
    }

    fn set_cutoff(&mut self, cutoff_hz: u16) {
        if cutoff_hz == self.cutoff_hz {
            return;
        }
        self.cutoff_hz = cutoff_hz;
        if cutoff_hz == 0 {
            self.alpha = 1.0;
        } else {
            let rc = 1.0 / (std::f32::consts::TAU * f32::from(cutoff_hz));
            let dt = 1.0 / INTERNAL_SAMPLE_RATE_HZ as f32;
            self.alpha = rc / (rc + dt);
        }
    }

    fn process_in_place(&mut self, samples: &mut [f32]) {
        if self.cutoff_hz == 0 {
            return;
        }
        let a = self.alpha;
        for s in samples.iter_mut() {
            let x = *s;
            let y = a * (self.prev_y + x - self.prev_x);
            self.prev_x = x;
            self.prev_y = y;
            *s = y;
        }
    }
}

pub(super) fn build_denoiser(cfg: &DenoiserEngineConfig) -> (Box<dyn Denoiser>, DenoiserStatus) {
    if !cfg.enabled {
        return (Box::new(BypassDenoiser), DenoiserStatus::Bypassed);
    }
    let Some(path) = cfg.model_path.as_ref() else {
        return (
            Box::new(BypassDenoiser),
            DenoiserStatus::ModelMissing {
                expected_path: format!("{}.onnx", cfg.model_id),
            },
        );
    };
    if !path.is_file() {
        return (
            Box::new(BypassDenoiser),
            DenoiserStatus::ModelMissing {
                expected_path: path.display().to_string(),
            },
        );
    }
    if let Some(expected_sha) = cfg.expected_sha256.as_deref() {
        match verify_model_sha256(path, expected_sha) {
            Ok(true) => {}
            Ok(false) => {
                return (
                    Box::new(BypassDenoiser),
                    DenoiserStatus::LoadError {
                        model: cfg.model_id.clone(),
                        reason: "SHA-256 verification failed".to_string(),
                    },
                );
            }
            Err(err) => {
                return (
                    Box::new(BypassDenoiser),
                    DenoiserStatus::LoadError {
                        model: cfg.model_id.clone(),
                        reason: err.to_string(),
                    },
                );
            }
        }
    }

    let mut dpdf_cfg = DpdfNetConfig::new(cfg.model_id.clone(), path);
    dpdf_cfg.attenuation_limit_db = cfg.attenuation_limit_db;
    dpdf_cfg.wet_mix_pct = cfg.wet_mix_pct;

    match DpdfNetDenoiser::load(dpdf_cfg) {
        Ok(denoiser) => {
            let status = denoiser.status();
            (Box::new(denoiser), status)
        }
        Err(err) => (
            Box::new(BypassDenoiser),
            DenoiserStatus::LoadError {
                model: cfg.model_id.clone(),
                reason: err.to_string(),
            },
        ),
    }
}

pub(super) fn run_capture_thread(
    config: AudioEngineConfig,
    shared: Arc<SharedAudioState>,
    encoded_tx: Option<SyncSender<EncodedVoiceFrame>>,
    loopback_tx: SyncSender<PlaybackCommand>,
    ready_tx: SyncSender<Result<(), AudioError>>,
) {
    let setup =
        (|| -> Result<(Stream, u32, ringbuf::HeapCons<f32>, CaptureProcessor), AudioError> {
            let device = select_input_device(config.input_device_id.as_deref())?;
            let (stream_cfg, sample_format) = pick_input_config(
                &device,
                config.preferred_sample_rate_hz,
                config.audio_buffer_ms,
            )?;
            let device_rate = stream_cfg.sample_rate.0;
            let rb = HeapRb::<f32>::new(device_rate as usize);
            let (prod, cons) = rb.split();
            let stream = build_capture_stream(&device, &stream_cfg, sample_format, prod)?;

            let encoder = OpusEncoder::new(config.opus_config)?;
            let vad = VadGate::new_with_release(
                config.vad_open_db,
                config.vad_close_db,
                config.vad_hold_ms,
                config.vad_release_ms,
                encoder.frame_ms(),
            );
            let (denoiser, denoiser_status) = build_denoiser(&config.denoiser);
            if let Ok(mut guard) = shared.denoiser_status.lock() {
                *guard = denoiser_status;
            }
            let processor = CaptureProcessor::new(
                denoiser,
                vad,
                encoder,
                f32::from(config.input_gain_pct) / 100.0,
            );
            Ok((stream, device_rate, cons, processor))
        })();

    let (_stream, device_rate, mut cons, mut processor) = match setup {
        Ok(parts) => {
            let _ = ready_tx.send(Ok(()));
            parts
        }
        Err(err) => {
            let _ = ready_tx.send(Err(err));
            return;
        }
    };

    let frame_samples = processor.frame_samples();
    let frame_ms = config.opus_config.frame_duration.ms().max(1);
    let mut resampler = LinearCubicResampler::new(device_rate, INTERNAL_SAMPLE_RATE_HZ);
    let mut hpf = OnePoleHpf::new(config.high_pass_filter_hz);
    let mut raw_buf = Vec::<f32>::with_capacity(2048);
    let mut pcm_48k = Vec::<f32>::with_capacity(frame_samples * 4);
    let mut ptt_hold_remaining_ms: u32 = 0;

    while !shared.stop.load(Ordering::Acquire) {
        raw_buf.clear();
        while raw_buf.len() < 2048 {
            match cons.try_pop() {
                Some(s) => raw_buf.push(s),
                None => break,
            }
        }

        if raw_buf.is_empty() {
            thread::sleep(Duration::from_millis(2));
            continue;
        }

        resampler.process(&raw_buf, &mut pcm_48k);

        while pcm_48k.len() >= frame_samples {
            if shared.vad_dirty.swap(false, Ordering::AcqRel) {
                let open = shared.vad_open_db_x10.load(Ordering::Relaxed) as f32 / 10.0;
                let close = shared.vad_close_db_x10.load(Ordering::Relaxed) as f32 / 10.0;
                let hold = shared.vad_hold_ms.load(Ordering::Relaxed);
                let release = shared.vad_release_ms.load(Ordering::Relaxed);
                processor.update_vad_with_release(open, close, hold, release);
            }
            if shared.denoiser_dirty.swap(false, Ordering::AcqRel) {
                let atten = shared.denoiser_atten_x10.load(Ordering::Relaxed) as f32 / 10.0;
                let wet = shared.denoiser_wet_mix_pct.load(Ordering::Relaxed);
                processor.set_denoiser_params(atten, wet);
            }

            let gain = f32::from(shared.input_gain_pct.load(Ordering::Relaxed)) / 100.0;
            processor.set_input_gain(gain);
            hpf.set_cutoff(shared.hpf_hz.load(Ordering::Relaxed));

            let frame_slice = &mut pcm_48k[..frame_samples];
            hpf.process_in_place(frame_slice);

            let muted = shared.muted.load(Ordering::Relaxed)
                || shared.deafened.load(Ordering::Relaxed)
                || shared.capture_holds.load(Ordering::Acquire) > 0;
            let ptt_mode = shared.ptt_mode.load(Ordering::Relaxed);
            let loopback = shared.loopback_enabled.load(Ordering::Acquire);
            if shared.reset_ptt_hold.swap(false, Ordering::AcqRel) || loopback || !ptt_mode {
                ptt_hold_remaining_ms = 0;
            }

            let ptt_gate = if muted {
                ptt_hold_remaining_ms = 0;
                Some(false)
            } else if loopback {
                Some(true)
            } else if ptt_mode {
                if shared.ptt_pressed.load(Ordering::Relaxed) {
                    ptt_hold_remaining_ms = shared.ptt_release_delay_ms.load(Ordering::Relaxed);
                    Some(true)
                } else if ptt_hold_remaining_ms > 0 {
                    ptt_hold_remaining_ms = ptt_hold_remaining_ms.saturating_sub(frame_ms);
                    Some(true)
                } else {
                    Some(false)
                }
            } else {
                None
            };

            if let Ok(outcome) = processor.process_frame_with_metrics(frame_slice, ptt_gate) {
                let db_x10 = (outcome.rms_db * 10.0).round().clamp(-1000.0, 0.0) as i32;
                let peak_db_x10 = (outcome.peak_db * 10.0).round().clamp(-1000.0, 0.0) as i32;
                let pre_db_x10 = (outcome.pre_denoise_rms_db * 10.0)
                    .round()
                    .clamp(-1000.0, 0.0) as i32;
                let inf_us = (outcome.denoiser_inference_ms * 1000.0)
                    .round()
                    .clamp(0.0, 1_000_000.0) as u32;
                shared.input_level_db_x10.store(db_x10, Ordering::Relaxed);
                shared
                    .input_peak_db_x10
                    .store(peak_db_x10, Ordering::Relaxed);
                shared
                    .pre_denoise_level_db_x10
                    .store(pre_db_x10, Ordering::Relaxed);
                shared
                    .denoiser_inference_us
                    .store(inf_us, Ordering::Relaxed);
                shared
                    .local_speaking
                    .store(outcome.speaking && !muted, Ordering::Relaxed);
                if let Some(encoded) = outcome.encoded {
                    if loopback {
                        // Self-test frames stay local: the gate is forced open in loopback,
                        // so forwarding them would broadcast an open mic to the channel.
                        if shared.loopback_playback.load(Ordering::Relaxed) {
                            let _ = loopback_tx.try_send(PlaybackCommand::PushPacket {
                                sender_id: 0,
                                packet: JitterPacket {
                                    generation: 0,
                                    seq: encoded.seq,
                                    timestamp: encoded.timestamp,
                                    flags: encoded.flags,
                                    payload: encoded.opus_payload,
                                },
                            });
                        }
                    } else if let Some(tx) = &encoded_tx {
                        let _ = tx.try_send(encoded);
                    }
                }
            }

            pcm_48k.drain(..frame_samples);
        }
    }

    shared.local_speaking.store(false, Ordering::Relaxed);
    shared.input_level_db_x10.store(-1000, Ordering::Relaxed);
    shared.input_peak_db_x10.store(-1000, Ordering::Relaxed);
    shared
        .pre_denoise_level_db_x10
        .store(-1000, Ordering::Relaxed);
    shared.denoiser_inference_us.store(0, Ordering::Relaxed);
}

fn handle_playback_cmd(mixer: &mut VoiceMixer, cues: &mut CueMixer, cmd: PlaybackCommand) {
    match cmd {
        PlaybackCommand::PushPacket { sender_id, packet } => {
            let _ = mixer.push_packet(sender_id, packet);
        }
        PlaybackCommand::RemoveSender(sender_id) => {
            mixer.remove_sender(sender_id);
        }
        PlaybackCommand::SetSenderGain { sender_id, gain } => {
            mixer.set_sender_gain(sender_id, gain);
        }
        PlaybackCommand::SetSenderMuted { sender_id, muted } => {
            mixer.set_sender_muted(sender_id, muted);
        }
        PlaybackCommand::SetSenderNormalization { sender_id, enabled } => {
            mixer.set_sender_normalization(sender_id, enabled);
        }
        PlaybackCommand::SetSoftLimiter(enabled) => {
            mixer.set_soft_limiter(enabled);
        }
        PlaybackCommand::SetNormalizer(config) => {
            mixer.set_normalizer(config);
        }
        PlaybackCommand::PlayCue(cue) => {
            cues.play(cue);
        }
        PlaybackCommand::Clear => {
            mixer.clear();
        }
    }
}

/// The longest sound that holds up closing the app: 4 seconds.
const ONESHOT_MAX_FRAMES: usize = 4 * INTERNAL_SAMPLE_RATE_HZ as usize;

/// Play a single short UI sound cue on a temporary output stream when no live `AudioEngine` is
/// running (for example when leaving voice or toggling mute in the lobby).
///
/// Safe to call on a background OS thread; silently no-ops if no audio output device is available.
pub fn play_cue_oneshot(output_device_id: Option<&str>, output_volume_pct: u16, cue: CueSound) {
    static ACTIVE_ONESHOTS: AtomicU8 = AtomicU8::new(0);
    // Avoid spawning a pile of overlapping temporary streams on rapid button mashing.
    if ACTIVE_ONESHOTS.fetch_add(1, Ordering::AcqRel) >= 2 {
        ACTIVE_ONESHOTS.fetch_sub(1, Ordering::AcqRel);
        return;
    }
    struct Guard;
    impl Drop for Guard {
        fn drop(&mut self) {
            ACTIVE_ONESHOTS.fetch_sub(1, Ordering::AcqRel);
        }
    }
    let _guard = Guard;

    let Ok(device) = select_output_device(output_device_id) else {
        return;
    };
    let Ok((stream_cfg, sample_format)) = pick_output_config(&device, INTERNAL_SAMPLE_RATE_HZ, 20)
    else {
        return;
    };
    let device_rate = stream_cfg.sample_rate.0;
    let gain = (f32::from(output_volume_pct.min(200)) / 100.0).clamp(0.0, 2.0);
    // The longest that is waited for below.
    let frames = cue.pcm.len() / if cue.stereo { 2 } else { 1 };
    let mut stereo_48k = vec![0.0; frames.min(ONESHOT_MAX_FRAMES) * 2];
    let mut mixer = CueMixer::new();
    mixer.play(cue);
    mixer.mix_into_stereo(&mut stereo_48k, gain);
    let mut resampler = StereoResampler::new(INTERNAL_SAMPLE_RATE_HZ, device_rate);
    let mut resampled = Vec::with_capacity(stereo_48k.len() * 2 + 128);
    resampler.process(&stereo_48k, &mut resampled);
    // Pad ~80 ms of trailing silence so the hardware buffer finishes draining cleanly.
    let pad_pairs = ((device_rate as usize) * 80) / 1000;
    resampled.resize(resampled.len() + pad_pairs * 2, 0.0);

    let rb = HeapRb::<f32>::new(resampled.len().max(4096) + 256);
    let (mut prod, cons) = rb.split();
    let _ = prod.push_slice(&resampled);

    let Ok(_stream) = build_playback_stream(&device, &stream_cfg, sample_format, cons) else {
        return;
    };
    let duration_ms = ((resampled.len() / 2) as u64 * 1000) / u64::from(device_rate).max(1);
    thread::sleep(Duration::from_millis(duration_ms.clamp(120, 4100)));
}

pub(super) fn run_playback_thread(
    config: AudioEngineConfig,
    shared: Arc<SharedAudioState>,
    playback_rx: Receiver<PlaybackCommand>,
    ready_tx: SyncSender<Result<(), AudioError>>,
) {
    let setup = (|| -> Result<(Stream, u32, ringbuf::HeapProd<f32>, VoiceMixer), AudioError> {
        let device = select_output_device(config.output_device_id.as_deref())?;
        let (stream_cfg, sample_format) = pick_output_config(
            &device,
            config.preferred_sample_rate_hz,
            config.audio_buffer_ms,
        )?;
        let device_rate = stream_cfg.sample_rate.0;
        // Interleaved stereo ring buffer (1 second of stereo floats).
        let rb = HeapRb::<f32>::new(device_rate as usize * 2);
        let (prod, cons) = rb.split();
        let stream = build_playback_stream(&device, &stream_cfg, sample_format, cons)?;

        let frame_samples = config.opus_config.frame_duration.samples();
        let mut mixer = VoiceMixer::new(frame_samples, config.jitter_config, config.soft_limiter);
        mixer.set_normalizer(config.normalizer);
        Ok((stream, device_rate, prod, mixer))
    })();

    let (_stream, device_rate, mut prod, mut mixer) = match setup {
        Ok(parts) => {
            let _ = ready_tx.send(Ok(()));
            parts
        }
        Err(err) => {
            let _ = ready_tx.send(Err(err));
            return;
        }
    };

    let frame_samples = config.opus_config.frame_duration.samples();
    let frame_duration = Duration::from_millis(u64::from(config.opus_config.frame_duration.ms()));
    // All ring-buffer watermarks are in interleaved stereo floats (2 floats per audio frame).
    let frame_device_floats =
        ((device_rate as usize * (config.opus_config.frame_duration.ms() as usize)) / 1000) * 2;
    let min_device_buffer = frame_device_floats * 2;
    let configured_buffer =
        ((device_rate as usize * usize::from(config.audio_buffer_ms.clamp(5, 60))) / 1000) * 3 * 2;
    let target_device_buffer = configured_buffer.max(min_device_buffer);
    let low_water_buffer = frame_device_floats.max(512 * 2);
    // Pre-fill the device ring buffer with stereo silence so the first hardware callback does not
    // underrun and force `mix_frame_stereo()` to burst-drain the jitter buffer.
    for _ in 0..(target_device_buffer / 2) {
        if prod.vacant_len() < 2 {
            break;
        }
        let _ = prod.try_push(0.0);
        let _ = prod.try_push(0.0);
    }

    let mut resampler = StereoResampler::new(INTERNAL_SAMPLE_RATE_HZ, device_rate);
    let mut cues = CueMixer::new();
    let mut mixed_48k = vec![0.0_f32; frame_samples * 2];
    let mut resampled_out = Vec::<f32>::with_capacity(frame_samples * 4);
    let mut next_mix_at = Instant::now() + frame_duration;

    while !shared.stop.load(Ordering::Acquire) {
        loop {
            match playback_rx.try_recv() {
                Ok(cmd) => handle_playback_cmd(&mut mixer, &mut cues, cmd),
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => return,
            }
        }

        let now = Instant::now();
        let occupied = prod.occupied_len();
        // Mix on schedule, or early if a slightly fast hardware DAC clock drained the
        // ring buffer below one frame so the RT callback never underruns.
        if now >= next_mix_at || occupied < low_water_buffer {
            if occupied < target_device_buffer {
                if mixer.mix_frame_stereo(&mut mixed_48k).is_ok() {
                    let out_gain =
                        f32::from(shared.output_volume_pct.load(Ordering::Relaxed)) / 100.0;
                    let deafened = shared.deafened.load(Ordering::Relaxed);
                    if deafened {
                        mixed_48k.fill(0.0);
                    } else {
                        for s in mixed_48k.iter_mut() {
                            *s = (*s * out_gain).clamp(-1.0, 1.0);
                        }
                    }
                    // Local UI cues (mute/deafen/join/leave) still mix in even when deafened so
                    // deafening plays its confirmation chime.
                    if cues.is_active() {
                        cues.mix_into_stereo(&mut mixed_48k, out_gain);
                    }

                    resampled_out.clear();
                    resampler.process(&mixed_48k, &mut resampled_out);
                    // Always push whole stereo pairs so L/R alignment in the ring buffer never shifts.
                    let fit = (prod.vacant_len() / 2).min(resampled_out.len() / 2) * 2;
                    let _ = prod.push_slice(&resampled_out[..fit]);
                }

                if let Ok(mut guard) = shared.speaking_senders.lock() {
                    *guard = if shared.deafened.load(Ordering::Relaxed) {
                        Vec::new()
                    } else {
                        mixer.speaking_senders()
                    };
                }
                if let Ok(mut guard) = shared.mixer_telemetry.lock() {
                    *guard = mixer.telemetry();
                }

                if occupied < low_water_buffer {
                    next_mix_at = now + frame_duration;
                } else {
                    next_mix_at += frame_duration;
                    // Cap catch-up after an OS scheduling stall so we never burst-drain the jitter buffer.
                    if now.saturating_duration_since(next_mix_at) > frame_duration * 2 {
                        next_mix_at = now + frame_duration;
                    }
                }
            } else {
                next_mix_at = now + frame_duration;
            }
        }

        let wait = next_mix_at
            .saturating_duration_since(Instant::now())
            .min(Duration::from_millis(5));
        if !wait.is_zero() {
            match playback_rx.recv_timeout(wait) {
                Ok(cmd) => handle_playback_cmd(&mut mixer, &mut cues, cmd),
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => return,
            }
        }
    }
}
