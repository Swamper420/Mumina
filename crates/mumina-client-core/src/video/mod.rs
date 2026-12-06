//! Screen-share media plumbing kept out of the controller: receive sinks with native decoding,
//! and the local capture -> encode -> uplink pipeline with adaptive bitrate.

mod delay;
pub mod sender;
pub mod sink;

pub use sender::{AbrController, AbrDecision, ShareControl, SharePipeline};
pub use sink::{
    PULL_KIND_DECODED, PULL_KIND_EMPTY, PULL_KIND_ENCODED, PULL_KIND_GONE, VideoPull,
    VideoPullMode, VideoSinkHub, VideoStreamTelemetry,
};
