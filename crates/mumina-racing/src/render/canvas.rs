//! The painter's pixels and the clipped drawing calls all racing art is made of.
use crate::angle;

/// Pixels per metre of the source art.
pub const NATIVE: i32 = 5;

/// One RGBA pixel, not premultiplied.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Pixel {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Pixel {
    pub const fn new(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }
}

pub fn shade(rgb: u32, d: i32) -> u32 {
    let ch = |shift: u32| ((((rgb >> shift) & 255) as i32 + d).clamp(0, 255) as u32) << shift;
    ch(0) | ch(8) | ch(16)
}

pub fn pixel(rgb: u32) -> Pixel {
    Pixel::new((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
}

/// Deterministic per-pixel grain, so any region can be repainted on its own.
pub fn grain(x: usize, y: usize) -> i32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 13;
    (h >> 27) as i32 - 16
}

/// An RGBA buffer whose (0, 0) sits at `origin` in a larger image. Drawing outside is clipped.
pub struct Canvas {
    pub px: Vec<Pixel>,
    pub origin: (i32, i32),
    size: (i32, i32),
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self::at(w, h, (0, 0))
    }
    pub fn at(w: usize, h: usize, origin: (i32, i32)) -> Self {
        Self {
            px: vec![Pixel::default(); w * h],
            origin,
            size: (w as i32, h as i32),
        }
    }
    pub fn width(&self) -> i32 {
        self.size.0
    }
    pub fn height(&self) -> i32 {
        self.size.1
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        self.fill(x, y, w, h, pixel(rgb));
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, px: Pixel) {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        let stride = self.width();
        let x0 = x.clamp(0, stride) as usize;
        let x1 = (x + w).clamp(0, stride) as usize;
        let bottom = (y + h).min(self.height());
        let stride = stride as usize;
        let buf = &mut self.px;
        for j in y.max(0)..bottom {
            let start = j as usize * stride;
            buf[start + x0..start + x1].fill(px);
        }
    }

    pub fn oval(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        for j in -h..=h {
            let r = (w as f32 * (1. - (j as f32 / h.max(1) as f32).powi(2)).sqrt()) as i32;
            self.rect(x - r, y + j, 2 * r + 1, 1, color);
        }
    }

    // Inverse mapping keeps the same orientation in the editor ghost and on the circuit.
    pub fn stamp(&mut self, x: i32, y: i32, tile: &Canvas, turns: u8, scale: usize) {
        let size = tile.width();
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        let width = self.width();
        let height = self.height();
        let pixels = &mut self.px;
        let (s, c) = angle(turns).sin_cos();
        let ratio = NATIVE as f32 / scale as f32;
        let r = (size as f32 * 0.52 / ratio).ceil() as i32;
        let source = &tile.px;
        for j in (-r).max(-y)..=r.min(height - 1 - y) {
            for i in (-r).max(-x)..=r.min(width - 1 - x) {
                let a = ((i as f32 * c + j as f32 * s) * ratio).round() as i32 + size / 2;
                let b = ((j as f32 * c - i as f32 * s) * ratio).round() as i32 + size / 2;
                if (0..size).contains(&a) && (0..size).contains(&b) {
                    let px = source[(b * size + a) as usize];
                    if px.a > 0 {
                        pixels[((j + y) * width + i + x) as usize] = px;
                    }
                }
            }
        }
    }
}
