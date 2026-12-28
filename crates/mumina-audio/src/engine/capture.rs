//! The capture thread: microphone to encoded voice.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::SyncSender;
use std::thread;
use std::time::{Duration, Instant};

use cpal::Stream;
use ringbuf::traits::{Consumer, Split};
use ringbuf::{HeapCons, HeapRb};

use crate::devices::{DeviceMatch, Direction};
use crate::dpdfnet::{DpdfNetConfig, DpdfNetDenoiser};
use crate::echo::LiveEchoCanceller;
use crate::jitter::JitterPacket;
use crate::model_manifest::verify_model_sha256;
use crate::opus_codec::OpusEncoder;
use crate::pipeline::{CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame};
use crate::resampler::LinearCubicResampler;
use crate::{
    AudioError, BypassDenoiser, Denoiser, DenoiserStatus, INTERNAL_SAMPLE_RATE_HZ, VadGate,
};

use super::config::{
    AudioEngineConfig, DenoiserEngineConfig, DeviceState, PlaybackCommand, SharedAudioState,
};
use super::cpal_io::{build_capture_stream, pick_input_config};
use super::recovery::{DeviceWatch, Step, StreamHealth, open_device};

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

/// The open microphone.
struct Input {
    _stream: Stream,
    cons: HeapCons<f32>,
    resampler: LinearCubicResampler,
    health: Arc<StreamHealth>,
    fit: DeviceMatch,
}

impl Input {
    fn open(config: &AudioEngineConfig) -> Result<Self, AudioError> {
        let choice = config.input_device.as_ref();
        let (mut input, fit) = open_device(Direction::Input, choice, |device| {
            let (stream_cfg, sample_format) = pick_input_config(
                device,
                config.preferred_sample_rate_hz,
                config.audio_buffer_ms,
            )?;
            let device_rate = stream_cfg.sample_rate;
            let (prod, cons) = HeapRb::<f32>::new(device_rate as usize).split();
            let health = Arc::new(StreamHealth::default());
            let stream = build_capture_stream(device, &stream_cfg, sample_format, prod, &health)?;
            Ok(Self {
                _stream: stream,
                cons,
                resampler: LinearCubicResampler::new(device_rate, INTERNAL_SAMPLE_RATE_HZ),
                health,
                fit: DeviceMatch::Exact,
            })
        })?;
        input.fit = fit;
        Ok(input)
    }
}

fn build_processor(
    config: &AudioEngineConfig,
    shared: &SharedAudioState,
) -> Result<CaptureProcessor, AudioError> {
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
    Ok(CaptureProcessor::new(
        denoiser,
        vad,
        encoder,
        f32::from(config.input_gain_pct) / 100.0,
    ))
}

pub(super) fn run_capture_thread(
    config: AudioEngineConfig,
    shared: Arc<SharedAudioState>,
    encoded_tx: Option<SyncSender<EncodedVoiceFrame>>,
    loopback_tx: SyncSender<PlaybackCommand>,
    ready_tx: SyncSender<Result<(), AudioError>>,
) {
    let setup = Input::open(&config).and_then(|i| Ok((i, build_processor(&config, &shared)?)));
    let (first, processor) = match setup {
        Ok(parts) => parts,
        Err(err) => {
            let _ = ready_tx.send(Err(err));
            return;
        }
    };
    let mut watch = DeviceWatch::new(Direction::Input, config.input_device.clone());
    watch.opened(Instant::now(), &first.health, first.fit);
    shared.input_state.set(DeviceState::of(first.fit));
    let _ = ready_tx.send(Ok(()));

    let frame_samples = processor.frame_samples();
    let mut voice = VoiceSender {
        processor,
        hpf: OnePoleHpf::new(config.high_pass_filter_hz),
        frame_ms: config.opus_config.frame_duration.ms().max(1),
        ptt_hold_remaining_ms: 0,
        shared: Arc::clone(&shared),
        encoded_tx,
        loopback_tx,
    };
    let mut input = Some(first);
    let mut canceller: Option<LiveEchoCanceller> = None;
    let mut raw_buf = Vec::<f32>::with_capacity(2048);
    let mut fresh = Vec::<f32>::with_capacity(8192);
    let mut pcm_48k = Vec::<f32>::with_capacity(frame_samples * 4);

    while !shared.stop.load(Ordering::Acquire) {
        match watch.step(Instant::now()) {
            Step::Keep => {}
            Step::Lost => {
                input = None;
                shared.input_state.set(DeviceState::Missing);
                shared.clear_input_levels();
            }
            Step::Open => {
                // Some devices can only be opened once.
                drop(input.take());
                match Input::open(&config) {
                    Ok(opened) => {
                        watch.opened(Instant::now(), &opened.health, opened.fit);
                        shared.input_state.set(DeviceState::of(opened.fit));
                        input = Some(opened);
                        // Another microphone, another echo path.
                        canceller = None;
                    }
                    Err(_) => {
                        watch.open_failed(Instant::now());
                        shared.input_state.set(DeviceState::Missing);
                        shared.clear_input_levels();
                    }
                }
            }
        }
        let Some(input) = &mut input else {
            thread::sleep(Duration::from_millis(20));
            continue;
        };

        raw_buf.clear();
        while raw_buf.len() < 2048 {
            match input.cons.try_pop() {
                Some(s) => raw_buf.push(s),
                None => break,
            }
        }
        if raw_buf.is_empty() {
            thread::sleep(Duration::from_millis(2));
            continue;
        }
        input.resampler.process(&raw_buf, &mut fresh);

        // A muted microphone needs no work. It keeps running in push-to-talk, so that the
        // canceller already knows the room when the key goes down.
        let cancel_echo =
            shared.echo_cancellation.load(Ordering::Relaxed) && !shared.is_input_blocked();
        if cancel_echo {
            canceller
                .get_or_insert_with(LiveEchoCanceller::new)
                .process(&mut fresh, &mut pcm_48k);
        } else {
            if let Some(canceller) = canceller.take() {
                pcm_48k.extend(canceller.into_rest());
            }
            pcm_48k.append(&mut fresh);
        }

        let whole = pcm_48k.len() / frame_samples * frame_samples;
        for frame in pcm_48k[..whole].chunks_exact_mut(frame_samples) {
            voice.send(frame);
        }
        pcm_48k.drain(..whole);
    }

    shared.clear_input_levels();
}

/// Turns clean microphone frames into voice packets, as far as mute and push-to-talk allow.
struct VoiceSender {
    processor: CaptureProcessor,
    hpf: OnePoleHpf,
    frame_ms: u32,
    ptt_hold_remaining_ms: u32,
    shared: Arc<SharedAudioState>,
    encoded_tx: Option<SyncSender<EncodedVoiceFrame>>,
    loopback_tx: SyncSender<PlaybackCommand>,
}

impl VoiceSender {
    fn apply_changed_params(&mut self) {
        let shared = &self.shared;
        if shared.vad_dirty.swap(false, Ordering::AcqRel) {
            let open = shared.vad_open_db_x10.load(Ordering::Relaxed) as f32 / 10.0;
            let close = shared.vad_close_db_x10.load(Ordering::Relaxed) as f32 / 10.0;
            let hold = shared.vad_hold_ms.load(Ordering::Relaxed);
            let release = shared.vad_release_ms.load(Ordering::Relaxed);
            self.processor
                .update_vad_with_release(open, close, hold, release);
        }
        if shared.denoiser_dirty.swap(false, Ordering::AcqRel) {
            let atten = shared.denoiser_atten_x10.load(Ordering::Relaxed) as f32 / 10.0;
            let wet = shared.denoiser_wet_mix_pct.load(Ordering::Relaxed);
            self.processor.set_denoiser_params(atten, wet);
        }
        let gain = f32::from(shared.input_gain_pct.load(Ordering::Relaxed)) / 100.0;
        self.processor.set_input_gain(gain);
        self.hpf.set_cutoff(shared.hpf_hz.load(Ordering::Relaxed));
    }

    /// Whether the microphone is open: always (`Some(true)`), never, or up to the VAD (`None`).
    fn gate(&mut self, muted: bool, loopback: bool) -> Option<bool> {
        let ptt_mode = self.shared.ptt_mode.load(Ordering::Relaxed);
        if self.shared.reset_ptt_hold.swap(false, Ordering::AcqRel) || loopback || !ptt_mode {
            self.ptt_hold_remaining_ms = 0;
        }
        if muted {
            self.ptt_hold_remaining_ms = 0;
            Some(false)
        } else if loopback {
            Some(true)
        } else if ptt_mode {
            if self.shared.ptt_pressed.load(Ordering::Relaxed) {
                self.ptt_hold_remaining_ms =
                    self.shared.ptt_release_delay_ms.load(Ordering::Relaxed);
                Some(true)
            } else if self.ptt_hold_remaining_ms > 0 {
                self.ptt_hold_remaining_ms =
                    self.ptt_hold_remaining_ms.saturating_sub(self.frame_ms);
                Some(true)
            } else {
                Some(false)
            }
        } else {
            None
        }
    }

    fn send(&mut self, frame: &mut [f32]) {
        self.apply_changed_params();
        self.hpf.process_in_place(frame);
        let muted = self.shared.is_input_blocked();
        let loopback = self.shared.loopback_enabled.load(Ordering::Acquire);
        let gate = self.gate(muted, loopback);
        let Ok(outcome) = self.processor.process_frame_with_metrics(frame, gate) else {
            return;
        };
        self.publish_levels(&outcome, muted);
        let Some(encoded) = outcome.encoded else {
            return;
        };
        if loopback {
            // Self-test frames stay local: the gate is forced open in loopback,
            // so forwarding them would broadcast an open mic to the channel.
            if self.shared.loopback_playback.load(Ordering::Relaxed) {
                let _ = self.loopback_tx.try_send(PlaybackCommand::PushPacket {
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
        } else if let Some(tx) = &self.encoded_tx {
            let _ = tx.try_send(encoded);
        }
    }

    fn publish_levels(&self, outcome: &CaptureFrameOutcome, muted: bool) {
        let shared = &self.shared;
        let x10 = |db: f32| (db * 10.0).round().clamp(-1000.0, 0.0) as i32;
        let inference_us = (outcome.denoiser_inference_ms * 1000.0)
            .round()
            .clamp(0.0, 1_000_000.0) as u32;
        shared
            .input_level_db_x10
            .store(x10(outcome.rms_db), Ordering::Relaxed);
        shared
            .input_peak_db_x10
            .store(x10(outcome.peak_db), Ordering::Relaxed);
        shared
            .pre_denoise_level_db_x10
            .store(x10(outcome.pre_denoise_rms_db), Ordering::Relaxed);
        shared
            .denoiser_inference_us
            .store(inference_us, Ordering::Relaxed);
        shared
            .local_speaking
            .store(outcome.speaking && !muted, Ordering::Relaxed);
    }
}
