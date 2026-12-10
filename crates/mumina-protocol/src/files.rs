//! Shared Files library: the server-wide list of files people share, carried on
//! `StreamKind::Files`.
//!
//! A *library file* is uploaded with the ordinary `StreamKind::MediaUpload` stream and then
//! published with `FilesFrame::AddToLibrary`. A *chat file* is an attachment of a live chat
//! message. Both are listed. Every file belongs to a channel, which acts as its folder.
//!
//! This is additive and keeps protocol v5: older clients never open `StreamKind::Files`, and an
//! older server drops the stream, which newer clients report as "server does not support Files".

use serde::{Deserialize, Serialize};

use crate::{AttachmentMetaDto, ChannelId, PublicKeyBytes};

/// Files per `FilesFrame::Listing` page (well inside `MAX_FRAME_BYTES` even with long names).
pub const FILES_LIST_PAGE: usize = 256;

/// One listed file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SharedFileDto {
    pub meta: AttachmentMetaDto,
    /// The channel the file was uploaded to (its folder).
    pub channel_id: ChannelId,
    pub uploader_pubkey: PublicKeyBytes,
    /// Last nickname the server saw for the uploader.
    pub uploader_nickname: String,
    /// The uploader last connected as a bot.
    pub uploader_is_bot: bool,
    pub created_at_unix_ms: i64,
    /// Published to the library (not only attached to a chat message).
    pub in_library: bool,
    /// Newest live chat message carrying the file, if any.
    pub message_id: Option<i64>,
}

/// Frames on `StreamKind::Files`. Requests carry a `request_id`; the server answers each with
/// `Listing` pages (for `List`), `Done`, or `Error`. Change events are pushed to every open
/// Files stream.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilesFrame {
    /// Client -> server: list every file (answered by `Listing` pages, newest first).
    List { request_id: u64 },
    /// Client -> server: publish an uploaded file (uploader or admin only).
    AddToLibrary { request_id: u64, media_id: String },
    /// Client -> server: rename a library file (uploader or admin only).
    Rename {
        request_id: u64,
        media_id: String,
        filename: String,
    },
    /// Client -> server: take a file out of the library (uploader or admin only). The file is
    /// deleted unless a chat message still carries it.
    Remove { request_id: u64, media_id: String },

    /// Server -> client: one page of a `List` answer; `done` marks the last page.
    Listing {
        request_id: u64,
        files: Vec<SharedFileDto>,
        done: bool,
    },
    /// Server -> client: the request succeeded.
    Done { request_id: u64 },
    /// Server -> client: a file was added or changed.
    Upsert(SharedFileDto),
    /// Server -> client: a file is no longer listed.
    Removed { media_id: String },
    /// Server -> client: changes were missed (or a channel went away); list again.
    Resync,
    /// Server -> client: a request failed (`request_id` set) or the stream hit an error.
    Error {
        request_id: Option<u64>,
        message: String,
    },
}

/// Whether `pubkey` may rename / remove `file`.
#[must_use]
pub fn can_manage_shared_file(
    file: &SharedFileDto,
    pubkey: &PublicKeyBytes,
    is_admin: bool,
) -> bool {
    is_admin || &file.uploader_pubkey == pubkey
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode_cbor_payload, encode_cbor_frame};

    fn sample() -> SharedFileDto {
        SharedFileDto {
            meta: AttachmentMetaDto {
                media_id: "ab".repeat(16),
                filename: "song.flac".into(),
                mime_type: "audio/flac".into(),
                byte_len: 1234,
            },
            channel_id: 2,
            uploader_pubkey: [9u8; 32],
            uploader_nickname: "buh".into(),
            uploader_is_bot: false,
            created_at_unix_ms: 1_700_000_000_000,
            in_library: true,
            message_id: Some(7),
        }
    }

    #[test]
    fn files_frames_cbor_round_trip() {
        let frames = [
            FilesFrame::List { request_id: 1 },
            FilesFrame::AddToLibrary {
                request_id: 2,
                media_id: "cd".repeat(16),
            },
            FilesFrame::Rename {
                request_id: 3,
                media_id: "cd".repeat(16),
                filename: "new.txt".into(),
            },
            FilesFrame::Remove {
                request_id: 4,
                media_id: "cd".repeat(16),
            },
            FilesFrame::Listing {
                request_id: 1,
                files: vec![sample()],
                done: true,
            },
            FilesFrame::Done { request_id: 2 },
            FilesFrame::Upsert(sample()),
            FilesFrame::Removed {
                media_id: "ef".repeat(16),
            },
            FilesFrame::Resync,
            FilesFrame::Error {
                request_id: None,
                message: "nope".into(),
            },
        ];
        for frame in frames {
            let encoded = encode_cbor_frame(&frame).expect("encode");
            let decoded: FilesFrame = decode_cbor_payload(&encoded[4..]).expect("decode");
            assert_eq!(decoded, frame);
        }
    }

    #[test]
    fn a_full_listing_page_fits_in_one_frame() {
        let mut file = sample();
        file.meta.filename = "é".repeat(180);
        file.meta.mime_type = "x".repeat(128);
        file.uploader_nickname = "ü".repeat(64);
        let frame = FilesFrame::Listing {
            request_id: u64::MAX,
            files: vec![file; FILES_LIST_PAGE],
            done: false,
        };
        assert!(encode_cbor_frame(&frame).is_ok());
    }

    #[test]
    fn only_the_uploader_or_an_admin_manages_a_file() {
        let file = sample();
        assert!(can_manage_shared_file(&file, &[9u8; 32], false));
        assert!(!can_manage_shared_file(&file, &[1u8; 32], false));
        assert!(can_manage_shared_file(&file, &[1u8; 32], true));
    }
}
