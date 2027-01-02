//! Pure wire types, binary voice datagram codec, and CBOR control/chat framing.
//!
//! Boundary invariant: this crate performs ZERO I/O and never depends on `tokio`.

use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;

mod account;
mod bot_panel;
pub mod cbor_bytes;
mod chat;
mod control;
mod files;
mod media;
mod music_release;
mod music_settings;
mod probe;
pub mod search;
mod server_admin;
mod video;
mod voice;
mod watch_party;

#[cfg(test)]
mod tests;

pub use account::{
    AccountEvent, AccountId, AccountInfo, AccountRequest, AuthCredential, AuthErrorCode,
    DeviceInfo, InviteInfo, InviteKind, MAX_DEVICE_LABEL_CHARS, MAX_DISPLAY_NAME_CHARS,
    MAX_USERNAME_CHARS, MIN_USERNAME_CHARS, PAIRING_ALPHABET, PAIRING_CODE_CHARS, PAIRING_TTL_SECS,
    Role, ServerCapabilities, ServerNotice, format_pairing_code, is_valid_username,
    normalize_pairing_code, suggest_username,
};
pub use bot_panel::{
    BotPanel, BotPanelEntry, BotPanelFrame, BotPanelRequest, BotPanelResponse, MAX_ARTIST_RELEASES,
    MAX_CHANNEL_RESULTS, MAX_MUSIC_BATCH, MAX_PANEL_PAGE, MAX_PANEL_QUEUE, MAX_PANEL_TEXT,
    MAX_PLAYLIST_COVERS, MAX_PLAYLIST_NAME, MAX_SEARCH_RESULTS, MAX_SONG_CHUNK, MusicChannel,
    MusicClear, MusicDuplicates, MusicHistoryEntry, MusicLibraryEntry, MusicLibrarySort,
    MusicPanel, MusicPlacement, MusicPlaylistItem, MusicPlaylistKind, MusicPlaylistSummary,
    MusicRelease, MusicRepeat, MusicRequest, MusicResponse, MusicSource, MusicStatus, MusicTrack,
    clip_chars, clip_panel_text,
};
pub use chat::{
    ChannelReadState, ChatFrame, ChatMessageDto, ChatPost, EMOJI_SIDE, EmojiSummary, HistoryQuery,
    MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS, MAX_EMOJI_FRAMES, MAX_EMOJI_VIDEO_SOURCE_MS,
    MAX_MESSAGE_ATTACHMENTS, MIN_EMOJI_FRAME_DELAY_MS, Mention, MessageEdit, Reaction,
    ReplyPreview, ServerEmoji, SocialEvent,
};
pub use control::{ChannelInfo, ControlMessage, PeerInfo};
pub use files::{
    FILES_LIST_PAGE, FOLDERS_LIST_PAGE, FilesFrame, FilesPlace, FolderDto, FolderId,
    MAX_FILES_PER_MOVE, MAX_FOLDER_DEPTH, MAX_FOLDER_NAME_CHARS, MAX_FOLDERS, SharedFileDto,
    can_manage_folder, can_manage_shared_file, clean_folder_name,
};
pub use media::{
    AttachmentMetaDto, ChunkUploadAck, ChunkUploadHeader, ChunkedDownloadRequest,
    ChunkedDownloadResponse, ChunkedUploadInit, ChunkedUploadInitResponse,
    DEFAULT_TRANSFER_CHUNK_BYTES, DownloadChunkHeader, MAX_MEDIA_THUMBNAIL_BYTES,
    MAX_TRANSFER_CHUNK_BYTES, MIN_TRANSFER_CHUNK_BYTES, MediaDetails, MediaDownloadRequest,
    MediaThumbnailResponse, UPLOAD_CANCELLED, UploadOptions, normalize_transfer_chunk_bytes,
};
pub use music_release::{MusicReleaseInfo, MusicReleaseKind};
pub use music_settings::{
    MAX_BOT_NICKNAME, MAX_COMMAND_PREFIX, MAX_COOKIES_BYTES, MUSIC_BITRATE_KBPS, MusicBotSettings,
    MusicSettingsReply, MusicSettingsRequest, YtDlpStatus,
};
pub use probe::{
    MAX_PROBE_BYTES, MAX_PROBE_DURATION_MS, MAX_PROBE_RECORD_BYTES, PROBE_RECORD_HEADER_LEN,
    PROBE_REPORT_INTERVAL_MS, PROBE_VERSION, ProbeRecordHeader, ProbeRecordKind, ProbeRefusal,
    ProbeReply, ProbeStart,
};
pub use server_admin::{
    AdminReply, AdminRequest, ArcadeGame, BackupInfo, BackupSettings, CacheKind, CacheStats,
    ChangeEntry, DayUsage, FixedSettings, MAX_CHANGES_PAGE, MAX_RESTART_DELAY_SECS,
    MAX_UNLISTED_PAGE, MemorySettings, Problem, ServerOverview, ServerSettings, SettingsReply,
    Severity, Statistics, StorageShare, UnlistedFile, UnlistedFiles, UpdateMode, UpdateStatus,
};
pub use video::{ScreenShareInfo, VideoCodec, VideoFlags, VideoFrame, VideoFrameHeader};
pub use voice::{
    EncodedVoiceFrame, MAX_RED_ENTRIES, RedBundler, RedEntry, VOICE_BIND_ERR, VOICE_BIND_OK,
    VOICE_BIND_PAYLOAD_LEN, VoiceDatagram, VoiceFlags, decode_red_payload, encode_red_payload,
};
pub use watch_party::{
    MAX_WATCH_PARTY_QUEUE, WatchPartyAction, WatchPartyQueueItem, WatchPartyQueueRequest,
    WatchPartyState, is_watch_party_mime,
};

/// Current Mumina wire protocol version (v10 adds dedicated audio-only QUIC connections,
/// packet-level audio redundancy (RED), channel voice-quality feedback, H.264-only screen sharing
/// with generations and microsecond timestamps, a separate sound stream and upload tests).
pub const PROTOCOL_VERSION: u8 = 10;

pub const AVATAR_SIDE: u32 = 48;
pub const AVATAR_BYTES: usize = AVATAR_SIDE as usize * AVATAR_SIDE as usize * 4;

/// ALPN identifier negotiated over QUIC / TLS 1.3.
pub const ALPN_PROTOCOL: &[u8] = b"mumina/1";

/// Fixed binary header length (bytes) for unreliable voice datagrams.
pub const VOICE_DATAGRAM_HEADER_LEN: usize = 18;

/// Fixed binary header length (bytes) of a `VideoFrame`.
pub const VIDEO_FRAME_HEADER_LEN: usize = 33;

/// Maximum encoded payload length (bytes) for a single video frame.
pub const MAX_VIDEO_FRAME_BYTES: usize = 4 * 1024 * 1024; // 4 MiB

/// QUIC application error code for an intentionally reset `VideoTrack` stream (congestion
/// resync / uplink restart). Receivers must NOT treat it as the end of a screen share.
pub const VIDEO_STREAM_RESTART_CODE: u32 = 0x5254;

/// Maximum serialized length (bytes) for a single CBOR control/chat frame.
pub const MAX_FRAME_BYTES: usize = 1024 * 1024; // 1 MiB

/// Maximum UTF-8 byte length of a single chat message body.
pub const MAX_CHAT_BODY_BYTES: usize = 16 * 1024; // 16 KiB

/// Maximum character length of a channel name.
pub const MAX_CHANNEL_NAME_CHARS: usize = 48;

/// Maximum character length of a channel description.
pub const MAX_CHANNEL_DESCRIPTION_CHARS: usize = 200;

/// Maximum character length of a screen share source label.
pub const MAX_SCREEN_SOURCE_NAME_CHARS: usize = 80;

/// Ephemeral per-connection numeric ID stamped on voice datagrams by the server.
pub type SessionId = u16;

/// Channel identifier.
pub type ChannelId = u16;

/// 32-byte Ed25519 public key of one device.
pub type PublicKeyBytes = [u8; 32];

#[derive(Debug, Error)]
pub enum ProtocolError {
    #[error("unknown stream kind byte: 0x{0:02x}")]
    UnknownStreamKind(u8),
    #[error("unknown video codec byte: 0x{0:02x}")]
    UnknownVideoCodec(u8),
    #[error("voice datagram too short: got {0} bytes, need at least {VOICE_DATAGRAM_HEADER_LEN}")]
    DatagramTooShort(usize),
    #[error("video frame too short: got {0} bytes, need at least {VIDEO_FRAME_HEADER_LEN}")]
    VideoFrameTooShort(usize),
    #[error("video frame exceeds maximum size ({size} > {MAX_VIDEO_FRAME_BYTES})")]
    VideoFrameTooLarge { size: usize },
    #[error("invalid video payload: {0}")]
    InvalidVideoPayload(String),
    #[error("invalid probe record: {0}")]
    InvalidProbeRecord(String),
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
    /// Bidirectional Shared Files library stream (see `FilesFrame`).
    Files = 0x05,
    /// Fetch one server-generated thumbnail for a stored video attachment.
    MediaThumbnail = 0x06,
    /// Chunked, resumable, deduplicating media upload.
    MediaUploadChunked = 0x07,
    /// Range / chunked media download.
    MediaDownloadChunked = 0x08,
    /// Bidirectional bot panel stream: bots publish panels, clients send them requests
    /// (see `BotPanelFrame`).
    BotPanel = 0x0A,
    /// Unidirectional media stream carrying screen-share pictures.
    VideoTrack = 0x10,
    /// Bidirectional voice-connection binding handshake (`session_id` + `voice_token` -> ack byte)
    /// sent as the first stream on a dedicated audio-only QUIC connection.
    VoiceBind = 0x12,
    /// Unidirectional stream with the sound of a screen share, apart from `VideoTrack` so that
    /// large keyframes and restarts of the picture never hold it up.
    ShareAudio = 0x13,
    /// Bidirectional upload test before a screen share (see `ProbeStart`).
    VideoProbe = 0x14,
    /// Bidirectional: one request of a SuperUser and its answer (see `AdminRequest`).
    ServerAdmin = 0x15,
    /// Bidirectional: the games of the server's arcade (see `mumina_arcade::wire`).
    Arcade = 0x16,
    // 0x09, 0x0D to 0x0F and 0x11 belonged to games that were part of Mumina 10 and older.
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
            0x05 => Ok(Self::Files),
            0x06 => Ok(Self::MediaThumbnail),
            0x07 => Ok(Self::MediaUploadChunked),
            0x08 => Ok(Self::MediaDownloadChunked),
            0x0A => Ok(Self::BotPanel),
            0x10 => Ok(Self::VideoTrack),
            0x12 => Ok(Self::VoiceBind),
            0x13 => Ok(Self::ShareAudio),
            0x14 => Ok(Self::VideoProbe),
            0x15 => Ok(Self::ServerAdmin),
            0x16 => Ok(Self::Arcade),
            other => Err(ProtocolError::UnknownStreamKind(other)),
        }
    }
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
    let mut cursor = std::io::Cursor::new(payload);
    let value = ciborium::de::from_reader_with_recursion_limit(&mut cursor, 32)
        .map_err(|e| ProtocolError::CborDecode(e.to_string()))?;
    let consumed = usize::try_from(cursor.position()).unwrap_or(usize::MAX);
    if consumed != payload.len() {
        return Err(ProtocolError::CborDecode(format!(
            "trailing bytes after CBOR value: {} unread",
            payload.len().saturating_sub(consumed)
        )));
    }
    Ok(value)
}

#[cfg(test)]
mod cbor_hardening_tests {
    use super::*;

    #[test]
    fn cbor_decode_rejects_trailing_bytes_and_deep_nesting() {
        let mut buf = Vec::new();
        ciborium::into_writer(&42u32, &mut buf).expect("encode");
        buf.push(0x00);
        assert!(decode_cbor_payload::<u32>(&buf).is_err());

        // 40 nested single-element CBOR arrays exceeds recursion limit 32.
        let mut nested = vec![0x81u8; 40];
        nested.push(0x00);
        assert!(decode_cbor_payload::<ciborium::Value>(&nested).is_err());
    }
}
