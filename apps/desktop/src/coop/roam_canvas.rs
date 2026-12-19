//! Tiny RGBA pixel canvas shared by the roaming overlay's procedural pixel art.

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Square pixel canvas; art is drawn once and cached as a Slint [`Image`].
pub struct Canvas {
    side: usize,
    px: Vec<u8>,
}

impl Canvas {
    pub fn new(side: usize) -> Self {
        Self {
            side,
            px: vec![0; side * side * 4],
        }
    }

    pub fn side(&self) -> i32 {
        self.side as i32
    }

    fn inside(&self, x: i32, y: i32) -> bool {
        (0..self.side()).contains(&x) && (0..self.side()).contains(&y)
    }

    pub fn set(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if self.inside(x, y) {
            let i = (y as usize * self.side + x as usize) * 4;
            self.px[i..i + 4].copy_from_slice(&rgba);
        }
    }

    /// Clear a pixel back to transparent.
    pub fn erase(&mut self, x: i32, y: i32) {
        self.set(x, y, [0; 4]);
    }

    pub fn filled(&self, x: i32, y: i32) -> bool {
        self.inside(x, y) && self.px[(y as usize * self.side + x as usize) * 4 + 3] > 0
    }

    pub fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rgba: [u8; 4]) {
        for y in 0..self.side() {
            for x in 0..self.side() {
                let dx = (x as f32 + 0.5 - cx) / rx;
                let dy = (y as f32 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.set(x, y, rgba);
                }
            }
        }
    }

    /// Draw a 1px pixel line (Bresenham).
    pub fn line(&mut self, (mut x0, mut y0): (i32, i32), (x1, y1): (i32, i32), rgba: [u8; 4]) {
        let dx = (x1 - x0).abs();
        let dy = -(y1 - y0).abs();
        let sx = if x0 < x1 { 1 } else { -1 };
        let sy = if y0 < y1 { 1 } else { -1 };
        let mut err = dx + dy;
        loop {
            self.set(x0, y0, rgba);
            if x0 == x1 && y0 == y1 {
                break;
            }
            let e2 = 2 * err;
            if e2 >= dy {
                err += dy;
                x0 += sx;
            }
            if e2 <= dx {
                err += dx;
                y0 += sy;
            }
        }
    }

    /// Ring every filled shape with a 1px outline of `color`.
    pub fn add_outline(&mut self, color: [u8; 4]) {
        let mut to_outline = Vec::new();
        for y in 0..self.side() {
            for x in 0..self.side() {
                if !self.filled(x, y)
                    && [(1, 0), (-1, 0), (0, 1), (0, -1)]
                        .iter()
                        .any(|(dx, dy)| self.filled(x + dx, y + dy))
                {
                    to_outline.push((x, y));
                }
            }
        }
        for (x, y) in to_outline {
            self.set(x, y, color);
        }
    }

    pub fn into_image(self) -> Image {
        Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            &self.px,
            self.side as u32,
            self.side as u32,
        ))
    }

    pub fn into_image_outlined(mut self, color: [u8; 4]) -> Image {
        self.add_outline(color);
        self.into_image()
    }
}

/// Scale an RGB colour's brightness (`f > 1` lightens, `f < 1` darkens).
pub fn shade(rgb: u32, f: f32) -> [u8; 4] {
    let ch = |shift: u32| {
        let v = ((rgb >> shift) & 0xFF) as f32;
        let out = if f >= 1.0 {
            v + (255.0 - v) * (f - 1.0)
        } else {
            v * f
        };
        out.round().clamp(0.0, 255.0) as u8
    };
    [ch(16), ch(8), ch(0), 255]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shade_lightens_and_darkens() {
        assert_eq!(shade(0x80_40_20, 1.0), [0x80, 0x40, 0x20, 255]);
        assert_eq!(shade(0x80_40_20, 0.5), [0x40, 0x20, 0x10, 255]);
        assert_eq!(shade(0x00_00_00, 2.0), [255, 255, 255, 255]);
    }

    #[test]
    fn line_and_outline_fill_expected_pixels() {
        let mut c = Canvas::new(8);
        c.line((1, 1), (5, 1), [9, 9, 9, 255]);
        assert!((1..=5).all(|x| c.filled(x, 1)));
        c.add_outline([1, 1, 1, 255]);
        assert!(c.filled(0, 1) && c.filled(3, 0) && c.filled(3, 2));
        assert!(!c.filled(7, 7));
        c.erase(3, 1);
        assert!(!c.filled(3, 1));
    }
}
