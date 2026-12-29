//! The pointer as Desktop Duplication reports it.

use crate::capture::cursor::CursorImage;

/// A pointer drawn into a frame: top left corner of its image, and which image.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Placed {
    pub x: i32,
    pub y: i32,
    pub shape: u32,
}

/// `DXGI_OUTDUPL_POINTER_SHAPE_INFO`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ShapeInfo {
    pub kind: i32,
    pub width: i32,
    pub height: i32,
    pub pitch: i32,
}

const MONOCHROME: i32 = 1;
const COLOR: i32 = 2;
const MASKED_COLOR: i32 = 4;
/// Far more than any pointer. Keeps nonsense from a driver from allocating gigabytes.
const MAX_SIDE: i32 = 2048;

/// Position and image of a pointer that Windows reports separately from the desktop.
///
/// When Windows (or a game) draws the pointer into the desktop image itself, it reports it as not
/// visible. Drawing only a visible one therefore never shows it twice.
#[derive(Debug, Default)]
pub struct Pointer {
    visible: bool,
    x: i32,
    y: i32,
    image: Option<CursorImage>,
    shape: u32,
}

impl Pointer {
    /// `x` and `y` are the top left corner of the image. Windows has applied the hotspot already.
    pub fn moved(&mut self, visible: bool, x: i32, y: i32) {
        self.visible = visible;
        if visible {
            (self.x, self.y) = (x, y);
        }
    }

    /// A new image. `None` (one that made no sense) hides the pointer until the next.
    pub fn reshaped(&mut self, image: Option<CursorImage>) {
        self.shape = self.shape.wrapping_add(1).max(1);
        self.image = image;
    }

    /// Duplication started over and will report the position again.
    pub fn forget_position(&mut self) {
        self.visible = false;
    }

    /// The image, and a number that changes with it (never 0).
    #[must_use]
    pub fn image(&self) -> Option<(&CursorImage, u32)> {
        self.image.as_ref().map(|image| (image, self.shape))
    }

    /// Where to draw it in a `width` x `height` picture. `None` if no part of it would show.
    #[must_use]
    pub fn placed(&self, width: u32, height: u32) -> Option<Placed> {
        let image = self.image.as_ref().filter(|_| self.visible)?;
        let overlaps = |pos: i32, len: u32, limit: u32| {
            i64::from(pos) < i64::from(limit) && i64::from(pos) + i64::from(len) > 0
        };
        (overlaps(self.x, image.width, width) && overlaps(self.y, image.height, height)).then_some(
            Placed {
                x: self.x,
                y: self.y,
                shape: self.shape,
            },
        )
    }
}

/// Turn a reported shape into pixels. `None` if it is malformed or of an unknown kind.
#[must_use]
pub fn decode_shape(info: ShapeInfo, data: &[u8]) -> Option<CursorImage> {
    let side = |v: i32| {
        (1..=MAX_SIDE)
            .contains(&v)
            .then(|| u32::try_from(v).ok())
            .flatten()
    };
    let (width, height) = (side(info.width)?, side(info.height)?);
    let pitch = usize::try_from(info.pitch).ok().filter(|&p| p > 0)?;
    if info.kind == MONOCHROME {
        // The AND mask sits on top of the XOR mask in one bitmap of twice the height.
        let height = height / 2;
        let half = pitch * height as usize;
        let (and_mask, xor_mask) = data.split_at_checked(half)?;
        return CursorImage::from_monochrome(width, height, (0, 0), and_mask, xor_mask, pitch);
    }
    let row = width as usize * 4;
    if pitch < row || data.len() < pitch * (height as usize - 1) + row {
        return None;
    }
    let mut pixels = Vec::with_capacity(row * height as usize);
    for line in data.chunks(pitch).take(height as usize) {
        pixels.extend_from_slice(&line[..row]);
    }
    match info.kind {
        COLOR => CursorImage::from_straight(width, height, (0, 0), pixels),
        MASKED_COLOR => CursorImage::from_masked_color(width, height, (0, 0), &pixels),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::capture::cursor::blend;

    fn info(kind: i32, width: i32, height: i32, pitch: i32) -> ShapeInfo {
        ShapeInfo {
            kind,
            width,
            height,
            pitch,
        }
    }

    /// The shape drawn on a grey row of its width.
    fn drawn(image: &CursorImage) -> Vec<[u8; 3]> {
        let (w, h) = (image.width, image.height);
        let mut dst = [100u8, 120, 140, 0].repeat((w * h) as usize);
        blend(&mut dst, w as usize * 4, w, h, 0, 0, image);
        dst.chunks(4).map(|p| [p[0], p[1], p[2]]).collect()
    }

    #[test]
    fn monochrome_masks_are_stacked() {
        // One row: black, white, clear, inverted. Two bytes a row, as Windows pads them.
        let shape =
            decode_shape(info(1, 4, 2, 2), &[0b0011_0000, 0, 0b0101_0000, 0]).expect("shape");
        assert_eq!((shape.width, shape.height), (4, 1));
        assert_eq!(
            drawn(&shape),
            [[0; 3], [255; 3], [100, 120, 140], [155, 135, 115]]
        );
    }

    #[test]
    fn colour_rows_may_be_padded_and_alpha_is_straight() {
        let data = [
            &[0u8, 0, 255, 255][..],
            &[9; 4], // padding
            &[0, 0, 255, 0],
            &[9; 4],
        ]
        .concat();
        let shape = decode_shape(info(2, 1, 2, 8), &data).expect("shape");
        assert_eq!(drawn(&shape), [[0, 0, 255], [100, 120, 140]]);
        // The last row does not need its padding.
        assert!(decode_shape(info(2, 1, 2, 8), &data[..12]).is_some());
        assert!(decode_shape(info(2, 1, 2, 8), &data[..11]).is_none());
    }

    #[test]
    fn masked_colour_replaces_or_inverts() {
        let shape =
            decode_shape(info(4, 2, 1, 8), &[1, 2, 3, 0, 255, 255, 255, 255]).expect("shape");
        assert_eq!(drawn(&shape), [[1, 2, 3], [155, 135, 115]]);
    }

    #[test]
    fn malformed_shapes_are_refused() {
        assert!(decode_shape(info(3, 1, 1, 4), &[0; 4]).is_none(), "kind");
        assert!(decode_shape(info(2, 2, 1, 4), &[0; 8]).is_none(), "pitch");
        assert!(decode_shape(info(2, 0, 1, 4), &[0; 8]).is_none(), "width");
        assert!(decode_shape(info(2, 1, -1, 4), &[0; 8]).is_none(), "height");
        assert!(decode_shape(info(1, 8, 4, 1), &[0; 3]).is_none(), "masks");
        assert!(
            decode_shape(info(1, 8, 1, 1), &[0; 2]).is_none(),
            "half a mask"
        );
        assert!(
            decode_shape(info(2, i32::MAX, i32::MAX, i32::MAX), &[]).is_none(),
            "huge"
        );
    }

    #[test]
    fn a_pointer_is_placed_only_where_it_shows() {
        let mut pointer = Pointer::default();
        pointer.moved(true, 10, 10);
        assert_eq!(pointer.placed(100, 50), None, "no shape yet");
        pointer.reshaped(CursorImage::from_premultiplied(
            8,
            4,
            (0, 0),
            vec![255; 128],
        ));
        let first = pointer.placed(100, 50).expect("placed");
        assert_eq!((first.x, first.y), (10, 10));

        for (x, y, shows) in [
            (-7, 0, true),
            (-8, 0, false),
            (99, 49, true),
            (100, 0, false),
            (0, 50, false),
            (0, -4, false),
            (i32::MIN, i32::MAX, false),
        ] {
            pointer.moved(true, x, y);
            assert_eq!(pointer.placed(100, 50).is_some(), shows, "{x},{y}");
        }

        pointer.moved(true, 10, 10);
        pointer.reshaped(CursorImage::from_premultiplied(1, 1, (0, 0), vec![255; 4]));
        assert_ne!(pointer.placed(100, 50), Some(first), "new shape");
        // Hidden, or drawn into the desktop by Windows itself.
        pointer.moved(false, 0, 0);
        assert_eq!(pointer.placed(100, 50), None);
        pointer.moved(true, 1, 1);
        pointer.forget_position();
        assert_eq!(pointer.placed(100, 50), None);
        pointer.moved(true, 1, 1);
        pointer.reshaped(None);
        assert_eq!(pointer.placed(100, 50), None);
    }
}
