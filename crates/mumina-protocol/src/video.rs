//! Screen-share frame codecs, headers, and metadata.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize};

use crate::{
    ChannelId, MAX_VIDEO_FRAME_BYTES, PROTOCOL_VERSION, ProtocolError, SessionId,
    VIDEO_FRAME_HEADER_LEN,
};

/// Payload encoding used on `StreamKind::VideoTrack` and `StreamKind::ShareAudio`.
///
/// Tags 1 and 2 were the JPEG codecs before v10. They are retired and must never be reused.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
#[repr(u8)]
pub enum VideoCodec {
    /// One H.264 Annex-B access unit per frame (no B-frames). Keyframes are IDR access units
    /// that always carry SPS + PPS so any watcher can start decoding from them.
    H264 = 3,
    /// Screen-share sound: one 48 kHz Opus packet per frame, `width` = channel count,
    /// `height` = 0. Only travels on `StreamKind::ShareAudio`, and every packet decodes on its
    /// own.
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

/// Parsed fixed-size binary header of a `VideoFrame`. The payload length stays last, so stream
/// readers can frame on it without knowing the other fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VideoFrameHeader {
    pub version: u8,
    pub codec: VideoCodec,
    pub flags: VideoFlags,
    pub channel_id: ChannelId,
    pub sender_id: SessionId,
    /// Which share of this presenter the frame belongs to (see [`ScreenShareInfo::generation`]).
    pub generation: u32,
    /// Which picture format of that share (see [`ScreenShareInfo::format_rev`]).
    pub format_rev: u16,
    pub seq: u32,
    pub width: u16,
    pub height: u16,
    /// Presentation time in microseconds on the clock that the pictures and the sound of one
    /// generation share.
    pub timestamp_us: u64,
    pub payload_len: u32,
}

impl VideoFrameHeader {
    #[must_use]
    pub fn encode(&self) -> [u8; VIDEO_FRAME_HEADER_LEN] {
        let mut raw = [0u8; VIDEO_FRAME_HEADER_LEN];
        let mut buf = &mut raw[..];
        buf.put_u8(self.version);
        buf.put_u8(self.codec.as_u8());
        buf.put_u8(self.flags.bits());
        buf.put_u16(self.channel_id);
        buf.put_u16(self.sender_id);
        buf.put_u32(self.generation);
        buf.put_u16(self.format_rev);
        buf.put_u32(self.seq);
        buf.put_u16(self.width);
        buf.put_u16(self.height);
        buf.put_u64(self.timestamp_us);
        buf.put_u32(self.payload_len);
        raw
    }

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
        let generation = slice.get_u32();
        let format_rev = slice.get_u16();
        let seq = slice.get_u32();
        let width = slice.get_u16();
        let height = slice.get_u16();
        let timestamp_us = slice.get_u64();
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
            generation,
            format_rev,
            seq,
            width,
            height,
            timestamp_us,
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
    /// Which share of this presenter the frame belongs to (see [`ScreenShareInfo::generation`]).
    pub generation: u32,
    /// Which picture format of that share (see [`ScreenShareInfo::format_rev`]).
    pub format_rev: u16,
    pub seq: u32,
    pub width: u16,
    pub height: u16,
    /// Presentation time in microseconds on the clock that the pictures and the sound of one
    /// generation share.
    pub timestamp_us: u64,
    pub payload: Bytes,
}

impl VideoFrame {
    #[must_use]
    pub const fn is_keyframe(&self) -> bool {
        self.flags.contains(VideoFlags::KEYFRAME)
    }

    pub fn encode(&self) -> Result<Bytes, ProtocolError> {
        if self.payload.len() > MAX_VIDEO_FRAME_BYTES {
            return Err(ProtocolError::VideoFrameTooLarge {
                size: self.payload.len(),
            });
        }
        let mut buf = BytesMut::with_capacity(VIDEO_FRAME_HEADER_LEN + self.payload.len());
        buf.put_slice(&self.header().encode());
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
        Ok(Self::from_parts(header, raw))
    }

    #[must_use]
    pub fn header(&self) -> VideoFrameHeader {
        VideoFrameHeader {
            version: self.version,
            codec: self.codec,
            flags: self.flags,
            channel_id: self.channel_id,
            sender_id: self.sender_id,
            generation: self.generation,
            format_rev: self.format_rev,
            seq: self.seq,
            width: self.width,
            height: self.height,
            timestamp_us: self.timestamp_us,
            payload_len: self.payload.len() as u32,
        }
    }

    /// Join a header with the `payload_len` bytes that followed it.
    #[must_use]
    pub fn from_parts(header: VideoFrameHeader, payload: Bytes) -> Self {
        Self {
            version: header.version,
            codec: header.codec,
            flags: header.flags,
            channel_id: header.channel_id,
            sender_id: header.sender_id,
            generation: header.generation,
            format_rev: header.format_rev,
            seq: header.seq,
            width: header.width,
            height: header.height,
            timestamp_us: header.timestamp_us,
            payload,
        }
    }

    /// Bytes this frame takes on the wire.
    #[must_use]
    pub fn wire_len(&self) -> usize {
        VIDEO_FRAME_HEADER_LEN + self.payload.len()
    }
}

/// Active screen share metadata announced over `StreamKind::Control`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ScreenShareInfo {
    pub session_id: SessionId,
    pub channel_id: ChannelId,
    pub codec: VideoCodec,
    /// Picked by the presenter for each share it starts. Frames, reports and updates carry it, so
    /// leftovers of an earlier share are recognised in whatever order the streams arrive.
    pub generation: u32,
    /// Goes up by one whenever the picture size or frame rate of the running share changes. The
    /// first frame of a revision is a keyframe with its own parameter sets.
    pub format_rev: u16,
    pub width: u16,
    pub height: u16,
    pub fps: u8,
    pub source_name: String,
    #[serde(default)]
    pub watcher_count: u16,
    /// Encoder implementation label (e.g. `h264_nvenc`, `h264_vaapi`), informational.
    #[serde(default)]
    pub encoder_name: String,
    /// Target bitrate announced by the presenter (0 = unknown).
    #[serde(default)]
    pub bitrate_kbps: u32,
    /// The presenter also sends sound on a `StreamKind::ShareAudio` stream.
    #[serde(default)]
    pub has_audio: bool,
    /// RFC 6381 codec string read from the actual SPS (e.g. `avc1.640033`), once known, for
    /// WebCodecs `VideoDecoder` configuration and decoder capability checks.
    #[serde(default)]
    pub codec_profile: Option<String>,
}
