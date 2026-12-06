//! Screen-sharing lifecycle, capture/encode OS thread orchestration, and typed video DTOs.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use base64::{Engine as _, engine::general_purpose::STANDARD as BASE64_STANDARD};
use mumina_protocol::{
    ScreenShareInfo, SessionId, VideoCodec, VideoFlags, VideoFrame, decode_jpeg_tiles,
};
use mumina_video::{
    CaptureConfig, EncodeOutcome, EncoderConfig, ScreenCapturer, ScreenSource, ScreenVideoEncoder,
    compute_scaled_dimensions, list_screen_sources, open_screen_capturer,
};
use serde::{Deserialize, Serialize};
use tokio::sync::{RwLock, broadcast, mpsc};
use tokio::task::JoinHandle;
use tracing::{debug, info, warn};

use super::{ClientController, ClientSnapshot, ControllerEvent, ControllerState};
use crate::ClientError;
use crate::session::ClientSession;
use crate::settings::ClientSettings;

/// A single dirty JPEG tile delivered to the UI `<canvas>` renderer.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoTileView {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub data_base64: String,
}

/// Decoded-frame-ready screen share update pushed to the UI or headless test subscriber.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VideoFrameView {
    pub sender_session_id: SessionId,
    pub seq: u32,
    pub width: u16,
    pub height: u16,
    pub codec: VideoCodec,
    pub is_keyframe: bool,
    pub local_preview: bool,
    pub timestamp_ms: u32,
    pub data_base64: Option<String>,
    pub tiles: Vec<VideoTileView>,
}

pub fn video_frame_to_view(
    frame: &VideoFrame,
    local_preview: bool,
) -> Result<VideoFrameView, ClientError> {
    let is_keyframe = frame.flags.contains(VideoFlags::KEYFRAME);
    let (data_base64, tiles) = match frame.codec {
        VideoCodec::Jpeg => (Some(BASE64_STANDARD.encode(&frame.payload)), Vec::new()),
        VideoCodec::JpegTiles => {
            let decoded = decode_jpeg_tiles(frame.payload.clone(), frame.width, frame.height)?;
            let tile_views = decoded
                .into_iter()
                .map(|t| VideoTileView {
                    x: t.x,
                    y: t.y,
                    width: t.width,
                    height: t.height,
                    data_base64: BASE64_STANDARD.encode(&t.jpeg_payload),
                })
                .collect();
            (None, tile_views)
        }
    };

    Ok(VideoFrameView {
        sender_session_id: frame.sender_id,
        seq: frame.seq,
        width: frame.width,
        height: frame.height,
        codec: frame.codec,
        is_keyframe,
        local_preview,
        timestamp_ms: frame.timestamp_ms,
        data_base64,
        tiles,
    })
}

pub(super) struct ActiveLocalShare {
    pub info: ScreenShareInfo,
    pub stop: Arc<AtomicBool>,
    pub force_keyframe: Arc<AtomicBool>,
    pub local_preview: Arc<AtomicBool>,
    pub last_encode_ms_x100: Arc<AtomicU32>,
    pub frames_sent: Arc<AtomicU64>,
    capture_thread: Option<thread::JoinHandle<()>>,
    writer_task: JoinHandle<()>,
}

impl ActiveLocalShare {
    pub fn request_keyframe(&self) {
        self.force_keyframe.store(true, Ordering::Release);
    }

    pub fn set_local_preview(&self, enabled: bool) {
        self.local_preview.store(enabled, Ordering::Release);
        if enabled {
            self.force_keyframe.store(true, Ordering::Release);
        }
    }

    pub fn last_encode_ms(&self) -> f32 {
        self.last_encode_ms_x100.load(Ordering::Relaxed) as f32 / 100.0
    }

    pub fn frames_sent(&self) -> u64 {
        self.frames_sent.load(Ordering::Relaxed)
    }

    pub fn shutdown(mut self) {
        self.stop.store(true, Ordering::Release);
        self.writer_task.abort();
        // Do not block the async executor waiting on slow portal/OS capture shutdown;
        // detach the thread after signalling `stop` (dropping its capturer on next iteration).
        let _ = self.capture_thread.take();
    }
}

impl ClientController {
    /// Enumerate capturable screens / desktop portal sources on the host OS.
    pub async fn list_screen_sources(&self) -> Vec<ScreenSource> {
        tokio::task::spawn_blocking(list_screen_sources)
            .await
            .unwrap_or_default()
    }

    /// Start sharing the requested OS screen source (or default/primary monitor when `None`).
    pub async fn start_screen_share(
        &self,
        source_id: Option<String>,
    ) -> Result<ClientSnapshot, ClientError> {
        let settings = self.settings().await;
        let cap_cfg = CaptureConfig {
            max_width: settings.screen_share_max_width,
            max_height: settings.screen_share_max_height,
            fps: settings.screen_share_fps,
        };
        let requested_id = source_id.clone();
        // Opening a capturer may show an interactive Wayland portal picker, so always run on a blocking thread.
        let capturer = tokio::task::spawn_blocking(move || {
            open_screen_capturer(requested_id.as_deref(), &cap_cfg)
        })
        .await
        .map_err(|e| ClientError::InvalidInput(format!("screen capture init panicked: {e}")))??;

        self.start_screen_share_with_capturer(capturer, None).await
    }

    /// Start screen sharing using an explicit `ScreenCapturer` (used by desktop capture and headless tests).
    pub async fn start_screen_share_with_capturer(
        &self,
        capturer: Box<dyn ScreenCapturer>,
        override_source_name: Option<String>,
    ) -> Result<ClientSnapshot, ClientError> {
        let (session, channel_id, settings) = {
            let guard = self.state.read().await;
            let session = guard.session.clone().ok_or(ClientError::NotConnected)?;
            let channel_id = guard.current_channel_id.ok_or_else(|| {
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
            guard.screen_share_error = None;
        }

        let src_info = capturer.source_info();
        let source_name = override_source_name
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| src_info.name.clone());
        let (width, height) = if src_info.width > 0 && src_info.height > 0 {
            compute_scaled_dimensions(
                src_info.width,
                src_info.height,
                settings.screen_share_max_width,
                settings.screen_share_max_height,
            )
        } else {
            (
                settings.screen_share_max_width,
                settings.screen_share_max_height,
            )
        };
        let codec = if settings.screen_share_tile_delta {
            VideoCodec::JpegTiles
        } else {
            VideoCodec::Jpeg
        };

        session
            .start_screen_share(
                width,
                height,
                settings.screen_share_fps,
                codec,
                source_name.clone(),
            )
            .await?;

        let video_sender = session.open_video_track_sender().await?;
        let share_info = ScreenShareInfo {
            session_id: session.session_id(),
            channel_id,
            codec,
            width,
            height,
            fps: settings.screen_share_fps,
            source_name,
            watcher_count: 0,
        };

        let active = spawn_local_share_pipeline(
            capturer,
            share_info,
            Arc::clone(&session),
            video_sender,
            &settings,
            Arc::clone(&self.state),
            self.events_tx.clone(),
            self.video_events_tx.clone(),
        )?;

        let snapshot = {
            let mut guard = self.state.write().await;
            guard.local_share = Some(active);
            guard.local_video_preview = false;
            guard.screen_share_error = None;
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        info!(
            channel_id,
            width,
            height,
            fps = settings.screen_share_fps,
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

        if had_share && let Some(sess) = session_opt {
            let _ = sess.stop_screen_share().await;
        }

        let snapshot = self.state.read().await.build_snapshot().await;
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    /// Subscribe to watch another peer's active screen share (or `None` to stop watching).
    pub async fn watch_screen_share(
        &self,
        presenter_session_id: Option<SessionId>,
    ) -> Result<ClientSnapshot, ClientError> {
        let session = {
            let guard = self.state.read().await;
            guard.session.clone().ok_or(ClientError::NotConnected)?
        };

        if presenter_session_id == Some(session.session_id()) {
            return Err(ClientError::InvalidInput(
                "cannot watch your own screen share; use local preview instead".into(),
            ));
        }

        session.watch_screen_share(presenter_session_id).await?;

        let snapshot = {
            let mut guard = self.state.write().await;
            guard.watching_session_id = presenter_session_id;
            guard.build_snapshot().await
        };

        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        Ok(snapshot)
    }

    /// Toggle emitting local preview frames to the UI while sharing our own screen.
    pub async fn set_local_video_preview(&self, enabled: bool) -> ClientSnapshot {
        let snapshot = {
            let mut guard = self.state.write().await;
            guard.local_video_preview = enabled && guard.local_share.is_some();
            if let Some(share) = &guard.local_share {
                share.set_local_preview(guard.local_video_preview);
            }
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snapshot.clone())));
        snapshot
    }
}

#[allow(clippy::too_many_arguments)]
fn spawn_local_share_pipeline(
    mut capturer: Box<dyn ScreenCapturer>,
    info: ScreenShareInfo,
    session: Arc<ClientSession>,
    mut video_sender: crate::session::VideoTrackSender,
    settings: &ClientSettings,
    state: Arc<RwLock<ControllerState>>,
    events_tx: broadcast::Sender<ControllerEvent>,
    video_events_tx: broadcast::Sender<VideoFrameView>,
) -> Result<ActiveLocalShare, ClientError> {
    let stop = Arc::new(AtomicBool::new(false));
    let force_keyframe = Arc::new(AtomicBool::new(true));
    let local_preview = Arc::new(AtomicBool::new(false));
    let last_encode_ms_x100 = Arc::new(AtomicU32::new(0));
    let frames_sent = Arc::new(AtomicU64::new(0));

    let (frame_tx, mut frame_rx) = mpsc::channel::<VideoFrame>(3);
    let stop_writer = Arc::clone(&stop);
    let writer_state = Arc::clone(&state);
    let writer_events = events_tx.clone();
    let writer_session = Arc::clone(&session);
    let writer_frames = Arc::clone(&frames_sent);
    let writer_task = tokio::spawn(async move {
        while let Some(frame) = frame_rx.recv().await {
            if stop_writer.load(Ordering::Acquire) {
                break;
            }
            if let Err(err) = video_sender.send_frame(&frame).await {
                debug!(error = %err, "video track writer stopped");
                break;
            }
            writer_frames.fetch_add(1, Ordering::Relaxed);
        }
        video_sender.finish();

        // If the capture loop ended unexpectedly (e.g. user closed Wayland portal), notify peers.
        if !stop_writer.load(Ordering::Acquire) {
            let _ = writer_session.stop_screen_share().await;
            let snap = {
                let mut guard = writer_state.write().await;
                guard.local_share = None;
                guard.local_video_preview = false;
                guard.build_snapshot().await
            };
            let _ = writer_events.send(ControllerEvent::StateChanged(Box::new(snap)));
        }
    });

    let enc_cfg = EncoderConfig {
        max_width: settings.screen_share_max_width,
        max_height: settings.screen_share_max_height,
        jpeg_quality: settings.screen_share_jpeg_quality,
        keyframe_interval: u32::from(settings.screen_share_fps.clamp(1, 60)) * 5,
        tile_delta_enabled: settings.screen_share_tile_delta,
    };
    let channel_id = info.channel_id;
    let local_session_id = session.session_id();
    let frame_interval =
        Duration::from_millis((1000 / u64::from(settings.screen_share_fps.clamp(1, 60))).max(1));

    let t_stop = Arc::clone(&stop);
    let t_force_kf = Arc::clone(&force_keyframe);
    let t_preview = Arc::clone(&local_preview);
    let t_enc_ms = Arc::clone(&last_encode_ms_x100);
    let t_video_tx = video_events_tx;

    let capture_thread = thread::Builder::new()
        .name("mumina-screen-cap".to_string())
        .spawn(move || {
            let mut encoder = ScreenVideoEncoder::new(enc_cfg);
            let started = Instant::now();
            while !t_stop.load(Ordering::Acquire) {
                let loop_start = Instant::now();
                let captured = match capturer.next_frame(Duration::from_millis(250)) {
                    Ok(Some(frame)) => frame,
                    Ok(None) => continue,
                    Err(err) => {
                        if !t_stop.load(Ordering::Acquire) {
                            warn!(error = %err, "screen capture thread terminated");
                        }
                        break;
                    }
                };

                let want_kf = t_force_kf.swap(false, Ordering::AcqRel);
                let ts_ms = started.elapsed().as_millis() as u32;
                match encoder.encode_frame(&captured, channel_id, ts_ms, want_kf) {
                    Ok(EncodeOutcome::Frame(mut frame)) => {
                        frame.sender_id = local_session_id;
                        let enc_ms = encoder.stats().last_encode_ms;
                        t_enc_ms.store((enc_ms * 100.0).round() as u32, Ordering::Relaxed);

                        if t_preview.load(Ordering::Relaxed)
                            && let Ok(view) = video_frame_to_view(&frame, true)
                        {
                            let _ = t_video_tx.send(view);
                        }

                        match frame_tx.try_send(frame) {
                            Ok(()) => {}
                            Err(mpsc::error::TrySendError::Full(_)) => {
                                // Network backpressure: drop this frame and request a fresh keyframe next time.
                                t_force_kf.store(true, Ordering::Release);
                            }
                            Err(mpsc::error::TrySendError::Closed(_)) => break,
                        }
                    }
                    Ok(EncodeOutcome::Unchanged) => {}
                    Err(err) => {
                        warn!(error = %err, "video frame encode failed");
                    }
                }

                let elapsed = loop_start.elapsed();
                if elapsed < frame_interval && !t_stop.load(Ordering::Acquire) {
                    let sleep_for = (frame_interval - elapsed).min(Duration::from_millis(50));
                    thread::sleep(sleep_for);
                }
            }
        })
        .map_err(|e| ClientError::InvalidInput(format!("failed to spawn capture thread: {e}")))?;

    Ok(ActiveLocalShare {
        info,
        stop,
        force_keyframe,
        local_preview,
        last_encode_ms_x100,
        frames_sent,
        capture_thread: Some(capture_thread),
        writer_task,
    })
}
