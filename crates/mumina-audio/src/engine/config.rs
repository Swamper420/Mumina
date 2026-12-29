//! Configuration types, lock-free shared state, and command handles for `AudioEngine`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU8, AtomicU16, AtomicU32, Ordering};
use std::sync::mpsc::SyncSender;
use std::sync::{Arc, PoisonError};
use std::time::Instant;

use mumina_protocol::SessionId;

use crate::cues::CueSound;
use crate::devices::{DeviceChoice, DeviceMatch};
use crate::jitter::{JitterBufferConfig, JitterPacket};
use crate::normalizer::NormalizerConfig;
use crate::opus_codec::OpusConfig;
use crate::pipeline::EncodedVoiceFrame;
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

/// Held by the workers of the running engine. A replacement waits here until the engine before it
/// has closed its devices, because some devices can only be opened once.
#[derive(Debug, Default)]
pub struct DeviceTurns {
    pub(super) input: std::sync::Mutex<()>,
    pub(super) output: std::sync::Mutex<()>,
}

/// Configuration used to start `AudioEngine` capture & playback threads.
#[derive(Debug, Clone)]
pub struct AudioEngineConfig {
    // Capture starts before the playback device finishes opening. Apply
    // privacy controls before either worker can process its first frame.
    pub initially_muted: bool,
    pub initially_deafened: bool,
    /// While above zero, nothing the microphone hears is sent or tested: the user is recording
    /// a sound for themselves. Shared so it outlives a restart of the engine.
    pub capture_holds: Arc<AtomicU32>,
    /// Shared by the engines that replace each other.
    pub device_turns: Arc<DeviceTurns>,
    /// None for normal capture, Some(false) for silent monitoring,
    /// Some(true) for audible loopback. Neither test sends voice.
    pub mic_test_playback: Option<bool>,
    pub input_device: Option<DeviceChoice>,
    pub output_device: Option<DeviceChoice>,
    pub preferred_sample_rate_hz: u32,
    pub audio_buffer_ms: u16,
    pub wasapi_exclusive_mode: bool,
    pub opus_config: OpusConfig,
    pub jitter_config: JitterBufferConfig,
    pub denoiser: DenoiserEngineConfig,
    /// Take out of the microphone what this process plays. Delays the voice by about 9 ms.
    pub echo_cancellation: bool,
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
            capture_holds: Arc::default(),
            device_turns: Arc::default(),
            mic_test_playback: None,
            input_device: None,
            output_device: None,
            preferred_sample_rate_hz: INTERNAL_SAMPLE_RATE_HZ,
            audio_buffer_ms: 10,
            wasapi_exclusive_mode: false,
            opus_config: OpusConfig::default(),
            jitter_config: JitterBufferConfig::default(),
            denoiser: DenoiserEngineConfig::default(),
            echo_cancellation: false,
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
    pub echo_cancellation: bool,
}

pub(super) enum PlaybackCommand {
    PushPacket {
        sender_id: SessionId,
        packet: JitterPacket,
        arrived_at: Instant,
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
    PlayCue(CueSound),
    Clear,
}

pub(super) struct SharedAudioState {
    /// Where the capture thread sends voice from now on, after a change of channel.
    pub(super) new_uplink: std::sync::Mutex<Option<SyncSender<EncodedVoiceFrame>>>,
    pub(super) stop: AtomicBool,
    pub(super) startup_error: std::sync::OnceLock<String>,
    pub(super) startup_changed: AtomicBool,
    pub(super) listen_only: AtomicBool,
    pub(super) queue_drops: Arc<AtomicU32>,
    pub(super) capture_overruns: AtomicU32,
    pub(super) underruns: AtomicU32,
    pub(super) playback_depth_ms: AtomicU32,
    pub(super) muted: AtomicBool,
    pub(super) deafened: AtomicBool,
    pub(super) capture_holds: Arc<AtomicU32>,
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
    pub(super) effective_bitrate_kbps: AtomicU16,
    pub(super) bitrate_dirty: AtomicBool,
    pub(super) echo_cancellation: AtomicBool,
    pub(super) input_state: DeviceStateCell,
    pub(super) output_state: DeviceStateCell,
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
            new_uplink: std::sync::Mutex::new(None),
            stop: AtomicBool::new(false),
            startup_error: Default::default(),
            startup_changed: AtomicBool::new(false),
            listen_only: AtomicBool::new(false),
            queue_drops: Arc::new(AtomicU32::new(0)),
            capture_overruns: AtomicU32::new(0),
            underruns: AtomicU32::new(0),
            playback_depth_ms: AtomicU32::new(0),
            muted: AtomicBool::new(cfg.initially_muted),
            deafened: AtomicBool::new(cfg.initially_deafened),
            capture_holds: Arc::clone(&cfg.capture_holds),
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
            effective_bitrate_kbps: AtomicU16::new(cfg.opus_config.bitrate_kbps.clamp(16, 128)),
            bitrate_dirty: AtomicBool::new(false),
            echo_cancellation: AtomicBool::new(cfg.echo_cancellation),
            input_state: DeviceStateCell::default(),
            output_state: DeviceStateCell::default(),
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

    /// Unmuting is the consent that a microphone missing at the start waits for.
    pub(super) fn set_muted(&self, muted: bool) {
        self.muted.store(muted, Ordering::Relaxed);
        if !muted {
            self.listen_only.store(false, Ordering::Release);
        }
    }

    pub(super) fn take_new_uplink(&self) -> Option<SyncSender<EncodedVoiceFrame>> {
        self.new_uplink
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take()
    }

    /// Wait until the engine before this one has closed its device. `None` if this one was
    /// replaced in the meantime.
    pub(super) fn wait_turn<'a>(
        &self,
        turn: &'a std::sync::Mutex<()>,
    ) -> Option<std::sync::MutexGuard<'a, ()>> {
        let turn = turn.lock().unwrap_or_else(PoisonError::into_inner);
        (!self.stop.load(Ordering::Acquire)).then_some(turn)
    }

    /// Muted, deafened, or recording a sound for themselves.
    pub(super) fn is_input_blocked(&self) -> bool {
        self.muted.load(Ordering::Relaxed)
            || self.listen_only.load(Ordering::Acquire)
            || self.deafened.load(Ordering::Relaxed)
            || self.capture_holds.load(Ordering::Acquire) > 0
    }

    pub(super) fn clear_input_levels(&self) {
        self.local_speaking.store(false, Ordering::Relaxed);
        self.input_level_db_x10.store(-1000, Ordering::Relaxed);
        self.input_peak_db_x10.store(-1000, Ordering::Relaxed);
        self.pre_denoise_level_db_x10
            .store(-1000, Ordering::Relaxed);
        self.denoiser_inference_us.store(0, Ordering::Relaxed);
    }
}

/// Which device one direction of the engine runs on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum DeviceState {
    /// The chosen one.
    #[default]
    Chosen,
    /// The system default, because the chosen one is missing.
    Fallback,
    /// None. The engine keeps trying to open one.
    Missing,
}

impl DeviceState {
    pub(super) fn of(fit: DeviceMatch) -> Self {
        if fit == DeviceMatch::Fallback {
            Self::Fallback
        } else {
            Self::Chosen
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct DeviceStateCell(AtomicU8);

impl DeviceStateCell {
    pub(super) fn set(&self, state: DeviceState) {
        self.0.store(state as u8, Ordering::Release);
    }

    pub(super) fn get(&self) -> DeviceState {
        match self.0.load(Ordering::Acquire) {
            0 => DeviceState::Chosen,
            1 => DeviceState::Fallback,
            _ => DeviceState::Missing,
        }
    }
}

/// Cloneable, lock-free handle to deliver remote voice packets directly to `AudioEngine`'s
/// playback thread without holding any controller lock.
#[derive(Clone)]
pub struct VoicePacketSink {
    pub(super) playback_tx: SyncSender<PlaybackCommand>,
    pub(super) queue_drops: Arc<AtomicU32>,
}

impl VoicePacketSink {
    /// Push a received voice datagram tagged with its socket-arrival `Instant`.
    pub fn push_remote_packet_at(
        &self,
        sender_id: SessionId,
        packet: JitterPacket,
        arrived_at: Instant,
    ) {
        if self
            .playback_tx
            .try_send(PlaybackCommand::PushPacket {
                sender_id,
                packet,
                arrived_at,
            })
            .is_err()
        {
            self.queue_drops.fetch_add(1, Ordering::Relaxed);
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
    pub fn play_cue(&self, cue: CueSound) -> bool {
        !matches!(
            self.playback_tx.try_send(PlaybackCommand::PlayCue(cue)),
            Err(std::sync::mpsc::TrySendError::Disconnected(_))
        )
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::*;

    #[test]
    fn a_replaced_engine_never_opens_a_device_after_the_one_before_it() {
        let turns = Arc::new(DeviceTurns::default());
        let running = turns.input.lock().unwrap();
        let (tx, rx) = mpsc::channel();
        let wait = |name: &'static str| {
            let shared = Arc::new(SharedAudioState::from_config(&AudioEngineConfig::default()));
            let (turns, tx, worker) = (Arc::clone(&turns), tx.clone(), Arc::clone(&shared));
            let thread = thread::spawn(move || {
                let turn = worker.wait_turn(&turns.input);
                tx.send((name, turn.is_some())).unwrap();
            });
            (shared, thread)
        };
        let (replaced, first) = wait("replaced");
        let (_current, second) = wait("current");
        assert!(
            rx.recv_timeout(Duration::from_millis(50)).is_err(),
            "the device is still in use"
        );
        replaced.stop.store(true, Ordering::Release);
        drop(running);

        let mut opened: Vec<_> = (0..2)
            .map(|_| rx.recv_timeout(Duration::from_secs(5)).unwrap())
            .collect();
        opened.sort_unstable();
        assert_eq!(opened, [("current", true), ("replaced", false)]);
        first.join().unwrap();
        second.join().unwrap();
    }
}
