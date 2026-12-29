//! Watching the shares of others, the preview of our own, and the codecs of this computer.

use std::sync::Arc;
use std::time::Duration;

use mumina_protocol::SessionId;
use mumina_video::hw::{encoder_candidates, open_best_encoder};
use mumina_video::{
    CodecRuntimeStatus, EncoderPreference, H264EncoderConfig, codec_runtime_status,
};
use serde::{Deserialize, Serialize};

use super::{ClientController, ClientSnapshot, ControllerEvent};
use crate::ClientError;
use crate::video::{VideoPull, VideoPullMode, VideoSinkHub};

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

impl ClientController {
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
