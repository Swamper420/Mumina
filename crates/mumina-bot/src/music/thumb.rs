//! Resize and encode `yt-dlp`-fetched thumbnails to crisp 512px baseline JPEGs for chat.
//!
//! Uses Mumina's runtime-loaded FFmpeg (`MediaDecoder`, aspect-fit downscaling to `<= 512×512`)
//! paired with the pure-Rust `JpegEncoder` from `mumina-video`. Zero extra crate dependencies.

use std::fs;
use std::path::{Path, PathBuf};

use mumina_video::{DecodedPixelFormat, JpegEncoder, MediaDecoder, MediaDecoderConfig, MediaItem};

use crate::BotError;

/// Maximum edge length (width or height, in pixels) for music-bot chat thumbnails.
pub const MAX_THUMBNAIL_PX: u16 = 512;
const THUMB_JPEG_QUALITY: u8 = 84;
/// Fallback size cap when FFmpeg image decoding is unavailable at runtime.
const MAX_PASSTHROUGH_BYTES: usize = 512 * 1024;

/// Locate a thumbnail written by `yt-dlp --write-thumbnail` next to the downloaded audio file
/// (`<stem>.{jpg,jpeg,webp,png,bmp}` inside `tmp_dir`, excluding `audio_path`).
#[must_use]
pub fn find_downloaded_thumbnail(
    tmp_dir: &Path,
    stem: &str,
    audio_path: Option<&Path>,
) -> Option<PathBuf> {
    let prefix = format!("{stem}.");
    let entries = fs::read_dir(tmp_dir).ok()?;
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if audio_path.is_some_and(|a| a == path) {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if !name.starts_with(&prefix) {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_ascii_lowercase)
            .unwrap_or_default();
        if matches!(ext.as_str(), "jpg" | "jpeg" | "webp" | "png" | "bmp") {
            return Some(path);
        }
    }
    None
}

/// Convert `src_path` (JPEG/WebP/PNG/BMP) into a `<= 512×512` baseline JPEG written to `dst_jpg`.
///
/// Returns `Ok(true)` if a thumbnail was written to `dst_jpg`, or `Ok(false)` if the input could
/// not be decoded and was too large/unsuitable to pass through safely.
pub fn normalize_thumbnail_512(src_path: &Path, dst_jpg: &Path) -> Result<bool, BotError> {
    let bytes = fs::read(src_path)?;
    if bytes.is_empty() {
        return Ok(false);
    }

    if let Some(jpeg_bytes) = decode_and_scale_to_jpeg(&bytes, MAX_THUMBNAIL_PX) {
        if let Some(parent) = dst_jpg.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(dst_jpg, jpeg_bytes)?;
        return Ok(true);
    }

    // Graceful fallback when FFmpeg is unavailable (e.g. unit-test host without FFmpeg libs):
    // accept already-valid JPEG images up to 512 KiB as-is.
    if bytes.len() <= MAX_PASSTHROUGH_BYTES && bytes.starts_with(&[0xFF, 0xD8, 0xFF]) {
        if let Some(parent) = dst_jpg.parent() {
            fs::create_dir_all(parent)?;
        }
        fs::write(dst_jpg, bytes)?;
        return Ok(true);
    }

    Ok(false)
}

/// Decode `image_bytes` with FFmpeg `MediaDecoder` aspect-fit to `max_px × max_px` and encode to
/// baseline JPEG bytes.
#[must_use]
pub fn decode_and_scale_to_jpeg(image_bytes: &[u8], max_px: u16) -> Option<Vec<u8>> {
    let cfg = MediaDecoderConfig {
        max_width: max_px.max(16),
        max_height: max_px.max(16),
        format: DecodedPixelFormat::Rgba,
        audio_rate: None,
    };
    let (mut decoder, info) = MediaDecoder::open(image_bytes.to_vec(), &cfg).ok()?;
    if !info.has_video {
        return None;
    }
    loop {
        match decoder.next_item().ok()? {
            MediaItem::Video {
                width,
                height,
                data,
                ..
            } => {
                let w = usize::from(width);
                let h = usize::from(height);
                if w < 2 || h < 2 || data.len() < w * h * 4 {
                    return None;
                }
                let mut rgb = Vec::with_capacity(w * h * 3);
                // Composite alpha over Dark Aero background (#0d0d0d).
                const BG: u16 = 13;
                for px in data[..w * h * 4].as_chunks::<4>().0 {
                    let a = u16::from(px[3]);
                    let inv = 255 - a;
                    rgb.push(((u16::from(px[0]) * a + BG * inv) / 255) as u8);
                    rgb.push(((u16::from(px[1]) * a + BG * inv) / 255) as u8);
                    rgb.push(((u16::from(px[2]) * a + BG * inv) / 255) as u8);
                }
                let encoder = JpegEncoder::new(THUMB_JPEG_QUALITY);
                let mut out = Vec::new();
                encoder.encode_rgb(&rgb, w, h, &mut out);
                return (!out.is_empty()).then_some(out);
            }
            MediaItem::Audio { .. } => {}
            MediaItem::End => return None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scales_oversized_image_down_to_512px_jpeg_when_ffmpeg_exists() {
        if mumina_video::media_playback_status().is_err() {
            return;
        }
        // Build a synthetic 1024x512 RGB image encoded as JPEG, then resize to max 512px.
        let src_w = 1024usize;
        let src_h = 512usize;
        let mut rgb = vec![0u8; src_w * src_h * 3];
        for y in 0..src_h {
            for x in 0..src_w {
                let i = (y * src_w + x) * 3;
                rgb[i] = (x * 255 / src_w) as u8;
                rgb[i + 1] = (y * 255 / src_h) as u8;
                rgb[i + 2] = 160;
            }
        }
        let mut big_jpg = Vec::new();
        JpegEncoder::new(85).encode_rgb(&rgb, src_w, src_h, &mut big_jpg);

        let resized = decode_and_scale_to_jpeg(&big_jpg, MAX_THUMBNAIL_PX)
            .expect("decode and scale 1024x512 jpeg");
        assert!(resized.starts_with(&[0xFF, 0xD8, 0xFF]));

        // Probe the resulting JPEG dimensions through MediaDecoder to verify <= 512x256.
        let cfg = MediaDecoderConfig {
            max_width: 2048,
            max_height: 2048,
            format: DecodedPixelFormat::Rgba,
            audio_rate: None,
        };
        let (_, info) = MediaDecoder::open(resized, &cfg).expect("probe resized jpeg");
        assert_eq!(info.source_width, 512);
        assert_eq!(info.source_height, 256);
    }
}
