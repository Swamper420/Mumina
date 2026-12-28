//! Real-time safe `cpal` + lock-free `ringbuf` audio I/O engine.
//!
//! Real-time safety invariant:
//! - Inside `cpal` input/output callbacks: ZERO heap allocations, ZERO mutex locks,
//!   ZERO logging, ZERO I/O, ZERO codec/DSP calls.
//! - Dedicated OS threads (`mumina-audio-capture`, `mumina-audio-playback`) run
//!   resampling, echo cancellation, HPF, Denoiser, VAD/PTT, Opus encode/decode, jitter buffering,
//!   and mixing. They also reopen their device when it is lost (`recovery`).

mod capture;
mod config;
mod cpal_io;
mod playback;
mod playback_buffer;
mod recovery;

pub use config::{
    AudioCueHandle, AudioEngineConfig, DenoiserEngineConfig, DeviceState, LiveAudioParams,
};
pub(crate) use cpal_io::{
    PlaybackWatermarks, build_capture_stream, build_playback_stream, pick_input_config,
    pick_output_config,
};
pub use playback::play_cue_oneshot;
pub(crate) use recovery::{StreamHealth, is_fatal};

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, SyncSender};
use std::thread::{self, JoinHandle};

use mumina_protocol::SessionId;

use crate::jitter::JitterPacket;
use crate::mixer::MixerTelemetry;
use crate::pipeline::EncodedVoiceFrame;
use crate::{AudioError, DenoiserStatus};

use capture::run_capture_thread;
use config::{PlaybackCommand, SharedAudioState};
use playback::run_playback_thread;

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
        self.shared
            .echo_cancellation
            .store(params.echo_cancellation, Ordering::Relaxed);
        if let Some(tx) = &self.playback_tx {
            let _ = tx.try_send(PlaybackCommand::SetSoftLimiter(params.soft_limiter));
            let _ = tx.try_send(PlaybackCommand::SetNormalizer(params.normalizer));
        }
    }

    /// Whether the microphone and the speakers in use are the chosen ones.
    #[must_use]
    pub fn device_states(&self) -> (DeviceState, DeviceState) {
        (
            self.shared.input_state.get(),
            self.shared.output_state.get(),
        )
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
