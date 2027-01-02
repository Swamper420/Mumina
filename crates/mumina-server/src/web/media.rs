//! Short-lived per-session media bearer tokens and authenticated HTTP `Range` streaming over
//! Mumina's O(1)-seekable 64 KiB AEAD encrypted media blobs.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, PoisonError};

use axum::body::Body;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode, header};
use axum::response::{IntoResponse, Response};
use futures_util::StreamExt;
use mumina_crypto::random_bytes;
use mumina_protocol::{DEFAULT_TRANSFER_CHUNK_BYTES, SessionId};
use serde::Deserialize;

use super::WebAppState;

/// In-memory map of active web session media tokens (`token_hex -> session_id`).
/// Tokens are minted when a web session authenticates and revoked immediately on disconnect.
#[derive(Clone, Default)]
pub struct MediaTokenStore {
    tokens: Arc<Mutex<HashMap<String, SessionId>>>,
}

impl MediaTokenStore {
    #[must_use]
    pub fn issue(&self, session_id: SessionId) -> String {
        let token = hex::encode(random_bytes::<32>());
        let mut guard = self.tokens.lock().unwrap_or_else(PoisonError::into_inner);
        guard.insert(token.clone(), session_id);
        token
    }

    pub fn revoke(&self, token: &str) {
        let mut guard = self.tokens.lock().unwrap_or_else(PoisonError::into_inner);
        guard.remove(token);
    }

    #[must_use]
    pub fn validate(&self, token: &str) -> bool {
        let guard = self.tokens.lock().unwrap_or_else(PoisonError::into_inner);
        guard.contains_key(token)
    }
}

#[derive(Debug, Deserialize)]
pub struct TokenQuery {
    pub token: Option<String>,
}

/// Applied to every stored file. Members choose the bytes and the MIME type, and the response comes
/// from the origin that holds the device key, so it must never run as a page of that origin. The
/// allowances are for the plain viewer a browser builds around a media file opened in its own tab.
const MEDIA_CSP: &str =
    "sandbox; default-src 'none'; img-src 'self'; media-src 'self'; style-src 'unsafe-inline'";

/// Types a browser may show in place. Everything else (HTML, SVG, PDF, text) is downloaded.
fn shows_inline(mime: &str) -> bool {
    mime.starts_with("video/")
        || mime.starts_with("audio/")
        || matches!(
            mime,
            "image/png" | "image/jpeg" | "image/gif" | "image/webp" | "image/avif" | "image/bmp"
        )
}

fn extract_bearer<'a>(headers: &'a HeaderMap, query: &'a TokenQuery) -> Option<&'a str> {
    if let Some(auth) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        && let Some(token) = auth.strip_prefix("Bearer ")
    {
        return Some(token.trim());
    }
    query.token.as_deref()
}

/// `GET /api/media/{media_id}`: streams plaintext bytes from an O(1)-seekable AEAD blob,
/// honoring HTTP `Range: bytes=start-end` for `<video>`, `<audio>`, and download requests.
pub(crate) async fn get_media(
    State(app): State<WebAppState>,
    Path(media_id): Path<String>,
    Query(query): Query<TokenQuery>,
    headers: HeaderMap,
) -> Response {
    let Some(token) = extract_bearer(&headers, &query) else {
        return (StatusCode::UNAUTHORIZED, "missing media token").into_response();
    };
    if !app.media_tokens.validate(token) {
        return (StatusCode::UNAUTHORIZED, "invalid or expired media token").into_response();
    }

    let blob = match app.shared.store.open_media_blob(media_id).await {
        Ok(b) => b,
        Err(_) => return (StatusCode::NOT_FOUND, "media not found").into_response(),
    };
    let total_len = blob.meta.byte_len;
    let mime = blob.meta.mime_type.clone();
    let disposition = if shows_inline(&mime) {
        "inline"
    } else {
        "attachment"
    };
    let content_disposition = format_content_disposition(disposition, &blob.meta.filename);

    let range_header = headers.get(header::RANGE).and_then(|v| v.to_str().ok());
    let (status, start, length) = match range_header {
        Some(raw) => match parse_byte_range(raw, total_len) {
            Some((s, e)) => (StatusCode::PARTIAL_CONTENT, s, e - s + 1),
            None => {
                return Response::builder()
                    .status(StatusCode::RANGE_NOT_SATISFIABLE)
                    .header(header::CONTENT_RANGE, format!("bytes */{total_len}"))
                    .body(Body::empty())
                    .unwrap_or_else(|_| StatusCode::RANGE_NOT_SATISFIABLE.into_response());
            }
        },
        None => (StatusCode::OK, 0, total_len),
    };

    let (actual_len, _chunk_size, rx) =
        match blob.stream_range(start, Some(length), DEFAULT_TRANSFER_CHUNK_BYTES) {
            Ok(v) => v,
            Err(_) => return (StatusCode::INTERNAL_SERVER_ERROR, "stream error").into_response(),
        };

    let byte_stream = tokio_stream_from_rx(rx).map(|res| match res {
        Ok((_hdr, bytes)) => Ok::<_, std::io::Error>(bytes::Bytes::from(bytes)),
        Err(err) => Err(std::io::Error::other(err.to_string())),
    });

    let mut builder = Response::builder()
        .status(status)
        .header(header::CONTENT_TYPE, mime)
        .header(header::CONTENT_LENGTH, actual_len.to_string())
        .header(header::ACCEPT_RANGES, "bytes")
        .header(header::CACHE_CONTROL, "private, max-age=3600")
        .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
        .header(header::CONTENT_SECURITY_POLICY, MEDIA_CSP)
        .header(header::CONTENT_DISPOSITION, content_disposition);

    if status == StatusCode::PARTIAL_CONTENT && actual_len > 0 {
        let end = start + actual_len - 1;
        builder = builder.header(
            header::CONTENT_RANGE,
            format!("bytes {start}-{end}/{total_len}"),
        );
    }

    builder
        .body(Body::from_stream(byte_stream))
        .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response())
}

/// `GET /api/thumbnail/{media_id}`: serves the JPEG thumbnail for a video or image attachment.
pub(crate) async fn get_thumbnail(
    State(app): State<WebAppState>,
    Path(media_id): Path<String>,
    Query(query): Query<TokenQuery>,
    headers: HeaderMap,
) -> Response {
    let Some(token) = extract_bearer(&headers, &query) else {
        return (StatusCode::UNAUTHORIZED, "missing media token").into_response();
    };
    if !app.media_tokens.validate(token) {
        return (StatusCode::UNAUTHORIZED, "invalid or expired media token").into_response();
    }

    match app.shared.store.video_thumbnail(media_id).await {
        Ok(Some(jpeg)) => Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "image/jpeg")
            .header(header::CACHE_CONTROL, "private, max-age=86400")
            .header(header::X_CONTENT_TYPE_OPTIONS, "nosniff")
            .header(header::CONTENT_SECURITY_POLICY, MEDIA_CSP)
            .body(Body::from(jpeg))
            .unwrap_or_else(|_| StatusCode::INTERNAL_SERVER_ERROR.into_response()),
        _ => (StatusCode::NOT_FOUND, "thumbnail unavailable").into_response(),
    }
}

/// Minimal `futures_util::Stream` adapter for `tokio::sync::mpsc::Receiver` (avoids pulling in
/// `tokio-stream`).
fn tokio_stream_from_rx<T: Send + 'static>(
    rx: tokio::sync::mpsc::Receiver<T>,
) -> impl futures_util::Stream<Item = T> {
    futures_util::stream::unfold(rx, |mut rx| async move {
        rx.recv().await.map(|item| (item, rx))
    })
}

/// Parse a single HTTP `Range: bytes=start-end` header into inclusive `(start, end)` bounds.
pub fn parse_byte_range(header: &str, total_len: u64) -> Option<(u64, u64)> {
    if total_len == 0 {
        return None;
    }
    let spec = header.trim().strip_prefix("bytes=")?;
    // Multi-range requests are not needed; handle the first range cleanly.
    let first = spec.split(',').next()?.trim();
    let (start_s, end_s) = first.split_once('-')?;
    if start_s.is_empty() {
        let suffix: u64 = end_s.parse().ok()?;
        if suffix == 0 {
            return None;
        }
        let start = total_len.saturating_sub(suffix);
        return Some((start, total_len - 1));
    }
    let start: u64 = start_s.parse().ok()?;
    if start >= total_len {
        return None;
    }
    let end = if end_s.is_empty() {
        total_len - 1
    } else {
        end_s.parse::<u64>().ok()?.min(total_len - 1)
    };
    (start <= end).then_some((start, end))
}

fn sanitize_header_filename(name: &str) -> String {
    name.chars()
        .filter(|c| !c.is_ascii_control() && !matches!(c, '"' | '\\' | '\r' | '\n'))
        .take(128)
        .collect()
}

fn format_content_disposition(disposition: &str, raw_name: &str) -> String {
    let cleaned = sanitize_header_filename(raw_name);
    let cleaned = if cleaned.is_empty() {
        "download".to_string()
    } else {
        cleaned
    };
    if cleaned.is_ascii() {
        return format!("{disposition}; filename=\"{cleaned}\"");
    }
    let fallback: String = cleaned
        .chars()
        .map(|c| if c.is_ascii() { c } else { '_' })
        .collect();
    let encoded = percent_encode_rfc5987(&cleaned);
    format!("{disposition}; filename=\"{fallback}\"; filename*=UTF-8''{encoded}")
}

fn percent_encode_rfc5987(input: &str) -> String {
    let mut out = String::with_capacity(input.len() * 2);
    for byte in input.bytes() {
        let is_attr_char = byte.is_ascii_alphanumeric()
            || matches!(
                byte,
                b'!' | b'#' | b'$' | b'&' | b'+' | b'-' | b'.' | b'^' | b'_' | b'`' | b'|' | b'~'
            );
        if is_attr_char {
            out.push(char::from(byte));
        } else {
            out.push('%');
            out.push(hex_upper(byte >> 4));
            out.push(hex_upper(byte & 0x0f));
        }
    }
    out
}

const fn hex_upper(nibble: u8) -> char {
    match nibble {
        0..=9 => (b'0' + nibble) as char,
        _ => (b'A' + (nibble - 10)) as char,
    }
}

#[cfg(test)]
mod tests {
    use super::{parse_byte_range, shows_inline};

    #[test]
    fn only_media_types_show_inline() {
        for mime in ["video/mp4", "audio/flac", "image/png", "image/jpeg"] {
            assert!(shows_inline(mime), "{mime}");
        }
        for mime in [
            "text/html",
            "image/svg+xml",
            "application/xhtml+xml",
            "application/pdf",
            "text/plain",
            "application/octet-stream",
        ] {
            assert!(!shows_inline(mime), "{mime}");
        }
    }

    #[test]
    fn byte_range_parsing() {
        assert_eq!(parse_byte_range("bytes=0-99", 1000), Some((0, 99)));
        assert_eq!(parse_byte_range("bytes=500-", 1000), Some((500, 999)));
        assert_eq!(parse_byte_range("bytes=-200", 1000), Some((800, 999)));
        assert_eq!(parse_byte_range("bytes=900-5000", 1000), Some((900, 999)));
        assert_eq!(parse_byte_range("bytes=1000-1001", 1000), None);
        assert_eq!(parse_byte_range("bytes=0-0", 0), None);
    }
}
