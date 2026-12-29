//! Screen-share media plumbing kept out of the controller: receive sinks with native decoding,
//! and the local capture -> encode -> uplink pipeline with adaptive bitrate.

mod av_sync;
mod delay;
pub mod sender;
mod share_audio_rx;
mod share_audio_tx;
pub mod sink;

pub use sender::{ShareBudget, ShareControl, SharePipeline};
pub use share_audio_rx::{ShareAudioRx, ShareAudioStats};
pub use sink::{VideoPull, VideoPullMode, VideoSinkHub, VideoStreamTelemetry};
