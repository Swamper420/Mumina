//! Typed CBOR stream codecs and binary voice/video datagram codecs for the Web PWA.

use bytes::Bytes;
use mumina_protocol::{
    BotPanelFrame, ChatFrame, ChunkUploadAck, ChunkUploadHeader, ChunkedUploadInit,
    ChunkedUploadInitResponse, ControlMessage, EncodedVoiceFrame, FilesFrame, PROTOCOL_VERSION,
    RedBundler, VIDEO_FRAME_HEADER_LEN, VOICE_DATAGRAM_HEADER_LEN, VideoFrameHeader, VoiceDatagram,
    VoiceFlags, decode_cbor_payload, encode_cbor_frame,
};
use serde::{Serialize, de::DeserializeOwned};
use wasm_bindgen::prelude::*;

fn encode_json_to_cbor<T: DeserializeOwned + Serialize>(json: &str) -> Result<Vec<u8>, String> {
    let val: T = serde_json::from_str(json).map_err(|e| format!("JSON parse error: {e}"))?;
    encode_cbor_frame(&val).map_err(|e| format!("CBOR encode error: {e}"))
}

fn decode_cbor_to_json<T: DeserializeOwned + Serialize>(payload: &[u8]) -> Result<String, String> {
    let val: T = decode_cbor_payload(payload).map_err(|e| format!("CBOR decode error: {e}"))?;
    serde_json::to_string(&val).map_err(|e| format!("JSON serialize error: {e}"))
}

#[wasm_bindgen]
pub fn protocol_version() -> u8 {
    PROTOCOL_VERSION
}

#[wasm_bindgen]
pub fn encode_control_json(json: &str) -> Result<Vec<u8>, String> {
    encode_json_to_cbor::<ControlMessage>(json)
}

#[wasm_bindgen]
pub fn decode_control_frame(cbor_payload: &[u8]) -> Result<String, String> {
    decode_cbor_to_json::<ControlMessage>(cbor_payload)
}

#[wasm_bindgen]
pub fn encode_chat_json(json: &str) -> Result<Vec<u8>, String> {
    encode_json_to_cbor::<ChatFrame>(json)
}

#[wasm_bindgen]
pub fn decode_chat_frame(cbor_payload: &[u8]) -> Result<String, String> {
    decode_cbor_to_json::<ChatFrame>(cbor_payload)
}

#[wasm_bindgen]
pub fn encode_files_json(json: &str) -> Result<Vec<u8>, String> {
    encode_json_to_cbor::<FilesFrame>(json)
}

#[wasm_bindgen]
pub fn decode_files_frame(cbor_payload: &[u8]) -> Result<String, String> {
    decode_cbor_to_json::<FilesFrame>(cbor_payload)
}

#[wasm_bindgen]
pub fn encode_bot_panel_json(json: &str) -> Result<Vec<u8>, String> {
    encode_json_to_cbor::<BotPanelFrame>(json)
}

#[wasm_bindgen]
pub fn decode_bot_panel_frame(cbor_payload: &[u8]) -> Result<String, String> {
    decode_cbor_to_json::<BotPanelFrame>(cbor_payload)
}

#[wasm_bindgen]
pub fn encode_upload_init_json(json: &str) -> Result<Vec<u8>, String> {
    encode_json_to_cbor::<ChunkedUploadInit>(json)
}

#[wasm_bindgen]
pub fn decode_upload_init_response(cbor_payload: &[u8]) -> Result<String, String> {
    decode_cbor_to_json::<ChunkedUploadInitResponse>(cbor_payload)
}

#[wasm_bindgen]
pub fn encode_upload_chunk_header_json(json: &str) -> Result<Vec<u8>, String> {
    encode_json_to_cbor::<ChunkUploadHeader>(json)
}

#[wasm_bindgen]
pub fn decode_upload_chunk_ack(cbor_payload: &[u8]) -> Result<String, String> {
    decode_cbor_to_json::<ChunkUploadAck>(cbor_payload)
}

/// Stateful sender-side RED voice datagram encoder for the Web / iOS PWA.
///
/// Piggybacks `red_depth` prior Opus frames (default `1`) onto each outgoing `VoiceDatagram`
/// using the protocol v10 `VoiceFlags::HAS_RED` framing so browser/mobile speakers recover
/// cleanly from single-packet drops without waiting for retransmission.
#[wasm_bindgen]
pub struct WebVoiceRedEncoder {
    bundler: RedBundler,
    red_depth: u8,
    max_payload_bytes: usize,
}

#[wasm_bindgen]
impl WebVoiceRedEncoder {
    #[wasm_bindgen(constructor)]
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Configure redundancy depth (`0` = off, `1` = 1x RED, `2` = 2x RED).
    pub fn set_red_depth(&mut self, depth: u8) {
        self.red_depth = depth.min(2);
    }

    /// Clear prior frame history (call on channel switch or capture restart).
    pub fn reset(&mut self) {
        self.bundler.reset();
    }

    /// Bundle prior frame(s) and serialize one `VoiceDatagram` (header + RED/Opus payload).
    #[must_use]
    pub fn encode_datagram(
        &mut self,
        channel_id: u16,
        generation: u32,
        seq: u32,
        timestamp: u32,
        flags: u8,
        opus_payload: &[u8],
    ) -> Vec<u8> {
        let bundled = self.bundler.bundle(
            EncodedVoiceFrame {
                flags: VoiceFlags::from_bits(flags),
                seq,
                timestamp,
                opus_payload: Bytes::copy_from_slice(opus_payload),
            },
            self.red_depth,
            self.max_payload_bytes,
        );
        VoiceDatagram {
            version: PROTOCOL_VERSION,
            flags: bundled.flags,
            channel_id,
            sender_id: 0,
            generation,
            seq: bundled.seq,
            timestamp: bundled.timestamp,
            opus_payload: bundled.opus_payload,
        }
        .encode()
        .to_vec()
    }
}

impl Default for WebVoiceRedEncoder {
    fn default() -> Self {
        Self {
            bundler: RedBundler::new(),
            red_depth: 1,
            max_payload_bytes: 1200 - VOICE_DATAGRAM_HEADER_LEN,
        }
    }
}

/// Encode one unreliable `VoiceDatagram` (18-byte binary header + Opus payload).
#[wasm_bindgen]
#[must_use]
pub fn encode_voice_datagram(
    channel_id: u16,
    generation: u32,
    seq: u32,
    timestamp: u32,
    flags: u8,
    opus_payload: &[u8],
) -> Vec<u8> {
    let dgram = VoiceDatagram {
        version: PROTOCOL_VERSION,
        flags: VoiceFlags::from_bits(flags),
        channel_id,
        sender_id: 0, // server overwrites with authenticated SessionId
        generation,
        seq,
        timestamp,
        opus_payload: Bytes::copy_from_slice(opus_payload),
    };
    dgram.encode().to_vec()
}

/// Decoded header of an incoming `VoiceDatagram`.
#[derive(serde::Serialize)]
struct DecodedVoiceHeader {
    version: u8,
    flags: u8,
    channel_id: u16,
    sender_id: u16,
    generation: u32,
    seq: u32,
    timestamp: u32,
    header_len: usize,
    payload_len: usize,
}

/// Decode a binary `VoiceDatagram` header to JSON (Opus bytes start at `header_len`).
#[wasm_bindgen]
pub fn decode_voice_datagram_header(raw: &[u8]) -> Result<String, String> {
    let dgram = VoiceDatagram::decode(Bytes::copy_from_slice(raw))
        .map_err(|e| format!("voice decode error: {e}"))?;
    let info = DecodedVoiceHeader {
        version: dgram.version,
        flags: dgram.flags.bits(),
        channel_id: dgram.channel_id,
        sender_id: dgram.sender_id,
        generation: dgram.generation,
        seq: dgram.seq,
        timestamp: dgram.timestamp,
        header_len: mumina_protocol::VOICE_DATAGRAM_HEADER_LEN,
        payload_len: dgram.opus_payload.len(),
    };
    serde_json::to_string(&info).map_err(|e| e.to_string())
}

#[derive(serde::Serialize)]
struct DecodedVideoHeader {
    version: u8,
    codec: u8,
    flags: u8,
    channel_id: u16,
    sender_id: u16,
    generation: u32,
    format_rev: u16,
    seq: u32,
    width: u16,
    height: u16,
    timestamp_us: u64,
    payload_len: u32,
    header_len: usize,
}

/// Decode the `VideoFrameHeader` at the start of a `VideoTrack` or `ShareAudio` frame.
#[wasm_bindgen]
pub fn decode_video_frame_header(raw: &[u8]) -> Result<String, String> {
    if raw.len() < VIDEO_FRAME_HEADER_LEN {
        return Err(format!("video header too short: {}", raw.len()));
    }
    let arr: &[u8; VIDEO_FRAME_HEADER_LEN] = raw[..VIDEO_FRAME_HEADER_LEN]
        .try_into()
        .map_err(|_| format!("video header too short: {}", raw.len()))?;
    let hdr =
        VideoFrameHeader::decode(arr).map_err(|e| format!("video header decode error: {e}"))?;
    let info = DecodedVideoHeader {
        version: hdr.version,
        codec: hdr.codec.as_u8(),
        flags: hdr.flags.bits(),
        channel_id: hdr.channel_id,
        sender_id: hdr.sender_id,
        generation: hdr.generation,
        format_rev: hdr.format_rev,
        seq: hdr.seq,
        width: hdr.width,
        height: hdr.height,
        timestamp_us: hdr.timestamp_us,
        payload_len: hdr.payload_len,
        header_len: VIDEO_FRAME_HEADER_LEN,
    };
    serde_json::to_string(&info).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn control_cbor_json_roundtrip() {
        let json = r#"{"JoinChannel":{"channel_id":2}}"#;
        let framed = encode_control_json(json).expect("encode");
        let back = decode_control_frame(&framed[4..]).expect("decode");
        assert_eq!(back, json);
    }

    #[test]
    fn voice_datagram_roundtrip() {
        let raw = encode_voice_datagram(3, 1, 99, 1920, 0, b"opus!");
        let hdr_json = decode_voice_datagram_header(&raw).expect("decode");
        assert!(hdr_json.contains("\"channel_id\":3"));
        assert!(hdr_json.contains("\"seq\":99"));
        assert!(hdr_json.contains("\"payload_len\":5"));
    }

    #[test]
    fn web_red_encoder_bundles_previous_frame_and_resets_cleanly() {
        let mut enc = WebVoiceRedEncoder::new();
        let d0_raw = enc.encode_datagram(1, 1, 0, 0, 0, b"frame0");
        let d0 = VoiceDatagram::decode(Bytes::from(d0_raw)).expect("decode d0");
        assert!(!d0.flags.contains(VoiceFlags::HAS_RED));
        assert_eq!(d0.opus_payload.as_ref(), b"frame0");

        let d1_raw = enc.encode_datagram(1, 1, 1, 960, 0, b"frame1");
        let d1 = VoiceDatagram::decode(Bytes::from(d1_raw)).expect("decode d1");
        assert!(d1.flags.contains(VoiceFlags::HAS_RED));
        let (primary, red) =
            mumina_protocol::decode_red_payload(d1.flags, d1.opus_payload).expect("decode RED");
        assert_eq!(primary.as_ref(), b"frame1");
        assert_eq!(red.len(), 1);
        assert_eq!(red[0].seq_offset, 1);
        assert_eq!(red[0].payload.as_ref(), b"frame0");

        enc.reset();
        let d2_raw = enc.encode_datagram(2, 2, 0, 0, 0, b"fresh");
        let d2 = VoiceDatagram::decode(Bytes::from(d2_raw)).expect("decode d2");
        assert!(!d2.flags.contains(VoiceFlags::HAS_RED));
        assert_eq!(d2.opus_payload.as_ref(), b"fresh");
    }
}
