//! Real-time safe `cpal` + lock-free `ringbuf` audio I/O engine.
//!
//! Real-time safety invariant:
//! - Inside `cpal` input/output callbacks: ZERO heap allocations, ZERO mutex locks,
//!   ZERO logging, ZERO I/O, ZERO codec/DSP calls.
//! - Dedicated OS threads (`mumina-audio-capture`, `mumina-audio-playback`) run
//!   resampling, HPF, Denoiser, VAD/PTT, Opus encode/decode, jitter buffering, and mixing.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU16, AtomicU32, Ordering};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender, TryRecvError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, SampleFormat, Stream, StreamConfig};
use mumina_protocol::SessionId;
use ringbuf::HeapRb;
use ringbuf::traits::{Consumer, Observer, Producer, Split};

use crate::cues::{CueMixer, CueRequest, load_cue_random_stereo};
use crate::dpdfnet::{DpdfNetConfig, DpdfNetDenoiser};
use crate::jitter::{JitterBufferConfig, JitterPacket};
use crate::mixer::{MixerTelemetry, VoiceMixer};
use crate::model_manifest::verify_model_sha256;
use crate::normalizer::NormalizerConfig;
use crate::opus_codec::{OpusConfig, OpusEncoder};
use crate::pipeline::{CaptureProcessor, EncodedVoiceFrame};
use crate::resampler::{LinearCubicResampler, StereoResampler};
use crate::{
    AudioError, BypassDenoiser, Denoiser, DenoiserStatus, INTERNAL_SAMPLE_RATE_HZ, VadGate,
};

/// Configuration for client-side noise suppression inside `AudioEngine`.
#[derive(Debug, Clone)]
pub struct DenoiserEngineConfig {
    pub enabled: bool,
    pub model_id: String,
    pub model_path: Option<PathBuf>,
    pub expected_sha256: Option<String>,
    pub attenuation_limit_db: f32,
    pub wet_mix_pct: u8,
}

impl Default for DenoiserEngineConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            model_id: crate::DEFAULT_DPDFNET_MODEL.to_string(),
            model_path: None,
            expected_sha256: None,
            attenuation_limit_db: 100.0,
            wet_mix_pct: 100,
        }
    }
}

/// Configuration used to start `AudioEngine` capture & playback threads.
#[derive(Debug, Clone)]
pub struct AudioEngineConfig {
    // Capture starts before the playback device finishes opening. Apply
    // privacy controls before either worker can process its first frame.
    pub initially_muted: bool,
    pub initially_deafened: bool,
    /// None for normal capture, Some(false) for silent monitoring,
    /// Some(true) for audible loopback. Neither test sends voice.
    pub mic_test_playback: Option<bool>,
    pub input_device_id: Option<String>,
    pub output_device_id: Option<String>,
    pub preferred_sample_rate_hz: u32,
    pub audio_buffer_ms: u16,
    pub wasapi_exclusive_mode: bool,
    pub opus_config: OpusConfig,
    pub jitter_config: JitterBufferConfig,
    pub denoiser: DenoiserEngineConfig,
    pub soft_limiter: bool,
    pub normalizer: NormalizerConfig,
    pub input_gain_pct: u16,
    pub output_volume_pct: u16,
    pub ptt_mode: bool,
    pub ptt_release_delay_ms: u32,
    pub vad_open_db: f32,
    pub vad_close_db: f32,
    pub vad_hold_ms: u32,
    pub vad_release_ms: u32,
    pub high_pass_filter_hz: u16,
}

impl Default for AudioEngineConfig {
    fn default() -> Self {
        Self {
            initially_muted: false,
            initially_deafened: false,
            mic_test_playback: None,
            input_device_id: None,
            output_device_id: None,
            preferred_sample_rate_hz: INTERNAL_SAMPLE_RATE_HZ,
            audio_buffer_ms: 10,
            wasapi_exclusive_mode: false,
            opus_config: OpusConfig::default(),
            jitter_config: JitterBufferConfig::default(),
            denoiser: DenoiserEngineConfig::default(),
            soft_limiter: true,
            normalizer: NormalizerConfig::default(),
            input_gain_pct: 100,
            output_volume_pct: 100,
            ptt_mode: cfg!(target_os = "android"),
            ptt_release_delay_ms: 120,
            vad_open_db: -36.0,
            vad_close_db: -44.0,
            vad_hold_ms: 250,
            vad_release_ms: 80,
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
    pub vad_release_ms: u32,
    pub high_pass_filter_hz: u16,
    pub soft_limiter: bool,
    pub normalizer: NormalizerConfig,
    pub denoiser_attenuation_limit_db: f32,
    pub denoiser_wet_mix_pct: u8,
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
    SetSenderNormalization {
        sender_id: SessionId,
        enabled: bool,
    },
    SetSoftLimiter(bool),
    SetNormalizer(NormalizerConfig),
    PlayCue(CueRequest),
    Clear,
}

struct SharedAudioState {
    stop: AtomicBool,
    muted: AtomicBool,
    deafened: AtomicBool,
    ptt_mode: AtomicBool,
    ptt_pressed: AtomicBool,
    reset_ptt_hold: AtomicBool,
    ptt_release_delay_ms: AtomicU32,
    input_gain_pct: AtomicU16,
    output_volume_pct: AtomicU16,
    vad_open_db_x10: AtomicI32,
    vad_close_db_x10: AtomicI32,
    vad_hold_ms: AtomicU32,
    vad_release_ms: AtomicU32,
    hpf_hz: AtomicU16,
    vad_dirty: AtomicBool,
    denoiser_atten_x10: AtomicU32,
    denoiser_wet_mix_pct: AtomicU8,
    denoiser_dirty: AtomicBool,
    loopback_enabled: AtomicBool,
    /// When false, loopback still runs the full capture pipeline (meters) but does not play
    /// the mic back, so level checks/VAD calibration through speakers cannot feed back.
    loopback_playback: AtomicBool,
    local_speaking: AtomicBool,
    input_level_db_x10: AtomicI32,
    input_peak_db_x10: AtomicI32,
    pre_denoise_level_db_x10: AtomicI32,
    denoiser_inference_us: AtomicU32,
    denoiser_status: std::sync::Mutex<DenoiserStatus>,
    speaking_senders: std::sync::Mutex<Vec<SessionId>>,
    mixer_telemetry: std::sync::Mutex<MixerTelemetry>,
}

impl SharedAudioState {
    fn from_config(cfg: &AudioEngineConfig) -> Self {
        Self {
            stop: AtomicBool::new(false),
            muted: AtomicBool::new(cfg.initially_muted),
            deafened: AtomicBool::new(cfg.initially_deafened),
            ptt_mode: AtomicBool::new(cfg.ptt_mode),
            ptt_pressed: AtomicBool::new(false),
            reset_ptt_hold: AtomicBool::new(false),
            ptt_release_delay_ms: AtomicU32::new(cfg.ptt_release_delay_ms),
            input_gain_pct: AtomicU16::new(cfg.input_gain_pct.min(200)),
            output_volume_pct: AtomicU16::new(cfg.output_volume_pct.min(200)),
            vad_open_db_x10: AtomicI32::new((cfg.vad_open_db * 10.0).round() as i32),
            vad_close_db_x10: AtomicI32::new((cfg.vad_close_db * 10.0).round() as i32),
            vad_hold_ms: AtomicU32::new(cfg.vad_hold_ms),
            vad_release_ms: AtomicU32::new(cfg.vad_release_ms),
            hpf_hz: AtomicU16::new(cfg.high_pass_filter_hz),
            vad_dirty: AtomicBool::new(false),
            denoiser_atten_x10: AtomicU32::new(
                (cfg.denoiser.attenuation_limit_db.clamp(6.0, 100.0) * 10.0).round() as u32,
            ),
            denoiser_wet_mix_pct: AtomicU8::new(cfg.denoiser.wet_mix_pct.min(100)),
            denoiser_dirty: AtomicBool::new(false),
            loopback_enabled: AtomicBool::new(cfg.mic_test_playback.is_some()),
            loopback_playback: AtomicBool::new(cfg.mic_test_playback.unwrap_or(true)),
            local_speaking: AtomicBool::new(false),
            input_level_db_x10: AtomicI32::new(-1000),
            input_peak_db_x10: AtomicI32::new(-1000),
            pre_denoise_level_db_x10: AtomicI32::new(-1000),
            denoiser_inference_us: AtomicU32::new(0),
            denoiser_status: std::sync::Mutex::new(DenoiserStatus::Bypassed),
            speaking_senders: std::sync::Mutex::new(Vec::new()),
            mixer_telemetry: std::sync::Mutex::new(MixerTelemetry::default()),
        }
    }
}

/// Cloneable, non-blocking handle to trigger UI cues directly on a live `AudioEngine`'s
/// playback stream without holding any controller mutex.
#[derive(Clone)]
pub struct AudioCueHandle {
    playback_tx: SyncSender<PlaybackCommand>,
}

impl AudioCueHandle {
    /// Queue `cue` on the live playback thread. Returns `false` if the engine has stopped.
    #[must_use]
    pub fn play_cue(&self, cue: impl Into<CueRequest>) -> bool {
        !matches!(
            self.playback_tx
                .try_send(PlaybackCommand::PlayCue(cue.into())),
            Err(std::sync::mpsc::TrySendError::Disconnected(_))
        )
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
        Self::start_inner(config, Some(encoded_tx))
    }

    /// Start `AudioEngine` in local microphone loopback self-test mode (no network TX).
    pub fn start_loopback(mut config: AudioEngineConfig) -> Result<Self, AudioError> {
        config.mic_test_playback.get_or_insert(true);
        Self::start_inner(config, None)
    }

    fn start_inner(
        config: AudioEngineConfig,
        encoded_tx: Option<SyncSender<EncodedVoiceFrame>>,
    ) -> Result<Self, AudioError> {
        let shared = Arc::new(SharedAudioState::from_config(&config));
        let (cap_ready_tx, cap_ready_rx) = mpsc::sync_channel::<Result<(), AudioError>>(1);
        let (play_ready_tx, play_ready_rx) = mpsc::sync_channel::<Result<(), AudioError>>(1);
        let (playback_tx, playback_rx) = mpsc::sync_channel::<PlaybackCommand>(512);

        let cap_shared = Arc::clone(&shared);
        let cap_cfg = config.clone();
        let cap_loopback_tx = playback_tx.clone();
        let capture_thread = thread::Builder::new()
            .name("mumina-audio-capture".to_string())
            .spawn(move || {
                run_capture_thread(
                    cap_cfg,
                    cap_shared,
                    encoded_tx,
                    cap_loopback_tx,
                    cap_ready_tx,
                );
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

    /// Opt one sender in or out of automatic level normalization (bots are opted out).
    pub fn set_sender_normalization(&self, sender_id: SessionId, enabled: bool) {
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::SetSenderNormalization { sender_id, enabled });
        }
    }

    pub fn clear_mixer(&self) {
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::Clear);
        }
    }

    /// Mix a synthesized UI sound cue into the active playback stream.
    pub fn play_cue(&self, cue: impl Into<CueRequest>) {
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::PlayCue(cue.into()));
        }
    }

    /// Return a lightweight handle for non-blocking cue playback into this engine's output stream.
    #[must_use]
    pub fn cue_handle(&self) -> Option<AudioCueHandle> {
        self.playback_tx
            .clone()
            .map(|playback_tx| AudioCueHandle { playback_tx })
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

    /// A binding or transmission-mode change cancels any pending release delay.
    pub fn reset_ptt(&self) {
        self.set_ptt_pressed(false);
        self.shared.reset_ptt_hold.store(true, Ordering::Release);
    }

    pub fn set_loopback_enabled(&self, enabled: bool) {
        self.shared
            .loopback_enabled
            .store(enabled, Ordering::Release);
        if !enabled && let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::RemoveSender(0));
        }
    }

    /// Enable or disable playing the loopback signal back to the output device.
    pub fn set_loopback_playback(&self, playback: bool) {
        self.shared
            .loopback_playback
            .store(playback, Ordering::Release);
        if !playback && let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::RemoveSender(0));
        }
    }

    #[must_use]
    pub fn loopback_playback(&self) -> bool {
        self.shared.loopback_playback.load(Ordering::Relaxed)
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
            .vad_release_ms
            .store(params.vad_release_ms, Ordering::Relaxed);
        self.shared
            .hpf_hz
            .store(params.high_pass_filter_hz, Ordering::Relaxed);
        self.shared.vad_dirty.store(true, Ordering::Release);
        self.shared.denoiser_atten_x10.store(
            (params.denoiser_attenuation_limit_db.clamp(6.0, 100.0) * 10.0).round() as u32,
            Ordering::Relaxed,
        );
        self.shared
            .denoiser_wet_mix_pct
            .store(params.denoiser_wet_mix_pct.min(100), Ordering::Relaxed);
        self.shared.denoiser_dirty.store(true, Ordering::Release);
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::SetSoftLimiter(params.soft_limiter));
            let _ = tx.try_send(PlaybackCommand::SetNormalizer(params.normalizer));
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
    pub fn input_peak_db(&self) -> f32 {
        self.shared.input_peak_db_x10.load(Ordering::Relaxed) as f32 / 10.0
    }

    #[must_use]
    pub fn pre_denoise_level_db(&self) -> f32 {
        self.shared.pre_denoise_level_db_x10.load(Ordering::Relaxed) as f32 / 10.0
    }

    #[must_use]
    pub fn denoiser_inference_ms(&self) -> f32 {
        self.shared.denoiser_inference_us.load(Ordering::Relaxed) as f32 / 1000.0
    }

    #[must_use]
    pub fn denoiser_status(&self) -> DenoiserStatus {
        self.shared
            .denoiser_status
            .lock()
            .map(|g| g.clone())
            .unwrap_or(DenoiserStatus::Bypassed)
    }

    #[must_use]
    pub fn speaking_senders(&self) -> Vec<SessionId> {
        self.shared
            .speaking_senders
            .lock()
            .map(|g| g.clone())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn mixer_telemetry(&self) -> MixerTelemetry {
        self.shared
            .mixer_telemetry
            .lock()
            .map(|g| *g)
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
    // Android routes audio itself; see `list_audio_devices`. A device saved by an older
    // version would only cost the slow probe and could pick the wrong device.
    let requested_id = requested_id.filter(|_| !cfg!(target_os = "android"));
    if let Some(id) = requested_id
        && let Ok(mut devs) = host.input_devices()
        && let Some(found) = devs.find(|d| d.name().ok().as_deref() == Some(id))
    {
        return Ok(found);
    }
    host.default_input_device()
        .ok_or_else(|| AudioError::DeviceError("no audio input device available".to_string()))
}

pub(crate) fn select_output_device(requested_id: Option<&str>) -> Result<cpal::Device, AudioError> {
    let host = cpal::default_host();
    let requested_id = requested_id.filter(|_| !cfg!(target_os = "android"));
    if let Some(id) = requested_id
        && let Ok(mut devs) = host.output_devices()
        && let Some(found) = devs.find(|d| d.name().ok().as_deref() == Some(id))
    {
        return Ok(found);
    }
    host.default_output_device()
        .ok_or_else(|| AudioError::DeviceError("no audio output device available".to_string()))
}

/// Compute a safe ALSA `BufferSize::Fixed` frame count for `cpal` on Linux.
///
/// `cpal`'s ALSA backend divides `BufferSize::Fixed(v)` by 4 for `period_size` and uses `v` for
/// total `buffer_size`. Passing 10 ms (480 frames) directly therefore requests a 120-frame (2.5 ms)
/// period, which collapses PipeWire's audio quantum and causes periodic XRUN buzzing even on silent
/// streams. We treat `buffer_ms` as the target period, enforce a 512-frame PipeWire-friendly power-of-two
/// floor (~10.7 ms at 48 kHz), and pass `period * 4` so ALSA gets `period_size == period`.
#[cfg(any(target_os = "linux", test))]
fn compute_alsa_buffer_size(
    sample_rate_hz: u32,
    buffer_size_range: cpal::SupportedBufferSize,
    buffer_ms: u16,
) -> BufferSize {
    let raw_period = (sample_rate_hz.saturating_mul(u32::from(buffer_ms.clamp(5, 60)))) / 1000;
    let period = raw_period.max(512).next_power_of_two().min(4096);
    let total_buffer = period.saturating_mul(4);
    if let cpal::SupportedBufferSize::Range { min, max } = buffer_size_range
        && total_buffer >= min
        && total_buffer <= max
    {
        return BufferSize::Fixed(total_buffer);
    }
    BufferSize::Default
}

/// Compute a safe non-ALSA (WASAPI/CoreAudio) `BufferSize` with a 20 ms minimum floor so
/// Windows shared-mode WASAPI (10 ms engine period) does not glitch on single-period boundaries.
#[cfg_attr(target_os = "linux", allow(dead_code))]
fn compute_non_alsa_buffer_size(
    sample_rate_hz: u32,
    buffer_size_range: cpal::SupportedBufferSize,
    buffer_ms: u16,
) -> BufferSize {
    let safe_ms = u32::from(buffer_ms.clamp(20, 60));
    let desired = (sample_rate_hz.saturating_mul(safe_ms)) / 1000;
    if let cpal::SupportedBufferSize::Range { min, max } = buffer_size_range
        && desired >= min
        && desired <= max
        && desired > 0
    {
        return BufferSize::Fixed(desired);
    }
    BufferSize::Default
}

fn apply_buffer_hint(
    mut cfg: StreamConfig,
    buffer_size_range: cpal::SupportedBufferSize,
    buffer_ms: u16,
) -> StreamConfig {
    #[cfg(target_os = "linux")]
    {
        cfg.buffer_size = compute_alsa_buffer_size(cfg.sample_rate.0, buffer_size_range, buffer_ms);
    }
    #[cfg(not(target_os = "linux"))]
    {
        cfg.buffer_size =
            compute_non_alsa_buffer_size(cfg.sample_rate.0, buffer_size_range, buffer_ms);
    }
    cfg
}

fn pick_f32_config(
    ranges: impl Iterator<Item = cpal::SupportedStreamConfigRange>,
    preferred_rate_hz: u32,
    preferred_channels: u16,
    buffer_ms: u16,
) -> Option<(StreamConfig, SampleFormat)> {
    let target_rates = if preferred_rate_hz == INTERNAL_SAMPLE_RATE_HZ {
        [INTERNAL_SAMPLE_RATE_HZ, INTERNAL_SAMPLE_RATE_HZ]
    } else {
        [preferred_rate_hz, INTERNAL_SAMPLE_RATE_HZ]
    };

    let collected: Vec<_> = ranges.collect();
    for match_channels in [true, false] {
        for target_rate in target_rates {
            for r in &collected {
                if r.sample_format() == SampleFormat::F32
                    && r.min_sample_rate().0 <= target_rate
                    && r.max_sample_rate().0 >= target_rate
                    && (!match_channels || r.channels() == preferred_channels)
                {
                    let chosen = (*r).with_sample_rate(cpal::SampleRate(target_rate));
                    let buf_range = *chosen.buffer_size();
                    let cfg = apply_buffer_hint(chosen.into(), buf_range, buffer_ms);
                    return Some((cfg, SampleFormat::F32));
                }
            }
        }
    }
    None
}

fn pick_input_config(
    device: &cpal::Device,
    preferred_rate_hz: u32,
    buffer_ms: u16,
) -> Result<(StreamConfig, SampleFormat), AudioError> {
    let default_cfg = device
        .default_input_config()
        .map_err(|e| AudioError::DeviceError(format!("default input config: {e}")))?;

    if let Ok(ranges) = device.supported_input_configs()
        && let Some(picked) =
            pick_f32_config(ranges, preferred_rate_hz, default_cfg.channels(), buffer_ms)
    {
        return Ok(picked);
    }

    let fmt = default_cfg.sample_format();
    Ok((default_cfg.into(), fmt))
}

pub(crate) fn pick_output_config(
    device: &cpal::Device,
    preferred_rate_hz: u32,
    buffer_ms: u16,
) -> Result<(StreamConfig, SampleFormat), AudioError> {
    let default_cfg = device
        .default_output_config()
        .map_err(|e| AudioError::DeviceError(format!("default output config: {e}")))?;

    if let Ok(ranges) = device.supported_output_configs()
        && let Some(picked) =
            pick_f32_config(ranges, preferred_rate_hz, default_cfg.channels(), buffer_ms)
    {
        return Ok(picked);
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

#[inline]
fn write_stereo_frame<T: Copy>(frame: &mut [T], l: f32, r: f32, convert: &impl Fn(f32) -> T) {
    match frame.len() {
        0 => {}
        1 => frame[0] = convert(0.5 * (l + r)),
        _ => {
            frame[0] = convert(l);
            frame[1] = convert(r);
            for extra in &mut frame[2..] {
                *extra = convert(0.0);
            }
        }
    }
}

pub(crate) fn build_playback_stream(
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
                    let (l, r) = if cons.occupied_len() >= 2 {
                        (cons.try_pop().unwrap_or(0.0), cons.try_pop().unwrap_or(0.0))
                    } else {
                        (0.0, 0.0)
                    };
                    write_stereo_frame(frame, l, r, &|s| s);
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::I16 => device.build_output_stream(
            stream_cfg,
            move |data: &mut [i16], _| {
                for frame in data.chunks_exact_mut(channels) {
                    let (l, r) = if cons.occupied_len() >= 2 {
                        (cons.try_pop().unwrap_or(0.0), cons.try_pop().unwrap_or(0.0))
                    } else {
                        (0.0, 0.0)
                    };
                    write_stereo_frame(frame, l, r, &|s| (s.clamp(-1.0, 1.0) * 32_767.0) as i16);
                }
            },
            err_cb,
            None,
        ),
        SampleFormat::U16 => device.build_output_stream(
            stream_cfg,
            move |data: &mut [u16], _| {
                for frame in data.chunks_exact_mut(channels) {
                    let (l, r) = if cons.occupied_len() >= 2 {
                        (cons.try_pop().unwrap_or(0.0), cons.try_pop().unwrap_or(0.0))
                    } else {
                        (0.0, 0.0)
                    };
                    write_stereo_frame(frame, l, r, &|s| {
                        ((s.clamp(-1.0, 1.0) * 32_767.0) + 32_768.0).clamp(0.0, 65_535.0) as u16
                    });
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

fn build_denoiser(cfg: &DenoiserEngineConfig) -> (Box<dyn Denoiser>, DenoiserStatus) {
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

fn run_capture_thread(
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

            let muted =
                shared.muted.load(Ordering::Relaxed) || shared.deafened.load(Ordering::Relaxed);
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
            cues.trigger(cue);
        }
        PlaybackCommand::Clear => {
            mixer.clear();
        }
    }
}

/// Play a single short UI sound cue on a temporary output stream when no live `AudioEngine` is
/// running (for example when leaving voice or toggling mute in the lobby).
///
/// Safe to call on a background OS thread; silently no-ops if no audio output device is available.
pub fn play_cue_oneshot(
    output_device_id: Option<&str>,
    output_volume_pct: u16,
    cue: impl Into<CueRequest>,
) {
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
    let stereo_raw = load_cue_random_stereo(cue);
    let mut stereo_48k = Vec::with_capacity(stereo_raw.len());
    for &s in &stereo_raw {
        stereo_48k.push((s * gain).clamp(-1.0, 1.0));
    }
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
    thread::sleep(Duration::from_millis(duration_ms.clamp(120, 2500)));
}

fn run_playback_thread(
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn privacy_controls_are_in_place_before_capture_starts() {
        let cfg = AudioEngineConfig {
            initially_muted: true,
            initially_deafened: true,
            mic_test_playback: Some(false),
            ..Default::default()
        };
        let shared = SharedAudioState::from_config(&cfg);
        assert!(shared.muted.load(Ordering::Relaxed));
        assert!(shared.deafened.load(Ordering::Relaxed));
        assert!(shared.loopback_enabled.load(Ordering::Relaxed));
        assert!(!shared.loopback_playback.load(Ordering::Relaxed));
    }

    #[test]
    fn alsa_buffer_size_avoids_tiny_periods() {
        let range = cpal::SupportedBufferSize::Range {
            min: 64,
            max: 16_384,
        };

        // Default 10 ms -> 512-frame period (10.67 ms), 2048-frame total ALSA buffer (v / 4 = 512).
        assert_eq!(
            compute_alsa_buffer_size(48_000, range, 10),
            BufferSize::Fixed(2048)
        );
        // 5 ms still stays floored at 512-frame period so PipeWire never drops to 120 frames.
        assert_eq!(
            compute_alsa_buffer_size(48_000, range, 5),
            BufferSize::Fixed(2048)
        );
        // 20 ms -> 1024-frame period (21.33 ms), 4096-frame total ALSA buffer.
        assert_eq!(
            compute_alsa_buffer_size(48_000, range, 20),
            BufferSize::Fixed(4096)
        );
        // Out-of-range hardware cap falls back cleanly to Default.
        let tiny_range = cpal::SupportedBufferSize::Range { min: 64, max: 1024 };
        assert_eq!(
            compute_alsa_buffer_size(48_000, tiny_range, 10),
            BufferSize::Default
        );
    }

    #[test]
    fn non_alsa_buffer_size_enforces_20ms_floor() {
        let range = cpal::SupportedBufferSize::Range {
            min: 64,
            max: 16_384,
        };
        assert_eq!(
            compute_non_alsa_buffer_size(48_000, range, 10),
            BufferSize::Fixed(960)
        );
        assert_eq!(
            compute_non_alsa_buffer_size(48_000, range, 40),
            BufferSize::Fixed(1920)
        );
    }
}
