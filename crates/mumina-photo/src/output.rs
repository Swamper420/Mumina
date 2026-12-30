//! Writes the finished picture.

use image::codecs::jpeg::JpegEncoder;
use image::codecs::png::PngEncoder;
use image::{DynamicImage, ExtendedColorType, ImageEncoder, RgbaImage};

use crate::PhotoError;

/// High enough that one more round of JPEG is not visible.
const JPEG_QUALITY: u8 = 92;

/// A finished file.
#[derive(Debug, Clone)]
pub struct Encoded {
    pub bytes: Vec<u8>,
    pub mime: &'static str,
    pub extension: &'static str,
}

/// PNG for screenshots and see-through pictures, JPEG for photos. Holds no hidden data: only the
/// pixels and the colour profile are written.
pub fn encode(
    pixels: RgbaImage,
    icc: Option<Vec<u8>>,
    lossless: bool,
) -> Result<Encoded, PhotoError> {
    let (w, h) = pixels.dimensions();
    let see_through = pixels.pixels().any(|p| p[3] != 255);
    let mut bytes = Vec::new();
    if lossless || see_through {
        let mut encoder = PngEncoder::new(&mut bytes);
        if let Some(icc) = icc {
            let _ = encoder.set_icc_profile(icc);
        }
        if see_through {
            encoder.write_image(pixels.as_raw(), w, h, ExtendedColorType::Rgba8)?;
        } else {
            let rgb = DynamicImage::ImageRgba8(pixels).into_rgb8();
            encoder.write_image(rgb.as_raw(), w, h, ExtendedColorType::Rgb8)?;
        }
        return Ok(Encoded {
            bytes,
            mime: "image/png",
            extension: "png",
        });
    }
    let rgb = DynamicImage::ImageRgba8(pixels).into_rgb8();
    let mut encoder = JpegEncoder::new_with_quality(&mut bytes, JPEG_QUALITY);
    if let Some(icc) = icc {
        let _ = encoder.set_icc_profile(icc);
    }
    encoder.write_image(rgb.as_raw(), w, h, ExtendedColorType::Rgb8)?;
    Ok(Encoded {
        bytes,
        mime: "image/jpeg",
        extension: "jpg",
    })
}
