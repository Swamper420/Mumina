//! Headless chat & media view DTOs and filename/MIME helpers.

use std::path::{Path, PathBuf};

use mumina_crypto::format_pubkey_fingerprint;
use mumina_protocol::{AccountId, AttachmentMetaDto, ChannelId, ChatMessageDto, PublicKeyBytes};
use mumina_video::{
    DecodedPixelFormat, MediaDecoder, MediaDecoderConfig, MediaItem, media_playback_status,
};
use serde::{Deserialize, Serialize};

use crate::ClientError;

/// Largest inline image preview size (mirrors `ChatPane.tsx`).
pub const MAX_INLINE_IMAGE_PREVIEW_BYTES: u64 = 10 * 1024 * 1024;

/// Inline image formats safely previewed in chat.
pub const SAFE_IMAGE_PREVIEW_MIMES: &[&str] = &[
    "image/png",
    "image/jpeg",
    "image/gif",
    "image/webp",
    "image/bmp",
    "image/avif",
];

/// Audio/video formats supported for inline playback and Watch Together.
pub const PLAYABLE_MEDIA_MIMES: &[&str] = &[
    "video/mp4",
    "video/webm",
    "video/ogg",
    "video/quicktime",
    "video/x-matroska",
    "video/x-msvideo",
    "video/avi",
    "video/mp2t",
    "video/mpeg",
    "video/x-flv",
    "audio/mpeg",
    "audio/mp4",
    "audio/aac",
    "audio/ogg",
    "audio/opus",
    "audio/webm",
    "audio/wav",
    "audio/x-wav",
    "audio/flac",
    "audio/x-flac",
    "audio/aiff",
    "audio/x-aiff",
];

/// Compatibility status of a file staged for chat upload.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "status", rename_all = "snake_case")]
pub enum MediaCompatibility {
    /// Supported image/audio/video format or regular non-media attachment.
    Compatible,
    /// Recognized media file that cannot be previewed or played inline / in Watch Together.
    IncompatibleMedia { reason: String },
}

/// Result of inspecting a local file before staging/uploading it to chat.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalFileInspection {
    pub path: String,
    pub filename: String,
    pub mime_type: String,
    pub byte_len: u64,
    pub compatibility: MediaCompatibility,
}

/// UI-ready chat message view model.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChatMessageView {
    pub sender_pubkey: PublicKeyBytes,
    pub mentioned: bool,
    pub mentions: Vec<mumina_protocol::Mention>,
    pub reactions: Vec<mumina_protocol::Reaction>,
    pub reply: Option<mumina_protocol::ReplyPreview>,
    pub pinned: bool,
    pub id: i64,
    pub channel_id: ChannelId,
    pub sender_pubkey_fingerprint: String,
    pub sender_nickname: String,
    pub is_own: bool,
    pub created_at_unix_ms: i64,
    pub edited_at_unix_ms: Option<i64>,
    pub deleted_at_unix_ms: Option<i64>,
    pub body: String,
    pub attachments: Vec<AttachmentMetaDto>,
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
pub fn to_chat_message_view(dto: ChatMessageDto, own_account: &AccountId) -> ChatMessageView {
    ChatMessageView {
        sender_pubkey: dto.sender_pubkey,
        mentioned: dto.mentions.iter().any(|m| m.pubkey == *own_account),
        mentions: dto.mentions,
        reactions: dto.reactions,
        reply: dto.reply,
        pinned: dto.pinned,
        id: dto.id,
        channel_id: dto.channel_id,
        sender_pubkey_fingerprint: format_pubkey_fingerprint(&dto.sender_pubkey),
        sender_nickname: dto.sender_nickname,
        is_own: dto.sender_pubkey == *own_account,
        created_at_unix_ms: dto.created_at_unix_ms,
        edited_at_unix_ms: dto.edited_at_unix_ms,
        deleted_at_unix_ms: dto.deleted_at_unix_ms,
        body: dto.body,
        attachments: dto.attachments,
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
        Some("heic") => "image/heic",
        Some("heif") => "image/heif",
        Some("avif") => "image/avif",
        Some("tif") | Some("tiff") => "image/tiff",
        Some("svg") => "image/svg+xml",
        Some("ico") => "image/x-icon",
        Some("jxl") => "image/jxl",
        Some("psd") => "image/vnd.adobe.photoshop",
        Some("txt") | Some("log") => "text/plain",
        Some("md") => "text/markdown",
        Some("json") => "application/json",
        Some("pdf") => "application/pdf",
        Some("zip") => "application/zip",
        Some("mp3") => "audio/mpeg",
        Some("ogg") | Some("oga") => "audio/ogg",
        Some("wav") => "audio/wav",
        Some("aac") => "audio/aac",
        Some("aif") | Some("aiff") => "audio/aiff",
        Some("wma") => "audio/x-ms-wma",
        Some("mid") | Some("midi") => "audio/midi",
        Some("amr") => "audio/amr",
        Some("mp4") | Some("m4v") => "video/mp4",
        Some("webm") => "video/webm",
        Some("ogv") => "video/ogg",
        Some("mov") => "video/quicktime",
        Some("mkv") => "video/x-matroska",
        Some("avi") => "video/x-msvideo",
        Some("flv") => "video/x-flv",
        Some("ts") => "video/mp2t",
        Some("mpg") | Some("mpeg") => "video/mpeg",
        Some("wmv") => "video/x-ms-wmv",
        Some("asf") => "video/x-ms-asf",
        Some("3gp") => "video/3gpp",
        Some("3g2") => "video/3gpp2",
        Some("m2ts") | Some("mts") => "video/mp2t",
        Some("vob") => "video/x-ms-vob",
        Some("rm") | Some("rmvb") => "application/vnd.rn-realmedia",
        Some("mxf") => "application/mxf",
        Some("m4a") => "audio/mp4",
        Some("opus") => "audio/opus",
        Some("flac") => "audio/flac",
        _ => "application/octet-stream",
    }
    .to_string()
}

/// Check whether a staged file is a media type incompatible with inline preview or playback.
///
/// Regular non-media files (PDF, ZIP, TXT, etc.) return [`MediaCompatibility::Compatible`].
#[must_use]
pub fn check_media_compatibility(
    filename: &str,
    mime_type: &str,
    byte_len: u64,
) -> MediaCompatibility {
    let resolved_mime = {
        let trimmed = mime_type.trim().to_ascii_lowercase();
        if trimmed.is_empty() || trimmed == "application/octet-stream" {
            guess_mime_from_filename(filename)
        } else {
            trimmed
        }
    };
    let ext = Path::new(filename)
        .extension()
        .and_then(|s| s.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();

    let is_image_ext = matches!(
        ext.as_str(),
        "heic"
            | "heif"
            | "avif"
            | "tif"
            | "tiff"
            | "svg"
            | "ico"
            | "jxl"
            | "psd"
            | "raw"
            | "dng"
            | "cr2"
            | "nef"
            | "arw"
            | "tga"
            | "exr"
            | "hdr"
    );
    if resolved_mime.starts_with("image/") || is_image_ext {
        if !SAFE_IMAGE_PREVIEW_MIMES.contains(&resolved_mime.as_str()) {
            return MediaCompatibility::IncompatibleMedia {
                reason: format!(
                    "Incompatible image file type \"{filename}\" ({resolved_mime}): cannot be previewed inline. Supported images: PNG, JPG, GIF, WebP, BMP, AVIF. You can still send it as a downloadable file."
                ),
            };
        }
        if byte_len > MAX_INLINE_IMAGE_PREVIEW_BYTES {
            return MediaCompatibility::IncompatibleMedia {
                reason: format!(
                    "Image \"{filename}\" exceeds the 10 MiB inline preview limit and will be sent as a downloadable file."
                ),
            };
        }
        return MediaCompatibility::Compatible;
    }

    let is_unsupported_av_ext = matches!(
        ext.as_str(),
        "wmv"
            | "wma"
            | "asf"
            | "3gp"
            | "3g2"
            | "vob"
            | "rm"
            | "rmvb"
            | "mxf"
            | "divx"
            | "f4v"
            | "mid"
            | "midi"
            | "amr"
            | "ac3"
            | "dts"
            | "ape"
            | "caf"
            | "m4b"
            | "ra"
            | "ram"
            | "ogm"
    );
    if resolved_mime.starts_with("video/")
        || resolved_mime.starts_with("audio/")
        || is_unsupported_av_ext
    {
        if !PLAYABLE_MEDIA_MIMES.contains(&resolved_mime.as_str()) {
            return MediaCompatibility::IncompatibleMedia {
                reason: format!(
                    "Incompatible media file type \"{filename}\" ({resolved_mime}): cannot be played inline or in Watch Together. Supported media: MP4, WebM, MKV, MOV, AVI, FLV, MPEG/TS, OGG, MP3, M4A, AAC, Opus, WAV, FLAC, AIFF. You can still send it as a downloadable file."
                ),
            };
        }
        return MediaCompatibility::Compatible;
    }

    MediaCompatibility::Compatible
}

/// Inspect a local file for staging via drag-and-drop or clipboard copy-paste, including
/// size validation, MIME detection, media compatibility check, and optional FFmpeg probe.
pub fn inspect_local_file(
    path: &Path,
    max_upload_bytes: Option<u64>,
) -> Result<LocalFileInspection, ClientError> {
    let meta = std::fs::metadata(path)?;
    if meta.is_dir() {
        return Err(ClientError::MediaError(
            "Cannot attach a folder. Drop or paste a file instead.".into(),
        ));
    }
    let byte_len = meta.len();
    if byte_len == 0 {
        return Err(ClientError::MediaError(
            "Cannot attach an empty (0-byte) file.".into(),
        ));
    }
    if let Some(limit) = max_upload_bytes
        && byte_len > limit
    {
        let filename = path.file_name().and_then(|s| s.to_str()).unwrap_or("file");
        return Err(ClientError::MediaError(format!(
            "File \"{filename}\" ({byte_len} bytes) exceeds server upload limit ({limit} bytes)."
        )));
    }

    let filename = path
        .file_name()
        .and_then(|s| s.to_str())
        .unwrap_or("attachment.bin")
        .to_string();
    let mime_type = guess_mime_from_filename(&filename);
    let mut compatibility = check_media_compatibility(&filename, &mime_type, byte_len);

    // If the extension looks like playable audio/video and FFmpeg is loaded, verify the container
    // and codecs can actually be opened using a streaming file reader (no full-file RAM copy).
    if compatibility == MediaCompatibility::Compatible
        && PLAYABLE_MEDIA_MIMES.contains(&mime_type.as_str())
        && media_playback_status().is_ok()
        && let Ok(file) = std::fs::File::open(path)
    {
        let probe_cfg = MediaDecoderConfig {
            max_width: 320,
            max_height: 180,
            format: DecodedPixelFormat::I420,
            audio_rate: Some(48_000),
        };
        if let Err(err) = MediaDecoder::open_reader(file, byte_len, &probe_cfg) {
            compatibility = MediaCompatibility::IncompatibleMedia {
                reason: format!(
                    "Incompatible media file \"{filename}\": {err}. It cannot be played inline or in Watch Together, though you can still send it as a downloadable file."
                ),
            };
        }
    }

    Ok(LocalFileInspection {
        path: path.to_string_lossy().into_owned(),
        filename,
        mime_type,
        byte_len,
        compatibility,
    })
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

/// Decode a still image (such as AVIF) via the bundled FFmpeg `MediaDecoder`, fitting it into
/// `max_w`×`max_h` and returning `(width, height, rgba_bytes)`.
pub fn decode_still_image_rgba(
    bytes: Vec<u8>,
    max_w: u16,
    max_h: u16,
) -> Result<(u32, u32, Vec<u8>), String> {
    let (decoder, info) =
        MediaDecoder::open(bytes, &rgba_config(max_w, max_h)).map_err(|e| e.to_string())?;
    if !info.has_video {
        return Err("image has no decodable frame".into());
    }
    pick_preview_frame(decoder, 1)
}

/// Decode a preview picture of a local video file (the first frame that is not a black fade-in)
/// without reading the whole file, fitted into `max_w`×`max_h`. Blocking: FFmpeg probes and
/// decodes on the calling thread, so call it from `spawn_blocking`.
pub fn decode_local_video_preview_rgba(
    path: &Path,
    max_w: u16,
    max_h: u16,
) -> Result<(u32, u32, Vec<u8>), String> {
    media_playback_status()?;
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let size = file.metadata().map_err(|e| e.to_string())?.len();
    let (decoder, info) = MediaDecoder::open_reader(file, size, &rgba_config(max_w, max_h))
        .map_err(|e| e.to_string())?;
    if !info.has_video {
        return Err("file has no video stream".into());
    }
    pick_preview_frame(decoder, 30)
}

fn rgba_config(max_w: u16, max_h: u16) -> MediaDecoderConfig {
    MediaDecoderConfig {
        max_width: max_w.max(16),
        max_height: max_h.max(16),
        format: DecodedPixelFormat::Rgba,
        audio_rate: None,
    }
}

/// Mean RGB level a frame needs to count as "not black" for previews.
const PREVIEW_MIN_LEVEL: u64 = 16;

/// The first of up to `max_frames` decoded pictures that is not (nearly) black, else the first.
fn pick_preview_frame(
    mut decoder: MediaDecoder,
    max_frames: usize,
) -> Result<(u32, u32, Vec<u8>), String> {
    let mut first: Option<(u32, u32, Vec<u8>)> = None;
    let mut seen = 0;
    while seen < max_frames {
        match decoder.next_item().map_err(|e| e.to_string())? {
            MediaItem::Video {
                width,
                height,
                data,
                ..
            } => {
                seen += 1;
                let w = u32::from(width);
                let h = u32::from(height);
                let expected = (w as usize) * (h as usize) * 4;
                if w == 0 || h == 0 || data.len() < expected {
                    continue;
                }
                let frame = &data[..expected];
                if seen == max_frames || frame_level(frame) >= PREVIEW_MIN_LEVEL {
                    return Ok((w, h, frame.to_vec()));
                }
                if first.is_none() {
                    first = Some((w, h, frame.to_vec()));
                }
            }
            MediaItem::Audio { .. } => {}
            MediaItem::End => break,
        }
    }
    first.ok_or_else(|| "media contained no video frame".into())
}

/// Mean RGB level of an RGBA frame, sampling every 16th pixel.
fn frame_level(rgba: &[u8]) -> u64 {
    let (pixels, _) = rgba.as_chunks::<4>();
    let (sum, count) = pixels
        .iter()
        .step_by(16)
        .fold((0u64, 0u64), |(sum, n), px| {
            (
                sum + u64::from(px[0]) + u64::from(px[1]) + u64::from(px[2]),
                n + 3,
            )
        });
    sum.checked_div(count).unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn preview_frame_level_tells_black_from_content() {
        let black = vec![0u8; 64 * 4];
        let dim: Vec<u8> = [8, 8, 8, 255].repeat(64);
        let bright: Vec<u8> = [200, 120, 40, 255].repeat(64);
        assert_eq!(frame_level(&black), 0);
        assert!(frame_level(&dim) < PREVIEW_MIN_LEVEL);
        assert_eq!(frame_level(&bright), 120);
        assert_eq!(frame_level(&[]), 0);
    }

    #[test]
    fn media_compatibility_flags_unsupported_images_and_av() {
        assert_eq!(
            check_media_compatibility("photo.png", "image/png", 1024),
            MediaCompatibility::Compatible
        );
        assert_eq!(
            check_media_compatibility("photo.avif", "image/avif", 1024),
            MediaCompatibility::Compatible
        );
        assert_eq!(
            check_media_compatibility("clip.mp4", "video/mp4", 4096),
            MediaCompatibility::Compatible
        );
        assert_eq!(
            check_media_compatibility("notes.pdf", "application/pdf", 2048),
            MediaCompatibility::Compatible
        );
        assert!(matches!(
            check_media_compatibility("iphone.heic", "image/heic", 1024),
            MediaCompatibility::IncompatibleMedia { .. }
        ));
        assert!(matches!(
            check_media_compatibility("vector.svg", "image/svg+xml", 1024),
            MediaCompatibility::IncompatibleMedia { .. }
        ));
        assert!(matches!(
            check_media_compatibility("old.wmv", "video/x-ms-wmv", 4096),
            MediaCompatibility::IncompatibleMedia { .. }
        ));
        assert!(matches!(
            check_media_compatibility("ringtone.mid", "application/octet-stream", 512),
            MediaCompatibility::IncompatibleMedia { .. }
        ));
        assert!(matches!(
            check_media_compatibility("huge.png", "image/png", MAX_INLINE_IMAGE_PREVIEW_BYTES + 1),
            MediaCompatibility::IncompatibleMedia { .. }
        ));
    }
}
