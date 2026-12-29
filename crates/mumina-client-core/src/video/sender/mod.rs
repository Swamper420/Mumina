//! Local screen-share pipeline: capture thread -> latest-frame slot -> encoder thread -> queue ->
//! network task. One [`ShareControl`] holds the budget and the quality of the moment.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use mumina_audio::ShareAudioCapture;
use mumina_protocol::{ChannelId, SessionId, VideoFrame};
use mumina_video::{ScreenCapturer, ScreenEncoder, ScreenEncoderConfig};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;
use tracing::warn;

use super::share_audio_tx::{AUDIO_QUEUE_PACKETS, AudioTxParams, spawn_share_audio};
use super::sink::VideoSinkHub;
use crate::ClientError;
use crate::session::{ClientSession, VideoTrackSender};

mod control;
mod encode;
mod own_delay;
mod queue;
mod slot;
mod writer;

pub use control::{ShareBudget, ShareControl, output_box};
use encode::EncodeJob;
use slot::FrameSlot;

/// Everything needed to run one local share.
pub struct SharePipelineParams {
    pub capturer: Box<dyn ScreenCapturer>,
    pub encoder: ScreenEncoder,
    pub encoder_config: ScreenEncoderConfig,
    pub budget: ShareBudget,
    pub channel_id: ChannelId,
    pub local_session_id: SessionId,
    pub session: Arc<ClientSession>,
    pub generation: u32,
    pub video_sender: VideoTrackSender,
    pub hub: Arc<VideoSinkHub>,
    /// Screen-share sound. Travels on a stream of its own, so pictures never hold it up.
    pub audio: Option<Box<dyn ShareAudioCapture>>,
}

/// The format of the frames from now on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SentFormat {
    pub format_rev: u16,
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    pub bitrate_kbps: u32,
    pub codec_profile: Option<String>,
}

impl SentFormat {
    fn of(encoder: &ScreenEncoder, bitrate_kbps: u32) -> Self {
        let (width, height, fps) = encoder.format();
        Self {
            format_rev: encoder.format_rev(),
            width,
            height,
            fps,
            bitrate_kbps,
            codec_profile: encoder.codec_profile().map(str::to_string),
        }
    }
}

/// Running pipeline handles. Dropping does not stop it; call `shutdown`.
pub struct SharePipeline {
    pub control: Arc<ShareControl>,
    /// Format changes to announce.
    pub format_rx: Option<mpsc::UnboundedReceiver<SentFormat>>,
    /// Resolves when the writer ends on its own (capture ended / connection lost).
    pub ended_rx: Option<oneshot::Receiver<()>>,
    writer_task: JoinHandle<()>,
    audio_task: Option<JoinHandle<()>>,
}

impl SharePipeline {
    pub fn shutdown(&mut self) {
        self.control.end();
        self.writer_task.abort();
        if let Some(task) = &self.audio_task {
            task.abort();
        }
    }
}

pub fn spawn_share_pipeline(params: SharePipelineParams) -> Result<SharePipeline, ClientError> {
    let SharePipelineParams {
        mut capturer,
        encoder,
        encoder_config,
        budget,
        channel_id,
        local_session_id,
        session,
        generation,
        video_sender,
        hub,
        audio,
    } = params;

    let control = Arc::new(ShareControl::new(
        generation,
        budget,
        audio.is_some(),
        encoder.info(),
    ));
    let slot = Arc::new(FrameSlot::default());
    // One timestamp clock for pictures and sound.
    let started = Instant::now();
    let audio_task = match audio {
        Some(capture) => {
            let (audio_tx, audio_rx) = mpsc::channel::<VideoFrame>(AUDIO_QUEUE_PACKETS);
            spawn_share_audio(AudioTxParams {
                capture,
                tx: audio_tx,
                control: Arc::clone(&control),
                started,
                channel_id,
                local_session_id,
                generation,
            })
            .map_err(|e| {
                ClientError::InvalidInput(format!("failed to spawn share audio thread: {e}"))
            })?;
            Some(tokio::spawn(writer::write_sound(
                audio_rx,
                Arc::clone(&control),
                Arc::clone(&session),
            )))
        }
        None => None,
    };
    let (formats, format_rx) = mpsc::unbounded_channel::<SentFormat>();
    let (ended_tx, ended_rx) = oneshot::channel::<()>();

    let cap_slot = Arc::clone(&slot);
    let cap_control = Arc::clone(&control);
    thread::Builder::new()
        .name("mumina-screen-cap".to_string())
        .spawn(move || {
            let mut storage = Vec::new();
            let mut gpu_frames = true;
            while !cap_control.stop.load(Ordering::Acquire) {
                let useful = cap_control.gpu_frames.load(Ordering::Relaxed);
                if useful != gpu_frames {
                    capturer.set_gpu_frames(useful);
                    gpu_frames = useful;
                }
                match capturer.next_frame_reusing(Duration::from_millis(250), &mut storage) {
                    Ok(Some(frame)) => storage = cap_slot.put(frame),
                    Ok(None) => {}
                    Err(err) => {
                        if !cap_control.stop.load(Ordering::Acquire) {
                            warn!(error = %err, "screen capture ended");
                        }
                        break;
                    }
                }
            }
            cap_slot.close();
            // Dropping the capturer here tears down portal sessions / GPU duplication handles.
        })
        .map_err(|e| ClientError::InvalidInput(format!("failed to spawn capture thread: {e}")))?;

    let enc_control = Arc::clone(&control);
    thread::Builder::new()
        .name("mumina-screen-enc".to_string())
        .spawn(move || {
            EncodeJob {
                encoder,
                config: encoder_config,
                started,
                slot: &slot,
                control: &enc_control,
                hub: &hub,
                formats,
                channel_id,
                local_session_id,
            }
            .run();
            // Capture ended or the encoder failed: the writer finishes what is queued.
            enc_control.queue.close();
        })
        .map_err(|e| ClientError::InvalidInput(format!("failed to spawn encode thread: {e}")))?;

    let w_control = Arc::clone(&control);
    let writer_task = tokio::spawn(async move {
        writer::write_video(video_sender, &w_control, &session).await;
        w_control.end();
        let _ = ended_tx.send(());
    });

    Ok(SharePipeline {
        control,
        format_rx: Some(format_rx),
        ended_rx: Some(ended_rx),
        writer_task,
        audio_task,
    })
}
