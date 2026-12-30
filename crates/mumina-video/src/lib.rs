//! Screen capture and hardware-accelerated H.264 encode/decode (runtime-loaded FFmpeg, or
//! MediaCodec on Android).
//!
//! Boundary invariant: this crate has ZERO networking (`quinn`), ZERO `tokio`, and ZERO GUI (Slint)
//! dependencies. `mumina-server` must NEVER depend on `mumina-video`.

pub mod capture;
pub mod convert;
#[cfg(target_os = "windows")]
pub mod d3d11;
pub mod encode_trial;
#[cfg(target_os = "linux")]
mod gl;
pub mod gpu;
pub mod h264;
pub mod hw;
mod jpeg;
pub mod media;
#[cfg(any(test, target_os = "android"))]
pub mod phone_camera;
mod scale;
pub mod screen_encoder;
#[cfg(any(test, target_os = "windows"))]
mod slots;
pub mod sps;

use std::time::Instant;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub use capture::{
    ScreenCapturer, SyntheticScreenCapturer, list_screen_sources, open_screen_capturer,
};
pub use encode_trial::{EncodeTrial, encode_trial};
pub use gpu::GpuSurface;
pub use hw::{
    CodecRuntimeStatus, DecodeTarget, DecodedPicture, DecodedPixelFormat, EncoderPreference,
    H264Decoder, H264Encoder, H264EncoderConfig, LiveBitrate, codec_runtime_status,
    set_ffmpeg_search_dirs,
};
pub use jpeg::JpegEncoder;
pub use media::{MediaDecoder, MediaDecoderConfig, MediaInfo, MediaItem, media_playback_status};
pub use scale::compute_scaled_dimensions;
pub use screen_encoder::{EncoderInfo, ScreenEncoder, ScreenEncoderConfig};

#[derive(Debug, Error)]
pub enum VideoError {
    #[error("screen capture unavailable: {0}")]
    CaptureUnavailable(String),
    #[error("screen capture source not found: {0}")]
    SourceNotFound(String),
    #[error("screen capture cancelled by user")]
    Cancelled,
    #[error("screen capture failed: {0}")]
    CaptureFailed(String),
    #[error("invalid video frame: {0}")]
    InvalidFrame(String),
    #[error("video codec unavailable: {0}")]
    CodecUnavailable(String),
    /// No decoder of this device can play the stream (profile, size or rate). Trying again doesn't
    /// help until the stream changes.
    #[error("{0}")]
    Unsupported(String),
    #[error("video encode failed: {0}")]
    EncodeFailed(String),
    #[error("video decode failed: {0}")]
    DecodeFailed(String),
    #[error("protocol error: {0}")]
    Protocol(#[from] mumina_protocol::ProtocolError),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenSourceKind {
    Monitor,
    Portal,
    Synthetic,
    Camera,
}

/// Capturable screen/display descriptor exposed to the desktop UI picker.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenSource {
    pub id: String,
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub is_primary: bool,
    pub kind: ScreenSourceKind,
    /// Highest refresh rate of the display in Hz, where the backend can tell.
    #[serde(default)]
    pub refresh_hz: Option<u16>,
}

/// Pixel layout of a captured raw frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PixelFormat {
    Rgb24,
    Rgba,
    Bgra,
}

impl PixelFormat {
    #[must_use]
    pub const fn bytes_per_pixel(self) -> usize {
        match self {
            Self::Rgb24 => 3,
            Self::Rgba | Self::Bgra => 4,
        }
    }
}

/// Raw uncompressed frame produced by a `ScreenCapturer`, with the pointer already drawn in.
#[derive(Debug, Clone)]
pub struct CapturedFrame {
    pub width: u32,
    pub height: u32,
    pub stride: usize,
    pub format: PixelFormat,
    /// Pixels in CPU memory. Empty when the frame is a `surface`.
    pub data: Vec<u8>,
    /// The frame as it still lies on the GPU, for encoders that take it from there.
    pub surface: Option<GpuSurface>,
    /// When the picture was taken off the screen.
    pub captured_at: Instant,
}

impl CapturedFrame {
    /// A frame in CPU memory, captured just now.
    #[must_use]
    pub fn cpu(width: u32, height: u32, stride: usize, format: PixelFormat, data: Vec<u8>) -> Self {
        Self {
            width,
            height,
            stride,
            format,
            data,
            surface: None,
            captured_at: Instant::now(),
        }
    }

    /// A frame on the GPU, captured just now.
    #[must_use]
    pub fn gpu(width: u32, height: u32, surface: GpuSurface) -> Self {
        Self {
            surface: Some(surface),
            ..Self::cpu(width, height, 0, PixelFormat::Bgra, Vec::new())
        }
    }
}

/// Desired capture dimensions and rate passed to `open_screen_capturer`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureConfig {
    pub max_width: u16,
    pub max_height: u16,
    pub fps: u8,
    /// Hand out [`GpuSurface`] frames where the backend can. Only for encoders that take them.
    pub allow_gpu: bool,
}

impl Default for CaptureConfig {
    fn default() -> Self {
        Self {
            max_width: 1280,
            max_height: 720,
            fps: 15,
            allow_gpu: false,
        }
    }
}
