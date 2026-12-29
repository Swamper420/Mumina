//! Desktop Duplication hands over the picture the way the panel scans it out. On a rotated
//! display that is not the way up the user sees it.

/// `DXGI_MODE_ROTATION`: how far the picture is turned clockwise for display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Rotation {
    #[default]
    None,
    Quarter,
    Half,
    ThreeQuarters,
}

impl Rotation {
    #[must_use]
    pub const fn from_dxgi(value: i32) -> Self {
        match value {
            2 => Self::Quarter,
            3 => Self::Half,
            4 => Self::ThreeQuarters,
            _ => Self::None,
        }
    }

    /// Size of the scanned-out picture for an upright one of `width` x `height`, and back.
    #[must_use]
    pub const fn turned(self, width: u32, height: u32) -> (u32, u32) {
        match self {
            Self::None | Self::Half => (width, height),
            Self::Quarter | Self::ThreeQuarters => (height, width),
        }
    }
}

/// Pixels turned together, so that both pictures stay in the cache.
const BLOCK: usize = 32;

/// Turn the scanned-out BGRA picture `raw` into the upright `out` of `width` x `height`. Both are
/// tightly packed.
///
/// # Panics
/// If a buffer does not hold `width * height` pixels.
pub fn upright(raw: &[u8], out: &mut [u8], width: u32, height: u32, rotation: Rotation) {
    let (w, h) = (width as usize, height as usize);
    assert!(raw.len() == w * h * 4 && out.len() == w * h * 4);
    let (raw, _) = raw.as_chunks::<4>();
    let (out, _) = out.as_chunks_mut::<4>();
    match rotation {
        Rotation::None => out.copy_from_slice(raw),
        Rotation::Half => {
            for (to, from) in out.iter_mut().zip(raw.iter().rev()) {
                *to = *from;
            }
        }
        Rotation::Quarter | Rotation::ThreeQuarters => {
            for top in (0..h).step_by(BLOCK) {
                for left in (0..w).step_by(BLOCK) {
                    for y in top..(top + BLOCK).min(h) {
                        for x in left..(left + BLOCK).min(w) {
                            // Row and column of this pixel in the raw picture, whose rows are
                            // `h` pixels long.
                            let (row, col) = if rotation == Rotation::Quarter {
                                (w - 1 - x, y)
                            } else {
                                (x, h - 1 - y)
                            };
                            out[y * w + x] = raw[row * h + col];
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A raw picture of 3 x 2 pixels, numbered row by row:
    /// 0 1 2
    /// 3 4 5
    fn raw() -> Vec<u8> {
        (0..6u8).flat_map(|n| [n; 4]).collect()
    }

    fn turned(width: u32, height: u32, rotation: Rotation) -> Vec<u8> {
        let mut out = vec![0; 24];
        upright(&raw(), &mut out, width, height, rotation);
        out.chunks(4).map(|p| p[0]).collect()
    }

    #[test]
    fn follows_microsofts_mapping() {
        // From SetDirtyVert in Microsoft's DXGIDesktopDuplication sample: a raw pixel (sx, sy)
        // appears at (W - 1 - sy, sx), (W - 1 - sx, H - 1 - sy) or (sy, H - 1 - sx).
        assert_eq!(turned(3, 2, Rotation::None), [0, 1, 2, 3, 4, 5]);
        assert_eq!(turned(2, 3, Rotation::Quarter), [3, 0, 4, 1, 5, 2]);
        assert_eq!(turned(3, 2, Rotation::Half), [5, 4, 3, 2, 1, 0]);
        assert_eq!(turned(2, 3, Rotation::ThreeQuarters), [2, 5, 1, 4, 0, 3]);
    }

    #[test]
    fn blocks_cover_pictures_of_any_size() {
        let (w, h) = (70u32, 45u32);
        let raw: Vec<u8> = (0..w * h).flat_map(u32::to_le_bytes).collect();
        let mut there = vec![0; raw.len()];
        let mut back = vec![0; raw.len()];
        upright(&raw, &mut there, h, w, Rotation::Quarter);
        assert_ne!(there, raw);
        upright(&there, &mut back, w, h, Rotation::ThreeQuarters);
        assert_eq!(back, raw);
    }

    #[test]
    fn sizes_and_codes_match_dxgi() {
        for (code, size) in [
            (0, (4, 3)),
            (1, (4, 3)),
            (2, (3, 4)),
            (3, (4, 3)),
            (4, (3, 4)),
        ] {
            assert_eq!(Rotation::from_dxgi(code).turned(4, 3), size, "{code}");
        }
    }
}
