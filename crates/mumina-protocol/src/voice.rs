//! Unreliable voice datagram header, flags, and binary codec.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::{ChannelId, PROTOCOL_VERSION, ProtocolError, SessionId, VOICE_DATAGRAM_HEADER_LEN};

/// Payload size of a `StreamKind::VoiceBind` request: `session_id (u16 BE)` + `voice_token ([u8; 16])`.
pub const VOICE_BIND_PAYLOAD_LEN: usize = 2 + 16;

/// Single-byte response on `StreamKind::VoiceBind` confirming the audio-only connection is bound.
pub const VOICE_BIND_OK: u8 = 0x01;

/// Single-byte response on `StreamKind::VoiceBind` rejecting an invalid/expired token.
pub const VOICE_BIND_ERR: u8 = 0x00;

/// Maximum number of redundant prior frames carried in one `VoiceFlags::HAS_RED` datagram.
pub const MAX_RED_ENTRIES: usize = 2;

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
    /// Payload begins with a RED redundancy block (`[red_count: u8]` + prior frames) before the
    /// primary Opus payload.
    pub const HAS_RED: Self = Self(1 << 2);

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

    #[must_use]
    pub const fn without(self, other: Self) -> Self {
        Self(self.0 & !other.0)
    }
}

/// One redundant prior Opus frame piggybacked inside a `VoiceFlags::HAS_RED` datagram.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RedEntry {
    /// Positive sequence distance before the primary packet (`1` = `seq - 1`, `2` = `seq - 2`).
    pub seq_offset: u8,
    /// Original flags of the redundant frame (excluding `HAS_RED`).
    pub flags: VoiceFlags,
    /// Raw Opus bytes of the redundant frame.
    pub payload: Bytes,
}

/// Pack `red_entries` (up to [`MAX_RED_ENTRIES`]) ahead of `primary` into one RED payload.
///
/// Format:
/// ```text
/// [red_count: u8]
/// repeat red_count:
///   [seq_offset: u8] [flags: u8] [len: u16 BE] [opus_bytes: len]
/// [primary_opus_bytes: remaining]
/// ```
/// Returns `primary` unchanged (caller should NOT set `VoiceFlags::HAS_RED`) when `red_entries`
/// is empty.
#[must_use]
pub fn encode_red_payload(primary: &Bytes, red_entries: &[RedEntry]) -> Bytes {
    let mut valid = [None; MAX_RED_ENTRIES];
    let mut count = 0usize;
    for entry in red_entries {
        if count >= MAX_RED_ENTRIES {
            break;
        }
        if entry.seq_offset == 0 || entry.payload.len() > usize::from(u16::MAX) {
            continue;
        }
        valid[count] = Some(entry);
        count += 1;
    }
    if count == 0 {
        return primary.clone();
    }
    let extra: usize = 1 + valid[..count]
        .iter()
        .flatten()
        .map(|e| 4 + e.payload.len())
        .sum::<usize>();
    let mut buf = BytesMut::with_capacity(extra + primary.len());
    buf.put_u8(count as u8);
    for entry in valid[..count].iter().flatten() {
        let len = entry.payload.len() as u16;
        buf.put_u8(entry.seq_offset);
        buf.put_u8(entry.flags.bits() & !VoiceFlags::HAS_RED.bits());
        buf.put_u16(len);
        buf.put_slice(&entry.payload);
    }
    buf.put_slice(primary);
    buf.freeze()
}

/// Unpack a `VoiceDatagram` payload into `(primary_opus_payload, redundant_entries)`.
///
/// When `flags` does not contain [`VoiceFlags::HAS_RED`], returns `(payload, Vec::new())` with
/// zero allocation. Malformed RED blocks return [`ProtocolError::DatagramTooShort`].
pub fn decode_red_payload(
    flags: VoiceFlags,
    mut payload: Bytes,
) -> Result<(Bytes, Vec<RedEntry>), ProtocolError> {
    if !flags.contains(VoiceFlags::HAS_RED) {
        return Ok((payload, Vec::new()));
    }
    if payload.is_empty() {
        return Err(ProtocolError::DatagramTooShort(0));
    }
    let count = usize::from(payload.get_u8());
    if count == 0 || count > MAX_RED_ENTRIES {
        return Err(ProtocolError::DatagramTooShort(payload.len()));
    }
    let mut entries = Vec::with_capacity(count);
    for _ in 0..count {
        if payload.len() < 4 {
            return Err(ProtocolError::DatagramTooShort(payload.len()));
        }
        let seq_offset = payload.get_u8();
        let entry_flags = VoiceFlags::from_bits(payload.get_u8() & !VoiceFlags::HAS_RED.bits());
        let len = usize::from(payload.get_u16());
        if seq_offset == 0 || payload.len() < len {
            return Err(ProtocolError::DatagramTooShort(payload.len()));
        }
        let entry_payload = payload.split_to(len);
        entries.push(RedEntry {
            seq_offset,
            flags: entry_flags,
            payload: entry_payload,
        });
    }
    Ok((payload, entries))
}

/// Stateful sender-side RED bundler that piggybacks up to `depth` (`0..=2`) prior Opus frames
/// onto each outgoing `EncodedVoiceFrame` while respecting the datagram payload size limit.
#[derive(Debug, Default, Clone)]
pub struct RedBundler {
    /// Recent frames, newest first: `(seq, flags, primary_opus_payload)`.
    history: [Option<(u32, VoiceFlags, Bytes)>; MAX_RED_ENTRIES],
}

impl RedBundler {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Clear retained frames (call on channel switch or encoder generation restart).
    pub fn reset(&mut self) {
        self.history = [None, None];
    }

    /// Bundle up to `depth` prior frames ahead of `frame`, trimming oldest redundant copies if
    /// needed so the resulting payload fits within `max_payload_bytes`.
    #[must_use]
    pub fn bundle(
        &mut self,
        frame: EncodedVoiceFrame,
        depth: u8,
        max_payload_bytes: usize,
    ) -> EncodedVoiceFrame {
        let primary_flags = frame.flags.without(VoiceFlags::HAS_RED);
        let primary_payload = frame.opus_payload;
        let want = usize::from(depth).min(MAX_RED_ENTRIES);

        let mut red_entries = Vec::with_capacity(want);
        if want > 0 && primary_payload.len() < max_payload_bytes {
            // 1 byte for `red_count` + primary length; each entry adds 4 + payload.len().
            let mut used = 1usize.saturating_add(primary_payload.len());
            for slot in self.history.iter().flatten() {
                if red_entries.len() >= want {
                    break;
                }
                let (prev_seq, prev_flags, prev_payload) = slot;
                let offset = frame.seq.wrapping_sub(*prev_seq);
                if (1..=8).contains(&offset) {
                    let entry_cost = 4usize.saturating_add(prev_payload.len());
                    if used.saturating_add(entry_cost) <= max_payload_bytes {
                        used = used.saturating_add(entry_cost);
                        red_entries.push(RedEntry {
                            seq_offset: offset as u8,
                            flags: *prev_flags,
                            payload: prev_payload.clone(),
                        });
                    }
                }
            }
        }

        // Record the primary frame for the next packet; EOS clears history after bundling so the
        // tail packet still protects the frame before it while the next talkspurt starts fresh.
        if primary_flags.contains(VoiceFlags::END_OF_STREAM) {
            self.reset();
        } else {
            self.history[1] = self.history[0].take();
            self.history[0] = Some((frame.seq, primary_flags, primary_payload.clone()));
        }

        if red_entries.is_empty() {
            EncodedVoiceFrame {
                flags: primary_flags,
                seq: frame.seq,
                timestamp: frame.timestamp,
                opus_payload: primary_payload,
            }
        } else {
            EncodedVoiceFrame {
                flags: primary_flags.union(VoiceFlags::HAS_RED),
                seq: frame.seq,
                timestamp: frame.timestamp,
                opus_payload: encode_red_payload(&primary_payload, &red_entries),
            }
        }
    }
}

/// Fixed-header QUIC unreliable datagram carrying a single Opus voice frame (optionally with RED).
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

    /// Inspect a raw wire datagram's version and `channel_id` without decoding the payload.
    pub fn peek_channel(raw: &[u8]) -> Result<ChannelId, ProtocolError> {
        if raw.len() < VOICE_DATAGRAM_HEADER_LEN {
            return Err(ProtocolError::DatagramTooShort(raw.len()));
        }
        let version = raw[0];
        if version != PROTOCOL_VERSION {
            return Err(ProtocolError::UnsupportedVersion(version));
        }
        Ok(u16::from_be_bytes([raw[2], raw[3]]))
    }

    /// Overwrite `sender_id` in-place on a validated wire datagram buffer.
    pub fn stamp_sender_id(raw: &mut [u8], sender_id: SessionId) {
        if raw.len() >= VOICE_DATAGRAM_HEADER_LEN {
            raw[4..6].copy_from_slice(&sender_id.to_be_bytes());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encode_red_skips_zero_offset_and_oversized_entries() {
        let huge = vec![0xAAu8; usize::from(u16::MAX) + 1];
        let entries = [
            RedEntry {
                seq_offset: 0,
                flags: VoiceFlags::from_bits(0),
                payload: Bytes::from_static(b"bad-offset"),
            },
            RedEntry {
                seq_offset: 1,
                flags: VoiceFlags::from_bits(0),
                payload: Bytes::from(huge),
            },
            RedEntry {
                seq_offset: 2,
                flags: VoiceFlags::from_bits(0),
                payload: Bytes::from_static(b"ok"),
            },
        ];
        let primary_in = Bytes::from_static(b"primary");
        let encoded = encode_red_payload(&primary_in, &entries);
        let (primary, decoded) =
            decode_red_payload(VoiceFlags::HAS_RED, encoded).expect("decode red");
        assert_eq!(primary.as_ref(), b"primary");
        assert_eq!(decoded.len(), 1);
        assert_eq!(decoded[0].seq_offset, 2);
        assert_eq!(decoded[0].payload.as_ref(), b"ok");
    }
}
