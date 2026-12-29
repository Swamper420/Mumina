//! Presenter side of screen-share sound: capture -> 40 ms stereo Opus packets on a dedicated
//! OS thread -> the share's `ShareAudio` stream.

use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::thread;
use std::time::{Duration, Instant};

use bytes::Bytes;
use mumina_audio::share_audio::{SHARE_AUDIO_CHANNELS, SHARE_AUDIO_FRAME_LEN, SHARE_AUDIO_RATE_HZ};
use mumina_audio::{ShareAudioCapture, ShareAudioEncoder};
use mumina_protocol::{ChannelId, PROTOCOL_VERSION, SessionId, VideoCodec, VideoFlags, VideoFrame};
use tokio::sync::mpsc;
use tracing::{debug, info, warn};

use super::sender::ShareControl;

/// Packets queued for the writer (~1 s); beyond that the uplink is stuck and sound is dropped.
pub(super) const AUDIO_QUEUE_PACKETS: usize = 25;
/// Captured audio kept while the encoder catches up; older samples are discarded.
const MAX_BACKLOG_SAMPLES: usize = SHARE_AUDIO_RATE_HZ as usize * SHARE_AUDIO_CHANNELS / 2;

pub(super) struct AudioTxParams {
    pub capture: Box<dyn ShareAudioCapture>,
    pub tx: mpsc::Sender<VideoFrame>,
    pub control: Arc<ShareControl>,
    /// Shared with the video encoder so both tracks use one timestamp clock.
    pub started: Instant,
    pub channel_id: ChannelId,
    pub local_session_id: SessionId,
    pub generation: u32,
}

pub(super) fn spawn_share_audio(params: AudioTxParams) -> std::io::Result<()> {
    thread::Builder::new()
        .name("mumina-share-audio-enc".to_string())
        .spawn(move || run(params))
        .map(|_| ())
}

fn run(params: AudioTxParams) {
    let AudioTxParams {
        mut capture,
        tx,
        control,
        started,
        channel_id,
        local_session_id,
        generation,
    } = params;
    let mut encoder = match ShareAudioEncoder::new() {
        Ok(e) => e,
        Err(err) => {
            warn!(error = %err, "screen-share audio encoder unavailable; sharing without sound");
            return;
        }
    };
    info!(source = %capture.describe(), "sharing sound with the screen");
    let mut pcm: Vec<f32> = Vec::with_capacity(MAX_BACKLOG_SAMPLES * 2);
    let mut packet = vec![0u8; 4000];
    let mut seq = 0u32;

    while !control.stop.load(Ordering::Acquire) {
        if let Err(err) = capture.read(&mut pcm, Duration::from_millis(100)) {
            warn!(error = %err, "screen-share audio capture ended");
            break;
        }
        if pcm.len() > MAX_BACKLOG_SAMPLES {
            let excess = pcm.len() - MAX_BACKLOG_SAMPLES;
            let excess = excess - excess % SHARE_AUDIO_CHANNELS;
            pcm.drain(..excess);
        }
        let mut used = 0;
        while pcm.len() - used >= SHARE_AUDIO_FRAME_LEN {
            let frame = &pcm[used..used + SHARE_AUDIO_FRAME_LEN];
            used += SHARE_AUDIO_FRAME_LEN;
            let len = match encoder.encode(frame, &mut packet) {
                Ok(n) => n,
                Err(err) => {
                    debug!(error = %err, "share audio encode failed");
                    continue;
                }
            };
            let out = VideoFrame {
                version: PROTOCOL_VERSION,
                codec: VideoCodec::Opus,
                flags: VideoFlags::NONE,
                channel_id,
                sender_id: local_session_id,
                generation,
                format_rev: 0,
                seq,
                width: SHARE_AUDIO_CHANNELS as u16,
                height: 0,
                timestamp_us: started.elapsed().as_micros() as u64,
                payload: Bytes::copy_from_slice(&packet[..len]),
            };
            seq = seq.wrapping_add(1);
            match tx.try_send(out) {
                Ok(()) => {}
                Err(mpsc::error::TrySendError::Full(_)) => {
                    control
                        .audio_packets_dropped
                        .fetch_add(1, Ordering::Relaxed);
                }
                Err(mpsc::error::TrySendError::Closed(_)) => return,
            }
        }
        pcm.drain(..used);
    }
    debug!("screen-share audio thread exiting");
}
