//! Wire types of the line-delimited JSON bridge protocol (one JSON object per line).
//!
//! The parent process writes [`BridgeCommand`]s to the bridge's stdin and reads
//! [`BridgeEvent`]s from its stdout. Voice is 48 kHz mono signed 16-bit little-endian PCM,
//! base64-encoded (standard alphabet, padded). Everything here is pure: no I/O.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use mumina_protocol::{AttachmentMetaDto, ChannelId, ChannelInfo, PeerInfo, SessionId};
use serde::{Deserialize, Serialize};

/// Bumped on any incompatible change to [`BridgeEvent`] or [`BridgeCommand`].
pub const BRIDGE_PROTOCOL_VERSION: u32 = 1;

/// A channel as the bridge reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeChannel {
    pub id: ChannelId,
    pub name: String,
    pub description: String,
    pub is_default: bool,
}

impl From<ChannelInfo> for BridgeChannel {
    fn from(c: ChannelInfo) -> Self {
        Self {
            id: c.id,
            name: c.name,
            description: c.description,
            is_default: c.is_default,
        }
    }
}

/// A connected user (or bot) as the bridge reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgePeer {
    pub session_id: SessionId,
    /// Whose session this is, in hex. A person has one session for each connected device.
    pub account_id: String,
    /// Unique on the server and never changes.
    pub username: String,
    /// The display name, which its owner can change.
    pub nickname: String,
    pub device_label: String,
    /// `None` while the peer is connected but not in a voice channel.
    pub channel_id: Option<ChannelId>,
    pub self_muted: bool,
    pub self_deafened: bool,
    pub is_bot: bool,
}

impl From<PeerInfo> for BridgePeer {
    fn from(p: PeerInfo) -> Self {
        Self {
            session_id: p.session_id,
            account_id: hex::encode(p.account_id),
            username: p.username,
            nickname: p.display_name,
            device_label: p.device_label,
            channel_id: p.channel_id,
            self_muted: p.self_muted,
            self_deafened: p.self_deafened,
            is_bot: p.is_bot,
        }
    }
}

/// A chat attachment (download it with the desktop client; the bridge does not fetch media).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BridgeAttachment {
    pub media_id: String,
    pub filename: String,
    pub mime_type: String,
    pub byte_len: u64,
}

impl From<AttachmentMetaDto> for BridgeAttachment {
    fn from(a: AttachmentMetaDto) -> Self {
        Self {
            media_id: a.media_id,
            filename: a.filename,
            mime_type: a.mime_type,
            byte_len: a.byte_len,
        }
    }
}

/// Bridge → parent (stdout).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum BridgeEvent {
    /// Connected, authenticated and (if requested) in the start channel. Always the first event
    /// on success.
    Ready {
        protocol: u32,
        session_id: SessionId,
        /// The bot's own account.
        account_id: String,
        nickname: String,
        server_name: String,
        identity_fingerprint: String,
        channel_id: Option<ChannelId>,
        channels: Vec<BridgeChannel>,
        /// Everyone connected, including the bridge's own session.
        peers: Vec<BridgePeer>,
    },
    /// Connecting failed; the bridge exits right after this. `retryable` is `false` for
    /// certificate pin problems, a refused sign-in and bad configuration.
    ConnectFailed {
        message: String,
        retryable: bool,
    },
    /// The full channel list after any channel was created, renamed or deleted.
    Channels {
        channels: Vec<BridgeChannel>,
    },
    PeerJoined {
        peer: BridgePeer,
    },
    /// A peer changed channel or mute state (also fires for the bridge's own session).
    PeerUpdated {
        peer: BridgePeer,
    },
    PeerLeft {
        session_id: SessionId,
    },
    /// A chat message in any channel, including the bridge's own (`is_own`).
    Chat {
        message_id: i64,
        channel_id: ChannelId,
        /// The sender's account; the same whichever device they write from.
        sender_account: String,
        /// A current session of the sender, if they are still connected. With several devices
        /// it is preferably the one in this channel.
        sender_session: Option<SessionId>,
        sender_nickname: String,
        is_own: bool,
        body: String,
        attachment: Option<BridgeAttachment>,
    },
    /// One decoded voice packet (base64 48 kHz mono s16le PCM). Dropped, never queued without
    /// bound, when the parent reads stdout too slowly.
    Voice {
        session_id: SessionId,
        channel_id: ChannelId,
        seq: u32,
        pcm: String,
    },
    /// A speaker finished a talkspurt.
    VoiceEnded {
        session_id: SessionId,
    },
    /// Outcome of a command that carried an `id`.
    Result {
        id: u64,
        ok: bool,
        error: Option<String>,
    },
    /// A malformed command, a failed command without `id`, or a server-side refusal.
    Error {
        message: String,
    },
    /// The connection is gone; the bridge exits right after this.
    Disconnected {
        reason: String,
    },
}

/// Parent → bridge (stdin).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
pub enum BridgeCommand {
    /// Post a plain-text chat message (to the current channel unless `channel_id` is given).
    SendMessage {
        #[serde(default)]
        id: Option<u64>,
        body: String,
        #[serde(default)]
        channel_id: Option<ChannelId>,
    },
    /// Upload a local file and post it as an attachment with an optional caption.
    SendFile {
        #[serde(default)]
        id: Option<u64>,
        path: String,
        #[serde(default)]
        caption: String,
        #[serde(default)]
        channel_id: Option<ChannelId>,
    },
    /// Queue base64 48 kHz mono s16le PCM to be spoken after anything already queued.
    Speak { pcm: String },
    /// Drop everything queued for speaking, immediately.
    StopSpeaking,
    /// Move to a voice channel by id (`"2"`) or case-insensitive name.
    JoinChannel {
        #[serde(default)]
        id: Option<u64>,
        channel: String,
    },
    SetVoiceState {
        #[serde(default)]
        id: Option<u64>,
        muted: bool,
        deafened: bool,
    },
    /// Disconnect cleanly and exit.
    Quit,
}

/// Maximum base64 PCM payload accepted by [`decode_pcm_s16le_b64`] (2 MiB).
const MAX_PCM_B64_BYTES: usize = 2 * 1024 * 1024;

/// Decode base64 s16le PCM into `f32` samples in `[-1, 1)`.
pub fn decode_pcm_s16le_b64(encoded: &str) -> Result<Vec<f32>, String> {
    if encoded.len() > MAX_PCM_B64_BYTES {
        return Err(format!(
            "pcm payload exceeds {MAX_PCM_B64_BYTES} bytes limit"
        ));
    }
    let bytes = B64
        .decode(encoded.as_bytes())
        .map_err(|e| format!("pcm is not valid base64: {e}"))?;
    if bytes.len() % 2 != 0 {
        return Err("pcm has an odd number of bytes (expected s16le samples)".into());
    }
    let (samples, _) = bytes.as_chunks::<2>();
    Ok(samples
        .iter()
        .map(|&b| f32::from(i16::from_le_bytes(b)) / 32_768.0)
        .collect())
}

/// Encode `f32` samples as base64 s16le PCM (clipping to the 16-bit range).
#[must_use]
pub fn encode_pcm_s16le_b64(samples: &[f32]) -> String {
    let mut bytes = Vec::with_capacity(samples.len() * 2);
    for &s in samples {
        // Clamped to the i16 range first, so the cast cannot truncate.
        let v = (s * 32_768.0).round().clamp(-32_768.0, 32_767.0) as i16;
        bytes.extend_from_slice(&v.to_le_bytes());
    }
    B64.encode(bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pcm_roundtrip_is_exact_for_16_bit_values() {
        let samples = [0.0, 0.5, -0.5, -1.0, 32_767.0 / 32_768.0, 1.0 / 32_768.0];
        let decoded = decode_pcm_s16le_b64(&encode_pcm_s16le_b64(&samples)).expect("decode");
        assert_eq!(decoded, samples);
    }

    #[test]
    fn pcm_encode_clips_out_of_range_samples() {
        let decoded = decode_pcm_s16le_b64(&encode_pcm_s16le_b64(&[3.0, -3.0])).expect("decode");
        assert_eq!(decoded, [32_767.0 / 32_768.0, -1.0]);
    }

    #[test]
    fn pcm_decode_rejects_bad_input() {
        assert!(decode_pcm_s16le_b64("not base64!").is_err());
        assert!(decode_pcm_s16le_b64(&B64.encode([1u8, 2, 3])).is_err());
        assert_eq!(decode_pcm_s16le_b64("").expect("empty"), Vec::<f32>::new());
    }

    #[test]
    fn commands_parse_from_the_documented_json() {
        let cmd: BridgeCommand =
            serde_json::from_str(r#"{"cmd":"send_message","body":"hi"}"#).expect("parse");
        assert_eq!(
            cmd,
            BridgeCommand::SendMessage {
                id: None,
                body: "hi".into(),
                channel_id: None
            }
        );
        let cmd: BridgeCommand =
            serde_json::from_str(r#"{"cmd":"join_channel","id":7,"channel":"General"}"#)
                .expect("parse");
        assert_eq!(
            cmd,
            BridgeCommand::JoinChannel {
                id: Some(7),
                channel: "General".into()
            }
        );
        let cmd: BridgeCommand = serde_json::from_str(r#"{"cmd":"quit"}"#).expect("parse");
        assert_eq!(cmd, BridgeCommand::Quit);
        assert!(serde_json::from_str::<BridgeCommand>(r#"{"cmd":"explode"}"#).is_err());
    }

    #[test]
    fn events_serialize_with_a_type_tag() {
        let json = serde_json::to_value(BridgeEvent::VoiceEnded { session_id: 4 }).expect("json");
        assert_eq!(
            json,
            serde_json::json!({"type": "voice_ended", "session_id": 4})
        );
        let json = serde_json::to_value(BridgeEvent::ConnectFailed {
            message: "nope".into(),
            retryable: false,
        })
        .expect("json");
        assert_eq!(json["type"], "connect_failed");
        assert_eq!(json["retryable"], false);
    }

    #[test]
    fn peers_carry_their_account_in_hex() {
        let peer = BridgePeer::from(PeerInfo {
            session_id: 4,
            account_id: [0xAB; 32],
            username: "aino".into(),
            display_name: "Aino".into(),
            device_label: "Laptop".into(),
            channel_id: Some(1),
            self_muted: false,
            self_deafened: false,
            server_muted: false,
            is_admin: false,
            screen_sharing: false,
            is_bot: false,
            is_superuser: false,
        });
        let json = serde_json::to_value(peer).expect("json");
        assert_eq!(json["account_id"], "ab".repeat(32));
        assert_eq!(json["username"], "aino");
        assert_eq!(json["nickname"], "Aino");
        assert_eq!(json["device_label"], "Laptop");
    }
}
