//! Unreliable voice datagram header, flags, and binary codec.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::{ChannelId, PROTOCOL_VERSION, ProtocolError, SessionId, VOICE_DATAGRAM_HEADER_LEN};

/// Encoded Opus packet ready for QUIC datagram transmission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EncodedVoiceFrame {
    pub flags: VoiceFlags,
    pub seq: u32,
    pub timestamp: u32,
    pub opus_payload: Bytes,
}

/// Bitflags carried in the voice datagram header.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct VoiceFlags(u8);

impl VoiceFlags {
    pub const NONE: Self = Self(0);
    /// End-of-talkspurt marker (triggers jitter buffer drain & speaking-LED off).
    pub const END_OF_STREAM: Self = Self(1 << 0);
    /// Discontinuous transmission / comfort-noise frame.
    pub const DTX: Self = Self(1 << 1);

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

/// Fixed-header QUIC unreliable datagram carrying a single Opus voice frame.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceDatagram {
    pub generation: u32,
    pub version: u8,
    pub flags: VoiceFlags,
    pub channel_id: ChannelId,
    pub sender_id: SessionId,
    pub seq: u32,
    pub timestamp: u32,
    pub opus_payload: Bytes,
}

impl VoiceDatagram {
    #[must_use]
    pub fn encode(&self) -> Bytes {
        let mut buf = BytesMut::with_capacity(VOICE_DATAGRAM_HEADER_LEN + self.opus_payload.len());
        buf.put_u8(self.version);
        buf.put_u8(self.flags.bits());
        buf.put_u16(self.channel_id);
        buf.put_u16(self.sender_id);
        buf.put_u32(self.generation);
        buf.put_u32(self.seq);
        buf.put_u32(self.timestamp);
        buf.put_slice(&self.opus_payload);
        buf.freeze()
    }

    pub fn decode(mut raw: Bytes) -> Result<Self, ProtocolError> {
        if raw.len() < VOICE_DATAGRAM_HEADER_LEN {
            return Err(ProtocolError::DatagramTooShort(raw.len()));
        }
        let version = raw.get_u8();
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(version));
        }
        let flags = VoiceFlags::from_bits(raw.get_u8());
        let channel_id = raw.get_u16();
        let sender_id = raw.get_u16();
        let generation = raw.get_u32();
        let seq = raw.get_u32();
        let timestamp = raw.get_u32();
        let opus_payload = raw;

        Ok(Self {
            version,
            flags,
            channel_id,
            sender_id,
            generation,
            seq,
            timestamp,
            opus_payload,
        })
    }
}
