//! Pixel plumbing between `mumina-client-core` and Slint: decoded RGBA pictures, chat image
//! thumbnails.

use image::{GenericImageView, ImageReader, imageops::FilterType};
use mumina_client_core::ClientController;
use slint::{Rgba8Pixel, SharedPixelBuffer};

/// Owned RGBA picture that can cross threads and become a `slint::Image` on the UI thread.
pub type Rgba = SharedPixelBuffer<Rgba8Pixel>;

/// Full-size lightbox/viewer decode ceiling.
pub const FULL_IMAGE_W: u32 = 2560;
pub const FULL_IMAGE_H: u32 = 1600;

const MIB: u64 = 1024 * 1024;

/// What a source picture may cost to decode, checked before its pixels are allocated.
#[derive(Clone, Copy)]
struct SourceLimits {
    side: u32,
    alloc: u64,
    /// Let FFmpeg try what the Rust decoders don't know (animated AVIF). It has no such limits.
    container: bool,
}

/// Previews load by themselves while scrolling.
const INLINE: SourceLimits = SourceLimits {
    side: 8192,
    alloc: 96 * MIB,
    container: false,
};

/// Pictures someone opens: long screenshots, panoramas and big camera photos still fit.
const VIEWER: SourceLimits = SourceLimits {
    side: 32_768,
    alloc: if cfg!(target_os = "android") {
        192 * MIB
    } else {
        512 * MIB
    },
    container: true,
};

impl SourceLimits {
    fn image(self) -> image::Limits {
        let mut limits = image::Limits::default();
        limits.max_image_width = Some(self.side);
        limits.max_image_height = Some(self.side);
        limits.max_alloc = Some(self.alloc);
        limits
    }
}

/// For pictures someone opens on purpose.
pub fn viewer_limits() -> image::Limits {
    VIEWER.image()
}

/// Download a media blob and decode it into an RGBA pixel buffer fitted to `max_w`x`max_h`.
pub async fn download_decoded(
    ctrl: &ClientController,
    id: &str,
    max_w: u32,
    max_h: u32,
) -> Result<Rgba, String> {
    let media = ctrl
        .download_media_bytes(id)
        .await
        .map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || decode_image(&media.bytes, max_w, max_h))
        .await
        .map_err(|e| e.to_string())?
}

/// Copy tightly packed RGBA bytes into a pixel buffer (`None` if the size does not add up).
#[must_use]
pub fn rgba_from_bytes(data: &[u8], width: u32, height: u32) -> Option<Rgba> {
    let expected = (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)?;
    if width == 0 || height == 0 || data.len() < expected {
        return None;
    }
    Some(SharedPixelBuffer::clone_from_slice(
        &data[..expected],
        width,
        height,
    ))
}

/// Decode an image file (PNG/JPEG/GIF first frame/WebP/BMP/AVIF, else via FFmpeg) and fit it
/// into `max_w`x`max_h`.
pub fn decode_image(bytes: &[u8], max_w: u32, max_h: u32) -> Result<Rgba, String> {
    decode_bounded(bytes, max_w, max_h, VIEWER)
}

/// Inline originals have no unbounded container decoder fallback.
pub async fn download_inline(
    ctrl: &ClientController,
    id: &str,
    max_w: u32,
    max_h: u32,
) -> Result<Rgba, String> {
    let media = ctrl
        .download_media_bytes(id)
        .await
        .map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || decode_bounded(&media.bytes, max_w, max_h, INLINE))
        .await
        .map_err(|e| e.to_string())?
}

fn decode_bounded(
    bytes: &[u8],
    max_w: u32,
    max_h: u32,
    source: SourceLimits,
) -> Result<Rgba, String> {
    let reader = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let rust_err = match mumina_photo::decode_upright(reader, source.image()) {
        Ok((mut img, _)) => {
            let (w, h) = img.dimensions();
            if w > max_w || h > max_h {
                img = img.resize(max_w, max_h, FilterType::Triangle);
            }
            let rgba = img.into_rgba8();
            let (w, h) = rgba.dimensions();
            return rgba_from_bytes(rgba.as_raw(), w, h).ok_or_else(|| "empty image".to_string());
        }
        Err(image::ImageError::Unsupported(e)) if source.container => e.to_string(),
        Err(e) => return Err(e.to_string()),
    };

    // Fallback to FFmpeg (handles animated AVIF without a still, and other container-backed images).
    let mw = u16::try_from(max_w.clamp(16, u32::from(u16::MAX))).unwrap_or(u16::MAX);
    let mh = u16::try_from(max_h.clamp(16, u32::from(u16::MAX))).unwrap_or(u16::MAX);
    if let Ok((w, h, rgba)) = mumina_client_core::decode_still_image_rgba(bytes.to_vec(), mw, mh)
        && let Some(buf) = rgba_from_bytes(&rgba, w, h)
    {
        return Ok(buf);
    }

    Err(rust_err)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn jpeg(w: u32, h: u32, rgb: [u8; 3]) -> Vec<u8> {
        let img = image::RgbImage::from_pixel(w, h, image::Rgb(rgb));
        let mut out = std::io::Cursor::new(Vec::new());
        img.write_to(&mut out, image::ImageFormat::Jpeg)
            .expect("encode jpeg");
        out.into_inner()
    }

    #[test]
    fn long_screenshots_open_in_the_viewer_but_not_inline() {
        let long = jpeg(64, 12_000, [1, 2, 3]);
        let opened = decode_image(&long, 2560, 1600).expect("viewer");
        assert_eq!(opened.height(), 1600);
        assert!(decode_bounded(&long, 480, 360, INLINE).is_err());
    }

    #[test]
    fn sideways_phone_photos_stand_up() {
        let mut photo = jpeg(64, 32, [1, 2, 3]);
        // EXIF: one entry, orientation 6 (turn it a quarter clockwise).
        let exif = b"\xff\xe1\x00\x22Exif\0\0MM\0\x2a\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";
        photo.splice(2..2, exif.iter().copied());
        let upright = decode_image(&photo, 100, 100).expect("decode");
        assert_eq!((upright.width(), upright.height()), (32, 64));
    }

    #[test]
    fn avif_opens_upright_everywhere() {
        let turned = include_bytes!("../../../crates/mumina-photo/tests/data/turned.avif");
        for limits in [INLINE, VIEWER] {
            let picture = decode_bounded(turned, 480, 360, limits).expect("decode");
            assert_eq!((picture.width(), picture.height()), (32, 48));
        }
    }

    #[test]
    fn source_limits_apply_even_for_tiny_outputs() {
        let wide = jpeg(VIEWER.side + 1, 1, [1, 2, 3]);
        assert!(decode_image(&wide, 32, 32).is_err());
        let small_budget = SourceLimits {
            alloc: 1000,
            ..VIEWER
        };
        assert!(decode_bounded(&jpeg(64, 64, [1, 2, 3]), 32, 32, small_budget).is_err());
    }

    #[test]
    fn decodes_and_fits_images() {
        let png = {
            let img = image::RgbaImage::from_pixel(400, 200, image::Rgba([1, 2, 3, 255]));
            let mut out = std::io::Cursor::new(Vec::new());
            img.write_to(&mut out, image::ImageFormat::Png)
                .expect("png");
            out.into_inner()
        };
        let buf = decode_image(&png, 100, 100).expect("decode");
        assert_eq!((buf.width(), buf.height()), (100, 50));
        assert!(decode_image(b"not an image", 10, 10).is_err());
        assert!(rgba_from_bytes(&[0; 3], 1, 1).is_none());
    }
}
