//! Our own share: starting it within its budget, and stopping it.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

use mumina_audio::ShareAudioCapture;
use mumina_protocol::ScreenShareInfo;
use mumina_video::{
    CaptureConfig, EncoderInfo, ScreenCapturer, ScreenEncoder, ScreenSource, ScreenSourceKind,
    compute_scaled_dimensions, list_screen_sources, open_screen_capturer,
};
use tokio::sync::RwLock;
use tokio::task::JoinHandle;
use tracing::info;

use super::share_audio::ShareAudioRequest;
use super::share_desk::KnownUpload;
use super::{ClientController, ClientSnapshot, ControllerEvent, ControllerState};
use crate::settings::ClientSettings;
use crate::share::LocalShareStatus;
use crate::share::device::EncoderChoice;
use crate::share::quality::{Quality, Resolution, required_bps, share_cap_bps};
use crate::video::SharePipeline;
use crate::video::sender::{ShareBudget, SharePipelineParams, output_box, spawn_share_pipeline};
use crate::{ClientError, ClientSession};

/// What cameras send. There is no choice for them, the connection only lowers it.
const CAMERA_QUALITY: Quality = Quality::new(Resolution::P1080, 30);

pub(super) struct ActiveLocalShare {
    pub info: ScreenShareInfo,
    camera: bool,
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

    pub fn on_uplink_report(&self, generation: u32, queue_delay_ms: u32, delivered_bytes: u64) {
        self.pipeline
            .control
            .on_uplink_report(generation, queue_delay_ms, delivered_bytes);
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

    /// Pictures that were captured but not sent.
    pub fn frames_dropped(&self) -> u64 {
        let control = &self.pipeline.control;
        control.frames_dropped.load(Ordering::Relaxed)
            + control.frames_skipped.load(Ordering::Relaxed)
    }

    pub fn target_kbps(&self) -> u32 {
        self.pipeline.control.target().1
    }

    pub fn status(&self) -> LocalShareStatus {
        let control = &self.pipeline.control;
        LocalShareStatus {
            selected: (!self.camera).then(|| control.selected()),
            width: self.info.width,
            height: self.info.height,
            fps: self.info.fps,
            video_kbps: self.target_kbps(),
            reduced: control.reduced(),
        }
    }

    pub fn encoder_info(&self) -> EncoderInfo {
        self.pipeline.control.encoder_info()
    }

    /// The monitor ends itself this way, so it must not be aborted.
    pub fn finish_from_monitor(mut self) {
        self.monitor_task = None;
        self.shutdown();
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

pub(super) fn encoder_choice(settings: &ClientSettings) -> EncoderChoice {
    EncoderChoice {
        preference: settings.screen_share_encoder,
        forced: Some(settings.screen_share_forced_encoder.clone()).filter(|s| !s.trim().is_empty()),
    }
}

/// Number of the next share of this process. Frames carry it, so leftovers of the share before
/// are recognised.
fn next_generation() -> u32 {
    static NEXT: AtomicU32 = AtomicU32::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

/// Ask the server to announce a share, or the change to one, and keep track of the answer due.
pub(super) async fn request_share(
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

/// Everything decided before a share starts.
pub(super) struct ShareStart {
    pub capturer: Box<dyn ScreenCapturer>,
    pub audio: Option<Box<dyn ShareAudioCapture>>,
    pub name: Option<String>,
    pub notice: Option<String>,
    pub budget: ShareBudget,
    /// What the budget was taken from, if it was measured.
    pub upload: Option<KnownUpload>,
}

impl ClientController {
    /// Enumerate capturable screens / desktop portal sources on the host OS.
    pub async fn list_screen_sources(&self) -> Vec<ScreenSource> {
        tokio::task::spawn_blocking(list_screen_sources)
            .await
            .unwrap_or_default()
    }

    /// Share a camera, or the test picture. Screens and windows go through the setup, which
    /// measures the connection first (see [`Self::start_prepared_share`]).
    pub async fn start_screen_share(
        &self,
        source_id: Option<String>,
        audio: ShareAudioRequest,
    ) -> Result<ClientSnapshot, ClientError> {
        let wanted = self.find_source(source_id.clone()).await;
        if !wanted.is_some_and(|source| is_unmeasured(source.kind)) {
            return Err(ClientError::InvalidInput(
                "test the connection before sharing a screen".into(),
            ));
        }
        let (width, height) = CAMERA_QUALITY.resolution.size();
        let config = CaptureConfig {
            max_width: width,
            max_height: height,
            fps: CAMERA_QUALITY.fps,
            allow_gpu: true,
        };
        let capturer = tokio::task::spawn_blocking(move || {
            open_screen_capturer(source_id.as_deref(), &config)
        })
        .await
        .map_err(|e| ClientError::InvalidInput(format!("screen capture init panicked: {e}")))?
        .map_err(|e| ClientError::Video(e.into()))?;

        // Cameras use the existing voice channel. Never start loopback for them.
        let (sound, notice) = if capturer.source_info().kind == ScreenSourceKind::Camera {
            (None, None)
        } else {
            self.open_share_audio_for(&audio).await
        };
        self.start_unmeasured(capturer, sound, None, notice).await
    }

    /// The source with this id, or the one that is used without an id.
    pub(super) async fn find_source(&self, id: Option<String>) -> Option<ScreenSource> {
        let sources = self.list_screen_sources().await;
        match id {
            Some(id) => sources.into_iter().find(|source| source.id == id),
            None => {
                let primary = sources.iter().position(|source| source.is_primary);
                sources.into_iter().nth(primary.unwrap_or(0))
            }
        }
    }

    /// Start sharing from an explicit `ScreenCapturer` (cameras, headless tests).
    pub async fn start_screen_share_with_capturer(
        &self,
        capturer: Box<dyn ScreenCapturer>,
        override_source_name: Option<String>,
    ) -> Result<ClientSnapshot, ClientError> {
        self.start_unmeasured(capturer, None, override_source_name, None)
            .await
    }

    /// Like [`Self::start_screen_share_with_capturer`], also sending `audio`.
    pub async fn start_screen_share_with_audio(
        &self,
        capturer: Box<dyn ScreenCapturer>,
        audio: Box<dyn ShareAudioCapture>,
        override_source_name: Option<String>,
    ) -> Result<ClientSnapshot, ClientError> {
        self.start_unmeasured(capturer, Some(audio), override_source_name, None)
            .await
    }

    /// Cameras have a fixed, modest quality. They use what a test has found, if there was one,
    /// and otherwise start with what the quality needs and adapt.
    async fn start_unmeasured(
        &self,
        capturer: Box<dyn ScreenCapturer>,
        audio: Option<Box<dyn ShareAudioCapture>>,
        name: Option<String>,
        notice: Option<String>,
    ) -> Result<ClientSnapshot, ClientError> {
        let kind = capturer.source_info().kind;
        if !is_unmeasured(kind) {
            return Err(ClientError::InvalidInput(
                "test the connection before sharing a screen".into(),
            ));
        }
        let session = self.require_session().await?;
        let quality = if kind == ScreenSourceKind::Camera {
            CAMERA_QUALITY
        } else {
            self.settings().await.screen_share_quality()
        };
        let known = self.known_upload(&session).await;
        let needed = required_bps(quality.video_bps().unwrap_or_default(), audio.is_some());
        let server_cap = session.capabilities().max_screen_share_bitrate_kbps;
        let cap_bps = known.as_ref().map_or_else(
            || server_cap.map_or(needed, |kbps| needed.min(u64::from(kbps) * 1_000)),
            |known| share_cap_bps(known.measured.upload_bps, server_cap),
        );
        self.start_share(ShareStart {
            capturer,
            audio,
            name,
            notice,
            budget: ShareBudget { quality, cap_bps },
            upload: known,
        })
        .await
    }

    pub(super) async fn require_session(&self) -> Result<Arc<ClientSession>, ClientError> {
        let session = self.state.read().await.session.clone();
        session.ok_or(ClientError::NotConnected)
    }

    pub(super) async fn start_share(
        &self,
        start: ShareStart,
    ) -> Result<ClientSnapshot, ClientError> {
        let ShareStart {
            capturer,
            audio,
            name,
            notice,
            budget,
            upload,
        } = start;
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

        let source = capturer.source_info();
        let source_name = name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| source.name.clone());
        let (src_w, src_h) = if source.width > 0 && source.height > 0 {
            (source.width, source.height)
        } else {
            let (w, h) = budget.quality.resolution.size();
            (w.into(), h.into())
        };
        let size = output_box(budget.quality.resolution, src_w, src_h);
        let mut enc_cfg = encoder_choice(&settings).config(budget.quality, size);
        enc_cfg.bitrate_kbps = enc_cfg.bitrate_kbps.min(budget.video_kbps(audio.is_some()));

        // Encoder probing touches GPU drivers (and may take ~100 ms): keep it off the runtime.
        let probe_cfg = enc_cfg.clone();
        let encoder =
            tokio::task::spawn_blocking(move || ScreenEncoder::open(&probe_cfg, src_w, src_h))
                .await
                .map_err(|e| ClientError::InvalidInput(format!("encoder init panicked: {e}")))?
                .map_err(|e| ClientError::Video(e.into()))?;
        let enc_info = encoder.info();
        let (width, height) = compute_scaled_dimensions(src_w, src_h, size.0, size.1);
        let generation = next_generation();

        let share_info = ScreenShareInfo {
            session_id: session.session_id(),
            channel_id,
            codec: enc_info.codec,
            width,
            height,
            fps: enc_cfg.fps,
            source_name,
            watcher_count: 0,
            encoder_name: enc_info.encoder_name.clone(),
            bitrate_kbps: enc_cfg.bitrate_kbps,
            has_audio: audio.is_some(),
            codec_profile: None,
            generation,
            format_rev: 0,
        };
        let video_sender = session.open_video_track_sender().await?;
        request_share(&self.state, &session, &share_info).await?;

        let started = spawn_share_pipeline(SharePipelineParams {
            capturer,
            encoder,
            encoder_config: enc_cfg.clone(),
            budget,
            channel_id,
            local_session_id: session.session_id(),
            session: Arc::clone(&session),
            video_sender,
            hub: Arc::clone(&self.video_hub),
            generation,
            audio,
        });
        let mut pipeline = match started {
            Ok(pipeline) => pipeline,
            Err(err) => {
                // Announced, but nothing will come.
                let _ = session.stop_screen_share().await;
                return Err(err);
            }
        };
        let monitor_task =
            self.spawn_share_monitor(&mut pipeline, share_info.clone(), &session, upload);

        let snapshot = {
            let mut guard = self.state.write().await;
            guard.screen.local_share = Some(ActiveLocalShare {
                info: share_info,
                camera: source.kind == ScreenSourceKind::Camera,
                pipeline,
                monitor_task: Some(monitor_task),
            });
            guard.screen.local_video_preview = false;
            guard.screen.screen_share_error = None;
            guard.screen.screen_share_notice = notice;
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
            video_kbps = enc_cfg.bitrate_kbps,
            cap_kbps = budget.cap_bps / 1_000,
            encoder = %enc_info.encoder_name,
            hardware = enc_info.hardware,
            "started screen sharing"
        );
        Ok(snapshot)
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
}

/// Sources that start without a test of the connection.
fn is_unmeasured(kind: ScreenSourceKind) -> bool {
    matches!(kind, ScreenSourceKind::Camera | ScreenSourceKind::Synthetic)
}
