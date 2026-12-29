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
mod mix_clock;
mod playback;
mod playback_buffer;
mod recovery;

pub use config::{
    AudioCueHandle, AudioEngineConfig, DenoiserEngineConfig, DeviceState, DeviceTurns,
    LiveAudioParams, VoicePacketSink,
};
pub(crate) use cpal_io::{
    PlaybackWatermarks, build_capture_stream, build_playback_stream, pick_input_config,
    pick_output_config,
};
pub(crate) use mix_clock::MixClock;
pub use playback::play_cue_oneshot;
pub(crate) use recovery::{StreamHealth, is_fatal};

use std::sync::atomic::Ordering;
use std::sync::mpsc::{self, SyncSender};
use std::sync::{Arc, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::Instant;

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
    /// Start capture and playback independently. Device opens and model loading
    /// happen on the workers. Inspect device_states and startup_error for failures.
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
        let (playback_tx, playback_rx) = mpsc::sync_channel::<PlaybackCommand>(512);

        let cap_shared = Arc::clone(&shared);
        let cap_cfg = config.clone();
        let cap_loopback_tx = playback_tx.clone();
        let capture_thread = thread::Builder::new()
            .name("mumina-audio-capture".to_string())
            .spawn(move || {
                run_capture_thread(cap_cfg, cap_shared, encoded_tx, cap_loopback_tx);
            })
            .map_err(|e| AudioError::DeviceError(format!("spawn capture thread: {e}")))?;

        let play_shared = Arc::clone(&shared);
        let play_cfg = config;
        let playback_thread = thread::Builder::new()
            .name("mumina-audio-playback".to_string())
            .spawn(move || {
                run_playback_thread(play_cfg, play_shared, playback_rx);
            })
            .map_err(|e| {
                shared.stop.store(true, Ordering::Release);
                AudioError::DeviceError(format!("spawn playback thread: {e}"))
            })?;

        Ok(Self {
            shared,
            playback_tx: Some(playback_tx),
            capture_thread: Some(capture_thread),
            playback_thread: Some(playback_thread),
        })
    }

    pub fn push_remote_packet(&self, sender_id: SessionId, packet: JitterPacket) {
        self.push_remote_packet_at(sender_id, packet, Instant::now());
    }

    pub fn push_remote_packet_at(
        &self,
        sender_id: SessionId,
        packet: JitterPacket,
        arrived_at: Instant,
    ) {
        if let Some(tx) = &self.playback_tx
            && tx
                .try_send(PlaybackCommand::PushPacket {
                    sender_id,
                    packet,
                    arrived_at,
                })
                .is_err()
        {
            self.shared.queue_drops.fetch_add(1, Ordering::Relaxed);
        }
    }

    /// Return a lock-free handle that can push incoming voice packets directly into this engine's
    /// playback thread without locking any controller state.
    #[must_use]
    pub fn voice_packet_sink(&self) -> Option<VoicePacketSink> {
        self.playback_tx.clone().map(|playback_tx| VoicePacketSink {
            playback_tx,
            queue_drops: Arc::clone(&self.shared.queue_drops),
        })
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

    /// Follow the user into another channel with the devices and the denoiser still open. Voice
    /// goes to `encoded_tx` from now on, and nothing recorded or received before is sent there or
    /// played. Returns false if the engine isn't up, so that the caller has to start a new one.
    #[must_use]
    pub fn switch_channel(&self, encoded_tx: SyncSender<EncodedVoiceFrame>) -> bool {
        let is_up = |thread: &Option<JoinHandle<()>>| {
            thread.as_ref().is_some_and(|thread| !thread.is_finished())
        };
        if self.startup_error().is_some()
            || !is_up(&self.capture_thread)
            || !is_up(&self.playback_thread)
        {
            return false;
        }
        // Packets of the old channel are ahead of this in the queue.
        if self
            .playback_tx
            .as_ref()
            .is_none_or(|tx| tx.try_send(PlaybackCommand::Clear).is_err())
        {
            return false;
        }
        *self
            .shared
            .new_uplink
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(encoded_tx);
        true
    }

    /// Return a lightweight handle for non-blocking cue playback into this engine's output stream.
    #[must_use]
    pub fn cue_handle(&self) -> Option<AudioCueHandle> {
        self.playback_tx
            .clone()
            .map(|playback_tx| AudioCueHandle { playback_tx })
    }

    pub fn set_muted(&self, muted: bool) {
        self.shared.set_muted(muted);
    }

    pub fn set_deafened(&self, deafened: bool) {
        self.shared.deafened.store(deafened, Ordering::Relaxed);
    }

    /// Dynamically adjust the live Opus voice bitrate (e.g. stepping down to 64 kbps when
    /// 2x RED is active so every redundant datagram stays well under MTU).
    pub fn set_effective_bitrate_kbps(&self, bitrate_kbps: u16) {
        let clamped = bitrate_kbps.clamp(16, 128);
        if self
            .shared
            .effective_bitrate_kbps
            .swap(clamped, Ordering::Relaxed)
            != clamped
        {
            self.shared.bitrate_dirty.store(true, Ordering::Release);
        }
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

    pub fn startup_changed(&self) -> bool {
        self.shared.startup_changed.swap(false, Ordering::AcqRel)
    }

    pub fn startup_error(&self) -> Option<&str> {
        self.shared.startup_error.get().map(String::as_str)
    }

    pub fn listen_only(&self) -> bool {
        self.shared.listen_only.load(Ordering::Acquire)
    }

    pub fn queue_drops(&self) -> u32 {
        self.shared.queue_drops.load(Ordering::Relaxed)
    }
    pub fn capture_overruns(&self) -> u32 {
        self.shared.capture_overruns.load(Ordering::Relaxed)
    }
    pub fn playback_underruns(&self) -> u32 {
        self.shared.underruns.load(Ordering::Relaxed)
    }
    pub fn playback_depth_ms(&self) -> u32 {
        self.shared.playback_depth_ms.load(Ordering::Relaxed)
    }

    /// Immediately silence retired workers. Their owner can join them off the controller thread.
    pub fn request_stop(&self) {
        self.shared.stop.store(true, Ordering::Release);
    }

    pub fn stop(&mut self) {
        self.request_stop();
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
