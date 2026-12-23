//! Shared chat metadata. An empty `frames` list removes that emoji from the server.
use super::{AttachmentMetaDto, ChannelId, PublicKeyBytes};
use serde::{Deserialize, Serialize};

/// Canonical resolution (width and height in pixels) of server emojis.
pub const EMOJI_SIDE: u32 = 64;
/// Maximum number of frames in an animated/video emoji (5 seconds at 10 fps).
pub const MAX_EMOJI_FRAMES: usize = 50;
/// Maximum playback duration (ms) of an animated/video emoji.
pub const MAX_EMOJI_DURATION_MS: u32 = 5_000;
/// Maximum input video duration (ms) accepted when creating a video emoji (2 minutes).
pub const MAX_EMOJI_VIDEO_SOURCE_MS: u64 = 120_000;
/// Minimum delay between frames (ms) in an animated/video emoji.
pub const MIN_EMOJI_FRAME_DELAY_MS: u16 = 40;
/// Maximum total encoded payload bytes across all frames of one emoji.
pub const MAX_EMOJI_BYTES: usize = 512 * 1024;
/// Maximum number of attachments allowed on a single chat message.
pub const MAX_MESSAGE_ATTACHMENTS: usize = 8;

/// Lightweight emoji manifest entry sent on connect so clients only fetch uncached emojis.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EmojiSummary {
    pub name: String,
    pub owner: PublicKeyBytes,
    /// First 8 bytes of the SHA-256 digest of the emoji's delay + frames.
    pub hash: [u8; 8],
}

/// A custom server emoji (static 64×64 PNG or animated/video sequence of 64×64 PNG/JPEG frames).
/// An empty `frames` list signals deletion.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ServerEmoji {
    pub name: String,
    pub owner: PublicKeyBytes,
    /// Content hash (first 8 bytes of SHA-256 over delay + frames; zeroed when deleted).
    #[serde(default)]
    pub hash: [u8; 8],
    /// Delay per frame in milliseconds (0 for static single-frame emojis).
    #[serde(default)]
    pub frame_delay_ms: u16,
    /// Encoded 64×64 image frames (PNG/JPEG/WebP). Empty means deleted.
    #[serde(with = "crate::cbor_bytes::list")]
    pub frames: Vec<Vec<u8>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reaction {
    /// Server-local `:name:` emoji shortcode.
    pub emoji: String,
    pub users: Vec<PublicKeyBytes>,
    /// Last known nickname of each of `users`, in the same order. Empty from an 8.4 server;
    /// a single name is empty when the server doesn't know it.
    #[serde(default)]
    pub names: Vec<String>,
}

/// One historical revision of an edited chat message (stored oldest to newest).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MessageEdit {
    /// Message text before it was replaced by the subsequent edit.
    pub body: String,
    /// Unix timestamp (ms) when this version was superseded by an edit.
    pub edited_at_unix_ms: i64,
}

/// Per-channel unread and read-cursor summary for the authenticated user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChannelReadState {
    pub channel_id: ChannelId,
    /// Highest message ID read by this user in `channel_id` (0 if none).
    pub last_read_message_id: i64,
    /// Non-deleted messages after `last_read_message_id` from other users.
    pub unread_count: u32,
    /// Subset of unread messages that explicitly mention this user.
    pub mention_count: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum SocialEvent {
    /// Full manifest of server emojis sent on connect; clients fetch only uncached entries.
    EmojiCatalog(Vec<EmojiSummary>),
    Emoji(ServerEmoji),
    Reactions {
        channel_id: ChannelId,
        message_id: i64,
        reactions: Vec<Reaction>,
    },
    Typing {
        channel_id: ChannelId,
        pubkey: PublicKeyBytes,
        nickname: String,
        typing: bool,
    },
    ReadState(Vec<ChannelReadState>),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mention {
    pub nickname: String,
    pub pubkey: PublicKeyBytes,
}

/// Retransmissions keep the same client_id, even across a reconnect.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatPost {
    pub client_id: [u8; 16],
    pub channel_id: ChannelId,
    pub body: String,
    #[serde(default)]
    pub attachment_ids: Vec<String>,
    pub reply_to: Option<i64>,
    pub mentions: Vec<Mention>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReplyPreview {
    pub id: i64,
    pub author: String,
    /// None when the original has been deleted.
    pub excerpt: Option<String>,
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
