//! Opens a picture upright.

use std::io::{Read, SeekFrom};

use image::metadata::Orientation;
use image::{DynamicImage, ImageDecoder, ImageFormat, ImageReader, RgbaImage};

use crate::PhotoError;

/// A decoded picture and what is needed to write it again.
pub struct Picture {
    pub pixels: RgbaImage,
    /// Colour profile of the file.
    pub icc: Option<Vec<u8>>,
    /// Compressed without loss (a screenshot, usually), so the result should be too.
    pub lossless: bool,
}

impl Picture {
    #[cfg(test)]
    pub fn from_pixels(pixels: RgbaImage) -> Self {
        Self {
            pixels,
            icc: None,
            lossless: false,
        }
    }

    /// A smaller copy with sides of at most `max`, and its scale. The same picture if it fits.
    #[must_use]
    pub fn proxy(pixels: RgbaImage, max: u32) -> (RgbaImage, f32) {
        let (w, h) = pixels.dimensions();
        let long = w.max(h);
        if long <= max {
            return (pixels, 1.0);
        }
        let scale = max as f32 / long as f32;
        let side = |v: u32| ((v as f32 * scale).round() as u32).max(1);
        let small = image::imageops::thumbnail(&pixels, side(w), side(h));
        (small, scale)
    }
}

/// Phones store photos the way the sensor was held and note which way is up: this turns them.
/// Also gives the colour profile. Unlike `ImageReader::decode`, the limits must come separately.
pub fn decode_upright<R: std::io::BufRead + std::io::Seek>(
    mut reader: ImageReader<R>,
    mut limits: image::Limits,
) -> image::ImageResult<(DynamicImage, Option<Vec<u8>>)> {
    // `image` can only write AVIF, and knows just the most usual start of such a file.
    if matches!(reader.format(), None | Some(ImageFormat::Avif)) {
        let format = reader.format();
        let mut file = reader.into_inner();
        let start = file.stream_position()?;
        let mut bytes = Vec::new();
        file.by_ref().take(64).read_to_end(&mut bytes)?;
        if crate::avif::is_avif(&bytes) {
            file.read_to_end(&mut bytes)?;
            return crate::avif::open(&bytes, limits);
        }
        file.seek(SeekFrom::Start(start))?;
        reader = ImageReader::new(file);
        if let Some(format) = format {
            reader.set_format(format);
        }
    }
    reader.limits(limits.clone());
    let mut decoder = reader.into_decoder()?;
    limits.reserve(decoder.total_bytes())?;
    let orientation = decoder.orientation().unwrap_or(Orientation::NoTransforms);
    let icc = decoder.icc_profile().ok().flatten();
    let mut image = DynamicImage::from_decoder(decoder)?;
    image.apply_orientation(orientation);
    Ok((image, icc))
}

/// Decode PNG, JPEG, WebP, AVIF or BMP, the right way up.
pub fn open(bytes: &[u8], limits: image::Limits) -> Result<Picture, PhotoError> {
    let reader = ImageReader::new(std::io::Cursor::new(bytes))
        .with_guessed_format()
        .map_err(|e| PhotoError(e.to_string()))?;
    let format = reader.format();
    let (image, icc) = decode_upright(reader, limits)?;
    Ok(Picture {
        pixels: image.into_rgba8(),
        icc,
        lossless: matches!(format, Some(ImageFormat::Png | ImageFormat::Bmp)),
    })
}

/// Whether the editor can open this file. Animated pictures would lose their movement.
#[must_use]
pub fn can_edit(mime: &str, start: &[u8]) -> bool {
    let has = |what: &[u8]| start.windows(what.len()).any(|w| w == what);
    match mime.to_ascii_lowercase().as_str() {
        "image/jpeg" | "image/jpg" | "image/bmp" => true,
        "image/avif" => !crate::avif::is_animated(start),
        "image/png" => !has(b"acTL"),
        "image/webp" => {
            !(start.get(12..16) == Some(b"VP8X") && start.get(20).is_some_and(|f| f & 2 != 0))
        }
        _ => false,
    }
}
