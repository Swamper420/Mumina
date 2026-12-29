//! Built without FFmpeg headers: media playback reports itself unavailable.

use std::io::{Read, Seek};
use std::path::PathBuf;

use super::{MediaDecoderConfig, MediaInfo, MediaItem};
use crate::VideoError;

pub(super) fn load(_dirs: &[PathBuf]) -> Result<(), String> {
    Err("this build has no FFmpeg support".to_string())
}

/// Placeholder decoder; `open` always fails in builds without FFmpeg.
pub struct MediaDecoder {
    _private: (),
}

impl MediaDecoder {
    pub fn set_target(&mut self, _target: crate::DecodeTarget) {
        unreachable!("no FFmpeg decoder")
    }
    pub fn hardware_name(&self) -> Option<String> {
        None
    }
    pub fn open(
        _data: Vec<u8>,
        _config: &MediaDecoderConfig,
    ) -> Result<(Self, MediaInfo), VideoError> {
        super::ensure_media_loaded()?;
        Err(VideoError::CodecUnavailable(
            "this build has no FFmpeg support".into(),
        ))
    }

    pub fn open_reader<R: Read + Seek + Send + 'static>(
        _reader: R,
        _size: u64,
        _config: &MediaDecoderConfig,
    ) -> Result<(Self, MediaInfo), VideoError> {
        super::ensure_media_loaded()?;
        Err(VideoError::CodecUnavailable(
            "this build has no FFmpeg support".into(),
        ))
    }

    pub fn next_item(&mut self) -> Result<MediaItem<'_>, VideoError> {
        Ok(MediaItem::End)
    }

    pub fn seek(&mut self, _ms: u64) -> Result<(), VideoError> {
        Ok(())
    }
}
