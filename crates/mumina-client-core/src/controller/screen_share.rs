//! Screen-sharing lifecycle: local share pipeline orchestration, multi-presenter watching, and
//! the video pull API used by the desktop UI.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::Duration;

use mumina_audio::ShareAudioCapture;
use mumina_protocol::{ScreenShareInfo, SessionId};
use mumina_video::hw::{encoder_candidates, open_best_encoder};
use mumina_video::{
    CaptureConfig, CodecRuntimeStatus, EncoderInfo, EncoderPreference, H264EncoderConfig,
    ScreenCapturer, ScreenEncoder, ScreenEncoderConfig, ScreenSource, codec_runtime_status,
    compute_scaled_dimensions, list_screen_sources, open_screen_capturer,
};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use tracing::{info, warn};

use super::share_audio::ShareAudioRequest;
use super::{ClientController, ClientSnapshot, ControllerEvent, ControllerState};
use crate::settings::ClientSettings;
use crate::share::{LocalShareStatus, Quality};
use crate::video::sender::{SharePipelineParams, spawn_share_pipeline};
use crate::video::{SharePipeline, VideoPull, VideoPullMode, VideoSinkHub};
use crate::{ClientError, ClientSession};

/// Result of probing every H.264 encoder on this machine (Settings -> Screen Share).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoCodecStatus {
    pub runtime: CodecRuntimeStatus,
    pub encoders: Vec<EncoderProbe>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EncoderProbe {
    pub name: String,
    pub hardware: bool,
    pub available: bool,
    pub error: Option<String>,
}

pub(super) struct ActiveLocalShare {
    pub info: ScreenShareInfo,
    selected: Option<Quality>,
    pipeline: SharePipeline,
    monitor_task: Option<JoinHandle<()>>,
}

impl ActiveLocalShare {
    pub fn request_keyframe(&self) {
        self.pipeline
            .control
            .force_keyframe
            .store(true, Ordering::Release);
    }

    pub fn set_local_preview(&self, enabled: bool) {
        self.pipeline
            .control
            .preview
            .store(enabled, Ordering::Release);
        if enabled {
            self.request_keyframe();
        }
    }

    pub fn on_uplink_report(&self, queue_delay_ms: u32) {
        self.pipeline.control.on_uplink_report(queue_delay_ms);
    }

    pub fn last_encode_ms(&self) -> f32 {
        self.pipeline
            .control
            .last_encode_ms_x100
            .load(Ordering::Relaxed) as f32
            / 100.0
    }

    pub fn frames_sent(&self) -> u64 {
        self.pipeline.control.frames_sent.load(Ordering::Relaxed)
    }

    pub fn frames_dropped(&self) -> u64 {
        self.pipeline.control.frames_dropped.load(Ordering::Relaxed)
    }

    pub fn target_kbps(&self) -> u32 {
        self.pipeline.control.target_kbps.load(Ordering::Relaxed)
    }

    pub fn status(&self) -> LocalShareStatus {
        LocalShareStatus {
            selected: self.selected,
            width: self.info.width,
            height: self.info.height,
            fps: self.info.fps,
            video_kbps: self.target_kbps(),
            reduced: None,
        }
    }

    pub fn encoder_info(&self) -> Option<EncoderInfo> {
        self.pipeline.control.encoder_info()
    }

    pub fn shutdown(mut self) {
        if let Some(task) = self.monitor_task.take() {
            task.abort();
        }
        // Signals capture/encode threads to stop; they exit within one capture timeout and
        // drop their OS capture handles without blocking the async executor.
        self.pipeline.shutdown();
    }
}

fn encoder_config(settings: &ClientSettings, quality: Quality) -> ScreenEncoderConfig {
    let (max_width, max_height) = quality.resolution.size();
    let kbps = quality.video_bps().unwrap_or_default() / 1_000;
    ScreenEncoderConfig {
        encoder_preference: settings.screen_share_encoder,
        forced_encoder: Some(settings.screen_share_forced_encoder.clone())
            .filter(|s| !s.trim().is_empty()),
        max_width,
        max_height,
        fps: quality.fps,
        bitrate_kbps: u32::try_from(kbps).unwrap_or(u32::MAX),
        keyframe_interval_secs: 2,
        low_latency: true,
    }
}

/// Number of the next share of this process. Frames carry it, so leftovers of the share before
/// are recognised.
fn next_generation() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Ask the server to announce a share, or the change to one, and keep track of the answer due.
async fn request_share(
    state: &RwLock<ControllerState>,
    session: &ClientSession,
    share: &ScreenShareInfo,
) -> Result<(), ClientError> {
    // Counted first, because the answer may be handled before the request returns.
    state.write().await.screen.unannounced_shares += 1;
    let sent = session.start_screen_share(share).await;
    if sent.is_err() {
        let waiting = &mut state.write().await.screen.unannounced_shares;
        *waiting = waiting.saturating_sub(1);
    }
    sent
}

impl ClientController {
    /// Enumerate capturable screens / desktop portal sources on the host OS.
    pub async fn list_screen_sources(&self) -> Vec<ScreenSource> {
        tokio::task::spawn_blocking(list_screen_sources)
            .await
            .unwrap_or_default()
    }

    /// The receive-side sink hub (pulled by the desktop UI's video renderer).
    #[must_use]
    pub fn video_hub(&self) -> Arc<VideoSinkHub> {
        Arc::clone(&self.video_hub)
    }

    /// Wait for the next frames/picture of `presenter`.
    pub async fn pull_video(
        &self,
        presenter: SessionId,
        mode: VideoPullMode,
        after_counter: u64,
        timeout: Duration,
    ) -> VideoPull {
        self.video_hub
            .pull(presenter, mode, after_counter, timeout)
            .await
    }

    /// Ask a presenter for a fresh keyframe (e.g. after a UI-side decoder error).
    pub fn request_video_keyframe(&self, presenter: SessionId) {
        self.video_hub.request_keyframe(presenter);
    }

    /// FFmpeg runtime state plus a live probe of every candidate H.264 encoder.
    pub async fn video_codec_status(&self) -> VideoCodecStatus {
        tokio::task::spawn_blocking(|| {
            let runtime = codec_runtime_status();
            let mut encoders = Vec::new();
            if runtime.loaded {
                let probe_cfg = H264EncoderConfig {
                    width: 640,
                    height: 360,
                    fps: 30,
                    bitrate_kbps: 2_000,
                    max_bitrate_kbps: 2_000,
                    keyframe_interval: 300,
                    low_latency: true,
                };
                for name in encoder_candidates(EncoderPreference::Auto, None) {
                    let result = open_best_encoder(std::slice::from_ref(&name), &probe_cfg);
                    encoders.push(EncoderProbe {
                        hardware: mumina_video::hw::is_hardware_encoder(&name),
                        available: result.is_ok(),
                        error: result.err().map(|(e, _)| e.to_string()),
                        name,
                    });
                }
            }
            VideoCodecStatus { runtime, encoders }
        })
        .await
        .unwrap_or_else(|e| VideoCodecStatus {
            runtime: CodecRuntimeStatus {
                compiled: false,
                loaded: false,
                ffmpeg_version: None,
                error: Some(format!("codec probe panicked: {e}")),
            },
            encoders: Vec::new(),
        })
    }

    /// Start sharing the requested OS screen source (or default/primary monitor when `None`),
    /// with sound when `audio.enabled` (the share still starts if sound is unavailable).
    pub async fn start_screen_share(
        &self,
        source_id: Option<String>,
        audio: ShareAudioRequest,
    ) -> Result<ClientSnapshot, ClientError> {
        let settings = self.settings().await;
        let quality = settings.screen_share_quality();
        let (max_width, max_height) = quality.resolution.size();
        let cap_cfg = CaptureConfig {
            max_width,
            max_height,
            fps: quality.fps,
            allow_gpu: true,
        };
        let requested_id = source_id.clone();
        // Opening a capturer may show an interactive Wayland portal picker, so always run on a blocking thread.
        let capturer = tokio::task::spawn_blocking(move || {
            open_screen_capturer(requested_id.as_deref(), &cap_cfg)
        })
        .await
        .map_err(|e| ClientError::InvalidInput(format!("screen capture init panicked: {e}")))?
        .map_err(|e| ClientError::Video(e.into()))?;

        // Cameras use the existing voice channel. Never start loopback or change screen defaults.
        if capturer.source_info().kind == mumina_video::ScreenSourceKind::Camera {
            return self.start_share(capturer, None, None, None).await;
        }
        self.remember_share_audio_choice(&audio).await;
        let (sound, sound_notice) = self.open_share_audio_for(&audio).await;
        self.start_share(capturer, sound, None, sound_notice).await
    }

    /// Start screen sharing using an explicit `ScreenCapturer` (used by desktop capture and headless tests).
    pub async fn start_screen_share_with_capturer(
        &self,
        capturer: Box<dyn ScreenCapturer>,
        override_source_name: Option<String>,
    ) -> Result<ClientSnapshot, ClientError> {
        self.start_share(capturer, None, override_source_name, None)
            .await
    }

    /// Like [`Self::start_screen_share_with_capturer`], also sending `audio` (headless tests,
    /// bots).
    pub async fn start_screen_share_with_audio(
        &self,
        capturer: Box<dyn ScreenCapturer>,
        audio: Box<dyn ShareAudioCapture>,
        override_source_name: Option<String>,
    ) -> Result<ClientSnapshot, ClientError> {
        self.start_share(capturer, Some(audio), override_source_name, None)
            .await
    }

    async fn start_share(
        &self,
        capturer: Box<dyn ScreenCapturer>,
        audio: Option<Box<dyn ShareAudioCapture>>,
        override_source_name: Option<String>,
        audio_notice: Option<String>,
    ) -> Result<ClientSnapshot, ClientError> {
        let (session, channel_id, settings) = {
            let guard = self.state.read().await;
            let session = guard.session.clone().ok_or(ClientError::NotConnected)?;
            let channel_id = guard.voice.current_channel_id.ok_or_else(|| {
                ClientError::InvalidInput(
                    "join a voice channel before starting screen sharing".to_string(),
                )
            })?;
            (session, channel_id, guard.engine.settings().clone())
        };

        // Stop any previous local share cleanly before starting a new one.
        {
            let mut guard = self.state.write().await;
            guard.stop_local_screen_share();
            self.video_hub.close_sink(session.session_id());
            guard.screen.screen_share_error = None;
            guard.screen.screen_share_notice = None;
        }

        let src_info = capturer.source_info();
        let source_name = override_source_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| src_info.name.clone());
        let quality = settings.screen_share_quality();
        let enc_cfg = encoder_config(&settings, quality);
        let (src_w, src_h) = if src_info.width > 0 && src_info.height > 0 {
            (src_info.width, src_info.height)
        } else {
            (enc_cfg.max_width.into(), enc_cfg.max_height.into())
        };

        // Encoder probing touches GPU drivers (and may take ~100 ms): keep it off the runtime.
        let probe_cfg = enc_cfg.clone();
        let encoder =
            tokio::task::spawn_blocking(move || ScreenEncoder::open(&probe_cfg, src_w, src_h))
                .await
                .map_err(|e| ClientError::InvalidInput(format!("encoder init panicked: {e}")))?
                .map_err(|e| ClientError::Video(e.into()))?;
        let enc_info = encoder.info();
        let (width, height) =
            compute_scaled_dimensions(src_w, src_h, enc_cfg.max_width, enc_cfg.max_height);
        let generation = next_generation();

        let share_info = ScreenShareInfo {
            session_id: session.session_id(),
            channel_id,
            codec: enc_info.codec,
            width,
            height,
            fps: enc_cfg.fps,
            source_name: source_name.clone(),
            watcher_count: 0,
            encoder_name: enc_info.encoder_name.clone(),
            bitrate_kbps: enc_cfg.bitrate_kbps,
            has_audio: audio.is_some(),
            codec_profile: None,
            generation,
            format_rev: 0,
        };
        request_share(&self.state, &session, &share_info).await?;
        let video_sender = session.open_video_track_sender().await?;

        let mut pipeline = spawn_share_pipeline(SharePipelineParams {
            capturer,
            encoder,
            encoder_config: enc_cfg.clone(),
            channel_id,
            local_session_id: session.session_id(),
            session: Arc::clone(&session),
            video_sender,
            hub: Arc::clone(&self.video_hub),
            generation,
            audio,
        })?;
        let monitor_task = self.spawn_share_monitor(&mut pipeline, share_info.clone());

        let snapshot = {
            let mut guard = self.state.write().await;
            guard.screen.local_share = Some(ActiveLocalShare {
                info: share_info,
                selected: Some(quality),
                pipeline,
                monitor_task: Some(monitor_task),
            });
            guard.screen.local_video_preview = false;
            guard.screen.screen_share_error = None;
            guard.screen.screen_share_notice = audio_notice;
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        info!(
            channel_id,
            width,
            height,
            fps = enc_cfg.fps,
            codec = ?enc_info.codec,
            encoder = %enc_info.encoder_name,
            hardware = enc_info.hardware,
            "started screen sharing"
        );
        Ok(snapshot)
    }

    /// Announce format changes and clean up when the pipeline ends on its own.
    fn spawn_share_monitor(
        &self,
        pipeline: &mut SharePipeline,
        mut info: ScreenShareInfo,
    ) -> JoinHandle<()> {
        let mut format_rx = pipeline.format_rx.take();
        let control = Arc::clone(&pipeline.control);
        let ended_rx = pipeline.ended_rx.take();
        let state = Arc::clone(&self.state);
        let events_tx = self.events_tx.clone();
        tokio::spawn(async move {
            let ended = async {
                if let Some(rx) = ended_rx {
                    let _ = rx.await;
                } else {
                    std::future::pending::<()>().await;
                }
            };
            tokio::pin!(ended);
            loop {
                let update = async {
                    match format_rx.as_mut() {
                        Some(rx) => rx.recv().await,
                        None => std::future::pending().await,
                    }
                };
                tokio::select! {
                    () = &mut ended => break,
                    maybe = update => {
                        let Some(format) = maybe else {
                            format_rx = None;
                            continue;
                        };
                        info.width = format.width;
                        info.height = format.height;
                        info.fps = format.fps;
                        info.format_rev = format.format_rev;
                        info.codec_profile = format.codec_profile;
                        let session = state.read().await.session.clone();
                        if let Some(sess) = session {
                            let _ = request_share(&state, &sess, &info).await;
                        }
                        let snap = {
                            let mut guard = state.write().await;
                            if let Some(local) = guard.screen.local_share.as_mut() {
                                local.info = info.clone();
                            }
                            guard.build_snapshot().await
                        };
                        let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
                    }
                }
            }

            // Capture ended (e.g. user closed the Wayland portal) or the uplink died.
            let (session, snap) = {
                let mut guard = state.write().await;
                let session = guard.session.clone();
                if let Some(local) = guard.screen.local_share.take() {
                    // Our own task is the monitor; dropping the handle must not abort us.
                    let mut local = local;
                    local.monitor_task = None;
                    local.shutdown();
                }
                guard.screen.local_video_preview = false;
                let why = control.failure.lock().ok().and_then(|mut f| f.take());
                let why = why.unwrap_or_else(|| "the capture source ended".to_string());
                guard.screen.screen_share_error = Some(format!("Screen sharing stopped: {why}"));
                (session, guard.build_snapshot().await)
            };
            if let Some(sess) = session {
                let _ = sess.stop_screen_share().await;
            }
            let _ = events_tx.send(ControllerEvent::StateChanged(Box::new(snap)));
            warn!("screen share pipeline ended unexpectedly");
        })
    }

    /// Stop the local screen share if active.
    pub async fn stop_screen_share(&self) -> Result<ClientSnapshot, ClientError> {
        let (session_opt, had_share) = {
            let mut guard = self.state.write().await;
            let had = guard.stop_local_screen_share();
            (guard.session.clone(), had)
        };
        if let Some(sess) = &session_opt {
            self.video_hub.close_sink(sess.session_id());
        }

        if had_share && let Some(sess) = session_opt {
            let _ = sess.stop_screen_share().await;
        }

        let snapshot = {
            let mut guard = self.state.write().await;
            guard.screen.screen_share_notice = None;
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    /// Start (`watch = true`) or stop watching one presenter. Any number of presenters can be
    /// watched at once; each has its own server stream and receive sink.
    pub async fn watch_screen_share(
        &self,
        presenter_session_id: SessionId,
        watch: bool,
    ) -> Result<ClientSnapshot, ClientError> {
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };

        if presenter_session_id == session.session_id() {
            return Err(ClientError::InvalidInput(
                "cannot watch your own screen share; use local preview instead".into(),
            ));
        }

        if watch {
            // Open the sink first so the very first keyframe is never missed.
            self.video_hub.open_sink(presenter_session_id, false);
        }
        let sent = session
            .watch_screen_share(presenter_session_id, watch)
            .await;
        if !watch || sent.is_err() {
            self.video_hub.close_sink(presenter_session_id);
        }
        sent?;

        let snapshot = {
            let mut guard = self.state.write().await;
            if watch {
                guard.screen.watching.insert(presenter_session_id);
            } else {
                guard.screen.watching.remove(&presenter_session_id);
            }
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    /// Watch `presenter` anew after a problem on this side, with a fresh stream and decoder.
    pub async fn retry_watching(
        &self,
        presenter: SessionId,
    ) -> Result<ClientSnapshot, ClientError> {
        self.watch_screen_share(presenter, false).await?;
        self.watch_screen_share(presenter, true).await
    }

    /// Toggle the decoded local preview of our own outgoing screen share.
    pub async fn set_local_video_preview(&self, enabled: bool) -> ClientSnapshot {
        let snapshot = {
            let mut guard = self.state.write().await;
            guard.screen.local_video_preview = enabled && guard.screen.local_share.is_some();
            if let Some(sess) = &guard.session {
                if guard.screen.local_video_preview {
                    self.video_hub.open_sink(sess.session_id(), true);
                } else {
                    self.video_hub.close_sink(sess.session_id());
                }
            }
            if let Some(share) = &guard.screen.local_share {
                share.set_local_preview(guard.screen.local_video_preview);
            }
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        snapshot
    }
}
