use super::*;
/// How the UI wants frames delivered for one presenter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum VideoPullMode {
    /// Raw wire frames (H.264 for WebCodecs, JPEG for `<canvas>`).
    Encoded,
    /// Natively decoded pictures (H.264 only; JPEG frames are still returned encoded).
    Decoded {
        format: DecodedPixelFormat,
        max_width: u16,
        max_height: u16,
    },
}

/// Result of one UI pull.
#[derive(Debug, Clone)]
pub enum VideoPull {
    Encoded(Vec<VideoFrame>),
    Decoded(Arc<DecodedFrame>),
    /// Nothing new before the timeout.
    Empty,
    /// No such stream (not watching / share ended).
    Gone,
}

pub const PULL_KIND_EMPTY: u8 = 0;
pub const PULL_KIND_ENCODED: u8 = 1;
pub const PULL_KIND_DECODED: u8 = 2;
pub const PULL_KIND_GONE: u8 = 3;

impl VideoPull {
    /// Binary body for the desktop UI (big-endian):
    /// - empty/gone: `[kind]`
    /// - encoded: `[1, 0, count:u16]` followed by `count` wire-format `VideoFrame`s
    /// - decoded: `[2, fmt, width:u16, height:u16, 0:u16, counter:u64, seq:u32, ts:u32]` + pixels
    #[must_use]
    pub fn to_bytes(&self) -> Vec<u8> {
        match self {
            Self::Empty => vec![PULL_KIND_EMPTY],
            Self::Gone => vec![PULL_KIND_GONE],
            Self::Encoded(frames) => {
                let encoded: Vec<_> = frames.iter().filter_map(|f| f.encode().ok()).collect();
                let total: usize = encoded.iter().map(bytes::Bytes::len).sum();
                let mut out = Vec::with_capacity(4 + total);
                out.push(PULL_KIND_ENCODED);
                out.push(0);
                out.extend_from_slice(
                    &(encoded.len().min(usize::from(u16::MAX)) as u16).to_be_bytes(),
                );
                for e in encoded.iter().take(usize::from(u16::MAX)) {
                    out.extend_from_slice(e);
                }
                out
            }
            Self::Decoded(frame) => {
                let pic = &frame.picture;
                let mut out = Vec::with_capacity(24 + pic.data.len());
                out.push(PULL_KIND_DECODED);
                out.push(match pic.format {
                    DecodedPixelFormat::I420 => 0,
                    DecodedPixelFormat::Rgba => 1,
                });
                out.extend_from_slice(&pic.width.to_be_bytes());
                out.extend_from_slice(&pic.height.to_be_bytes());
                out.extend_from_slice(&0u16.to_be_bytes());
                out.extend_from_slice(&frame.counter.to_be_bytes());
                out.extend_from_slice(&frame.seq.to_be_bytes());
                out.extend_from_slice(&frame.timestamp_ms.to_be_bytes());
                out.extend_from_slice(&pic.data);
                out
            }
        }
    }
}

/// A natively decoded picture plus the stream position it came from.
#[derive(Debug)]
pub struct DecodedFrame {
    pub counter: u64,
    pub seq: u32,
    pub timestamp_ms: u32,
    pub picture: DecodedPicture,
}

/// Live per-stream receive statistics for the telemetry overlay.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct VideoStreamTelemetry {
    pub presenter_session_id: SessionId,
    pub local_preview: bool,
    pub codec: Option<VideoCodec>,
    pub width: u16,
    pub height: u16,
    pub fps: f32,
    pub kbps: f32,
    /// `vaapi`, `d3d11va`, `cuda`, `software`, or `browser` (WebCodecs in the UI).
    pub decoder: String,
    pub delay_ms: u32,
    pub dropped_frames: u64,
    pub keyframe_requests: u64,
    pub resyncs: u64,
    /// Screen-share sound packets received / decoded so far (0 = presenter sends no sound).
    pub audio_packets: u64,
    pub audio_decoded: u64,
    /// The sound is reaching an output device.
    pub audio_playing: bool,
}
