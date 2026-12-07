//! Headless chat & media view DTOs and filename/MIME helpers.

use std::path::{Path, PathBuf};

use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::{AttachmentMetaDto, ChannelId, ChatMessageDto, PublicKeyBytes};
use serde::{Deserialize, Serialize};

/// UI-ready chat message view model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageView {
    pub id: i64,
    pub channel_id: ChannelId,
    pub sender_pubkey_fingerprint: String,
    pub sender_nickname: String,
    pub is_own: bool,
    pub created_at_unix_ms: i64,
    pub edited_at_unix_ms: Option<i64>,
    pub deleted_at_unix_ms: Option<i64>,
    pub body: String,
    pub attachment: Option<AttachmentMetaDto>,
}

/// Paginated history result returned to UI / headless callers.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatHistoryPageView {
    pub channel_id: ChannelId,
    pub messages: Vec<ChatMessageView>,
    pub has_more: bool,
}

/// Event emitted when a chat message is soft-deleted.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageDeletedEvent {
    pub channel_id: ChannelId,
    pub message_id: i64,
    pub deleted_at_unix_ms: i64,
}

/// In-memory downloaded media payload (used for inline previews and headless tests).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DownloadedMedia {
    pub meta: AttachmentMetaDto,
    pub bytes: Vec<u8>,
}

/// Confirmation returned after saving an encrypted server attachment to local disk.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SavedMediaInfo {
    pub media_id: String,
    pub filename: String,
    pub path: String,
    pub byte_len: u64,
}

#[must_use]
pub fn to_chat_message_view(dto: ChatMessageDto, own_pubkey: &PublicKeyBytes) -> ChatMessageView {
    ChatMessageView {
        id: dto.id,
        channel_id: dto.channel_id,
        sender_pubkey_fingerprint: format_pubkey_fingerprint(&dto.sender_pubkey),
        sender_nickname: dto.sender_nickname,
        is_own: dto.sender_pubkey == *own_pubkey,
        created_at_unix_ms: dto.created_at_unix_ms,
        edited_at_unix_ms: dto.edited_at_unix_ms,
        deleted_at_unix_ms: dto.deleted_at_unix_ms,
        body: dto.body,
        attachment: dto.attachment,
    }
}

#[must_use]
pub fn sanitize_download_filename(raw: &str) -> String {
    let tail = raw.rsplit(['/', '\\']).next().unwrap_or("");
    let cleaned: String = tail
        .chars()
        .filter(|c| !c.is_control() && *c != '\0')
        .collect();
    let trimmed = cleaned.trim().trim_start_matches('.');
    let truncated: String = trimmed.chars().take(180).collect();
    let final_name = truncated.trim();
    if final_name.is_empty() {
        "attachment.bin".to_string()
    } else {
        final_name.to_string()
    }
}

#[must_use]
pub fn guess_mime_from_filename(filename: &str) -> String {
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase);
    match ext.as_deref() {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("gif") => "image/gif",
        Some("webp") => "image/webp",
        Some("bmp") => "image/bmp",
        Some("txt") | Some("log") => "text/plain",
        Some("md") => "text/markdown",
        Some("json") => "application/json",
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        Some("mp3") => "audio/mpeg",
        Some("ogg") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("ogv") => "video/ogg",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        Some("m4a") => "audio/mp4",
        Some("opus") => "audio/opus",
        Some("flac") => "audio/flac",
        _ => "application/octet-stream",
    }
    .to_string()
}

/// Pick a collision-free destination path inside `dir` for `filename`.
#[must_use]
pub fn unique_destination_path(dir: &Path, filename: &str) -> PathBuf {
    let safe = sanitize_download_filename(filename);
    let candidate = dir.join(&safe);
    if !candidate.exists() {
        return candidate;
    }

    let path_obj = Path::new(&safe);
    let stem = path_obj
        .file_stem()
        .and_then(|s| s.to_str())
        .filter(|s| !s.is_empty())
        .unwrap_or("attachment");
    let ext = path_obj.extension().and_then(|s| s.to_str());

    for idx in 1..=9999 {
        let name = match ext {
            Some(e) if !e.is_empty() => format!("{stem} ({idx}).{e}"),
            _ => format!("{stem} ({idx})"),
        };
        let next = dir.join(name);
        if !next.exists() {
            return next;
        }
    }

    dir.join(format!("{stem}-download"))
}
