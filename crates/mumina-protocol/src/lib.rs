//! Pure wire types, binary voice datagram codec, and CBOR control/chat framing.
//!
//! Boundary invariant: this crate performs ZERO I/O and never depends on `tokio`.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;

/// Current Mumina wire protocol version.
pub const PROTOCOL_VERSION: u8 = 1;

/// ALPN identifier negotiated over QUIC / TLS 1.3.
pub const ALPN_PROTOCOL: &[u8] = b"mumina/1";

/// Fixed binary header length (bytes) for unreliable voice datagrams.
pub const VOICE_DATAGRAM_HEADER_LEN: usize = 14;

/// Maximum serialized length (bytes) for a single CBOR control/chat frame.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024; // 1 MiB

/// Maximum UTF-8 byte length of a single chat message body.
pub const MAX_CHAT_BODY_BYTES: usize = 16 * 1024; // 16 KiB

/// Maximum character length of a channel name.
pub const MAX_CHANNEL_NAME_CHARS: usize = 48;

/// Maximum character length of a channel description.
pub const MAX_CHANNEL_DESCRIPTION_CHARS: usize = 200;

/// Ephemeral per-connection numeric ID stamped on voice datagrams by the server.
pub type SessionId = u16;

/// Channel identifier.
pub type ChannelId = u16;

/// Stable 32-byte Ed25519 client public key.
pub type PublicKeyBytes = [u8; 32];

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("unknown stream kind byte: 0x{0:02x}")]
    UnknownStreamKind(u8),
    #[error("voice datagram too short: got {0} bytes, need at least {VOICE_DATAGRAM_HEADER_LEN}")]
    DatagramTooShort(usize),
    #[error("unsupported protocol version: {0} (expected {PROTOCOL_VERSION})")]
    UnsupportedVersion(u8),
    #[error("frame exceeds maximum size ({size} > {MAX_FRAME_BYTES})")]
    FrameTooLarge { size: usize },
    #[error("CBOR serialization failed: {0}")]
    CborEncode(String),
    #[error("CBOR deserialization failed: {0}")]
    CborDecode(String),
}

/// First byte on every QUIC stream identifies its logical protocol handler.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[repr(u8)]
pub enum StreamKind {
    Control = 0x01,
    Chat = 0x02,
    MediaUpload = 0x03,
    MediaDownload = 0x04,
    /// Reserved for Milestone 6 screensharing.
    VideoTrack = 0x10,
}

impl StreamKind {
    #[must_use]
    pub const fn as_u8(self) -> u8 {
        self as u8
    }
}

impl TryFrom<u8> for StreamKind {
    type Error = ProtocolError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0x01 => Ok(Self::Control),
            0x02 => Ok(Self::Chat),
            0x03 => Ok(Self::MediaUpload),
            0x04 => Ok(Self::MediaDownload),
            0x10 => Ok(Self::VideoTrack),
            other => Err(ProtocolError::UnknownStreamKind(other)),
        }
    }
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
        let seq = raw.get_u32();
        let timestamp = raw.get_u32();
        let opus_payload = raw;

        Ok(Self {
            version,
            flags,
            channel_id,
            sender_id,
            seq,
            timestamp,
            opus_payload,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelInfo {
    pub id: ChannelId,
    pub name: String,
    pub description: String,
    pub is_default: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PeerInfo {
    pub session_id: SessionId,
    pub pubkey: PublicKeyBytes,
    pub nickname: String,
    pub channel_id: Option<ChannelId>,
    pub self_muted: bool,
    pub self_deafened: bool,
    pub server_muted: bool,
    pub is_admin: bool,
}

/// Control messages exchanged on `StreamKind::Control`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ControlMessage {
    ServerHello {
        protocol_version: u8,
        server_name: String,
        nonce: [u8; 32],
        max_upload_bytes: u64,
    },
    ClientAuth {
        pubkey: PublicKeyBytes,
        nickname: String,
        password: Option<String>,
        signature: Vec<u8>,
    },
    AuthOk {
        session_id: SessionId,
        is_admin: bool,
        channels: Vec<ChannelInfo>,
        peers: Vec<PeerInfo>,
    },
    AuthErr {
        reason: String,
    },
    JoinChannel {
        channel_id: Option<ChannelId>,
    },
    CreateChannel {
        name: String,
        description: String,
    },
    UpdateChannel {
        channel_id: ChannelId,
        name: String,
        description: String,
    },
    DeleteChannel {
        channel_id: ChannelId,
    },
    ChannelCreated(ChannelInfo),
    ChannelUpdated(ChannelInfo),
    ChannelDeleted {
        channel_id: ChannelId,
    },
    ControlError {
        message: String,
    },
    VoiceStateUpdate {
        self_muted: bool,
        self_deafened: bool,
    },
    PeerJoined(PeerInfo),
    PeerUpdated(PeerInfo),
    PeerLeft {
        session_id: SessionId,
    },
    Ping {
        nonce: u64,
    },
    Pong {
        nonce: u64,
    },
}

/// Chat messages exchanged on `StreamKind::Chat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatFrame {
    SendMessage {
        channel_id: ChannelId,
        body: String,
        attachment_id: Option<String>,
    },
    EditMessage {
        message_id: i64,
        body: String,
    },
    DeleteMessage {
        message_id: i64,
    },
    FetchHistory {
        request_id: u64,
        channel_id: ChannelId,
        before_id: Option<i64>,
        limit: u16,
    },
    MessageBroadcast(ChatMessageDto),
    MessageUpdated(ChatMessageDto),
    MessageDeleted {
        channel_id: ChannelId,
        message_id: i64,
        deleted_at_unix_ms: i64,
    },
    HistoryPage {
        request_id: u64,
        channel_id: ChannelId,
        messages: Vec<ChatMessageDto>,
        has_more: bool,
    },
    Error {
        request_id: Option<u64>,
        message: String,
    },
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageDto {
    pub id: i64,
    pub channel_id: ChannelId,
    pub sender_pubkey: PublicKeyBytes,
    pub sender_nickname: String,
    pub created_at_unix_ms: i64,
    #[serde(default)]
    pub edited_at_unix_ms: Option<i64>,
    #[serde(default)]
    pub deleted_at_unix_ms: Option<i64>,
    pub body: String,
    pub attachment: Option<AttachmentMetaDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentMetaDto {
    pub media_id: String,
    pub filename: String,
    pub mime_type: String,
    pub byte_len: u64,
}

/// Request header sent at the start of `StreamKind::MediaUpload`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaUploadRequest {
    pub channel_id: ChannelId,
    pub filename: String,
    pub mime_type: String,
    pub byte_len: u64,
    pub content_sha256: [u8; 32],
}

/// Response written by the server at the end of `StreamKind::MediaUpload`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaUploadResponse {
    Ok(AttachmentMetaDto),
    Err { reason: String },
}

/// Request header sent at the start of `StreamKind::MediaDownload`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaDownloadRequest {
    pub media_id: String,
}

/// Response header written by the server before streaming plaintext bytes on `StreamKind::MediaDownload`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaDownloadResponse {
    Ok {
        meta: AttachmentMetaDto,
        content_sha256: [u8; 32],
    },
    Err {
        reason: String,
    },
}

/// Encode any serde value as a 4-byte big-endian length-prefixed CBOR frame.
pub fn encode_cbor_frame<T: Serialize>(value: &T) -> Result<Vec<u8>, ProtocolError> {
    let mut payload = Vec::new();
    ciborium::into_writer(value, &mut payload)
        .map_err(|e| ProtocolError::CborEncode(e.to_string()))?;
    if payload.len() > MAX_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge {
            size: payload.len(),
        });
    }
    let mut out = Vec::with_capacity(4 + payload.len());
    out.extend_from_slice(&(payload.len() as u32).to_be_bytes());
    out.extend_from_slice(&payload);
    Ok(out)
}

/// Decode a CBOR payload (without its 4-byte length prefix).
pub fn decode_cbor_payload<T: DeserializeOwned>(payload: &[u8]) -> Result<T, ProtocolError> {
    if payload.len() > MAX_FRAME_BYTES {
        return Err(ProtocolError::FrameTooLarge {
            size: payload.len(),
        });
    }
    ciborium::from_reader(payload).map_err(|e| ProtocolError::CborDecode(e.to_string()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn voice_datagram_round_trip() {
        let original = VoiceDatagram {
            version: PROTOCOL_VERSION,
            flags: VoiceFlags::END_OF_STREAM.union(VoiceFlags::DTX),
            channel_id: 3,
            sender_id: 42,
            seq: 123_456,
            timestamp: 960 * 100,
            opus_payload: Bytes::from_static(&[0xde, 0xad, 0xbe, 0xef]),
        };

        let encoded = original.encode();
        assert_eq!(encoded.len(), VOICE_DATAGRAM_HEADER_LEN + 4);

        let decoded = VoiceDatagram::decode(encoded).expect("valid datagram");
        assert_eq!(decoded, original);
        assert!(decoded.flags.contains(VoiceFlags::END_OF_STREAM));
        assert!(decoded.flags.contains(VoiceFlags::DTX));
    }

    #[test]
    fn voice_datagram_rejects_short_and_wrong_version() {
        assert!(matches!(
            VoiceDatagram::decode(Bytes::from_static(&[1, 0, 0])),
            Err(ProtocolError::DatagramTooShort(3))
        ));

        let mut bad_ver = vec![99u8; VOICE_DATAGRAM_HEADER_LEN + 2];
        bad_ver[0] = 99;
        assert!(matches!(
            VoiceDatagram::decode(Bytes::from(bad_ver)),
            Err(ProtocolError::UnsupportedVersion(99))
        ));
    }

    #[test]
    fn stream_kind_round_trip() {
        for kind in [
            StreamKind::Control,
            StreamKind::Chat,
            StreamKind::MediaUpload,
            StreamKind::MediaDownload,
            StreamKind::VideoTrack,
        ] {
            assert_eq!(StreamKind::try_from(kind.as_u8()).unwrap(), kind);
        }
        assert!(StreamKind::try_from(0xff).is_err());
    }

    #[test]
    fn control_message_cbor_round_trip() {
        let msg = ControlMessage::ServerHello {
            protocol_version: PROTOCOL_VERSION,
            server_name: "Mumina Private".to_string(),
            nonce: [7u8; 32],
            max_upload_bytes: 25 * 1024 * 1024,
        };
        let frame = encode_cbor_frame(&msg).expect("encode");
        let len = u32::from_be_bytes(frame[..4].try_into().unwrap()) as usize;
        assert_eq!(len, frame.len() - 4);
        let decoded: ControlMessage = decode_cbor_payload(&frame[4..]).expect("decode");
        assert_eq!(decoded, msg);
    }

    #[test]
    fn chat_and_media_frames_cbor_round_trip() {
        let dto = ChatMessageDto {
            id: 42,
            channel_id: 1,
            sender_pubkey: [5u8; 32],
            sender_nickname: "Alice".to_string(),
            created_at_unix_ms: 1_700_000_000_000,
            edited_at_unix_ms: Some(1_700_000_010_000),
            deleted_at_unix_ms: None,
            body: "hello encrypted world".to_string(),
            attachment: Some(AttachmentMetaDto {
                media_id: "0123456789abcdef0123456789abcdef".to_string(),
                filename: "screenshot.png".to_string(),
                mime_type: "image/png".to_string(),
                byte_len: 12_345,
            }),
        };

        let frames = [
            ChatFrame::SendMessage {
                channel_id: 1,
                body: "hi".to_string(),
                attachment_id: None,
            },
            ChatFrame::EditMessage {
                message_id: 42,
                body: "edited".to_string(),
            },
            ChatFrame::DeleteMessage { message_id: 42 },
            ChatFrame::FetchHistory {
                request_id: 99,
                channel_id: 1,
                before_id: Some(50),
                limit: 30,
            },
            ChatFrame::MessageBroadcast(dto.clone()),
            ChatFrame::MessageUpdated(dto.clone()),
            ChatFrame::MessageDeleted {
                channel_id: 1,
                message_id: 42,
                deleted_at_unix_ms: 1_700_000_020_000,
            },
            ChatFrame::HistoryPage {
                request_id: 99,
                channel_id: 1,
                messages: vec![dto.clone()],
                has_more: true,
            },
            ChatFrame::Error {
                request_id: Some(99),
                message: "nope".to_string(),
            },
        ];

        for frame in frames {
            let encoded = encode_cbor_frame(&frame).expect("encode chat frame");
            let decoded: ChatFrame = decode_cbor_payload(&encoded[4..]).expect("decode chat frame");
            assert_eq!(decoded, frame);
        }

        let up_req = MediaUploadRequest {
            channel_id: 1,
            filename: "photo.jpg".to_string(),
            mime_type: "image/jpeg".to_string(),
            byte_len: 1024,
            content_sha256: [0xAB; 32],
        };
        let enc_up_req = encode_cbor_frame(&up_req).expect("encode up_req");
        let dec_up_req: MediaUploadRequest =
            decode_cbor_payload(&enc_up_req[4..]).expect("decode up_req");
        assert_eq!(dec_up_req, up_req);

        let up_resp = MediaUploadResponse::Ok(dto.attachment.clone().unwrap());
        let enc_up_resp = encode_cbor_frame(&up_resp).expect("encode up_resp");
        let dec_up_resp: MediaUploadResponse =
            decode_cbor_payload(&enc_up_resp[4..]).expect("decode up_resp");
        assert_eq!(dec_up_resp, up_resp);

        let dl_req = MediaDownloadRequest {
            media_id: "0123456789abcdef0123456789abcdef".to_string(),
        };
        let enc_dl_req = encode_cbor_frame(&dl_req).expect("encode dl_req");
        let dec_dl_req: MediaDownloadRequest =
            decode_cbor_payload(&enc_dl_req[4..]).expect("decode dl_req");
        assert_eq!(dec_dl_req, dl_req);

        let dl_resp = MediaDownloadResponse::Ok {
            meta: dto.attachment.unwrap(),
            content_sha256: [0xCD; 32],
        };
        let enc_dl_resp = encode_cbor_frame(&dl_resp).expect("encode dl_resp");
        let dec_dl_resp: MediaDownloadResponse =
            decode_cbor_payload(&enc_dl_resp[4..]).expect("decode dl_resp");
        assert_eq!(dec_dl_resp, dl_resp);
    }

    #[test]
    fn channel_crud_control_messages_round_trip() {
        let msgs = [
            ControlMessage::CreateChannel {
                name: "Gaming".to_string(),
                description: "Late night games".to_string(),
            },
            ControlMessage::UpdateChannel {
                channel_id: 3,
                name: "Gaming 2".to_string(),
                description: "Updated".to_string(),
            },
            ControlMessage::DeleteChannel { channel_id: 3 },
            ControlMessage::ChannelCreated(ChannelInfo {
                id: 3,
                name: "Gaming".to_string(),
                description: "Late night games".to_string(),
                is_default: false,
            }),
            ControlMessage::ChannelUpdated(ChannelInfo {
                id: 3,
                name: "Gaming 2".to_string(),
                description: "Updated".to_string(),
                is_default: false,
            }),
            ControlMessage::ChannelDeleted { channel_id: 3 },
            ControlMessage::ControlError {
                message: "permission denied".to_string(),
            },
        ];

        for msg in msgs {
            let encoded = encode_cbor_frame(&msg).expect("encode control msg");
            let decoded: ControlMessage =
                decode_cbor_payload(&encoded[4..]).expect("decode control msg");
            assert_eq!(decoded, msg);
        }
    }
}
