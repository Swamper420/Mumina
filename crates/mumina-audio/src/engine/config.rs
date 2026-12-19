//! Configuration types, lock-free shared state, and command handles for `AudioEngine`.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU16, AtomicU32};
use std::sync::mpsc::SyncSender;

use mumina_protocol::SessionId;

use crate::cues::CueRequest;
use crate::jitter::{JitterBufferConfig, JitterPacket};
use crate::normalizer::NormalizerConfig;
use crate::opus_codec::OpusConfig;
use crate::{DenoiserStatus, INTERNAL_SAMPLE_RATE_HZ, MixerTelemetry};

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

pub(super) enum PlaybackCommand {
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
    /// Mono 48 kHz PCM clip (e.g. a cluck) mixed like a cue.
    PlayPcm(Arc<[f32]>),
    Clear,
}

pub(super) struct SharedAudioState {
    pub(super) stop: AtomicBool,
    pub(super) muted: AtomicBool,
    pub(super) deafened: AtomicBool,
    pub(super) ptt_mode: AtomicBool,
    pub(super) ptt_pressed: AtomicBool,
    pub(super) reset_ptt_hold: AtomicBool,
    pub(super) ptt_release_delay_ms: AtomicU32,
    pub(super) input_gain_pct: AtomicU16,
    pub(super) output_volume_pct: AtomicU16,
    pub(super) vad_open_db_x10: AtomicI32,
    pub(super) vad_close_db_x10: AtomicI32,
    pub(super) vad_hold_ms: AtomicU32,
    pub(super) vad_release_ms: AtomicU32,
    pub(super) hpf_hz: AtomicU16,
    pub(super) vad_dirty: AtomicBool,
    pub(super) denoiser_atten_x10: AtomicU32,
    pub(super) denoiser_wet_mix_pct: AtomicU8,
    pub(super) denoiser_dirty: AtomicBool,
    pub(super) loopback_enabled: AtomicBool,
    /// When false, loopback still runs the full capture pipeline (meters) but does not play
    /// the mic back, so level checks/VAD calibration through speakers cannot feed back.
    pub(super) loopback_playback: AtomicBool,
    pub(super) local_speaking: AtomicBool,
    pub(super) input_level_db_x10: AtomicI32,
    pub(super) input_peak_db_x10: AtomicI32,
    pub(super) pre_denoise_level_db_x10: AtomicI32,
    pub(super) denoiser_inference_us: AtomicU32,
    pub(super) denoiser_status: std::sync::Mutex<DenoiserStatus>,
    pub(super) speaking_senders: std::sync::Mutex<Vec<SessionId>>,
    pub(super) mixer_telemetry: std::sync::Mutex<MixerTelemetry>,
}

impl SharedAudioState {
    pub(super) fn from_config(cfg: &AudioEngineConfig) -> Self {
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
    pub(super) playback_tx: SyncSender<PlaybackCommand>,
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

    /// Queue a mono 48 kHz PCM clip on the live playback thread. Returns `false` if the engine
    /// has stopped.
    #[must_use]
    pub fn play_pcm(&self, pcm: Arc<[f32]>) -> bool {
        !matches!(
            self.playback_tx.try_send(PlaybackCommand::PlayPcm(pcm)),
            Err(std::sync::mpsc::TrySendError::Disconnected(_))
        )
    }
}
