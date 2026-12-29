//! Build without FFmpeg headers: every codec constructor reports `CodecUnavailable` which
//! the UI shows. Nothing is silently faked.

use std::path::PathBuf;

use super::{DecodeTarget, DecodedPicture, EncodedPacket, H264EncoderConfig, LiveBitrate};
use crate::{CapturedFrame, GpuSurface, VideoError};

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

    pub fn open_verified(
        name: &str,
        config: &H264EncoderConfig,
        _gpu: Option<&GpuSurface>,
    ) -> Result<Self, VideoError> {
        Self::open(name, config)
    }

    #[must_use]
    pub fn accepts(&self, _surface: &GpuSurface) -> bool {
        false
    }

    #[must_use]
    pub fn live_bitrate(&self) -> LiveBitrate {
        LiveBitrate::Unsupported
    }

    pub fn set_bitrate_kbps(&mut self, _kbps: u32) -> Result<bool, VideoError> {
        Ok(false)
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

    pub fn recycle(&mut self, _data: Vec<u8>) {}

    pub fn decode(
        &mut self,
        _access_unit: &[u8],
        _target: &DecodeTarget,
    ) -> Result<Vec<DecodedPicture>, VideoError> {
        Err(VideoError::CodecUnavailable(REASON.to_string()))
    }

    pub fn decode_at(
        &mut self,
        access_unit: &[u8],
        _timestamp_us: u64,
        target: &DecodeTarget,
    ) -> Result<Vec<DecodedPicture>, VideoError> {
        self.decode(access_unit, target)
    }

    pub fn poll(&mut self, _target: &DecodeTarget) -> Result<Vec<DecodedPicture>, VideoError> {
        Ok(Vec::new())
    }

    #[must_use]
    pub const fn has_pending(&self) -> bool {
        false
    }
}
