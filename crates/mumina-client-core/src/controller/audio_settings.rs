//! Audio controls, settings persistence, model management, and identity export/import.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use mumina_audio::{
    AudioEngine, AudioEngineConfig, DenoiserEngineConfig, EncodedVoiceFrame, JitterBufferConfig,
    LiveAudioParams, OpusConfig, OpusFrameDuration, SoundCue,
};
use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::SessionId;
use tokio::sync::{RwLock, broadcast};
use tracing::warn;

use super::{
    ClientController, ClientSnapshot, ControllerEvent, ControllerState, ModelAutoInstallState,
    VoiceTelemetry, model_install,
};
use crate::ClientError;
use crate::hotkeys::create_hotkey_backend;
use crate::models::ModelInstallStatus;
use crate::session::ClientSession;
use crate::settings::{
    ClientSettings, DenoiserBackend, MAX_PEER_VOLUME_PCT, OpusFrameDurationMs, VoiceActivationMode,
};

impl ClientController {
    pub async fn set_mute(&self, muted: bool) -> Result<ClientSnapshot, ClientError> {
        let (session, deafened) = {
            let mut guard = self.state.write().await;
            let sess = guard.session.clone().ok_or(ClientError::NotConnected)?;
            let prev_muted = guard.self_muted;
            guard.self_muted = muted;
            if let Some(audio) = &guard.audio {
                audio.set_muted(muted);
            }
            if prev_muted != muted {
                guard.play_cue(if muted {
                    SoundCue::Mute
                } else {
                    SoundCue::Unmute
                });
            }
            (sess, guard.self_deafened)
        };

        session.set_voice_state(muted, deafened).await?;
        let snap = self.state.read().await.build_snapshot().await;
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap.clone())));
        Ok(snap)
    }

    pub async fn set_deafen(&self, deafened: bool) -> Result<ClientSnapshot, ClientError> {
        let (session, muted) = {
            let mut guard = self.state.write().await;
            let sess = guard.session.clone().ok_or(ClientError::NotConnected)?;
            let prev_deafened = guard.self_deafened;
            guard.self_deafened = deafened;
            self.video_hub.audio.set_deafened(deafened);
            if deafened {
                guard.self_muted = true;
            }
            if let Some(audio) = &guard.audio {
                audio.set_deafened(deafened);
                audio.set_muted(guard.self_muted);
            }
            if prev_deafened != deafened {
                guard.play_cue(if deafened {
                    SoundCue::Deafen
                } else {
                    SoundCue::Undeafen
                });
            }
            (sess, guard.self_muted)
        };

        session.set_voice_state(muted, deafened).await?;
        let snap = self.state.read().await.build_snapshot().await;
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap.clone())));
        Ok(snap)
    }

    pub async fn set_peer_volume(
        &self,
        session_id: SessionId,
        volume_pct: u16,
        local_muted: bool,
    ) -> Result<ClientSnapshot, ClientError> {
        let clamped_pct = volume_pct.min(MAX_PEER_VOLUME_PCT);
        let peer_fp = {
            let session = self.state.read().await.session.clone();
            if let Some(sess) = session {
                sess.peers()
                    .await
                    .into_iter()
                    .find(|p| p.session_id == session_id)
                    .map(|p| format_pubkey_fingerprint(&p.pubkey))
            } else {
                None
            }
        };
        let snapshot = {
            let mut guard = self.state.write().await;
            let mut pref = guard
                .peer_overrides
                .get(&session_id)
                .copied()
                .or_else(|| {
                    peer_fp
                        .as_deref()
                        .and_then(|fp| guard.engine.settings().peer_preferences.get(fp).copied())
                })
                .unwrap_or_default();
            let prev_muted = pref.muted;
            pref.volume_pct = clamped_pct;
            pref.muted = local_muted;
            if prev_muted != local_muted {
                guard.play_cue(if local_muted {
                    SoundCue::Mute
                } else {
                    SoundCue::Unmute
                });
            }
            if pref.is_default() {
                guard.peer_overrides.remove(&session_id);
            } else {
                guard.peer_overrides.insert(session_id, pref);
            }
            if let Some(audio) = &guard.audio {
                audio.set_sender_gain(session_id, f32::from(clamped_pct) / 100.0);
                audio.set_sender_muted(session_id, local_muted);
            }
            if let Some(fp) = peer_fp {
                let mut next = guard.engine.settings().clone();
                if pref.is_default() {
                    next.peer_preferences.remove(&fp);
                } else {
                    next.peer_preferences.insert(fp, pref);
                }
                if let Err(err) = guard.engine.update_settings(next) {
                    warn!(error = %err, "failed to persist peer audio preference");
                }
            }
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    /// Record focused-window key edges in delivery order, even while a settings
    /// write holds the controller lock. The session tick also reads this flag.
    pub fn set_manual_ptt_now(&self, pressed: bool) {
        self.manual_ptt.store(pressed, Ordering::Release);
        if let Ok(guard) = self.state.try_read()
            && let Some(audio) = &guard.audio
        {
            audio.set_ptt_pressed(pressed || guard.hotkey.is_pressed());
        }
    }

    pub async fn set_manual_ptt(&self, pressed: bool) {
        self.set_manual_ptt_now(pressed);
    }

    /// Update only the file transfer speed limits (in KiB/s, `0` = unlimited), persisting to
    /// `settings.toml` and applying immediately to any active upload or download.
    pub async fn set_transfer_speed_limits(
        &self,
        upload_kib_s: u32,
        download_kib_s: u32,
    ) -> Result<ClientSnapshot, ClientError> {
        self.edit_settings(|next| {
            next.upload_speed_limit_kib_s = upload_kib_s;
            next.download_speed_limit_kib_s = download_kib_s;
        })
        .await
    }

    pub async fn update_settings(
        &self,
        next: ClientSettings,
    ) -> Result<ClientSnapshot, ClientError> {
        self.edit_settings(move |settings| *settings = next).await
    }

    /// Edit the latest settings under the controller lock so concurrent, unrelated
    /// changes (e.g. bookmarks and volume) cannot overwrite each other.
    pub async fn edit_settings(
        &self,
        edit: impl FnOnce(&mut ClientSettings),
    ) -> Result<ClientSnapshot, ClientError> {
        let (snapshot, model_recheck) = {
            let mut guard = Arc::clone(&self.state).write_owned().await;
            let prev = guard.engine.settings().clone();
            let mut next = prev.clone();
            edit(&mut next);
            let rebind = prev.linux_hotkey_mode != next.linux_hotkey_mode
                || prev.ptt_hotkey != next.ptt_hotkey;
            if rebind && crate::normalize_keybind(&next.ptt_hotkey).is_none() {
                return Err(ClientError::InvalidInput(
                    "Unsupported push-to-talk key".into(),
                ));
            }
            let reset_ptt = rebind || prev.voice_mode != next.voice_mode;
            let (mut guard, saved) = tokio::task::spawn_blocking(move || {
                let saved = guard.engine.update_settings(next)?;
                if reset_ptt {
                    guard.manual_ptt.store(false, Ordering::Release);
                    if let Some(audio) = &guard.audio {
                        audio.reset_ptt();
                    }
                }
                if rebind {
                    // The retired input worker may still report a key edge
                    // while stopping. Never share its flag with a new binding.
                    guard.hotkey = create_hotkey_backend(
                        saved.linux_hotkey_mode,
                        &saved.ptt_hotkey,
                        Arc::new(AtomicBool::new(false)),
                    );
                }
                Ok::<_, ClientError>((guard, saved))
            })
            .await
            .map_err(std::io::Error::other)??;

            if prev.nickname != saved.nickname
                && let Some(session) = &guard.session
            {
                session.set_nickname(saved.nickname.clone()).await?;
            }
            guard
                .video_hub
                .set_prefer_hardware_decode(saved.video_hardware_decode);
            guard
                .video_hub
                .audio
                .set_output_device(saved.output_device_id.clone());
            if prev.output_device_id != saved.output_device_id
                || prev.audio_buffer_ms != saved.audio_buffer_ms
            {
                self.media_players
                    .change_output(saved.output_device_id.as_deref(), saved.audio_buffer_ms);
            }
            self.upload_limit_bps.store(
                u64::from(saved.upload_speed_limit_kib_s) * 1024,
                Ordering::Relaxed,
            );
            self.download_limit_bps.store(
                u64::from(saved.download_speed_limit_kib_s) * 1024,
                Ordering::Relaxed,
            );
            self.cue_router.sync_settings(&saved);

            let model_recheck = guard.model_auto_install_enabled
                && model_install::model_settings_changed(&prev, &saved);
            if model_recheck
                && matches!(
                    guard.model_auto_install,
                    ModelAutoInstallState::Failed { .. }
                )
            {
                guard.model_auto_install = ModelAutoInstallState::Idle;
            }

            let needs_audio_restart = prev.input_device_id != saved.input_device_id
                || prev.output_device_id != saved.output_device_id
                || prev.preferred_sample_rate_hz != saved.preferred_sample_rate_hz
                || prev.audio_buffer_ms != saved.audio_buffer_ms
                || prev.wasapi_exclusive_mode != saved.wasapi_exclusive_mode
                || prev.noise_suppression_enabled != saved.noise_suppression_enabled
                || prev.denoiser_backend != saved.denoiser_backend
                || prev.dpdfnet_model != saved.dpdfnet_model
                || prev.opus_frame_duration != saved.opus_frame_duration
                || prev.opus_bitrate_kbps != saved.opus_bitrate_kbps
                || prev.opus_vbr != saved.opus_vbr
                || prev.opus_inband_fec != saved.opus_inband_fec
                || prev.opus_expected_packet_loss_pct != saved.opus_expected_packet_loss_pct
                || prev.opus_dtx != saved.opus_dtx
                || prev.jitter_min_ms != saved.jitter_min_ms
                || prev.jitter_target_ms != saved.jitter_target_ms
                || prev.jitter_max_ms != saved.jitter_max_ms;

            if guard.current_channel_id.is_some()
                && let Some(session) = guard.session.clone()
            {
                if needs_audio_restart || guard.audio.is_none() {
                    Self::start_audio_locked(&mut guard, session);
                } else if let Some(audio) = &guard.audio {
                    audio.apply_live_params(live_params_from_settings(&saved));
                }
            } else if guard.loopback_active {
                if needs_audio_restart || guard.audio.is_none() {
                    guard.stop_audio();
                    self.start_loopback_locked(&mut guard);
                } else if let Some(audio) = &guard.audio {
                    audio.apply_live_params(live_params_from_settings(&saved));
                }
            }

            (guard.build_snapshot().await, model_recheck)
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        if model_recheck {
            self.spawn_model_auto_install();
        }
        Ok(snapshot)
    }

    pub async fn list_models(&self) -> Vec<ModelInstallStatus> {
        let manager = {
            let guard = self.state.read().await;
            guard.engine.model_manager()
        };
        let models = tokio::task::spawn_blocking(move || manager.list_models())
            .await
            .unwrap_or_default();
        let snap = {
            let mut guard = self.state.write().await;
            guard.models.clone_from(&models);
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
        models
    }

    pub async fn delete_model(&self, model_id: String) -> Result<ClientSnapshot, ClientError> {
        let manager = {
            let guard = self.state.read().await;
            guard.engine.model_manager()
        };
        let del_id = model_id.clone();
        let models =
            tokio::task::spawn_blocking(move || -> Result<Vec<ModelInstallStatus>, ClientError> {
                manager.delete_model(&del_id)?;
                Ok(manager.list_models())
            })
            .await
            .map_err(|e| ClientError::InvalidInput(format!("model task panicked: {e}")))??;

        let snapshot = {
            let mut guard = self.state.write().await;
            guard.models = models;
            if guard.engine.settings().dpdfnet_model == model_id {
                if guard.current_channel_id.is_some()
                    && let Some(session) = guard.session.clone()
                {
                    Self::start_audio_locked(&mut guard, session);
                } else if guard.loopback_active {
                    guard.stop_audio();
                    self.start_loopback_locked(&mut guard);
                }
            }
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    pub async fn set_loopback_test(&self, enabled: bool) -> Result<ClientSnapshot, ClientError> {
        self.set_mic_test(enabled, true).await
    }

    /// Start/stop the local mic self-test. With `playback == false` the capture pipeline and
    /// level meters run without playing the mic back (VAD calibration through speakers).
    /// Self-test audio is never transmitted to the channel.
    pub async fn set_mic_test(
        &self,
        enabled: bool,
        playback: bool,
    ) -> Result<ClientSnapshot, ClientError> {
        let mut start_err: Option<String> = None;
        let snapshot = {
            let mut guard = self.state.write().await;
            if enabled {
                guard.loopback_playback = playback;
                if guard.loopback_active
                    && let Some(audio) = &guard.audio
                {
                    audio.set_loopback_playback(playback);
                } else if guard.current_channel_id.is_some()
                    && let Some(session) = guard.session.clone()
                {
                    if guard.audio.is_some() {
                        guard.resume_loopback();
                    } else {
                        guard.loopback_active = true;
                        Self::start_audio_locked(&mut guard, session);
                    }
                } else {
                    guard.stop_audio();
                    self.start_loopback_locked(&mut guard);
                }
                if !guard.loopback_active {
                    start_err = guard.audio_error.clone();
                }
            } else if guard.current_channel_id.is_some() {
                if let Some(audio) = &guard.audio {
                    audio.set_loopback_enabled(false);
                }
                guard.loopback_active = false;
            } else {
                guard.stop_audio();
                guard.audio_error = None;
            }
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));

        if let Some(err) = start_err {
            return Err(ClientError::Audio(mumina_audio::AudioError::DeviceError(
                err,
            )));
        }
        Ok(snapshot)
    }

    pub(super) fn start_loopback_locked(&self, guard: &mut ControllerState) {
        Self::start_loopback_with(&self.state, &self.events_tx, guard);
    }

    pub(super) fn start_loopback_with(
        state: &Arc<RwLock<ControllerState>>,
        events_tx: &broadcast::Sender<ControllerEvent>,
        guard: &mut ControllerState,
    ) {
        let mut cfg = audio_config(guard);
        cfg.mic_test_playback = Some(guard.loopback_playback);
        match AudioEngine::start_loopback(cfg) {
            Ok(audio) => {
                guard.cue_router.set_audio_handle(audio.cue_handle());
                guard.audio = Some(audio);
                guard.audio_error = None;
                guard.loopback_active = true;

                let state_tick = Arc::clone(state);
                let tx_tick = events_tx.clone();
                let last_telemetry = Arc::clone(&guard.last_telemetry);
                guard.loopback_task = Some(tokio::spawn(async move {
                    let mut interval = tokio::time::interval(Duration::from_millis(60));
                    loop {
                        interval.tick().await;
                        let telemetry = {
                            let guard = state_tick.read().await;
                            if !guard.loopback_active || guard.session.is_some() {
                                break;
                            }
                            if let Some(audio) = &guard.audio {
                                let ls = audio.local_speaking();
                                VoiceTelemetry {
                                    local_speaking: ls,
                                    input_level_db: audio.input_level_db(),
                                    input_peak_db: audio.input_peak_db(),
                                    pre_denoise_level_db: audio.pre_denoise_level_db(),
                                    denoiser_inference_ms: audio.denoiser_inference_ms(),
                                    loopback_active: true,
                                    speaking_session_ids: Vec::new(),
                                    rtt_ms: None,
                                    jitter_ms: 0.0,
                                    packet_loss_pct: 0.0,
                                    tx_kbps: 0.0,
                                    rx_kbps: 0.0,
                                    active_talkers: u16::from(ls),
                                    plc_frames: 0,
                                    late_dropped: 0,
                                    ..VoiceTelemetry::default()
                                }
                            } else {
                                break;
                            }
                        };
                        if let Ok(mut lt) = last_telemetry.lock() {
                            *lt = telemetry.clone();
                        }
                        let _ = tx_tick.send(ControllerEvent::VoiceTelemetry(telemetry));
                    }
                }));
            }
            Err(err) => {
                warn!(error = %err, "failed to start loopback audio engine");
                guard.cue_router.set_audio_handle(None);
                guard.audio = None;
                guard.loopback_active = false;
                guard.audio_error = Some(err.to_string());
            }
        }
    }

    pub(super) fn start_audio_locked(guard: &mut ControllerState, session: Arc<ClientSession>) {
        let cfg = audio_config(guard);
        let testing = cfg.mic_test_playback.is_some();
        guard.stop_audio();
        let (encoded_tx, encoded_rx) = std::sync::mpsc::sync_channel::<EncodedVoiceFrame>(128);

        match AudioEngine::start(cfg, encoded_tx) {
            Ok(audio) => {
                guard.loopback_active = testing;
                for (&sid, ov) in &guard.peer_overrides {
                    audio.set_sender_gain(sid, f32::from(ov.volume_pct) / 100.0);
                    audio.set_sender_muted(sid, ov.muted);
                }
                for &sid in &guard.bot_sessions {
                    audio.set_sender_normalization(sid, false);
                }
                guard.cue_router.set_audio_handle(audio.cue_handle());
                guard.audio = Some(audio);
                guard.audio_error = None;

                let active_channel = guard.start_voice_route();
                let generation = session.restart_voice_stream();
                let tx_session = session;
                let _ = std::thread::Builder::new()
                    .name("mumina-voice-tx".to_string())
                    .spawn(move || {
                        while let Ok(frame) = encoded_rx.recv() {
                            let cid = active_channel.load(Ordering::Acquire);
                            if cid != 0 {
                                let _ = tx_session.send_voice_in_generation(cid, frame, generation);
                            }
                        }
                    });
            }
            Err(err) => {
                warn!(error = %err, "failed to start live audio engine");
                guard.cue_router.set_audio_handle(None);
                guard.audio = None;
                guard.audio_error = Some(err.to_string());
            }
        }
    }

    /// Export the local Ed25519 identity secret key (`mumina-id-v1:<hex>`) for machine migration.
    pub async fn export_identity_key(&self) -> String {
        self.state.read().await.engine.export_identity_key()
    }

    /// Replace the local Ed25519 identity keypair, disconnecting any active session first.
    pub async fn import_identity_key(&self, raw: String) -> Result<ClientSnapshot, ClientError> {
        let _conn_guard = self.connect_lock.lock().await;
        let _ = self.disconnect_locked(false).await;
        let snapshot = {
            let mut guard = self.state.write().await;
            guard.engine.import_identity_key(&raw)?;
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    /// Return the resolved client log directory path.
    pub async fn log_dir_path(&self) -> String {
        self.state
            .read()
            .await
            .engine
            .log_dir()
            .display()
            .to_string()
    }
}

pub(super) fn audio_config(guard: &ControllerState) -> AudioEngineConfig {
    let settings = guard.engine.settings();
    let model_manager = guard.engine.model_manager();
    let frame_duration = match settings.opus_frame_duration {
        OpusFrameDurationMs::Ms10 => OpusFrameDuration::Ms10,
        OpusFrameDurationMs::Ms20 => OpusFrameDuration::Ms20,
        OpusFrameDurationMs::Ms40 => OpusFrameDuration::Ms40,
    };
    let frame_ms = frame_duration.ms() as u16;
    let (model_path, expected_sha256) = model_manager.resolve_model(&settings.dpdfnet_model);
    let denoiser_enabled =
        settings.noise_suppression_enabled && settings.denoiser_backend == DenoiserBackend::DpdfNet;
    AudioEngineConfig {
        initially_muted: guard.self_muted,
        initially_deafened: guard.self_deafened,
        capture_holds: Arc::clone(&guard.cue_router.capture_holds),
        mic_test_playback: guard.loopback_active.then_some(guard.loopback_playback),
        input_device_id: settings.input_device_id.clone(),
        output_device_id: settings.output_device_id.clone(),
        preferred_sample_rate_hz: settings.preferred_sample_rate_hz,
        audio_buffer_ms: settings.audio_buffer_ms,
        wasapi_exclusive_mode: settings.wasapi_exclusive_mode,
        opus_config: OpusConfig {
            frame_duration,
            bitrate_kbps: settings.opus_bitrate_kbps,
            vbr: settings.opus_vbr,
            inband_fec: settings.opus_inband_fec,
            expected_packet_loss_pct: settings.opus_expected_packet_loss_pct,
            dtx: settings.opus_dtx,
        },
        jitter_config: JitterBufferConfig {
            min_delay_ms: settings.jitter_min_ms,
            target_delay_ms: settings.jitter_target_ms,
            max_delay_ms: settings.jitter_max_ms,
            frame_ms,
        },
        denoiser: DenoiserEngineConfig {
            enabled: denoiser_enabled,
            model_id: settings.dpdfnet_model.clone(),
            model_path: Some(model_path),
            expected_sha256,
            attenuation_limit_db: settings.dpdfnet_attenuation_limit_db,
            wet_mix_pct: settings.dpdfnet_wet_mix_pct,
        },
        soft_limiter: settings.soft_limiter_enabled,
        normalizer: settings.normalizer_config(),
        input_gain_pct: settings.input_volume_pct,
        output_volume_pct: settings.output_volume_pct,
        ptt_mode: settings.voice_mode == VoiceActivationMode::PushToTalk,
        ptt_release_delay_ms: settings.ptt_release_delay_ms,
        vad_open_db: settings.vad_open_threshold_db,
        vad_close_db: settings.vad_close_threshold_db,
        vad_hold_ms: settings.vad_hold_ms,
        vad_release_ms: settings.vad_release_ms,
        high_pass_filter_hz: settings.high_pass_filter_hz,
    }
}

pub(super) fn live_params_from_settings(settings: &ClientSettings) -> LiveAudioParams {
    LiveAudioParams {
        input_gain_pct: settings.input_volume_pct,
        output_volume_pct: settings.output_volume_pct,
        ptt_mode: settings.voice_mode == VoiceActivationMode::PushToTalk,
        ptt_release_delay_ms: settings.ptt_release_delay_ms,
        vad_open_db: settings.vad_open_threshold_db,
        vad_close_db: settings.vad_close_threshold_db,
        vad_hold_ms: settings.vad_hold_ms,
        vad_release_ms: settings.vad_release_ms,
        high_pass_filter_hz: settings.high_pass_filter_hz,
        soft_limiter: settings.soft_limiter_enabled,
        normalizer: settings.normalizer_config(),
        denoiser_attenuation_limit_db: settings.dpdfnet_attenuation_limit_db,
        denoiser_wet_mix_pct: settings.dpdfnet_wet_mix_pct,
    }
}
