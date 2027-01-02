//! The capture thread: microphone to encoded voice.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::SyncSender;
use std::thread;
use std::time::{Duration, Instant};

use cpal::Stream;
use ringbuf::traits::{Consumer, Observer, Split};
use ringbuf::{HeapCons, HeapRb};

use crate::devices::{DeviceMatch, Direction};
use crate::dpdfnet::{DpdfNetConfig, DpdfNetDenoiser};
use crate::echo::LiveEchoCanceller;
use crate::jitter::JitterPacket;
use crate::model_manifest::verify_model_sha256;
use crate::opus_codec::OpusEncoder;
use crate::pipeline::{CaptureFrameOutcome, CaptureProcessor, EncodedVoiceFrame};
use crate::resampler::LinearCubicResampler;
use crate::thread_priority::{Urgency, raise};
use crate::{
    AudioError, BypassDenoiser, Denoiser, DenoiserStatus, INTERNAL_SAMPLE_RATE_HZ, VadGate,
};

use super::config::{
    AudioEngineConfig, DenoiserEngineConfig, DeviceState, PlaybackCommand, SharedAudioState,
};
use super::cpal_io::{build_capture_stream, pick_input_config};
use super::recovery::{DeviceWatch, Step, StreamHealth, open_device};

/// The longest that sound stays inside the device, the canceller, the denoiser and the encoder.
const PIPELINE_MS: u32 = 60;
/// If the capture ring backs up past this (e.g. a momentary OS/inference stall), drop stale
/// oldest samples instead of transmitting a burst of guaranteed-late packets.
const MAX_CAPTURE_BACKLOG_MS: usize = 80;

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
    let Some(expected_sha) = cfg.expected_sha256.as_deref() else {
        return (
            Box::new(BypassDenoiser),
            DenoiserStatus::LoadError {
                model: cfg.model_id.clone(),
                reason: "missing expected SHA-256 checksum".to_string(),
            },
        );
    };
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
    rate: u32,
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
                rate: device_rate,
                resampler: LinearCubicResampler::new(device_rate, INTERNAL_SAMPLE_RATE_HZ),
                health,
                fit: DeviceMatch::Exact,
            })
        })?;
        input.fit = fit;
        Ok(input)
    }

    /// How much was recorded but not looked at yet.
    fn queued_ms(&self) -> usize {
        self.cons.occupied_len() * 1000 / self.rate.max(1) as usize
    }
}

/// Voice may start without a microphone. If one turns up later, it must not go live by itself.
struct FirstOpen {
    pending: bool,
}

impl FirstOpen {
    fn opened(&mut self) {
        self.pending = false;
    }

    /// Called from the thread that would send, so even a recovery before the controller's next
    /// tick stays silent.
    fn failed(&mut self, shared: &SharedAudioState) {
        if std::mem::take(&mut self.pending) {
            shared.listen_only.store(true, Ordering::Release);
        }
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
) {
    let processor = match build_processor(&config, &shared) {
        Ok(processor) => processor,
        Err(err) => {
            let _ = shared.startup_error.set(err.to_string());
            shared
                .listen_only
                .store(encoded_tx.is_some(), Ordering::Release);
            shared.startup_changed.store(true, Ordering::Release);
            return;
        }
    };
    shared.startup_changed.store(true, Ordering::Release);
    // Declared before the stream, so that it is let go of after the device has closed.
    let Some(_turn) = shared.wait_turn(&config.device_turns.input) else {
        return;
    };
    raise(Urgency::Mixer);
    let mut watch = DeviceWatch::new(Direction::Input, config.input_device.clone());
    let mut first_open = FirstOpen {
        pending: encoded_tx.is_some(),
    };

    let frame_samples = processor.frame_samples();
    let mut voice = VoiceSender {
        processor,
        hpf: OnePoleHpf::new(config.high_pass_filter_hz),
        frame_ms: config.opus_config.frame_duration.ms().max(1),
        ptt_hold_remaining_ms: 0,
        hold_back_ms: 0,
        shared: Arc::clone(&shared),
        encoded_tx,
        loopback_tx,
    };
    let mut input: Option<Input> = None;
    let mut canceller: Option<LiveEchoCanceller> = None;
    let mut raw_buf = Vec::<f32>::with_capacity(2048);
    let mut fresh = Vec::<f32>::with_capacity(8192);
    let mut pcm_48k = Vec::<f32>::with_capacity(frame_samples * 4);

    while !shared.stop.load(Ordering::Acquire) {
        if let Some(encoded_tx) = shared.take_new_uplink() {
            let queued_ms = input.as_ref().map_or(0, Input::queued_ms)
                + pcm_48k.len() * 1000 / INTERNAL_SAMPLE_RATE_HZ as usize;
            voice.switch_uplink(encoded_tx, queued_ms as u32);
        }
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
                        first_open.opened();
                        // Another microphone, another echo path.
                        canceller = None;
                    }
                    Err(_) => {
                        first_open.failed(&shared);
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

        let max_backlog_samples = input.rate as usize * MAX_CAPTURE_BACKLOG_MS / 1000;
        let occupied = input.cons.occupied_len();
        if occupied > max_backlog_samples {
            let keep = input.rate as usize * voice.frame_ms as usize / 1000;
            let drop_n = occupied.saturating_sub(keep);
            input.cons.skip(drop_n);
            shared.capture_overruns.fetch_add(1, Ordering::Relaxed);
        }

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
    /// How much longer the sound may be from before a change of channel.
    hold_back_ms: u32,
    shared: Arc<SharedAudioState>,
    encoded_tx: Option<SyncSender<EncodedVoiceFrame>>,
    loopback_tx: SyncSender<PlaybackCommand>,
}

impl VoiceSender {
    /// Voice goes to `encoded_tx` once `queued_ms` and all that is still on its way are through.
    fn switch_uplink(&mut self, encoded_tx: SyncSender<EncodedVoiceFrame>, queued_ms: u32) {
        self.encoded_tx = Some(encoded_tx);
        self.hold_back_ms = queued_ms + PIPELINE_MS;
    }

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
        if shared.bitrate_dirty.swap(false, Ordering::AcqRel) {
            let kbps = shared.effective_bitrate_kbps.load(Ordering::Relaxed);
            self.processor.set_bitrate_kbps(kbps);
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
        let held_back = self.hold_back_ms > 0;
        self.hold_back_ms = self.hold_back_ms.saturating_sub(self.frame_ms);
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
                    arrived_at: Instant::now(),
                });
            }
        } else if !held_back
            && let Some(tx) = &self.encoded_tx
            && tx.try_send(encoded).is_err()
        {
            self.shared.queue_drops.fetch_add(1, Ordering::Relaxed);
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

#[cfg(test)]
mod tests {
    use std::sync::mpsc::{self, Receiver};

    use super::*;

    #[test]
    fn only_a_microphone_missing_from_the_start_waits_for_an_unmute() {
        let shared = SharedAudioState::from_config(&AudioEngineConfig::default());
        let mut live = FirstOpen { pending: true };
        live.failed(&shared);
        assert!(shared.is_input_blocked());
        live.opened();
        assert!(shared.is_input_blocked(), "it came back by itself");
        shared.set_muted(false);
        assert!(!shared.is_input_blocked());
        live.failed(&shared);
        assert!(!shared.is_input_blocked(), "the user already unmuted");

        // Losing one that worked, or a microphone test: neither needs consent again.
        for (mut first, opened) in [
            (FirstOpen { pending: true }, true),
            (FirstOpen { pending: false }, false),
        ] {
            let shared = SharedAudioState::from_config(&AudioEngineConfig::default());
            if opened {
                first.opened();
            }
            first.failed(&shared);
            assert!(!shared.is_input_blocked());
        }
    }

    #[test]
    fn nothing_said_before_a_change_of_channel_is_sent_after_it() {
        let config = AudioEngineConfig {
            ptt_mode: true,
            ..Default::default()
        };
        let shared = Arc::new(SharedAudioState::from_config(&config));
        shared.ptt_pressed.store(true, Ordering::Relaxed);
        let (old_tx, old_rx) = mpsc::sync_channel(64);
        let (loopback_tx, _loopback_rx) = mpsc::sync_channel(1);
        let mut voice = VoiceSender {
            processor: build_processor(&config, &shared).unwrap(),
            hpf: OnePoleHpf::new(0),
            frame_ms: config.opus_config.frame_duration.ms(),
            ptt_hold_remaining_ms: 0,
            hold_back_ms: 0,
            shared,
            encoded_tx: Some(old_tx),
            loopback_tx,
        };
        let frame = vec![0.1_f32; voice.processor.frame_samples()];
        let send = |voice: &mut VoiceSender| voice.send(&mut frame.clone());
        let received = |rx: &Receiver<EncodedVoiceFrame>| rx.try_iter().count() as u32;
        send(&mut voice);
        assert_eq!(received(&old_rx), 1);

        let (new_tx, new_rx) = mpsc::sync_channel(64);
        voice.switch_uplink(new_tx, 20);
        let held = (20 + PIPELINE_MS).div_ceil(voice.frame_ms);
        for _ in 0..held {
            send(&mut voice);
        }
        assert_eq!((received(&old_rx), received(&new_rx)), (0, 0));
        send(&mut voice);
        assert_eq!(received(&new_rx), 1, "speech goes on without a new start");
    }
}
