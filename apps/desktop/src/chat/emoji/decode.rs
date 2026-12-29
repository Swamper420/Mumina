//! Emoji frame decoding, 64×64 PNG encoding, and per-server disk cache.

use std::io::Cursor;

use mumina_protocol::EMOJI_SIDE;
use slint::Image;

pub(super) fn decode_frame(bytes: &[u8]) -> Option<Image> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = if img.width() == EMOJI_SIDE && img.height() == EMOJI_SIDE {
        img.into_rgba8()
    } else {
        scale_rgba(img)
    };
    let buf = crate::pixels::rgba_from_bytes(rgba.as_raw(), EMOJI_SIDE, EMOJI_SIDE)?;
    Some(Image::from_rgba8(buf))
}

fn emoji_cache_dir(server_fp: [u8; 32]) -> Option<std::path::PathBuf> {
    let dirs = directories::ProjectDirs::from("org", "mumina", "Mumina")?;
    let mut prefix = String::with_capacity(16);
    for b in &server_fp[..8] {
        use std::fmt::Write;
        let _ = write!(&mut prefix, "{b:02x}");
    }
    Some(dirs.cache_dir().join("emoji_cache").join(prefix))
}

fn emoji_cache_path(server_fp: [u8; 32], name: &str, hash: [u8; 8]) -> Option<std::path::PathBuf> {
    let mut h = String::with_capacity(16);
    for b in &hash {
        use std::fmt::Write;
        let _ = write!(&mut h, "{b:02x}");
    }
    Some(emoji_cache_dir(server_fp)?.join(format!("{name}-{h}.bin")))
}

pub(super) fn save_cached_emoji(
    server_fp: [u8; 32],
    name: &str,
    hash: [u8; 8],
    frame_delay_ms: u16,
    frames: &[Vec<u8>],
) {
    let Some(path) = emoji_cache_path(server_fp, name, hash) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut buf = Vec::with_capacity(4 + frames.iter().map(|f| 4 + f.len()).sum::<usize>());
    buf.extend_from_slice(&frame_delay_ms.to_be_bytes());
    buf.extend_from_slice(&(frames.len() as u16).to_be_bytes());
    for f in frames {
        buf.extend_from_slice(&(f.len() as u32).to_be_bytes());
        buf.extend_from_slice(f);
    }
    let _ = std::fs::write(path, buf);
}

pub(super) fn load_cached_emoji(
    server_fp: [u8; 32],
    name: &str,
    hash: [u8; 8],
) -> Option<(u16, Vec<Vec<u8>>)> {
    let path = emoji_cache_path(server_fp, name, hash)?;
    let raw = std::fs::read(path).ok()?;
    if raw.len() < 4 {
        return None;
    }
    let delay = u16::from_be_bytes([raw[0], raw[1]]);
    let count = usize::from(u16::from_be_bytes([raw[2], raw[3]]));
    let mut pos = 4;
    let mut frames = Vec::with_capacity(count);
    for _ in 0..count {
        if pos + 4 > raw.len() {
            return None;
        }
        let len = u32::from_be_bytes([raw[pos], raw[pos + 1], raw[pos + 2], raw[pos + 3]]) as usize;
        pos += 4;
        if pos + len > raw.len() {
            return None;
        }
        frames.push(raw[pos..pos + len].to_vec());
        pos += len;
    }
    Some((delay, frames))
}

pub(super) fn scale_rgba(img: image::DynamicImage) -> image::RgbaImage {
    let scaled = img
        .resize(
            EMOJI_SIDE,
            EMOJI_SIDE,
            image::imageops::FilterType::Lanczos3,
        )
        .into_rgba8();
    let mut icon = image::RgbaImage::new(EMOJI_SIDE, EMOJI_SIDE);
    image::imageops::overlay(
        &mut icon,
        &scaled,
        i64::from((EMOJI_SIDE - scaled.width()) / 2),
        i64::from((EMOJI_SIDE - scaled.height()) / 2),
    );
    icon
}

pub(super) fn encode_png(rgba: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(rgba.clone())
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}
