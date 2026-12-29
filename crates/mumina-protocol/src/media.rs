//! Chunked, resumable, deduplicating media uploads (`StreamKind::MediaUploadChunked`) and
//! ranged / chunked media downloads (`StreamKind::MediaDownloadChunked`).

use serde::{Deserialize, Serialize};

use crate::ChannelId;

/// Default wire chunk size for chunked uploads and downloads (512 KiB = 8 x 64 KiB AEAD blocks).
pub const DEFAULT_TRANSFER_CHUNK_BYTES: u32 = 512 * 1024;

/// Minimum wire chunk size (64 KiB, matching one at-rest AEAD block).
pub const MIN_TRANSFER_CHUNK_BYTES: u32 = 64 * 1024;

/// Maximum wire chunk size (4 MiB).
pub const MAX_TRANSFER_CHUNK_BYTES: u32 = 4 * 1024 * 1024;

/// Clamp and align a requested transfer chunk size to a multiple of `MIN_TRANSFER_CHUNK_BYTES`.
#[must_use]
pub const fn normalize_transfer_chunk_bytes(requested: u32) -> u32 {
    if requested <= MIN_TRANSFER_CHUNK_BYTES {
        return MIN_TRANSFER_CHUNK_BYTES;
    }
    let clamped = if requested > MAX_TRANSFER_CHUNK_BYTES {
        MAX_TRANSFER_CHUNK_BYTES
    } else {
        requested
    };
    (clamped / MIN_TRANSFER_CHUNK_BYTES) * MIN_TRANSFER_CHUNK_BYTES
}

/// QUIC application reset code for deliberate cancellation (discard staging).
pub const UPLOAD_CANCELLED: u32 = 0x6a;
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MediaDetails {
    pub modified_ms: Option<i64>,
    pub dimensions: Option<(u32, u32)>,
    pub duration_ms: Option<u64>,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadOptions {
    pub library: bool,
    /// The folder a library upload goes to. If it was deleted meanwhile, the file goes to the
    /// channel's top level.
    #[serde(default)]
    pub folder_id: Option<crate::FolderId>,
    pub details: MediaDetails,
}
/// First frame sent by the client on `StreamKind::MediaUploadChunked`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkedUploadInit {
    pub options: UploadOptions,
    pub channel_id: ChannelId,
    pub filename: String,
    pub mime_type: String,
    pub byte_len: u64,
    pub content_sha256: [u8; 32],
    /// Preferred transfer chunk size in bytes (aligned to 64 KiB by the server).
    pub chunk_size: u32,
    /// Optional token from a previous interrupted upload to resume from its confirmed offset.
    #[serde(default)]
    pub resume_upload_id: Option<String>,
}

/// Server reply to [`ChunkedUploadInit`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChunkedUploadInitResponse {
    /// An identical blob (same SHA-256 and length) is already stored on the server.
    /// Metadata was created immediately with zero extra disk usage and no payload transfer needed.
    Deduplicated(AttachmentMetaDto),
    /// Server is ready to receive chunks starting at `next_offset`.
    Ready {
        upload_id: String,
        chunk_size: u32,
        next_offset: u64,
    },
    /// Upload rejected (quota, size limit, unknown channel, etc.).
    Err { reason: String },
}

/// Precedes each raw chunk payload on `StreamKind::MediaUploadChunked`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkUploadHeader {
    pub offset: u64,
    pub len: u32,
    pub chunk_sha256: [u8; 32],
}

/// Server acknowledgement sent after each verified chunk on `StreamKind::MediaUploadChunked`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChunkUploadAck {
    /// Chunk verified and written to encrypted staging storage; server expects `next_offset` next.
    Accepted { next_offset: u64 },
    /// Final chunk verified, full-file SHA-256 matched, and attachment committed.
    Complete(AttachmentMetaDto),
    /// Upload failed and was aborted.
    Err { reason: String },
}

/// Range/chunk download request sent on `StreamKind::MediaDownloadChunked`.
///
/// Clients may send multiple sequential requests on the same bidirectional stream (for example
/// while seeking a large video) and finish the send half when done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChunkedDownloadRequest {
    pub media_id: String,
    /// Starting plaintext byte offset (0 for start of file).
    pub offset: u64,
    /// Maximum number of plaintext bytes to stream (`None` = until EOF).
    #[serde(default)]
    pub max_len: Option<u64>,
    /// Preferred chunk size in bytes (server clamps to `MIN_TRANSFER_CHUNK_BYTES..=MAX_TRANSFER_CHUNK_BYTES`).
    pub chunk_size: u32,
}

/// Server reply to [`ChunkedDownloadRequest`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChunkedDownloadResponse {
    /// Followed by chunk frames (`DownloadChunkHeader` + `len` raw bytes) totalling `length` bytes.
    Ok {
        meta: AttachmentMetaDto,
        content_sha256: [u8; 32],
        offset: u64,
        length: u64,
        chunk_size: u32,
    },
    Err {
        reason: String,
    },
}

/// Precedes each raw plaintext chunk payload on `StreamKind::MediaDownloadChunked`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DownloadChunkHeader {
    pub offset: u64,
    pub len: u32,
    pub chunk_sha256: [u8; 32],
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{decode_cbor_payload, encode_cbor_frame};

    #[test]
    fn normalize_chunk_size_clamps_and_aligns() {
        assert_eq!(normalize_transfer_chunk_bytes(0), MIN_TRANSFER_CHUNK_BYTES);
        assert_eq!(
            normalize_transfer_chunk_bytes(1024),
            MIN_TRANSFER_CHUNK_BYTES
        );
        assert_eq!(
            normalize_transfer_chunk_bytes(100_000),
            MIN_TRANSFER_CHUNK_BYTES
        );
        assert_eq!(
            normalize_transfer_chunk_bytes(DEFAULT_TRANSFER_CHUNK_BYTES),
            DEFAULT_TRANSFER_CHUNK_BYTES
        );
        assert_eq!(
            normalize_transfer_chunk_bytes(u32::MAX),
            MAX_TRANSFER_CHUNK_BYTES
        );
    }

    #[test]
    fn chunked_media_frames_round_trip() {
        let meta = AttachmentMetaDto {
            details: Default::default(),
            media_id: "ab".repeat(16),
            filename: "movie.mkv".into(),
            mime_type: "video/x-matroska".into(),
            byte_len: 5 * 1024 * 1024 * 1024,
        };

        let init = ChunkedUploadInit {
            options: Default::default(),
            channel_id: 1,
            filename: meta.filename.clone(),
            mime_type: meta.mime_type.clone(),
            byte_len: meta.byte_len,
            content_sha256: [0x11; 32],
            chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
            resume_upload_id: Some("cd".repeat(16)),
        };
        let enc = encode_cbor_frame(&init).expect("encode init");
        assert_eq!(
            decode_cbor_payload::<ChunkedUploadInit>(&enc[4..]).expect("decode init"),
            init
        );

        for resp in [
            ChunkedUploadInitResponse::Deduplicated(meta.clone()),
            ChunkedUploadInitResponse::Ready {
                upload_id: "ef".repeat(16),
                chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
                next_offset: 1024 * 1024,
            },
            ChunkedUploadInitResponse::Err {
                reason: "quota".into(),
            },
        ] {
            let enc = encode_cbor_frame(&resp).expect("encode resp");
            assert_eq!(
                decode_cbor_payload::<ChunkedUploadInitResponse>(&enc[4..]).expect("decode resp"),
                resp
            );
        }

        let hdr = ChunkUploadHeader {
            offset: 524_288,
            len: 524_288,
            chunk_sha256: [0x22; 32],
        };
        let enc = encode_cbor_frame(&hdr).expect("encode hdr");
        assert_eq!(
            decode_cbor_payload::<ChunkUploadHeader>(&enc[4..]).expect("decode hdr"),
            hdr
        );

        for ack in [
            ChunkUploadAck::Accepted {
                next_offset: 1_048_576,
            },
            ChunkUploadAck::Complete(meta.clone()),
            ChunkUploadAck::Err {
                reason: "bad chunk".into(),
            },
        ] {
            let enc = encode_cbor_frame(&ack).expect("encode ack");
            assert_eq!(
                decode_cbor_payload::<ChunkUploadAck>(&enc[4..]).expect("decode ack"),
                ack
            );
        }

        let dl_req = ChunkedDownloadRequest {
            media_id: meta.media_id.clone(),
            offset: 1024 * 1024,
            max_len: Some(512 * 1024),
            chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
        };
        let enc = encode_cbor_frame(&dl_req).expect("encode dl_req");
        assert_eq!(
            decode_cbor_payload::<ChunkedDownloadRequest>(&enc[4..]).expect("decode dl_req"),
            dl_req
        );

        let dl_resp = ChunkedDownloadResponse::Ok {
            meta,
            content_sha256: [0x33; 32],
            offset: 1024 * 1024,
            length: 512 * 1024,
            chunk_size: DEFAULT_TRANSFER_CHUNK_BYTES,
        };
        let enc = encode_cbor_frame(&dl_resp).expect("encode dl_resp");
        assert_eq!(
            decode_cbor_payload::<ChunkedDownloadResponse>(&enc[4..]).expect("decode dl_resp"),
            dl_resp
        );

        let dl_hdr = DownloadChunkHeader {
            offset: 1024 * 1024,
            len: 512 * 1024,
            chunk_sha256: [0x44; 32],
        };
        let enc = encode_cbor_frame(&dl_hdr).expect("encode dl_hdr");
        assert_eq!(
            decode_cbor_payload::<DownloadChunkHeader>(&enc[4..]).expect("decode dl_hdr"),
            dl_hdr
        );
    }
}
