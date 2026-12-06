//! Real-time safe `cpal` + lock-free `ringbuf` audio I/O engine.
//!
//! Real-time safety invariant:
//! - Inside `cpal` input/output callbacks: ZERO heap allocations, ZERO mutex locks,
//!   ZERO logging, ZERO I/O, ZERO codec/DSP calls.
//! - Dedicated OS threads (`mumina-audio-capture`, `mumina-audio-playback`) run
//!   resampling, HPF, Denoiser, VAD/PTT, Opus encode/decode, jitter buffering, and mixing.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU16, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, SyncSender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleFormat, Stream, StreamConfig};
use mumina_protocol::SessionId;
use ringbuf::HeapRb;
use ringbuf::traits::{Consumer, Observer, Producer, Split};

use crate::jitter::{JitterBufferConfig, JitterPacket};
use crate::mixer::VoiceMixer;
use crate::opus_codec::{OpusConfig, OpusEncoder};
use crate::pipeline::{CaptureProcessor, EncodedVoiceFrame};
use crate::resampler::LinearCubicResampler;
use crate::{AudioError, BypassDenoiser, INTERNAL_SAMPLE_RATE_HZ, VadGate};

/// Configuration used to start `AudioEngine` capture & playback threads.
#[derive(Debug, Clone)]
pub struct AudioEngineConfig {
    pub input_device_id: Option<String>,
    pub output_device_id: Option<String>,
    pub opus_config: OpusConfig,
    pub jitter_config: JitterBufferConfig,
    pub soft_limiter: bool,
    pub input_gain_pct: u16,
    pub output_volume_pct: u16,
    pub ptt_mode: bool,
    pub ptt_release_delay_ms: u32,
    pub vad_open_db: f32,
    pub vad_close_db: f32,
    pub vad_hold_ms: u32,
    pub high_pass_filter_hz: u16,
}

impl Default for AudioEngineConfig {
    fn default() -> Self {
        Self {
            input_device_id: None,
            output_device_id: None,
            opus_config: OpusConfig::default(),
            jitter_config: JitterBufferConfig::default(),
            soft_limiter: true,
            input_gain_pct: 100,
            output_volume_pct: 100,
            ptt_mode: true,
            ptt_release_delay_ms: 120,
            vad_open_db: -36.0,
            vad_close_db: -44.0,
            vad_hold_ms: 250,
            high_pass_filter_hz: 80,
        }
    }
}

/// Live parameter updates applied without restarting audio streams.
#[derive(Debug, Clone, Copy)]
pub struct LiveAudioParams {
    pub input_gain_pct: u16,
    pub output_volume_pct: u16,
    pub ptt_mode: bool,
    pub ptt_release_delay_ms: u32,
    pub vad_open_db: f32,
    pub vad_close_db: f32,
    pub vad_hold_ms: u32,
    pub high_pass_filter_hz: u16,
    pub soft_limiter: bool,
}

enum PlaybackCommand {
    PushPacket {
        sender_id: SessionId,
        packet: JitterPacket,
    },
    RemoveSender(SessionId),
    SetSenderGain {
        sender_id: SessionId,
        gain: f32,
    },
    SetSenderMuted {
        sender_id: SessionId,
        muted: bool,
    },
    SetSoftLimiter(bool),
    Clear,
}

struct SharedAudioState {
    stop: AtomicBool,
    muted: AtomicBool,
    deafened: AtomicBool,
    ptt_mode: AtomicBool,
    ptt_pressed: AtomicBool,
    ptt_release_delay_ms: AtomicU32,
    input_gain_pct: AtomicU16,
    output_volume_pct: AtomicU16,
    vad_open_db_x10: AtomicI32,
    vad_close_db_x10: AtomicI32,
    vad_hold_ms: AtomicU32,
    hpf_hz: AtomicU16,
    vad_dirty: AtomicBool,
    local_speaking: AtomicBool,
    input_level_db_x10: AtomicI32,
    speaking_senders: std::sync::Mutex<Vec<SessionId>>,
}

impl SharedAudioState {
    fn from_config(cfg: &AudioEngineConfig) -> Self {
        Self {
            stop: AtomicBool::new(false),
            muted: AtomicBool::new(false),
            deafened: AtomicBool::new(false),
            ptt_mode: AtomicBool::new(cfg.ptt_mode),
            ptt_pressed: AtomicBool::new(false),
            ptt_release_delay_ms: AtomicU32::new(cfg.ptt_release_delay_ms),
            input_gain_pct: AtomicU16::new(cfg.input_gain_pct.min(200)),
            output_volume_pct: AtomicU16::new(cfg.output_volume_pct.min(200)),
            vad_open_db_x10: AtomicI32::new((cfg.vad_open_db * 10.0).round() as i32),
            vad_close_db_x10: AtomicI32::new((cfg.vad_close_db * 10.0).round() as i32),
            vad_hold_ms: AtomicU32::new(cfg.vad_hold_ms),
            hpf_hz: AtomicU16::new(cfg.high_pass_filter_hz),
            vad_dirty: AtomicBool::new(false),
            local_speaking: AtomicBool::new(false),
            input_level_db_x10: AtomicI32::new(-1000),
            speaking_senders: std::sync::Mutex::new(Vec::new()),
        }
    }
}

/// Active client audio engine managing capture and playback OS threads.
pub struct AudioEngine {
    shared: Arc<SharedAudioState>,
    playback_tx: Option<SyncSender<PlaybackCommand>>,
    capture_thread: Option<JoinHandle<()>>,
    playback_thread: Option<JoinHandle<()>>,
}

impl AudioEngine {
    /// Open `cpal` input and output devices and start capture + playback OS worker threads.
    pub fn start(
        config: AudioEngineConfig,
        encoded_tx: SyncSender<EncodedVoiceFrame>,
    ) -> Result<Self, AudioError> {
        let shared = Arc::new(SharedAudioState::from_config(&config));
        let (cap_ready_tx, cap_ready_rx) = mpsc::sync_channel::<Result<(), AudioError>>(1);
        let (play_ready_tx, play_ready_rx) = mpsc::sync_channel::<Result<(), AudioError>>(1);
        let (playback_tx, playback_rx) = mpsc::sync_channel::<PlaybackCommand>(512);

        let cap_shared = Arc::clone(&shared);
        let cap_cfg = config.clone();
        let capture_thread = thread::Builder::new()
            .name("mumina-audio-capture".to_string())
            .spawn(move || {
                run_capture_thread(cap_cfg, cap_shared, encoded_tx, cap_ready_tx);
            })
            .map_err(|e| AudioError::DeviceError(format!("spawn capture thread: {e}")))?;

        match cap_ready_rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                shared.stop.store(true, Ordering::Release);
                let _ = capture_thread.join();
                return Err(err);
            }
            Err(_) => {
                shared.stop.store(true, Ordering::Release);
                let _ = capture_thread.join();
                return Err(AudioError::DeviceError(
                    "capture thread exited unexpectedly during init".to_string(),
                ));
            }
        }

        let play_shared = Arc::clone(&shared);
        let play_cfg = config;
        let playback_thread = thread::Builder::new()
            .name("mumina-audio-playback".to_string())
            .spawn(move || {
                run_playback_thread(play_cfg, play_shared, playback_rx, play_ready_tx);
            })
            .map_err(|e| {
                shared.stop.store(true, Ordering::Release);
                AudioError::DeviceError(format!("spawn playback thread: {e}"))
            })?;

        match play_ready_rx.recv() {
            Ok(Ok(())) => {}
            Ok(Err(err)) => {
                shared.stop.store(true, Ordering::Release);
                let _ = capture_thread.join();
                let _ = playback_thread.join();
                return Err(err);
            }
            Err(_) => {
                shared.stop.store(true, Ordering::Release);
                let _ = capture_thread.join();
                let _ = playback_thread.join();
                return Err(AudioError::DeviceError(
                    "playback thread exited unexpectedly during init".to_string(),
                ));
            }
        }

        Ok(Self {
            shared,
            playback_tx: Some(playback_tx),
            capture_thread: Some(capture_thread),
            playback_thread: Some(playback_thread),
        })
    }

    pub fn push_remote_packet(&self, sender_id: SessionId, packet: JitterPacket) {
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::PushPacket { sender_id, packet });
        }
    }

    pub fn remove_sender(&self, sender_id: SessionId) {
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::RemoveSender(sender_id));
        }
    }

    pub fn set_sender_gain(&self, sender_id: SessionId, gain: f32) {
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::SetSenderGain { sender_id, gain });
        }
    }

    pub fn set_sender_muted(&self, sender_id: SessionId, muted: bool) {
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::SetSenderMuted { sender_id, muted });
        }
    }

    pub fn clear_mixer(&self) {
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::Clear);
        }
    }

    pub fn set_muted(&self, muted: bool) {
        self.shared.muted.store(muted, Ordering::Relaxed);
    }

    pub fn set_deafened(&self, deafened: bool) {
        self.shared.deafened.store(deafened, Ordering::Relaxed);
    }

    pub fn set_ptt_pressed(&self, pressed: bool) {
        self.shared.ptt_pressed.store(pressed, Ordering::Relaxed);
    }

    pub fn apply_live_params(&self, params: LiveAudioParams) {
        self.shared
            .input_gain_pct
            .store(params.input_gain_pct.min(200), Ordering::Relaxed);
        self.shared
            .output_volume_pct
            .store(params.output_volume_pct.min(200), Ordering::Relaxed);
        self.shared
            .ptt_mode
            .store(params.ptt_mode, Ordering::Relaxed);
        self.shared
            .ptt_release_delay_ms
            .store(params.ptt_release_delay_ms, Ordering::Relaxed);
        self.shared.vad_open_db_x10.store(
            (params.vad_open_db * 10.0).round() as i32,
            Ordering::Relaxed,
        );
        self.shared.vad_close_db_x10.store(
            (params.vad_close_db * 10.0).round() as i32,
            Ordering::Relaxed,
        );
        self.shared
            .vad_hold_ms
            .store(params.vad_hold_ms, Ordering::Relaxed);
        self.shared
            .hpf_hz
            .store(params.high_pass_filter_hz, Ordering::Relaxed);
        self.shared.vad_dirty.store(true, Ordering::Release);
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::SetSoftLimiter(params.soft_limiter));
        }
    }

    #[must_use]
    pub fn local_speaking(&self) -> bool {
        self.shared.local_speaking.load(Ordering::Relaxed)
    }

    #[must_use]
    pub fn input_level_db(&self) -> f32 {
        self.shared.input_level_db_x10.load(Ordering::Relaxed) as f32 / 10.0
    }

    #[must_use]
    pub fn speaking_senders(&self) -> Vec<SessionId> {
        self.shared
            .speaking_senders
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    pub fn stop(&mut self) {
        self.shared.stop.store(true, Ordering::Release);
        self.playback_tx.take();
        if let Some(handle) = self.capture_thread.take() {
            let _ = handle.join();
        }
        if let Some(handle) = self.playback_thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for AudioEngine {
    fn drop(&mut self) {
        self.stop();
    }
}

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

fn select_input_device(requested_id: Option<&str>) -> Result<cpal::Device, AudioError> {
    let host = cpal::default_host();
    if let Some(id) = requested_id
        && let Ok(mut devs) = host.input_devices()
        && let Some(found) = devs.find(|d| d.name().ok().as_deref() == Some(id))
    {
        return Ok(found);
    }
    host.default_input_device()
        .ok_or_else(|| AudioError::DeviceError("no audio input device available".to_string()))
}

fn select_output_device(requested_id: Option<&str>) -> Result<cpal::Device, AudioError> {
    let host = cpal::default_host();
    if let Some(id) = requested_id
        && let Ok(mut devs) = host.output_devices()
        && let Some(found) = devs.find(|d| d.name().ok().as_deref() == Some(id))
    {
        return Ok(found);
    }
    host.default_output_device()
        .ok_or_else(|| AudioError::DeviceError("no audio output device available".to_string()))
}

fn pick_input_config(device: &cpal::Device) -> Result<(StreamConfig, SampleFormat), AudioError> {
    let default_cfg = device
        .default_input_config()
        .map_err(|e| AudioError::DeviceError(format!("default input config: {e}")))?;

    if let Ok(ranges) = device.supported_input_configs() {
        for r in ranges {
            if r.sample_format() == SampleFormat::F32
                && r.min_sample_rate().0 <= INTERNAL_SAMPLE_RATE_HZ
                && r.max_sample_rate().0 >= INTERNAL_SAMPLE_RATE_HZ
            {
                let chosen = r.with_sample_rate(cpal::SampleRate(INTERNAL_SAMPLE_RATE_HZ));
                return Ok((chosen.into(), SampleFormat::F32));
            }
        }
    }

    let fmt = default_cfg.sample_format();
    Ok((default_cfg.into(), fmt))
}

fn pick_output_config(device: &cpal::Device) -> Result<(StreamConfig, SampleFormat), AudioError> {
    let default_cfg = device
        .default_output_config()
        .map_err(|e| AudioError::DeviceError(format!("default output config: {e}")))?;

    if let Ok(ranges) = device.supported_output_configs() {
        for r in ranges {
            if r.sample_format() == SampleFormat::F32
                && r.min_sample_rate().0 <= INTERNAL_SAMPLE_RATE_HZ
                && r.max_sample_rate().0 >= INTERNAL_SAMPLE_RATE_HZ
            {
                let chosen = r.with_sample_rate(cpal::SampleRate(INTERNAL_SAMPLE_RATE_HZ));
                return Ok((chosen.into(), SampleFormat::F32));
            }
        }
    }

    let fmt = default_cfg.sample_format();
    Ok((default_cfg.into(), fmt))
}

fn build_capture_stream(
    device: &cpal::Device,
    stream_cfg: &StreamConfig,
    sample_format: SampleFormat,
    mut prod: ringbuf::HeapProd<f32>,
) -> Result<Stream, AudioError> {
    let channels = usize::from(stream_cfg.channels).max(1);
    let err_cb = |_| {};

    let stream = match sample_format {
        SampleFormat::F32 => device.build_input_stream(
            stream_cfg,
            move |data: &[f32], _| {
                let inv = 1.0 / channels as f32;
                for frame in data.chunks_exact(channels) {
                    let mut sum = 0.0_f32;
                    for &s in frame {
                        sum += s;
                    }
                    let _ = prod.try_push(sum * inv);
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::I16 => device.build_input_stream(
            stream_cfg,
            move |data: &[i16], _| {
                let inv = 1.0 / (channels as f32 * 32_768.0);
                for frame in data.chunks_exact(channels) {
                    let mut sum = 0.0_f32;
                    for &s in frame {
                        sum += f32::from(s);
                    }
                    let _ = prod.try_push(sum * inv);
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::U16 => device.build_input_stream(
            stream_cfg,
            move |data: &[u16], _| {
                let inv = 1.0 / (channels as f32 * 32_768.0);
                for frame in data.chunks_exact(channels) {
                    let mut sum = 0.0_f32;
                    for &s in frame {
                        sum += f32::from(s) - 32_768.0;
                    }
                    let _ = prod.try_push(sum * inv);
                }
            },
            err_cb,
            None,
        ),
        other => {
            return Err(AudioError::DeviceError(format!(
                "unsupported input sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::DeviceError(format!("build input stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::DeviceError(format!("start input stream: {e}")))?;
    Ok(stream)
}

fn build_playback_stream(
    device: &cpal::Device,
    stream_cfg: &StreamConfig,
    sample_format: SampleFormat,
    mut cons: ringbuf::HeapCons<f32>,
) -> Result<Stream, AudioError> {
    let channels = usize::from(stream_cfg.channels).max(1);
    let err_cb = |_| {};

    let stream = match sample_format {
        SampleFormat::F32 => device.build_output_stream(
            stream_cfg,
            move |data: &mut [f32], _| {
                for frame in data.chunks_exact_mut(channels) {
                    let sample = cons.try_pop().unwrap_or(0.0);
                    for ch in frame.iter_mut() {
                        *ch = sample;
                    }
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            stream_cfg,
            move |data: &mut [i16], _| {
                for frame in data.chunks_exact_mut(channels) {
                    let sample = cons.try_pop().unwrap_or(0.0).clamp(-1.0, 1.0);
                    let scaled = (sample * 32_767.0) as i16;
                    for ch in frame.iter_mut() {
                        *ch = scaled;
                    }
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            stream_cfg,
            move |data: &mut [u16], _| {
                for frame in data.chunks_exact_mut(channels) {
                    let sample = cons.try_pop().unwrap_or(0.0).clamp(-1.0, 1.0);
                    let scaled = ((sample * 32_767.0) + 32_768.0).clamp(0.0, 65_535.0) as u16;
                    for ch in frame.iter_mut() {
                        *ch = scaled;
                    }
                }
            },
            err_cb,
            None,
        ),
        other => {
            return Err(AudioError::DeviceError(format!(
                "unsupported output sample format: {other:?}"
            )));
        }
    }
    .map_err(|e| AudioError::DeviceError(format!("build output stream: {e}")))?;

    stream
        .play()
        .map_err(|e| AudioError::DeviceError(format!("start output stream: {e}")))?;
    Ok(stream)
}

fn run_capture_thread(
    config: AudioEngineConfig,
    shared: Arc<SharedAudioState>,
    encoded_tx: SyncSender<EncodedVoiceFrame>,
    ready_tx: SyncSender<Result<(), AudioError>>,
) {
    let setup =
        (|| -> Result<(Stream, u32, ringbuf::HeapCons<f32>, CaptureProcessor), AudioError> {
            let device = select_input_device(config.input_device_id.as_deref())?;
            let (stream_cfg, sample_format) = pick_input_config(&device)?;
            let device_rate = stream_cfg.sample_rate.0;
            let rb = HeapRb::<f32>::new(device_rate as usize);
            let (prod, cons) = rb.split();
            let stream = build_capture_stream(&device, &stream_cfg, sample_format, prod)?;

            let encoder = OpusEncoder::new(config.opus_config)?;
            let vad = VadGate::new(
                config.vad_open_db,
                config.vad_close_db,
                config.vad_hold_ms,
                encoder.frame_ms(),
            );
            let processor = CaptureProcessor::new(
                Box::new(BypassDenoiser),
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
                processor.update_vad(open, close, hold);
            }

            let gain = f32::from(shared.input_gain_pct.load(Ordering::Relaxed)) / 100.0;
            processor.set_input_gain(gain);
            hpf.set_cutoff(shared.hpf_hz.load(Ordering::Relaxed));

            let frame_slice = &mut pcm_48k[..frame_samples];
            hpf.process_in_place(frame_slice);

            let muted =
                shared.muted.load(Ordering::Relaxed) || shared.deafened.load(Ordering::Relaxed);
            let ptt_mode = shared.ptt_mode.load(Ordering::Relaxed);

            let ptt_gate = if muted {
                ptt_hold_remaining_ms = 0;
                Some(false)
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
                shared.input_level_db_x10.store(db_x10, Ordering::Relaxed);
                shared
                    .local_speaking
                    .store(outcome.speaking && !muted, Ordering::Relaxed);
                if let Some(encoded) = outcome.encoded {
                    let _ = encoded_tx.try_send(encoded);
                }
            }

            pcm_48k.drain(..frame_samples);
        }
    }

    shared.local_speaking.store(false, Ordering::Relaxed);
    shared.input_level_db_x10.store(-1000, Ordering::Relaxed);
}

fn run_playback_thread(
    config: AudioEngineConfig,
    shared: Arc<SharedAudioState>,
    playback_rx: Receiver<PlaybackCommand>,
    ready_tx: SyncSender<Result<(), AudioError>>,
) {
    let setup = (|| -> Result<(Stream, u32, ringbuf::HeapProd<f32>, VoiceMixer), AudioError> {
        let device = select_output_device(config.output_device_id.as_deref())?;
        let (stream_cfg, sample_format) = pick_output_config(&device)?;
        let device_rate = stream_cfg.sample_rate.0;
        let rb = HeapRb::<f32>::new(device_rate as usize);
        let (prod, cons) = rb.split();
        let stream = build_playback_stream(&device, &stream_cfg, sample_format, cons)?;

        let frame_samples = config.opus_config.frame_duration.samples();
        let mixer = VoiceMixer::new(frame_samples, config.jitter_config, config.soft_limiter);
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
    let target_device_buffer =
        ((device_rate as usize * (config.opus_config.frame_duration.ms() as usize)) / 1000) * 3;
    let mut resampler = LinearCubicResampler::new(INTERNAL_SAMPLE_RATE_HZ, device_rate);
    let mut mixed_48k = vec![0.0_f32; frame_samples];
    let mut resampled_out = Vec::<f32>::with_capacity(frame_samples * 2);
    let mut next_tick = Instant::now();

    while !shared.stop.load(Ordering::Acquire) {
        loop {
            match playback_rx.try_recv() {
                Ok(PlaybackCommand::PushPacket { sender_id, packet }) => {
                    let _ = mixer.push_packet(sender_id, packet);
                }
                Ok(PlaybackCommand::RemoveSender(sender_id)) => {
                    mixer.remove_sender(sender_id);
                }
                Ok(PlaybackCommand::SetSenderGain { sender_id, gain }) => {
                    mixer.set_sender_gain(sender_id, gain);
                }
                Ok(PlaybackCommand::SetSenderMuted { sender_id, muted }) => {
                    mixer.set_sender_muted(sender_id, muted);
                }
                Ok(PlaybackCommand::SetSoftLimiter(enabled)) => {
                    mixer.set_soft_limiter(enabled);
                }
                Ok(PlaybackCommand::Clear) => {
                    mixer.clear();
                }
                Err(TryRecvError::Empty) => break,
                Err(TryRecvError::Disconnected) => {
                    return;
                }
            }
        }

        if prod.occupied_len() < target_device_buffer {
            if mixer.mix_frame(&mut mixed_48k).is_ok() {
                let deafened = shared.deafened.load(Ordering::Relaxed);
                if deafened {
                    mixed_48k.fill(0.0);
                } else {
                    let out_gain =
                        f32::from(shared.output_volume_pct.load(Ordering::Relaxed)) / 100.0;
                    for s in mixed_48k.iter_mut() {
                        *s = (*s * out_gain).clamp(-1.0, 1.0);
                    }
                }

                resampled_out.clear();
                resampler.process(&mixed_48k, &mut resampled_out);
                for &sample in &resampled_out {
                    if prod.try_push(sample).is_err() {
                        break;
                    }
                }
            }

            if let Ok(mut guard) = shared.speaking_senders.lock() {
                *guard = if shared.deafened.load(Ordering::Relaxed) {
                    Vec::new()
                } else {
                    mixer.speaking_senders()
                };
            }
        }

        next_tick += frame_duration;
        let now = Instant::now();
        if next_tick > now {
            thread::sleep((next_tick - now).min(Duration::from_millis(5)));
        } else {
            next_tick = now;
        }
    }
}
