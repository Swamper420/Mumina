use super::*;
/// How the UI wants frames delivered for one presenter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "mode", rename_all = "snake_case")]
pub enum VideoPullMode {
    /// Raw wire frames, for consumers with a decoder of their own.
    Encoded,
    /// Natively decoded pictures.
    Decoded(DecodeTarget),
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

/// A natively decoded picture plus the stream position it came from.
#[derive(Debug)]
pub struct DecodedFrame {
    pub counter: u64,
    pub seq: u32,
    pub timestamp_us: u64,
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
    /// Pictures decoded (or handed out encoded) per second.
    pub fps: f32,
    /// Pictures that the UI reported as drawn, per second.
    #[serde(default)]
    pub presented_fps: f32,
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
    /// How much later than the pictures the sound is heard. Unknown while the screen is still.
    #[serde(default)]
    pub audio_skew_ms: Option<i32>,
    /// Why the stream does not play well on this device.
    #[serde(default)]
    pub problem: Option<crate::share::ViewerProblem>,
    /// The sound is reaching an output device.
    pub audio_playing: bool,
}
