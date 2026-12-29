//! Upload test before a screen share (`StreamKind::VideoProbe`).
//!
//! The client opens the stream with a CBOR [`ProbeStart`]. Once the server answers
//! [`ProbeReply::Accepted`], the client sends paced binary records: a fixed header followed by
//! `payload_len` bytes that the server counts and throws away. The server reports every
//! [`PROBE_REPORT_INTERVAL_MS`] what arrived. Nothing is captured, stored or forwarded.

use bytes::{Buf, BufMut};
use serde::{Deserialize, Serialize};

use crate::ProtocolError;

/// Version of the measuring procedure. Results of another version are not comparable.
pub const PROBE_VERSION: u16 = 1;

/// Fixed binary header length (bytes) of a probe record.
pub const PROBE_RECORD_HEADER_LEN: usize = 19;

/// Largest payload of one probe record. Keyframe-sized bursts are split into several.
pub const MAX_PROBE_RECORD_BYTES: usize = 64 * 1024;

/// Most bytes (headers included) one probe may send.
pub const MAX_PROBE_BYTES: u64 = 40 * 1024 * 1024;

/// Longest a probe may run.
pub const MAX_PROBE_DURATION_MS: u64 = 10_000;

/// How often the server reports.
pub const PROBE_REPORT_INTERVAL_MS: u64 = 250;

/// First message of the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProbeStart {
    /// Picked by the client, repeated in every reply.
    pub probe_id: u32,
    pub version: u16,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ProbeRecordKind {
    /// Payload that counts towards the measurement.
    Sample = 1,
    /// The client is done. No payload. The server answers [`ProbeReply::Finished`].
    Finish = 2,
    /// The client gave up. No payload and no answer.
    Cancel = 3,
}

impl TryFrom<u8> for ProbeRecordKind {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, ProtocolError> {
        match value {
            1 => Ok(Self::Sample),
            2 => Ok(Self::Finish),
            3 => Ok(Self::Cancel),
            other => Err(ProtocolError::InvalidProbeRecord(format!(
                "unknown kind {other}"
            ))),
        }
    }
}

/// Header of one client record.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ProbeRecordHeader {
    pub kind: ProbeRecordKind,
    /// Which rate step the record belongs to. Never goes down.
    pub step: u16,
    /// Goes up by one with every record.
    pub seq: u32,
    /// When the client handed the record to the transport, on its own monotonic clock.
    pub sent_us: u64,
    pub payload_len: u32,
}

impl ProbeRecordHeader {
    #[must_use]
    pub fn encode(&self) -> [u8; PROBE_RECORD_HEADER_LEN] {
        let mut raw = [0u8; PROBE_RECORD_HEADER_LEN];
        let mut buf = &mut raw[..];
        buf.put_u8(self.kind as u8);
        buf.put_u16(self.step);
        buf.put_u32(self.seq);
        buf.put_u64(self.sent_us);
        buf.put_u32(self.payload_len);
        raw
    }

    pub fn decode(raw: &[u8; PROBE_RECORD_HEADER_LEN]) -> Result<Self, ProtocolError> {
        let mut buf = &raw[..];
        let kind = ProbeRecordKind::try_from(buf.get_u8())?;
        let header = Self {
            kind,
            step: buf.get_u16(),
            seq: buf.get_u32(),
            sent_us: buf.get_u64(),
            payload_len: buf.get_u32(),
        };
        let len = header.payload_len as usize;
        if len > MAX_PROBE_RECORD_BYTES || (kind != ProbeRecordKind::Sample && len != 0) {
            return Err(ProtocolError::InvalidProbeRecord(format!(
                "{kind:?} with {len} payload bytes"
            )));
        }
        Ok(header)
    }
}

/// Why the server does not run a probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeRefusal {
    /// This account is already testing.
    AlreadyRunning,
    /// Others are testing right now.
    ServerBusy,
    /// This account tested a moment ago.
    Cooldown,
    /// Client and server measure differently.
    Version,
}

/// Server -> client messages of a probe.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProbeReply {
    Accepted {
        probe_id: u32,
    },
    Refused {
        probe_id: u32,
        reason: ProbeRefusal,
        retry_after_ms: u32,
    },
    /// What arrived so far. All totals are since the first record.
    Report {
        probe_id: u32,
        /// Step and sequence number of the last complete record.
        step: u16,
        last_seq: u32,
        /// Complete records, headers included.
        received_bytes: u64,
        /// The part of `received_bytes` that belongs to `step`.
        step_bytes: u64,
        /// Server time between the first record of `step` and the last one received.
        step_elapsed_us: u64,
        /// Server time since the first record of the probe.
        elapsed_us: u64,
        /// Largest and median one-way delay growth over the best seen, among the records since the
        /// report before. A lone peak over a low median is a retransmission, not a queue.
        peak_delay_us: u32,
        median_delay_us: u32,
    },
    /// Final totals after [`ProbeRecordKind::Finish`].
    Finished {
        probe_id: u32,
        received_bytes: u64,
        elapsed_us: u64,
    },
    /// The server ended the probe at one of its limits. Totals as in `Finished`.
    LimitReached {
        probe_id: u32,
        received_bytes: u64,
        elapsed_us: u64,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode_cbor_payload, encode_cbor_frame};

    #[test]
    fn record_headers_round_trip_and_reject_impossible_lengths() {
        let header = ProbeRecordHeader {
            kind: ProbeRecordKind::Sample,
            step: 3,
            seq: 77,
            sent_us: 1_234_567_890_123,
            payload_len: MAX_PROBE_RECORD_BYTES as u32,
        };
        assert_eq!(ProbeRecordHeader::decode(&header.encode()).unwrap(), header);
        let decode = |kind, payload_len| {
            ProbeRecordHeader::decode(
                &ProbeRecordHeader {
                    kind,
                    payload_len,
                    ..header
                }
                .encode(),
            )
        };
        assert!(decode(ProbeRecordKind::Sample, MAX_PROBE_RECORD_BYTES as u32 + 1).is_err());
        assert!(decode(ProbeRecordKind::Finish, 1).is_err());
        assert!(decode(ProbeRecordKind::Cancel, 0).is_ok());
        let mut raw = header.encode();
        raw[0] = 9;
        assert!(ProbeRecordHeader::decode(&raw).is_err());
    }

    #[test]
    fn replies_round_trip() {
        let replies = [
            ProbeReply::Accepted { probe_id: 5 },
            ProbeReply::Refused {
                probe_id: 5,
                reason: ProbeRefusal::ServerBusy,
                retry_after_ms: 4_000,
            },
            ProbeReply::Report {
                probe_id: 5,
                step: 2,
                last_seq: 90,
                received_bytes: 1 << 40,
                step_bytes: 10,
                step_elapsed_us: 11,
                elapsed_us: 12,
                peak_delay_us: 13,
                median_delay_us: 1,
            },
            ProbeReply::Finished {
                probe_id: 5,
                received_bytes: 7,
                elapsed_us: 8,
            },
        ];
        for reply in replies {
            let frame = encode_cbor_frame(&reply).unwrap();
            assert_eq!(
                decode_cbor_payload::<ProbeReply>(&frame[4..]).unwrap(),
                reply
            );
        }
    }
}
