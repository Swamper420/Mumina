//! Windows screenshots arrive as a device-independent bitmap: a BMP without its file header.

use std::borrow::Cow;
use std::io::Cursor;

use image::codecs::bmp::BmpDecoder;
use image::{DynamicImage, ImageFormat};

/// Convert a `CF_DIB` block to PNG, a fraction of the size and readable everywhere.
pub(super) fn to_png(dib: &[u8]) -> Option<Vec<u8>> {
    let decoder = BmpDecoder::new_without_file_header(Cursor::new(with_masks(dib))).ok()?;
    let mut picture = DynamicImage::from_decoder(decoder).ok()?;
    if let DynamicImage::ImageRgba8(pixels) = &picture {
        // Many programs leave the alpha byte at 0 and mean an opaque picture; without
        // transparency the file is smaller, too.
        let empty = pixels.pixels().all(|p| p[3] == 0);
        if empty || pixels.pixels().all(|p| p[3] == u8::MAX) {
            picture = DynamicImage::ImageRgb8(picture.to_rgb8());
        }
    }
    let mut png = Cursor::new(Vec::new());
    picture.write_to(&mut png, ImageFormat::Png).ok()?;
    Some(png.into_inner())
}

/// The longer headers (V4, V5) contain the colour masks. Some programs repeat them after the
/// header, which the decoder relies on, and some do not.
fn with_masks(dib: &[u8]) -> Cow<'_, [u8]> {
    const BI_BITFIELDS: &[u8] = &[3, 0, 0, 0];
    let header = match dib.first_chunk::<4>().map(|size| u32::from_le_bytes(*size)) {
        Some(size @ (108 | 124)) => size as usize,
        _ => return dib.into(),
    };
    let (Some(masks), Some(after)) = (dib.get(40..52), dib.get(header..header + 12)) else {
        return dib.into();
    };
    if &dib[16..20] != BI_BITFIELDS || masks == after {
        return dib.into();
    }
    [&dib[..header], masks, &dib[header..]].concat().into()
}

#[cfg(test)]
mod tests {
    use super::*;

    const BI_RGB: u32 = 0;
    const BI_BITFIELDS: u32 = 3;
    const RED: [u8; 4] = [0, 0, 255, 0]; // Blue, green, red, then alpha or nothing.

    /// A 2x2 bitmap: `bottom` is the lower row, which comes first.
    fn bitmap(
        header: u32,
        bits: u16,
        compression: u32,
        masks: &[u32],
        bottom: &[u8],
        top: &[u8],
    ) -> Vec<u8> {
        let mut dib = Vec::new();
        dib.extend(header.to_le_bytes());
        dib.extend(2i32.to_le_bytes());
        dib.extend(2i32.to_le_bytes());
        dib.extend(1u16.to_le_bytes());
        dib.extend(bits.to_le_bytes());
        dib.extend(compression.to_le_bytes());
        dib.extend([0; 20]);
        dib.extend(masks.iter().flat_map(|m| m.to_le_bytes()));
        // Bitmaps of the longer headers keep the masks inside them.
        dib.resize(dib.len().max(header as usize), 0);
        dib.extend(bottom);
        dib.extend(top);
        dib
    }

    fn decoded(dib: &[u8]) -> DynamicImage {
        let png = to_png(dib).expect("a readable bitmap");
        image::load_from_memory_with_format(&png, ImageFormat::Png).unwrap()
    }

    fn pixel(picture: &DynamicImage, x: u32, y: u32) -> [u8; 4] {
        picture.to_rgba8().get_pixel(x, y).0
    }

    #[test]
    fn a_screenshot_with_an_unused_alpha_byte_is_opaque() {
        let blue = [255, 0, 0, 0];
        let masks = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff];
        let v5_masks = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000];
        for dib in [
            bitmap(40, 32, BI_RGB, &[], &blue.repeat(2), &RED.repeat(2)),
            bitmap(
                40,
                32,
                BI_BITFIELDS,
                &masks,
                &blue.repeat(2),
                &RED.repeat(2),
            ),
            bitmap(
                124,
                32,
                BI_BITFIELDS,
                &v5_masks,
                &blue.repeat(2),
                &RED.repeat(2),
            ),
        ] {
            let picture = decoded(&dib);
            assert_eq!(pixel(&picture, 0, 0), [255, 0, 0, 255]);
            assert_eq!(pixel(&picture, 1, 1), [0, 0, 255, 255]);
            assert!(!picture.color().has_alpha());
        }
    }

    #[test]
    fn rows_of_24_bits_are_padded() {
        let row = [0, 255, 0, 0, 0, 255, 0, 0]; // Green, red, two bytes of padding.
        let picture = decoded(&bitmap(40, 24, BI_RGB, &[], &row, &row));
        assert_eq!(pixel(&picture, 0, 0), [0, 255, 0, 255]);
        assert_eq!(pixel(&picture, 1, 1), [255, 0, 0, 255]);
    }

    #[test]
    fn real_transparency_survives() {
        let masks = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000];
        let row = [0, 0, 255, 128, 0, 0, 0, 0];
        let picture = decoded(&bitmap(124, 32, BI_BITFIELDS, &masks, &row, &row));
        assert_eq!(pixel(&picture, 0, 0), [255, 0, 0, 128]);
        assert_eq!(pixel(&picture, 1, 0)[3], 0);
    }

    #[test]
    fn masks_repeated_after_the_header_are_not_pixels() {
        let masks = [0x00ff_0000, 0x0000_ff00, 0x0000_00ff, 0xff00_0000];
        let row = [0, 0, 255, 255].repeat(2);
        let dib = bitmap(124, 32, BI_BITFIELDS, &masks, &row, &row);
        let repeated = [&dib[..124], &dib[40..52], &dib[124..]].concat();
        assert_eq!(to_png(&dib), to_png(&repeated));
        assert_eq!(pixel(&decoded(&dib), 0, 0), [255, 0, 0, 255]);
    }

    #[test]
    fn broken_bitmaps_are_refused() {
        let whole = bitmap(40, 32, BI_RGB, &[], &RED.repeat(2), &RED.repeat(2));
        assert!(to_png(&[]).is_none());
        assert!(to_png(&whole[..20]).is_none());
        assert!(to_png(&whole[..whole.len() - 8]).is_none());
    }
}
