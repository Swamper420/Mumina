//! Resize and encode `yt-dlp`-fetched thumbnails to crisp 512px baseline JPEGs for chat.
//!
//! Uses Mumina's runtime-loaded FFmpeg (`MediaDecoder`, aspect-fit downscaling to `<= 512×512`)
//! paired with the pure-Rust `JpegEncoder` from `mumina-video`. Zero extra crate dependencies.

use std::collections::{HashMap, VecDeque};
use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use mumina_video::{DecodedPixelFormat, JpegEncoder, MediaDecoder, MediaDecoderConfig, MediaItem};

use crate::BotError;
use crate::music::ytdlp::validate_media_url;

/// Maximum edge length (width or height, in pixels) for music-bot chat thumbnails.
pub const MAX_THUMBNAIL_PX: u16 = 512;
const THUMB_JPEG_QUALITY: u8 = 84;
/// Fallback size cap when FFmpeg image decoding is unavailable at runtime.
const MAX_PASSTHROUGH_BYTES: usize = 512 * 1024;
/// Maximum remote preview image size fetched for search results / artist releases.
const MAX_PREVIEW_DOWNLOAD_BYTES: usize = 2 * 1024 * 1024;
/// Maximum preview thumbnail URLs kept in memory on the bot.
const MAX_PREVIEW_URLS: usize = 1024;
/// Maximum bytes of fetched preview JPEGs kept in memory on the bot (a whole discography of list
/// covers is a few MiB).
const MAX_PREVIEW_BYTES: usize = 32 * 1024 * 1024;
/// Covers up to this size are cut from YouTube's 320x180 picture, larger ones from 1280x720.
const SMALL_COVER_PX: u16 = 180;
/// Timeout for fetching a remote preview thumbnail.
const PREVIEW_FETCH_TIMEOUT: Duration = Duration::from_secs(10);

/// Bounded in-memory cache of remote preview thumbnail URLs (from YouTube search results and
/// artist release listings) and their fetched JPEG bytes.
#[derive(Default)]
pub(crate) struct PreviewThumbCache {
    urls: HashMap<String, String>,
    url_order: VecDeque<String>,
    /// Fetched covers by key and size.
    jpegs: HashMap<(String, u16), Vec<u8>>,
    jpeg_order: VecDeque<(String, u16)>,
    jpeg_bytes: usize,
}

/// The video id of a `youtube:<id>` song key.
fn youtube_id(key: &str) -> Option<&str> {
    key.strip_prefix("youtube:").filter(|id| {
        id.len() == 11
            && id
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}

/// Whether a song that is not saved yet still has a cover we can fetch.
#[must_use]
pub(crate) fn has_remote_cover(key: &str) -> bool {
    youtube_id(key).is_some()
}

/// Where to fetch the cover of `key`, best first (empty for songs that are not on YouTube).
#[must_use]
pub(crate) fn remote_cover_urls(key: &str, px: u16) -> Vec<String> {
    let Some(id) = youtube_id(key) else {
        return Vec::new();
    };
    // Older videos lack the large picture.
    let names: &[&str] = if px <= SMALL_COVER_PX {
        &["mqdefault"]
    } else {
        &["hq720", "mqdefault"]
    };
    names
        .iter()
        .map(|name| format!("https://i.ytimg.com/vi/{id}/{name}.jpg"))
        .collect()
}

/// Whether a release's picture is its album cover, not one of a video of it.
#[must_use]
pub(crate) fn is_album_cover(url: &str) -> bool {
    [
        "https://yt3.googleusercontent.com/",
        "https://lh3.googleusercontent.com/",
    ]
    .iter()
    .any(|host| url.starts_with(host))
}

/// An album cover of about `px` a side: they are served in any size.
#[must_use]
pub(crate) fn album_cover_url(url: &str, px: u16) -> String {
    let sized = url.rsplit_once("=w").and_then(|(base, size)| {
        let (_, rest) = size.split_once("-h")?;
        let rest = rest.trim_start_matches(|c: char| c.is_ascii_digit());
        Some(format!("{base}=w{px}-h{px}{rest}"))
    });
    sized.unwrap_or_else(|| url.to_string())
}

impl PreviewThumbCache {
    pub(crate) fn register_url(&mut self, key: String, url: String) {
        if !self.urls.contains_key(&key) {
            if self.url_order.len() >= MAX_PREVIEW_URLS
                && let Some(old) = self.url_order.pop_front()
            {
                self.urls.remove(&old);
            }
            self.url_order.push_back(key.clone());
        }
        self.urls.insert(key, url);
    }

    pub(crate) fn get_url(&self, key: &str) -> Option<String> {
        self.urls.get(key).cloned()
    }

    pub(crate) fn get_jpeg(&self, key: &str, px: u16) -> Option<Vec<u8>> {
        self.jpegs.get(&(key.to_string(), px)).cloned()
    }

    pub(crate) fn insert_jpeg(&mut self, key: String, px: u16, jpeg: Vec<u8>) {
        let id = (key, px);
        self.jpeg_bytes += jpeg.len();
        if let Some(old) = self.jpegs.insert(id.clone(), jpeg) {
            self.jpeg_bytes -= old.len();
        } else {
            self.jpeg_order.push_back(id);
        }
        while self.jpeg_bytes > MAX_PREVIEW_BYTES {
            let Some(old) = self.jpeg_order.pop_front() else {
                break;
            };
            self.jpeg_bytes -= self.jpegs.remove(&old).map_or(0, |j| j.len());
        }
    }
}

/// Download a remote thumbnail image and cut a square cover of at most `max_px` from it.
pub(crate) async fn fetch_preview_thumbnail(
    http: &reqwest::Client,
    raw_url: &str,
    max_px: u16,
) -> Option<Vec<u8>> {
    let url = validate_media_url(raw_url).ok()?;
    let mut resp = http
        .get(&url)
        .timeout(PREVIEW_FETCH_TIMEOUT)
        .send()
        .await
        .ok()?
        .error_for_status()
        .ok()?;
    if resp
        .content_length()
        .is_some_and(|len| len > MAX_PREVIEW_DOWNLOAD_BYTES as u64)
    {
        return None;
    }
    let mut raw = Vec::new();
    while let Some(chunk) = resp.chunk().await.ok()? {
        if raw.len().saturating_add(chunk.len()) > MAX_PREVIEW_DOWNLOAD_BYTES {
            return None;
        }
        raw.extend_from_slice(&chunk);
    }
    if raw.is_empty() {
        return None;
    }
    let max_px = max_px.clamp(32, MAX_THUMBNAIL_PX);
    tokio::task::spawn_blocking(move || {
        if let Some(jpeg) = square_cover_jpeg(&raw, max_px) {
            return Some(jpeg);
        }
        // Fallback when FFmpeg is unavailable: accept already-valid JPEG images.
        (raw.len() <= MAX_PASSTHROUGH_BYTES && raw.starts_with(&[0xFF, 0xD8, 0xFF])).then_some(raw)
    })
    .await
    .ok()
    .flatten()
}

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
    let (rgb, w, h) = decode_rgb(image_bytes, max_px)?;
    encode_jpeg(&rgb, w, h)
}

/// Cut the middle square out of `image_bytes` and scale it to at most `max_px`. Players show
/// square covers, and YouTube puts album art in the middle of a 16:9 picture.
#[must_use]
pub fn square_cover_jpeg(image_bytes: &[u8], max_px: u16) -> Option<Vec<u8>> {
    // Decode so that the short side of a 16:9 picture still has `max_px`.
    let (rgb, w, h) = decode_rgb(image_bytes, max_px.saturating_mul(16).div_ceil(9))?;
    let side = w.min(h);
    let (left, top) = ((w - side) / 2, (h - side) / 2);
    let out = side.min(usize::from(max_px));
    let mut square = Vec::with_capacity(out * out * 3);
    // Average the source pixels each output pixel covers.
    let span = |i: usize| (i * side / out, ((i + 1) * side).div_ceil(out));
    for y in 0..out {
        let (y0, y1) = span(y);
        for x in 0..out {
            let (x0, x1) = span(x);
            let mut sum = [0usize; 3];
            for sy in y0..y1 {
                let row = (top + sy) * w + left;
                for px in rgb[(row + x0) * 3..(row + x1) * 3].as_chunks::<3>().0 {
                    for (total, value) in sum.iter_mut().zip(px) {
                        *total += usize::from(*value);
                    }
                }
            }
            let count = (y1 - y0) * (x1 - x0);
            square.extend(sum.map(|total| (total / count) as u8));
        }
    }
    encode_jpeg(&square, out, out)
}

fn encode_jpeg(rgb: &[u8], w: usize, h: usize) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    JpegEncoder::new(THUMB_JPEG_QUALITY).encode_rgb(rgb, w, h, &mut out);
    (!out.is_empty()).then_some(out)
}

/// Decode an image to RGB24, aspect-fit to `max_px × max_px`; returns pixels, width and height.
fn decode_rgb(image_bytes: &[u8], max_px: u16) -> Option<(Vec<u8>, usize, usize)> {
    let cfg = MediaDecoderConfig {
        prefer_hardware: false,
        allow_gpu: false,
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
                return Some((rgb, w, h));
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
            prefer_hardware: false,
            allow_gpu: false,
            max_width: 2048,
            max_height: 2048,
            format: DecodedPixelFormat::Rgba,
            audio_rate: None,
        };
        let (_, info) = MediaDecoder::open(resized, &cfg).expect("probe resized jpeg");
        assert_eq!(info.source_width, 512);
        assert_eq!(info.source_height, 256);
    }

    #[test]
    fn covers_are_the_middle_square() {
        if mumina_video::media_playback_status().is_err() {
            return;
        }
        // A 16:9 picture: a red square in the middle, blue at the sides.
        let (w, h) = (1280usize, 720usize);
        let mut rgb = Vec::with_capacity(w * h * 3);
        for i in 0..w * h {
            let inside = (280..1000).contains(&(i % w));
            rgb.extend(if inside { [220, 20, 20] } else { [20, 20, 220] });
        }
        let source = encode_jpeg(&rgb, w, h).expect("encode");
        for px in [96u16, 256, 512] {
            let cover = square_cover_jpeg(&source, px).expect("cover");
            let (pixels, cw, ch) = decode_rgb(&cover, 2048).expect("decode");
            assert_eq!((cw, ch), (usize::from(px), usize::from(px)));
            for (x, y) in [(2, 2), (cw / 2, ch / 2), (cw - 3, ch - 3)] {
                let at = (y * cw + x) * 3;
                assert!(
                    pixels[at] > 180 && pixels[at + 2] < 70,
                    "{px}px at {x},{y}: {:?}",
                    &pixels[at..at + 3]
                );
            }
        }
        // Small pictures are not blown up.
        let small = encode_jpeg(&vec![128; 60 * 40 * 3], 60, 40).expect("encode");
        let (_, cw, ch) =
            decode_rgb(&square_cover_jpeg(&small, 256).expect("cover"), 2048).expect("decode");
        assert_eq!((cw, ch), (40, 40));
    }

    #[test]
    fn only_real_youtube_songs_have_remote_covers() {
        assert_eq!(
            remote_cover_urls("youtube:dQw4w9WgXcQ", 96),
            ["https://i.ytimg.com/vi/dQw4w9WgXcQ/mqdefault.jpg"]
        );
        assert!(remote_cover_urls("youtube:dQw4w9WgXcQ", 512)[0].ends_with("/hq720.jpg"));
        assert!(has_remote_cover("youtube:a-b_c123456"));
        for key in [
            "soundcloud:12345678901",
            "youtube:short",
            "youtube:../../../ab",
            "youtube:",
            "url:dQw4w9WgXcQ",
        ] {
            assert!(!has_remote_cover(key), "{key}");
        }
    }

    #[test]
    fn preview_covers_are_kept_per_size_within_a_byte_budget() {
        let mut cache = PreviewThumbCache::default();
        cache.insert_jpeg("a".into(), 96, vec![1; 10]);
        cache.insert_jpeg("a".into(), 512, vec![2; 20]);
        assert_eq!(cache.get_jpeg("a", 96), Some(vec![1; 10]));
        assert_eq!(cache.get_jpeg("a", 512), Some(vec![2; 20]));
        assert_eq!(cache.get_jpeg("a", 256), None);
        cache.insert_jpeg("a".into(), 96, vec![3; 5]);
        assert_eq!(cache.jpeg_bytes, 25);
        for n in 0..3 {
            cache.insert_jpeg(format!("big{n}"), 512, vec![0; MAX_PREVIEW_BYTES / 2]);
        }
        assert!(cache.jpeg_bytes <= MAX_PREVIEW_BYTES);
        assert_eq!(cache.get_jpeg("a", 96), None, "oldest out first");
        assert!(cache.get_jpeg("big2", 512).is_some());
    }

    /// Needs network access: `cargo test -p mumina-bot --lib live_covers -- --ignored --nocapture`
    #[tokio::test]
    #[ignore = "needs network access"]
    async fn live_covers_are_square_pictures() {
        use crate::music::youtube_music::YouTubeMusic;
        mumina_session::install_tls_crypto_provider();
        let http = reqwest::Client::new();
        let mut covers = Vec::new();
        for px in [96, 512] {
            for url in remote_cover_urls("youtube:dQw4w9WgXcQ", px) {
                covers.push((url, px));
            }
        }
        let channel = "https://www.youtube.com/channel/UC_kRDKYrUlrbtrSiyu5Tflg";
        let music = YouTubeMusic::new(http.clone());
        let found = music.artist(channel, 5).await.expect("releases");
        covers.push((found.picture_url.expect("picture"), 512));
        for release in found.releases {
            covers.push((release.thumbnail_url.expect("cover"), 96));
        }
        for (n, (url, px)) in covers.into_iter().enumerate() {
            let jpeg = fetch_preview_thumbnail(&http, &url, px)
                .await
                .unwrap_or_else(|| panic!("no picture from {url}"));
            let (_, w, h) = decode_rgb(&jpeg, 1024).expect("decode");
            println!("{w}x{h}, {} bytes: {url}", jpeg.len());
            assert_eq!(w, h);
            assert!(w <= usize::from(px));
            if let Ok(dir) = std::env::var("MUMINA_COVER_DIR") {
                std::fs::write(Path::new(&dir).join(format!("{n}.jpg")), &jpeg).expect("write");
            }
        }
    }
}
