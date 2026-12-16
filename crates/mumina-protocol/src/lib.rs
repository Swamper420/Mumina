//! Pure wire types, binary voice datagram codec, and CBOR control/chat framing.
//!
//! Boundary invariant: this crate performs ZERO I/O and never depends on `tokio`.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use thiserror::Error;

mod bot_panel;
mod chat;
pub use chat::{
    ChannelReadState, ChatPost, EMOJI_SIDE, EmojiSummary, MAX_EMOJI_BYTES, MAX_EMOJI_DURATION_MS,
    MAX_EMOJI_FRAMES, MAX_EMOJI_VIDEO_SOURCE_MS, MAX_MESSAGE_ATTACHMENTS, MIN_EMOJI_FRAME_DELAY_MS,
    Mention, MessageEdit, Reaction, ServerEmoji, SocialEvent,
};
pub(crate) mod cbor_bytes;
mod draw_game;
mod draw_word_lists;
mod files;
mod media;
pub mod search;
mod watch_party;

pub use bot_panel::{
    BotPanel, BotPanelEntry, BotPanelFrame, BotPanelRequest, BotPanelResponse, MAX_ARTIST_RELEASES,
    MAX_CHANNEL_RESULTS, MAX_PANEL_PAGE, MAX_PANEL_QUEUE, MAX_PANEL_TEXT, MAX_PLAYLIST_NAME,
    MAX_SEARCH_RESULTS, MAX_SONG_CHUNK, MusicChannel, MusicHistoryEntry, MusicLibraryEntry,
    MusicLibrarySort, MusicPanel, MusicPlacement, MusicPlaylistItem, MusicPlaylistSummary,
    MusicRelease, MusicRepeat, MusicRequest, MusicResponse, MusicSource, MusicStatus, MusicTrack,
    clip_chars, clip_panel_text,
};
pub use draw_game::{
    CanvasReject, DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_LOW_TIME_MS, DRAW_SUBPIXEL,
    DrawCanvas, DrawChatEntry, DrawChatKind, DrawCustomWord, DrawGameEvent, DrawGamePhase,
    DrawGameRequest, DrawGameSettings, DrawGameState, DrawGameSummary, DrawOp, DrawPlayerInfo,
    DrawTurnEndReason, DrawTurnScore, MAX_BRUSH_DIAMETER_PX, MAX_CANVAS_POINTS,
    MAX_CUSTOM_WORDS_PER_PLAYER, MAX_DRAW_GUESS_CHARS, MAX_DRAW_OPS_PER_BATCH, MAX_DRAW_WORD_CHARS,
    MAX_LASSO_POINTS, MAX_POINTS_PER_OP, MAX_SAVEABLE_WORDS, PasteTransform,
};
pub use draw_word_lists::{
    DrawWordListDraft, DrawWordListRequest, DrawWordListResponse, DrawWordListSummary,
    DrawWordListVersion, MAX_DRAW_LIST_WORDS,
};
pub use files::{FILES_LIST_PAGE, FilesFrame, SharedFileDto, can_manage_shared_file};
pub use media::{
    ChunkUploadAck, ChunkUploadHeader, ChunkedDownloadRequest, ChunkedDownloadResponse,
    ChunkedUploadInit, ChunkedUploadInitResponse, DEFAULT_TRANSFER_CHUNK_BYTES,
    DownloadChunkHeader, MAX_TRANSFER_CHUNK_BYTES, MIN_TRANSFER_CHUNK_BYTES, MediaDetails,
    UPLOAD_CANCELLED, UploadOptions, normalize_transfer_chunk_bytes,
};
pub use watch_party::{
    MAX_WATCH_PARTY_QUEUE, WatchPartyAction, WatchPartyQueueItem, WatchPartyQueueRequest,
    WatchPartyState, is_watch_party_mime,
};

/// Current Mumina wire protocol version (v7 adds replies, pins and avatars).
pub const PROTOCOL_VERSION: u8 = 7;

pub const AVATAR_SIDE: u32 = 48;
pub const AVATAR_BYTES: usize = AVATAR_SIDE as usize * AVATAR_SIDE as usize * 4;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplyPreview {
    pub id: i64,
    pub author: String,
    /// None when the original has been deleted.
    pub excerpt: Option<String>,
}

/// ALPN identifier negotiated over QUIC / TLS 1.3.
pub const ALPN_PROTOCOL: &[u8] = b"mumina/1";

/// Fixed binary header length (bytes) for unreliable voice datagrams.
pub const VOICE_DATAGRAM_HEADER_LEN: usize = 18;

/// Fixed binary header length (bytes) for video frames on `StreamKind::VideoTrack`.
pub const VIDEO_FRAME_HEADER_LEN: usize = 23;

/// Maximum encoded payload length (bytes) for a single video frame.
pub const MAX_VIDEO_FRAME_BYTES: usize = 2 * 1024 * 1024; // 2 MiB

/// QUIC application error code for an intentionally reset `VideoTrack` stream (congestion
/// resync / uplink restart). Receivers must NOT treat it as the end of a screen share.
pub const VIDEO_STREAM_RESTART_CODE: u32 = 0x5254;

/// Maximum number of dirty tiles permitted in a single `VideoCodec::JpegTiles` frame.
pub const MAX_VIDEO_TILES: usize = 1024;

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

/// Stable 32-byte Ed25519 client public key.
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
    /// One request and response for the server's Draw & Guess word lists.
    DrawWordLists = 0x09,
    /// Bidirectional bot panel stream: bots publish panels, clients send them requests
    /// (see `BotPanelFrame`).
    BotPanel = 0x0A,
    /// Unidirectional media stream carrying screen-share video frames (Milestone 6).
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
            0x05 => Ok(Self::Files),
            0x06 => Ok(Self::MediaThumbnail),
            0x07 => Ok(Self::MediaUploadChunked),
            0x08 => Ok(Self::MediaDownloadChunked),
            0x09 => Ok(Self::DrawWordLists),
            0x0A => Ok(Self::BotPanel),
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
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelInfo {
    pub id: ChannelId,
    pub name: String,
    pub description: String,
    pub is_default: bool,
    #[serde(default)]
    pub position: u16,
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
    #[serde(default)]
    pub screen_sharing: bool,
    /// Automated client (announced by the client at auth, shown with a BOT badge).
    #[serde(default)]
    pub is_bot: bool,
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
        /// This client is an automated bot (`mumina-bot`), not a person.
        #[serde(default)]
        is_bot: bool,
    },
    AuthOk {
        session_id: SessionId,
        is_admin: bool,
        channels: Vec<ChannelInfo>,
        peers: Vec<PeerInfo>,
        #[serde(default)]
        active_screen_shares: Vec<ScreenShareInfo>,
        #[serde(default)]
        active_watch_parties: Vec<WatchPartyState>,
        #[serde(default)]
        active_draw_games: Vec<DrawGameSummary>,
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
    ReorderChannels {
        channel_ids: Vec<ChannelId>,
    },
    ChannelCreated(ChannelInfo),
    ChannelUpdated(ChannelInfo),
    ChannelDeleted {
        channel_id: ChannelId,
    },
    ChannelsReordered {
        channels: Vec<ChannelInfo>,
    },
    /// Admin -> server: mute or unmute a peer at the SFU.
    ServerMutePeer {
        session_id: SessionId,
        muted: bool,
    },
    /// Admin -> server: disconnect a peer with an optional reason.
    KickPeer {
        session_id: SessionId,
        reason: Option<String>,
    },
    /// Admin -> server: move a peer to another voice channel (or `None` for lobby).
    MovePeer {
        session_id: SessionId,
        channel_id: Option<ChannelId>,
    },
    /// Server -> kicked peer: sent right before closing the connection.
    Kicked {
        reason: String,
    },
    ControlError {
        message: String,
    },
    SetNickname {
        nickname: String,
    },
    VoiceStateUpdate {
        self_muted: bool,
        self_deafened: bool,
    },
    StartScreenShare {
        width: u16,
        height: u16,
        fps: u8,
        codec: VideoCodec,
        source_name: String,
        #[serde(default)]
        encoder_name: String,
        #[serde(default)]
        bitrate_kbps: u32,
        #[serde(default)]
        has_audio: bool,
    },
    StopScreenShare,
    /// Subscribe to (`watch = true`) or unsubscribe from one presenter. A client may watch any
    /// number of presenters simultaneously; each gets its own server->client VideoTrack stream.
    WatchScreenShare {
        presenter_session_id: SessionId,
        watch: bool,
    },
    /// Watcher -> server: my decoder needs a fresh keyframe from this presenter.
    RequestScreenShareKeyframe {
        presenter_session_id: SessionId,
    },
    /// Watcher -> server: my downlink fell behind; discard queued video for this presenter,
    /// restart my VideoTrack stream at the next keyframe.
    ResyncScreenShare {
        presenter_session_id: SessionId,
    },
    /// Server -> presenter: uplink congestion feedback for adaptive bitrate.
    /// `queue_delay_ms` is the server-observed one-way delay growth of the presenter's
    /// VideoTrack stream relative to its best recent delay (no clock sync required).
    VideoUplinkReport {
        queue_delay_ms: u32,
        watcher_resyncs: u16,
    },
    ScreenShareStarted(ScreenShareInfo),
    ScreenShareUpdated(ScreenShareInfo),
    ScreenShareStopped {
        session_id: SessionId,
        channel_id: ChannelId,
    },
    RequestVideoKeyframe,
    /// Start (or replace) the watch party of the sender's current voice channel with a chat
    /// attachment. `duration_ms` is informational (the server never decodes media).
    StartWatchParty {
        media_id: String,
        #[serde(default)]
        duration_ms: Option<u64>,
    },
    /// Play / pause / seek the watch party of the sender's current voice channel.
    WatchPartyControl {
        entry_id: u32,
        action: WatchPartyAction,
    },
    /// End the watch party of the sender's current voice channel for everyone.
    StopWatchParty {
        entry_id: u32,
    },
    /// Edit the clip queue of the sender's channel party.
    WatchPartyQueue(WatchPartyQueueRequest),
    /// Server -> all: a party started or changed (position is valid at send time).
    WatchPartyUpdated(WatchPartyState),
    /// Server -> all: the party in `channel_id` ended.
    WatchPartyEnded {
        channel_id: ChannelId,
    },
    /// Client -> server: a Draw & Guess request (see `draw_game`).
    DrawGame(DrawGameRequest),
    /// Server -> client: a Draw & Guess event.
    DrawGameEvent(DrawGameEvent),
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

/// Direction and anchor of a bounded history page.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum HistoryQuery {
    Before(Option<i64>),
    After(i64),
    Around(i64),
    Pinned(Option<i64>),
    Search { query: String, before: Option<i64> },
}
/// Chat messages exchanged on `StreamKind::Chat`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChatFrame {
    SetAvatar {
        #[serde(with = "crate::cbor_bytes")]
        rgba: Vec<u8>,
    },
    AvatarChanged {
        pubkey: PublicKeyBytes,
        #[serde(with = "crate::cbor_bytes")]
        rgba: Vec<u8>,
    },
    SetPin {
        channel_id: ChannelId,
        message_id: i64,
        pinned: bool,
    },
    PinChanged {
        channel_id: ChannelId,
        message_id: i64,
        pinned: bool,
    },
    SendMessage {
        request_id: u64,
        post: ChatPost,
    },
    Committed {
        request_id: u64,
        message_id: i64,
    },
    SetEmoji {
        name: String,
        #[serde(default)]
        frame_delay_ms: u16,
        #[serde(with = "crate::cbor_bytes::list")]
        frames: Vec<Vec<u8>>,
    },
    /// Client -> server: convert an uploaded video attachment into a 64×64 animated server emoji
    /// (up to 5 s, frame-skipping videos up to 2 min) and delete the original video.
    CreateVideoEmoji {
        name: String,
        media_id: String,
    },
    /// Client -> server: request full payloads for specific emojis missing from the client cache.
    FetchEmojis {
        names: Vec<String>,
    },
    SetReaction {
        channel_id: ChannelId,
        message_id: i64,
        emoji: String,
        selected: bool,
    },
    SetTyping {
        channel_id: ChannelId,
        typing: bool,
    },
    MarkRead {
        channel_id: ChannelId,
        last_read_message_id: i64,
    },
    FetchEditHistory {
        request_id: u64,
        message_id: i64,
    },
    EditHistory {
        request_id: u64,
        message_id: i64,
        edits: Vec<MessageEdit>,
    },
    Social(SocialEvent),
    EditMessage {
        mentions: Vec<Mention>,
        message_id: i64,
        body: String,
    },
    DeleteMessage {
        message_id: i64,
    },
    FetchHistory {
        request_id: u64,
        channel_id: ChannelId,
        query: HistoryQuery,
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
    pub mentions: Vec<Mention>,
    pub reactions: Vec<Reaction>,
    pub reply: Option<ReplyPreview>,
    pub pinned: bool,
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
    #[serde(default)]
    pub attachments: Vec<AttachmentMetaDto>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AttachmentMetaDto {
    pub details: MediaDetails,
    pub media_id: String,
    pub filename: String,
    pub mime_type: String,
    pub byte_len: u64,
}

/// Attachment ID requested on `StreamKind::MediaThumbnail`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaDownloadRequest {
    pub media_id: String,
}

/// Maximum size of the JPEG payload on a thumbnail stream.
pub const MAX_MEDIA_THUMBNAIL_BYTES: usize = 128 * 1024;

/// Response on `StreamKind::MediaThumbnail`. `Jpeg` is followed by raw JPEG bytes until EOF.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaThumbnailResponse {
    Jpeg,
    Unavailable,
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
            generation: 7,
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
            StreamKind::Files,
            StreamKind::MediaThumbnail,
            StreamKind::MediaUploadChunked,
            StreamKind::MediaDownloadChunked,
            StreamKind::DrawWordLists,
            StreamKind::BotPanel,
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
            mentions: vec![],
            reactions: vec![],
            reply: None,
            pinned: false,
            id: 42,
            channel_id: 1,
            sender_pubkey: [5u8; 32],
            sender_nickname: "Alice".to_string(),
            created_at_unix_ms: 1_700_000_000_000,
            edited_at_unix_ms: Some(1_700_000_010_000),
            deleted_at_unix_ms: None,
            body: "hello encrypted world".to_string(),
            attachments: vec![AttachmentMetaDto {
                details: Default::default(),
                media_id: "0123456789abcdef0123456789abcdef".to_string(),
                filename: "screenshot.png".to_string(),
                mime_type: "image/png".to_string(),
                byte_len: 12_345,
            }],
        };

        let frames = [
            ChatFrame::Committed {
                request_id: 4,
                message_id: 42,
            },
            ChatFrame::SendMessage {
                request_id: 4,
                post: ChatPost {
                    client_id: [1; 16],
                    mentions: vec![],
                    reply_to: Some(12),
                    channel_id: 1,
                    body: "hi".to_string(),
                    attachment_ids: vec![],
                },
            },
            ChatFrame::FetchEmojis {
                names: vec!["wave".to_string()],
            },
            ChatFrame::Social(SocialEvent::EmojiCatalog(vec![EmojiSummary {
                name: "wave".to_string(),
                owner: [2u8; 32],
                hash: [9u8; 8],
            }])),
            ChatFrame::EditMessage {
                mentions: vec![],
                message_id: 42,
                body: "edited".to_string(),
            },
            ChatFrame::DeleteMessage { message_id: 42 },
            ChatFrame::FetchHistory {
                request_id: 99,
                channel_id: 1,
                query: HistoryQuery::Before(Some(50)),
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

        let dl_req = MediaDownloadRequest {
            media_id: "0123456789abcdef0123456789abcdef".to_string(),
        };
        let enc_dl_req = encode_cbor_frame(&dl_req).expect("encode dl_req");
        let dec_dl_req: MediaDownloadRequest =
            decode_cbor_payload(&enc_dl_req[4..]).expect("decode dl_req");
        assert_eq!(dec_dl_req, dl_req);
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
            ControlMessage::ReorderChannels {
                channel_ids: vec![2, 1, 3],
            },
            ControlMessage::ChannelCreated(ChannelInfo {
                id: 3,
                name: "Gaming".to_string(),
                description: "Late night games".to_string(),
                is_default: false,
                position: 2,
            }),
            ControlMessage::ChannelUpdated(ChannelInfo {
                id: 3,
                name: "Gaming 2".to_string(),
                description: "Updated".to_string(),
                is_default: false,
                position: 2,
            }),
            ControlMessage::ChannelsReordered {
                channels: vec![ChannelInfo {
                    id: 1,
                    name: "Lobby".to_string(),
                    description: String::new(),
                    is_default: true,
                    position: 0,
                }],
            },
            ControlMessage::ServerMutePeer {
                session_id: 2,
                muted: true,
            },
            ControlMessage::MovePeer {
                session_id: 2,
                channel_id: Some(1),
            },
            ControlMessage::KickPeer {
                session_id: 2,
                reason: Some("AFK".to_string()),
            },
            ControlMessage::Kicked {
                reason: "AFK".to_string(),
            },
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

    #[test]
    fn video_frame_and_tiles_round_trip() {
        let tiles = vec![
            VideoTile {
                x: 0,
                y: 0,
                width: 64,
                height: 64,
                jpeg_payload: Bytes::from_static(&[0xff, 0xd8, 0x01, 0xff, 0xd9]),
            },
            VideoTile {
                x: 128,
                y: 64,
                width: 64,
                height: 64,
                jpeg_payload: Bytes::from_static(&[0xff, 0xd8, 0x02, 0x03, 0xff, 0xd9]),
            },
        ];
        let tile_payload = encode_jpeg_tiles(&tiles).expect("encode tiles");
        let decoded_tiles =
            decode_jpeg_tiles(tile_payload.clone(), 1280, 720).expect("decode tiles");
        assert_eq!(decoded_tiles, tiles);

        // Out-of-bounds tile must be rejected.
        assert!(decode_jpeg_tiles(tile_payload.clone(), 100, 100).is_err());

        let frame = VideoFrame {
            version: PROTOCOL_VERSION,
            codec: VideoCodec::JpegTiles,
            flags: VideoFlags::KEYFRAME,
            channel_id: 2,
            sender_id: 9,
            seq: 42,
            width: 1280,
            height: 720,
            timestamp_ms: 12_345,
            payload: tile_payload,
        };
        let encoded = frame.encode().expect("encode video frame");
        assert_eq!(encoded.len(), VIDEO_FRAME_HEADER_LEN + frame.payload.len());
        let decoded = VideoFrame::decode(encoded).expect("decode video frame");
        assert_eq!(decoded, frame);
        assert!(decoded.flags.contains(VideoFlags::KEYFRAME));

        let h264 = VideoFrame {
            codec: VideoCodec::H264,
            payload: Bytes::from_static(&[0, 0, 0, 1, 0x65, 0x88]),
            ..frame
        };
        let decoded = VideoFrame::decode(h264.encode().expect("encode h264")).expect("decode");
        assert_eq!(decoded.codec, VideoCodec::H264);
        assert_eq!(VideoCodec::try_from(3).expect("codec 3"), VideoCodec::H264);

        let audio = VideoFrame {
            codec: VideoCodec::Opus,
            flags: VideoFlags::NONE,
            width: 2,
            height: 0,
            payload: Bytes::from_static(&[0xfc, 0xff, 0xfe]),
            ..frame
        };
        let decoded = VideoFrame::decode(audio.encode().expect("encode opus")).expect("decode");
        assert_eq!(decoded, audio);
        assert!(decoded.codec.is_audio() && !VideoCodec::H264.is_audio());
        assert!(VideoCodec::try_from(5).is_err());
    }

    #[test]
    fn bot_and_watch_party_control_messages_round_trip() {
        let party = WatchPartyState {
            entry_id: 1,
            viewers: vec![],
            channel_id: 2,
            host_session_id: 4,
            host_nickname: "PartyBot".to_string(),
            media: AttachmentMetaDto {
                details: Default::default(),
                media_id: "0123456789abcdef0123456789abcdef".to_string(),
                filename: "movie.mp4".to_string(),
                mime_type: "video/mp4".to_string(),
                byte_len: 4096,
            },
            duration_ms: Some(90_000),
            playing: true,
            position_ms: 1_234,
            revision: 7,
            changed_by: 5,
            queue: vec![WatchPartyQueueItem {
                entry_id: 2,
                media: AttachmentMetaDto {
                    details: Default::default(),
                    media_id: "fedcba9876543210fedcba9876543210".to_string(),
                    filename: "next.webm".to_string(),
                    mime_type: "video/webm".to_string(),
                    byte_len: 512,
                },
                added_by: 5,
                added_by_nickname: "Guest".to_string(),
            }],
        };
        let peer = PeerInfo {
            session_id: 4,
            pubkey: [1u8; 32],
            nickname: "PartyBot".to_string(),
            channel_id: Some(2),
            self_muted: false,
            self_deafened: false,
            server_muted: false,
            is_admin: false,
            screen_sharing: false,
            is_bot: true,
        };
        let msgs = [
            ControlMessage::ClientAuth {
                pubkey: [1u8; 32],
                nickname: "PartyBot".to_string(),
                password: None,
                signature: vec![9; 64],
                is_bot: true,
            },
            ControlMessage::AuthOk {
                session_id: 4,
                is_admin: false,
                channels: Vec::new(),
                peers: vec![peer.clone()],
                active_screen_shares: Vec::new(),
                active_watch_parties: vec![party.clone()],
                active_draw_games: Vec::new(),
            },
            ControlMessage::PeerJoined(peer),
            ControlMessage::StartWatchParty {
                media_id: party.media.media_id.clone(),
                duration_ms: Some(90_000),
            },
            ControlMessage::WatchPartyControl {
                entry_id: 1,
                action: WatchPartyAction::Seek { position_ms: 5_000 },
            },
            ControlMessage::WatchPartyControl {
                entry_id: 1,
                action: WatchPartyAction::Pause,
            },
            ControlMessage::StopWatchParty { entry_id: 1 },
            ControlMessage::WatchPartyQueue(WatchPartyQueueRequest::Add {
                media_id: party.media.media_id.clone(),
            }),
            ControlMessage::WatchPartyQueue(WatchPartyQueueRequest::Remove { entry_id: 2 }),
            ControlMessage::WatchPartyQueue(WatchPartyQueueRequest::Advance { entry_id: 1 }),
            ControlMessage::WatchPartyUpdated(party),
            ControlMessage::WatchPartyEnded { channel_id: 2 },
        ];
        for msg in msgs {
            let encoded = encode_cbor_frame(&msg).expect("encode bot/party msg");
            let decoded: ControlMessage =
                decode_cbor_payload(&encoded[4..]).expect("decode bot/party msg");
            assert_eq!(decoded, msg);
        }
    }

    #[test]
    fn draw_game_control_messages_round_trip() {
        let summary = DrawGameSummary {
            game_id: 77,
            channel_id: 2,
            host_nickname: "Ann".to_string(),
            player_count: 3,
            in_progress: true,
            round: 1,
            rounds: 3,
        };
        let state = DrawGameState {
            game_id: 77,
            channel_id: 2,
            host_session_id: 1,
            settings: DrawGameSettings::default(),
            players: vec![DrawPlayerInfo {
                session_id: 1,
                nickname: "Ann".to_string(),
                score: 120,
                guessed: true,
                words_submitted: 2,
            }],
            phase: DrawGamePhase::Drawing {
                drawer: 1,
                remaining_ms: 40_000,
                total_ms: 80_000,
                hint: "_a_".to_string(),
                word: None,
            },
            round: 1,
            turn_id: 4,
            my_words: vec![DrawCustomWord {
                text: "rocket".to_string(),
                used: false,
            }],
            custom_words_left: 5,
            saveable_words: vec!["rocket".to_string()],
        };
        let msgs = [
            ControlMessage::DrawGame(DrawGameRequest::Create { channel_id: 2 }),
            ControlMessage::DrawGame(DrawGameRequest::Draw {
                ops: vec![
                    DrawOp::Paste {
                        transform: Default::default(),
                        x: 1,
                        y: 2,
                        width: 30,
                        height: 40,
                        to_x: 500,
                        to_y: 600,
                        transparent: true,
                        lasso: vec![1, 2, 31, 2, 16, 42],
                    },
                    DrawOp::Stroke {
                        color: 0xFF_0000,
                        points: vec![10, 20, 16, 30, 40, 16],
                    },
                    DrawOp::Extend {
                        points: vec![50, 60, 16],
                    },
                    DrawOp::Fill {
                        x: 3,
                        y: 4,
                        color: 0,
                    },
                    DrawOp::Undo,
                ],
            }),
            ControlMessage::DrawGame(DrawGameRequest::SubmitWords {
                words: vec!["rocket".to_string()],
            }),
            ControlMessage::DrawGameEvent(DrawGameEvent::Listed(summary)),
            ControlMessage::DrawGameEvent(DrawGameEvent::State(state)),
            ControlMessage::DrawGameEvent(DrawGameEvent::Closed {
                channel_id: 2,
                game_id: 77,
            }),
            ControlMessage::DrawGameEvent(DrawGameEvent::Chat(DrawChatEntry {
                kind: DrawChatKind::Correct,
                session_id: Some(3),
                nickname: "Bo".to_string(),
                text: "Bo guessed the word!".to_string(),
            })),
        ];
        for msg in msgs {
            let encoded = encode_cbor_frame(&msg).expect("encode draw game msg");
            let decoded: ControlMessage =
                decode_cbor_payload(&encoded[4..]).expect("decode draw game msg");
            assert_eq!(decoded, msg);
        }
    }

    #[test]
    fn screen_share_control_messages_round_trip() {
        let info = ScreenShareInfo {
            session_id: 7,
            channel_id: 2,
            codec: VideoCodec::JpegTiles,
            width: 1280,
            height: 720,
            fps: 15,
            source_name: "Monitor 1".to_string(),
            watcher_count: 3,
            encoder_name: "h264_vaapi".to_string(),
            bitrate_kbps: 8000,
            has_audio: true,
        };
        let msgs = [
            ControlMessage::StartScreenShare {
                width: 1280,
                height: 720,
                fps: 15,
                codec: VideoCodec::H264,
                source_name: "Monitor 1".to_string(),
                encoder_name: "h264_nvenc".to_string(),
                bitrate_kbps: 12_000,
                has_audio: true,
            },
            ControlMessage::StopScreenShare,
            ControlMessage::WatchScreenShare {
                presenter_session_id: 7,
                watch: true,
            },
            ControlMessage::WatchScreenShare {
                presenter_session_id: 7,
                watch: false,
            },
            ControlMessage::RequestScreenShareKeyframe {
                presenter_session_id: 7,
            },
            ControlMessage::ResyncScreenShare {
                presenter_session_id: 7,
            },
            ControlMessage::VideoUplinkReport {
                queue_delay_ms: 120,
                watcher_resyncs: 1,
            },
            ControlMessage::ScreenShareStarted(info.clone()),
            ControlMessage::ScreenShareUpdated(info),
            ControlMessage::ScreenShareStopped {
                session_id: 7,
                channel_id: 2,
            },
            ControlMessage::RequestVideoKeyframe,
        ];
        for msg in msgs {
            let encoded = encode_cbor_frame(&msg).expect("encode screen share msg");
            let decoded: ControlMessage =
                decode_cbor_payload(&encoded[4..]).expect("decode screen share msg");
            assert_eq!(decoded, msg);
        }
    }
}
