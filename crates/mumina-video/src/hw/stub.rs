//! Build without FFmpeg headers: every codec constructor reports `CodecUnavailable` so callers
//! fall back to the JPEG tile codec. This is surfaced in the UI, never silently faked.

use std::path::PathBuf;

use super::{DecodedPicture, DecodedPixelFormat, EncodedPacket, H264EncoderConfig};
use crate::{CapturedFrame, VideoError};

const REASON: &str = "this build of Mumina was compiled without FFmpeg (H.264) support";

pub(super) fn load(_dirs: &[PathBuf]) -> Result<String, String> {
    Err(REASON.to_string())
}

pub struct H264Encoder {
    config: H264EncoderConfig,
}

impl H264Encoder {
    pub fn open(_name: &str, _config: &H264EncoderConfig) -> Result<Self, VideoError> {
        Err(VideoError::CodecUnavailable(REASON.to_string()))
    }

    pub fn open_verified(name: &str, config: &H264EncoderConfig) -> Result<Self, VideoError> {
        Self::open(name, config)
    }

    #[must_use]
    pub fn name(&self) -> &str {
        "none"
    }

    #[must_use]
    pub fn is_hardware(&self) -> bool {
        false
    }

    #[must_use]
    pub const fn config(&self) -> &H264EncoderConfig {
        &self.config
    }

    pub fn encode(
        &mut self,
        _frame: &CapturedFrame,
        _force_idr: bool,
    ) -> Result<Vec<EncodedPacket>, VideoError> {
        Err(VideoError::CodecUnavailable(REASON.to_string()))
    }
}

pub struct H264Decoder;

impl H264Decoder {
    pub fn open(_prefer_hardware: bool) -> Result<Self, VideoError> {
        Err(VideoError::CodecUnavailable(REASON.to_string()))
    }

    #[must_use]
    pub fn hardware_name(&self) -> Option<String> {
        None
    }

    pub fn flush(&mut self) {}

    pub fn decode(
        &mut self,
        _access_unit: &[u8],
        _format: DecodedPixelFormat,
        _max_w: u16,
        _max_h: u16,
    ) -> Result<Vec<DecodedPicture>, VideoError> {
        Err(VideoError::CodecUnavailable(REASON.to_string()))
    }
}
