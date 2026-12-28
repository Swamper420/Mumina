//! Screen-share video frame codecs, headers, JPEG tile codec, and metadata.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize};

use crate::{
    ChannelId, MAX_VIDEO_FRAME_BYTES, MAX_VIDEO_TILES, PROTOCOL_VERSION, ProtocolError, SessionId,
    VIDEO_FRAME_HEADER_LEN,
};

/// Video payload encoding used on `StreamKind::VideoTrack`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum VideoCodec {
    /// Full-frame baseline JPEG.
    Jpeg = 1,
    /// Binary-packed dirty 64x64 JPEG tile deltas against the previous frame.
    JpegTiles = 2,
    /// One H.264 Annex-B access unit per frame (no B-frames). Keyframes are IDR access units
    /// that always carry SPS + PPS so any watcher can start decoding from them.
    H264 = 3,
    /// Screen-share sound (protocol v4): one 48 kHz Opus packet per frame, `width` = channel
    /// count, `height` = 0. Independently decodable, so relays forward it without keyframe
    /// gating; it never reaches the video decoder.
    Opus = 4,
}

impl VideoCodec {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }

    /// True for the screen-share audio track (not a picture).
    #[must_use]
    pub const fn is_audio(self) -> bool {
        matches!(self, Self::Opus)
    }
}

impl TryFrom<u8> for VideoCodec {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            1 => Ok(Self::Jpeg),
            2 => Ok(Self::JpegTiles),
            3 => Ok(Self::H264),
            4 => Ok(Self::Opus),
            other => Err(ProtocolError::UnknownVideoCodec(other)),
        }
    }
}

/// Bitflags carried in the `VideoFrame` header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VideoFlags(u8);

impl VideoFlags {
    pub const NONE: Self = Self(0);
    /// Independent full frame safe as an entry point for newly joined watchers.
    pub const KEYFRAME: Self = Self(1 << 0);
    /// Clean end-of-track marker.
    pub const END_OF_TRACK: Self = Self(1 << 1);

    #[must_use]
    pub const fn from_bits(bits: u8) -> Self {
        Self(bits)
    }

    #[must_use]
    pub const fn bits(self) -> u8 {
        self.0
    }

    #[must_use]
    pub const fn contains(self, other: Self) -> bool {
        (self.0 & other.0) == other.0
    }

    #[must_use]
    pub const fn union(self, other: Self) -> Self {
        Self(self.0 | other.0)
    }
}

/// Parsed 23-byte binary header of a `VideoFrame` on `StreamKind::VideoTrack`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFrameHeader {
    pub version: u8,
    pub codec: VideoCodec,
    pub flags: VideoFlags,
    pub channel_id: ChannelId,
    pub sender_id: SessionId,
    pub seq: u32,
    pub width: u16,
    pub height: u16,
    pub timestamp_ms: u32,
    pub payload_len: u32,
}

impl VideoFrameHeader {
    pub fn decode(raw: &[u8; VIDEO_FRAME_HEADER_LEN]) -> Result<Self, ProtocolError> {
        let mut slice = &raw[..];
        let version = slice.get_u8();
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(version));
        }
        let codec = VideoCodec::try_from(slice.get_u8())?;
        let flags = VideoFlags::from_bits(slice.get_u8());
        let channel_id = slice.get_u16();
        let sender_id = slice.get_u16();
        let seq = slice.get_u32();
        let width = slice.get_u16();
        let height = slice.get_u16();
        let timestamp_ms = slice.get_u32();
        let payload_len = slice.get_u32();

        if payload_len as usize > MAX_VIDEO_FRAME_BYTES {
            return Err(ProtocolError::VideoFrameTooLarge {
                size: payload_len as usize,
            });
        }

        Ok(Self {
            version,
            codec,
            flags,
            channel_id,
            sender_id,
            seq,
            width,
            height,
            timestamp_ms,
            payload_len,
        })
    }
}

/// Framed screen-share video packet transmitted on `StreamKind::VideoTrack`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoFrame {
    pub version: u8,
    pub codec: VideoCodec,
    pub flags: VideoFlags,
    pub channel_id: ChannelId,
    pub sender_id: SessionId,
    pub seq: u32,
    pub width: u16,
    pub height: u16,
    pub timestamp_ms: u32,
    pub payload: Bytes,
}

impl VideoFrame {
    pub fn encode(&self) -> Result<Bytes, ProtocolError> {
        if self.payload.len() > MAX_VIDEO_FRAME_BYTES {
            return Err(ProtocolError::VideoFrameTooLarge {
                size: self.payload.len(),
            });
        }
        let mut buf = BytesMut::with_capacity(VIDEO_FRAME_HEADER_LEN + self.payload.len());
        buf.put_u8(self.version);
        buf.put_u8(self.codec.as_u8());
        buf.put_u8(self.flags.bits());
        buf.put_u16(self.channel_id);
        buf.put_u16(self.sender_id);
        buf.put_u32(self.seq);
        buf.put_u16(self.width);
        buf.put_u16(self.height);
        buf.put_u32(self.timestamp_ms);
        buf.put_u32(self.payload.len() as u32);
        buf.put_slice(&self.payload);
        Ok(buf.freeze())
    }

    pub fn decode(mut raw: Bytes) -> Result<Self, ProtocolError> {
        if raw.len() < VIDEO_FRAME_HEADER_LEN {
            return Err(ProtocolError::VideoFrameTooShort(raw.len()));
        }
        let header_arr: [u8; VIDEO_FRAME_HEADER_LEN] = raw[..VIDEO_FRAME_HEADER_LEN]
            .try_into()
            .expect("slice length checked");
        let header = VideoFrameHeader::decode(&header_arr)?;
        raw.advance(VIDEO_FRAME_HEADER_LEN);
        let expected = header.payload_len as usize;
        if raw.len() != expected {
            return Err(ProtocolError::InvalidVideoPayload(format!(
                "expected {expected} payload bytes, got {}",
                raw.len()
            )));
        }
        Ok(Self {
            version: header.version,
            codec: header.codec,
            flags: header.flags,
            channel_id: header.channel_id,
            sender_id: header.sender_id,
            seq: header.seq,
            width: header.width,
            height: header.height,
            timestamp_ms: header.timestamp_ms,
            payload: raw,
        })
    }
}

/// A single dirty JPEG tile inside a `VideoCodec::JpegTiles` payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VideoTile {
    pub x: u16,
    pub y: u16,
    pub width: u16,
    pub height: u16,
    pub jpeg_payload: Bytes,
}

/// Pack dirty JPEG tiles into the wire payload for `VideoCodec::JpegTiles`.
pub fn encode_jpeg_tiles(tiles: &[VideoTile]) -> Result<Bytes, ProtocolError> {
    if tiles.len() > MAX_VIDEO_TILES {
        return Err(ProtocolError::InvalidVideoPayload(format!(
            "too many tiles: {} > {MAX_VIDEO_TILES}",
            tiles.len()
        )));
    }
    let total_bytes: usize = 2 + tiles
        .iter()
        .map(|t| 12 + t.jpeg_payload.len())
        .sum::<usize>();
    if total_bytes > MAX_VIDEO_FRAME_BYTES {
        return Err(ProtocolError::VideoFrameTooLarge { size: total_bytes });
    }
    let mut buf = BytesMut::with_capacity(total_bytes);
    buf.put_u16(tiles.len() as u16);
    for tile in tiles {
        buf.put_u16(tile.x);
        buf.put_u16(tile.y);
        buf.put_u16(tile.width);
        buf.put_u16(tile.height);
        buf.put_u32(tile.jpeg_payload.len() as u32);
        buf.put_slice(&tile.jpeg_payload);
    }
    Ok(buf.freeze())
}

/// Unpack and bounds-validate dirty JPEG tiles from a `VideoCodec::JpegTiles` payload.
pub fn decode_jpeg_tiles(
    mut payload: Bytes,
    frame_width: u16,
    frame_height: u16,
) -> Result<Vec<VideoTile>, ProtocolError> {
    if payload.len() < 2 {
        return Err(ProtocolError::InvalidVideoPayload(
            "tile payload shorter than 2-byte count".to_string(),
        ));
    }
    let count = usize::from(payload.get_u16());
    if count > MAX_VIDEO_TILES {
        return Err(ProtocolError::InvalidVideoPayload(format!(
            "tile count {count} exceeds limit {MAX_VIDEO_TILES}"
        )));
    }
    let mut tiles = Vec::with_capacity(count);
    for idx in 0..count {
        if payload.len() < 12 {
            return Err(ProtocolError::InvalidVideoPayload(format!(
                "truncated tile header at index {idx}"
            )));
        }
        let x = payload.get_u16();
        let y = payload.get_u16();
        let width = payload.get_u16();
        let height = payload.get_u16();
        let len = payload.get_u32() as usize;
        if width == 0 || height == 0 {
            return Err(ProtocolError::InvalidVideoPayload(format!(
                "zero-sized tile at index {idx}"
            )));
        }
        if u32::from(x) + u32::from(width) > u32::from(frame_width)
            || u32::from(y) + u32::from(height) > u32::from(frame_height)
        {
            return Err(ProtocolError::InvalidVideoPayload(format!(
                "tile {idx} ({x},{y} {width}x{height}) out of frame bounds ({frame_width}x{frame_height})"
            )));
        }
        if payload.len() < len {
            return Err(ProtocolError::InvalidVideoPayload(format!(
                "truncated tile payload at index {idx}: need {len}, have {}",
                payload.len()
            )));
        }
        let jpeg_payload = payload.split_to(len);
        tiles.push(VideoTile {
            x,
            y,
            width,
            height,
            jpeg_payload,
        });
    }
    if !payload.is_empty() {
        return Err(ProtocolError::InvalidVideoPayload(format!(
            "unexpected trailing bytes in tile payload: {}",
            payload.len()
        )));
    }
    Ok(tiles)
}

/// Active screen share metadata announced over `StreamKind::Control`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenShareInfo {
    pub session_id: SessionId,
    pub channel_id: ChannelId,
    pub codec: VideoCodec,
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    pub source_name: String,
    #[serde(default)]
    pub watcher_count: u16,
    /// Encoder implementation label (e.g. `h264_nvenc`, `h264_vaapi`, `jpeg`), informational.
    #[serde(default)]
    pub encoder_name: String,
    /// Target bitrate announced by the presenter (0 = unknown / quality-based codec).
    #[serde(default)]
    pub bitrate_kbps: u32,
    /// The presenter also sends sound (`VideoCodec::Opus` frames on the same track).
    #[serde(default)]
    pub has_audio: bool,
    /// Optional RFC 6381 codec profile string (e.g. `avc1.42E01E`, `avc1.640028`) for WebCodecs
    /// `VideoDecoder` configuration on browser/iOS watchers.
    #[serde(default)]
    pub codec_profile: Option<String>,
}
