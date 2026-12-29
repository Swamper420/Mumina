//! The pointer as pixels, and drawing it into a captured picture.
//!
//! Capture backends that get the pointer separately from the desktop draw it here, once, before
//! anything is scaled. They always draw into a fresh copy of the clean desktop, so the pointer
//! leaves no trail.

/// One pointer shape.
///
/// A pixel ends up as `over + below * (255 - alpha) / 255`, then `^ xor`. The second plane is for
/// pointers that invert what is under them, like the Windows text beam.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CursorImage {
    pub width: u32,
    pub height: u32,
    /// The pixel of the image that sits on the pointer position.
    pub hot_x: i32,
    pub hot_y: i32,
    /// Tightly packed BGRA, colours premultiplied with alpha.
    bgra: Vec<u8>,
    /// Tightly packed BGRX to XOR into the result.
    xor: Option<Vec<u8>>,
}

impl CursorImage {
    /// From premultiplied BGRA. `None` if the buffer does not hold `width * height` pixels.
    #[must_use]
    pub fn from_premultiplied(
        width: u32,
        height: u32,
        hot: (i32, i32),
        bgra: Vec<u8>,
    ) -> Option<Self> {
        (width > 0 && height > 0 && bgra.len() == pixel_bytes(width, height)?).then_some(Self {
            width,
            height,
            hot_x: hot.0,
            hot_y: hot.1,
            bgra,
            xor: None,
        })
    }

    /// From BGRA whose colours are not multiplied with alpha yet.
    #[must_use]
    pub fn from_straight(
        width: u32,
        height: u32,
        hot: (i32, i32),
        mut bgra: Vec<u8>,
    ) -> Option<Self> {
        for px in bgra.as_chunks_mut::<4>().0 {
            let alpha = px[3];
            for c in &mut px[..3] {
                *c = mul255(*c, alpha);
            }
        }
        Self::from_premultiplied(width, height, hot, bgra)
    }

    /// From XFixes or Xcursor pixels: premultiplied `0xAARRGGBB`, one per word.
    #[must_use]
    pub fn from_argb_words(
        width: u32,
        height: u32,
        hot: (i32, i32),
        words: &[u32],
    ) -> Option<Self> {
        let bgra = words.iter().flat_map(|w| w.to_le_bytes()).collect();
        Self::from_premultiplied(width, height, hot, bgra)
    }

    /// From "masked colour": BGRA where alpha 0 replaces the pixel below with the colour and any
    /// other alpha XORs the colour into it.
    #[must_use]
    pub fn from_masked_color(
        width: u32,
        height: u32,
        hot: (i32, i32),
        pixels: &[u8],
    ) -> Option<Self> {
        if pixels.len() != pixel_bytes(width, height)? {
            return None;
        }
        let mut bgra = Vec::with_capacity(pixels.len());
        let mut xor = Vec::with_capacity(pixels.len());
        for &[b, g, r, mask] in pixels.as_chunks::<4>().0 {
            if mask == 0 {
                bgra.extend_from_slice(&[b, g, r, 255]);
                xor.extend_from_slice(&[0; 4]);
            } else {
                bgra.extend_from_slice(&[0; 4]);
                xor.extend_from_slice(&[b, g, r, 0]);
            }
        }
        let mut image = Self::from_premultiplied(width, height, hot, bgra)?;
        image.set_xor(xor);
        Some(image)
    }

    /// From a monochrome shape: an AND mask, then an XOR mask of the same size, one bit per pixel,
    /// most significant bit first, rows `stride` bytes apart.
    #[must_use]
    pub fn from_monochrome(
        width: u32,
        height: u32,
        hot: (i32, i32),
        and_mask: &[u8],
        xor_mask: &[u8],
        stride: usize,
    ) -> Option<Self> {
        let needed = stride.checked_mul(height as usize)?;
        if stride < (width as usize).div_ceil(8)
            || and_mask.len() < needed
            || xor_mask.len() < needed
        {
            return None;
        }
        let bytes = pixel_bytes(width, height)?;
        let mut bgra = Vec::with_capacity(bytes);
        let mut xor = Vec::with_capacity(bytes);
        for y in 0..height as usize {
            for x in 0..width as usize {
                let bit = |mask: &[u8]| mask[y * stride + x / 8] >> (7 - x % 8) & 1 == 1;
                let (over, invert): ([u8; 4], [u8; 4]) = match (bit(and_mask), bit(xor_mask)) {
                    (false, false) => ([0, 0, 0, 255], [0; 4]),
                    (false, true) => ([255; 4], [0; 4]),
                    (true, false) => ([0; 4], [0; 4]),
                    (true, true) => ([0; 4], [255, 255, 255, 0]),
                };
                bgra.extend_from_slice(&over);
                xor.extend_from_slice(&invert);
            }
        }
        let mut image = Self::from_premultiplied(width, height, hot, bgra)?;
        image.set_xor(xor);
        Some(image)
    }

    fn set_xor(&mut self, xor: Vec<u8>) {
        self.xor = xor.iter().any(|&b| b != 0).then_some(xor);
    }

    #[must_use]
    pub fn bgra(&self) -> &[u8] {
        &self.bgra
    }

    /// BGRX to XOR in, if the shape inverts anything.
    #[must_use]
    pub fn xor(&self) -> Option<&[u8]> {
        self.xor.as_deref()
    }
}

fn pixel_bytes(width: u32, height: u32) -> Option<usize> {
    (width as usize)
        .checked_mul(height as usize)?
        .checked_mul(4)
}

/// `a * b / 255`, rounded.
#[inline]
const fn mul255(a: u8, b: u8) -> u8 {
    let v = a as u32 * b as u32 + 128;
    ((v + (v >> 8)) >> 8) as u8
}

/// Draw `cursor` with its top left corner at (`x`, `y`) into the BGRA or BGRX picture `dst`
/// (`width` x `height`, rows `stride` bytes apart). Whatever lies outside the picture is cut off.
pub fn blend(
    dst: &mut [u8],
    stride: usize,
    width: u32,
    height: u32,
    x: i32,
    y: i32,
    cursor: &CursorImage,
) {
    let visible = |pos: i32, len: u32, limit: u32| {
        let start = i64::from(pos).clamp(0, i64::from(limit));
        let end = (i64::from(pos) + i64::from(len)).clamp(0, i64::from(limit));
        (
            start as usize,
            (end - start) as usize,
            (start - i64::from(pos)) as usize,
        )
    };
    let (dst_x, cols, skip_x) = visible(x, cursor.width, width);
    let (dst_y, rows, skip_y) = visible(y, cursor.height, height);
    if cols == 0 || rows == 0 || stride < width as usize * 4 {
        return;
    }
    let src_stride = cursor.width as usize * 4;
    for row in 0..rows {
        let start = (dst_y + row) * stride + dst_x * 4;
        let Some(out) = dst.get_mut(start..start + cols * 4) else {
            return;
        };
        let src = (skip_y + row) * src_stride + skip_x * 4;
        let over = &cursor.bgra[src..src + cols * 4];
        for (px, over) in out
            .as_chunks_mut::<4>()
            .0
            .iter_mut()
            .zip(over.as_chunks::<4>().0)
        {
            let through = 255 - over[3];
            for c in 0..3 {
                px[c] = over[c].saturating_add(mul255(px[c], through));
            }
        }
        if let Some(xor) = &cursor.xor {
            let xor = &xor[src..src + cols * 4];
            for (px, xor) in out
                .as_chunks_mut::<4>()
                .0
                .iter_mut()
                .zip(xor.as_chunks::<4>().0)
            {
                for c in 0..3 {
                    px[c] ^= xor[c];
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: u32 = 8;
    const H: u32 = 6;
    const GREY: [u8; 4] = [100, 120, 140, 255];

    fn picture() -> Vec<u8> {
        GREY.repeat((W * H) as usize)
    }

    fn at(picture: &[u8], x: u32, y: u32) -> [u8; 3] {
        let i = ((y * W + x) * 4) as usize;
        [picture[i], picture[i + 1], picture[i + 2]]
    }

    fn draw(cursor: &CursorImage, x: i32, y: i32) -> Vec<u8> {
        let mut dst = picture();
        blend(&mut dst, W as usize * 4, W, H, x, y, cursor);
        dst
    }

    fn solid(w: u32, h: u32) -> CursorImage {
        CursorImage::from_premultiplied(w, h, (0, 0), [1u8, 2, 3, 255].repeat((w * h) as usize))
            .expect("cursor")
    }

    #[test]
    fn blends_opaque_half_and_clear_pixels() {
        let cursor = CursorImage::from_straight(
            3,
            1,
            (0, 0),
            vec![0, 0, 255, 255, 0, 0, 255, 128, 9, 9, 9, 0],
        )
        .expect("cursor");
        let out = draw(&cursor, 2, 1);
        assert_eq!(at(&out, 2, 1), [0, 0, 255]);
        let [b, g, r] = at(&out, 3, 1);
        assert!((49..=51).contains(&b) && (59..=61).contains(&g), "{b} {g}");
        assert!((196..=199).contains(&r), "{r}");
        assert_eq!(at(&out, 4, 1), GREY[..3]);
        assert_eq!(at(&out, 1, 1), GREY[..3]);
    }

    #[test]
    fn clips_at_every_edge_and_far_outside() {
        for (x, y) in [
            (-2, -2),
            (W as i32 - 1, 0),
            (0, H as i32 - 1),
            (-1, 2),
            (3, -3),
        ] {
            let out = draw(&solid(4, 4), x, y);
            for py in 0..H {
                for px in 0..W {
                    let inside =
                        (x..x + 4).contains(&(px as i32)) && (y..y + 4).contains(&(py as i32));
                    let want = if inside { [1, 2, 3] } else { [100, 120, 140] };
                    assert_eq!(at(&out, px, py), want, "cursor {x},{y} pixel {px},{py}");
                }
            }
        }
        for (x, y) in [
            (-4, 0),
            (W as i32, 0),
            (0, -4),
            (0, H as i32),
            (i32::MIN, i32::MAX),
            (i32::MAX, 0),
        ] {
            assert_eq!(draw(&solid(4, 4), x, y), picture());
        }
        // Larger than the picture.
        assert_eq!(at(&draw(&solid(20, 20), -5, -5), 7, 5), [1, 2, 3]);
    }

    #[test]
    fn monochrome_draws_black_white_nothing_and_inverted() {
        // Pixels: black, white, transparent, inverted.
        let cursor = CursorImage::from_monochrome(4, 1, (0, 0), &[0b0011_0000], &[0b0101_0000], 1)
            .expect("cursor");
        let out = draw(&cursor, 0, 0);
        assert_eq!(at(&out, 0, 0), [0, 0, 0]);
        assert_eq!(at(&out, 1, 0), [255, 255, 255]);
        assert_eq!(at(&out, 2, 0), [100, 120, 140]);
        assert_eq!(at(&out, 3, 0), [155, 135, 115]);
    }

    #[test]
    fn masked_color_replaces_or_inverts() {
        let cursor =
            CursorImage::from_masked_color(2, 1, (0, 0), &[10, 20, 30, 0, 255, 0, 255, 255])
                .expect("cursor");
        let out = draw(&cursor, 6, 5);
        assert_eq!(at(&out, 6, 5), [10, 20, 30]);
        assert_eq!(at(&out, 7, 5), [155, 120, 115]);
    }

    #[test]
    fn refuses_buffers_of_the_wrong_size() {
        assert!(CursorImage::from_premultiplied(2, 2, (0, 0), vec![0; 12]).is_none());
        assert!(CursorImage::from_premultiplied(0, 2, (0, 0), vec![]).is_none());
        assert!(CursorImage::from_monochrome(9, 1, (0, 0), &[0], &[0], 1).is_none());
        assert!(CursorImage::from_masked_color(1, 1, (0, 0), &[0; 3]).is_none());
        let words = CursorImage::from_argb_words(1, 1, (0, 0), &[0xFF11_2233]).expect("cursor");
        assert_eq!(words.bgra(), [0x33, 0x22, 0x11, 0xFF]);
    }
}
