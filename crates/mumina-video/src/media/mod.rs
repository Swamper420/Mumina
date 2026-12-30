//! Media-file playback (chat video attachments) through the runtime-loaded FFmpeg.
//!
//! The WebView's own `<video>` element depends on the OS media stack (GStreamer plugins on
//! Linux, Media Foundation on Windows), which is frequently missing or incomplete. This module
//! demuxes and decodes attachments with the FFmpeg libraries Mumina already bundles, from a memory
//! buffer, so decrypted plaintext never touches the disk:
//! - video pictures come out as GPU surfaces, NV12, I420 or RGBA, aspect-fit and even-sized;
//! - audio comes out as interleaved `f32` stereo at the caller's output sample rate.
//!
//! `MediaDecoder` is a plain pull decoder with no threads; pacing, A/V sync and audio output
//! live in `mumina-client-core` / `mumina-audio`.

use std::sync::OnceLock;

use serde::{Deserialize, Serialize};

use crate::{DecodedPixelFormat, VideoError};

#[cfg(mumina_ffmpeg)]
mod ffi;
#[cfg(mumina_ffmpeg)]
pub(crate) mod io;
#[cfg(mumina_ffmpeg)]
use ffi as imp;

#[cfg(not(mumina_ffmpeg))]
mod stub;
#[cfg(not(mumina_ffmpeg))]
use stub as imp;

pub use imp::MediaDecoder;

/// Largest attachment accepted for in-memory playback (also bounded by the server upload limit).
pub const MAX_MEDIA_PLAYBACK_BYTES: usize = 2 * 1024 * 1024 * 1024 - 1;

static MEDIA_LOAD: OnceLock<Result<(), String>> = OnceLock::new();

/// Load libavformat + libswresample once (after the core FFmpeg libraries).
pub(crate) fn ensure_media_loaded() -> Result<(), VideoError> {
    crate::hw::ensure_loaded()?;
    let result = MEDIA_LOAD.get_or_init(|| imp::load(&crate::hw::search_dirs()));
    result
        .clone()
        .map_err(|e| VideoError::CodecUnavailable(format!("video playback unavailable: {e}")))
}

/// Whether native media-file playback works in this process (FFmpeg demux + decode loaded).
pub fn media_playback_status() -> Result<(), String> {
    ensure_media_loaded().map_err(|e| e.to_string())
}

/// Options for opening one media file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MediaDecoderConfig {
    pub prefer_hardware: bool,
    pub allow_gpu: bool,
    /// Pictures are aspect-fit (never upscaled) into this box.
    pub max_width: u16,
    pub max_height: u16,
    pub format: DecodedPixelFormat,
    /// Output sample rate for the audio track; `None` skips audio decoding entirely.
    pub audio_rate: Option<u32>,
}

impl Default for MediaDecoderConfig {
    fn default() -> Self {
        Self {
            prefer_hardware: false,
            allow_gpu: false,
            max_width: 1280,
            max_height: 720,
            format: DecodedPixelFormat::I420,
            audio_rate: Some(48_000),
        }
    }
}

/// What the container holds, as seen after probing.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaInfo {
    pub duration_ms: Option<u64>,
    pub has_video: bool,
    pub has_audio: bool,
    /// Output picture size (after aspect-fit); zero when there is no video track.
    pub width: u16,
    pub height: u16,
    /// Of the upright picture: portrait videos are stored sideways.
    pub source_width: u32,
    pub source_height: u32,
    pub hardware_decoder: Option<String>,
    pub video_codec: Option<String>,
    pub audio_codec: Option<String>,
    /// Pictures per 1000 seconds, and bitrates. 0 when unknown.
    pub fps_milli: u32,
    pub video_kbps: u32,
    pub audio_kbps: u32,
    pub hdr: bool,
}

/// One decoded unit. Borrowed data stays valid until the next `MediaDecoder` call.
#[derive(Debug)]
pub enum MediaItem<'a> {
    Video {
        /// Presentation time relative to the start of the media.
        pts_ms: i64,
        width: u16,
        height: u16,
        format: DecodedPixelFormat,
        surface: Option<crate::GpuSurface>,
        data: &'a [u8],
    },
    /// Interleaved stereo `f32` samples at the configured output rate.
    Audio {
        pts_ms: i64,
        samples: &'a [f32],
    },
    End,
}

/// Best-effort duration and dimensions for an attachment upload. Runs on a blocking worker.
pub fn probe_details(
    reader: impl std::io::Read + std::io::Seek + Send + 'static,
    len: u64,
    mime: &str,
) -> mumina_protocol::MediaDetails {
    if !(mime.starts_with("video/") || mime.starts_with("audio/") || mime.starts_with("image/")) {
        return Default::default();
    }
    let cfg = MediaDecoderConfig {
        prefer_hardware: false,
        allow_gpu: false,
        max_width: 320,
        max_height: 180,
        format: DecodedPixelFormat::I420,
        audio_rate: Some(48000),
    };
    let Ok((_, info)) = MediaDecoder::open_reader(reader, len, &cfg) else {
        return Default::default();
    };
    mumina_protocol::MediaDetails {
        modified_ms: None,
        dimensions: info
            .has_video
            .then_some((info.source_width, info.source_height)),
        duration_ms: info.duration_ms.filter(|d| *d > 0),
    }
}
