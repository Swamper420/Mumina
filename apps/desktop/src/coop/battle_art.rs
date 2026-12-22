//! The battle scene as low-resolution pixel art (drawn scaled up with hard pixels): a meadow at
//! dusk, or the league's arena, both tinted by the foe's type, and the pads the fighters stand on.

use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const W: usize = 240;
const H: usize = 120;
/// Row where the ground starts. The middle of the picture is always visible (cover fit).
const HORIZON: usize = 54;
const PAD_W: usize = 72;
const PAD_H: usize = 18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// Wild chickens and other players.
    Meadow,
    /// League trainers.
    Arena,
}

/// `a` mixed with `t` (0..=1) of `b`.
fn mix(a: u32, b: u32, t: f32) -> u32 {
    let ch = |shift: u32| {
        let (x, y) = (((a >> shift) & 0xFF) as f32, ((b >> shift) & 0xFF) as f32);
        ((x + (y - x) * t).round() as u32) << shift
    };
    ch(16) | ch(8) | ch(0)
}

/// A repeatable 0..=1 value for a cell.
fn noise(x: usize, y: usize) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    h = (h ^ (h >> 15)).wrapping_mul(0x2C1B_3C6D);
    ((h ^ (h >> 12)) & 0xFFFF) as f32 / 65535.0
}

struct Picture {
    w: usize,
    h: usize,
    px: Vec<[u8; 4]>,
}

impl Picture {
    fn new(w: usize, h: usize) -> Self {
        Self {
            w,
            h,
            px: vec![[0; 4]; w * h],
        }
    }

    fn set(&mut self, x: usize, y: usize, rgb: u32) {
        if x < self.w && y < self.h {
            let [_, r, g, b] = rgb.to_be_bytes();
            self.px[y * self.w + x] = [r, g, b, 255];
        }
    }

    /// Blend `rgb` over what is there.
    fn glaze(&mut self, x: usize, y: usize, rgb: u32, t: f32) {
        if x < self.w && y < self.h {
            let [r, g, b, _] = self.px[y * self.w + x];
            self.set(x, y, mix(u32::from_be_bytes([0, r, g, b]), rgb, t));
        }
    }

    fn fill(&mut self, x: usize, y: usize, w: usize, h: usize, rgb: u32) {
        for yy in y..y + h {
            for xx in x..x + w {
                self.set(xx, yy, rgb);
            }
        }
    }

    fn into_image(self) -> Image {
        Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            self.px.as_flattened(),
            self.w as u32,
            self.h as u32,
        ))
    }
}

/// The backdrop for a foe of this type colour.
pub fn scene(place: Place, tint: u32) -> Image {
    let mut p = Picture::new(W, H);
    match place {
        Place::Meadow => meadow(&mut p, tint),
        Place::Arena => arena(&mut p, tint),
    }
    p.into_image()
}

/// Sky in flat bands from `top` down to `low` at the horizon.
fn sky(p: &mut Picture, top: u32, low: u32) {
    const BAND: usize = 6;
    for y in 0..HORIZON {
        let t = (y / BAND * BAND) as f32 / HORIZON as f32;
        p.fill(0, y, W, 1, mix(top, low, t * t));
    }
}

/// Ground in bands that widen towards the viewer.
fn ground(p: &mut Picture, far: u32, near: u32) {
    let (mut y, mut band) = (HORIZON, 2);
    while y < H {
        let t = (y - HORIZON) as f32 / (H - HORIZON) as f32;
        p.fill(0, y, W, band, mix(far, near, t.sqrt()));
        y += band;
        band += 2;
    }
}

fn meadow(p: &mut Picture, tint: u32) {
    let low = mix(0x2C3C50, tint, 0.38);
    sky(p, mix(0x0A121E, tint, 0.10), low);
    for y in 0..HORIZON - 16 {
        for x in 0..W {
            if noise(x, y) > 0.9965 {
                p.set(x, y, mix(low, 0xFFFFFF, 0.45));
            }
        }
    }
    // A crescent moon near the middle, where the fighters leave room.
    let (mx, my) = (130.0, 24.0);
    for y in 0..HORIZON {
        for x in 0..W {
            let (dx, dy) = (x as f32 + 0.5 - mx, y as f32 + 0.5 - my);
            if dx.hypot(dy) < 6.5 && (dx + 3.0).hypot(dy + 1.5) > 5.8 {
                p.set(x, y, mix(0xE8E4D0, tint, 0.15));
            }
        }
    }
    // Two rows of hills, then a dark tree line.
    let hills = [
        (19.0, 7.0, 13.0, mix(low, 0x101A20, 0.45)),
        (11.0, 4.0, 8.0, mix(low, 0x0C1618, 0.70)),
    ];
    for (width, rise, base, color) in hills {
        for x in 0..W {
            let at = x as f32 / width + base;
            let h = (base + rise * 0.7 * (at.sin() + 0.4 * (at * 2.3).sin())).max(1.0) as usize;
            p.fill(x, HORIZON - h, 1, h, color);
        }
    }
    let tree = mix(0x0C1812, tint, 0.06);
    for x in 0..W {
        let h = 3 + (noise(x / 3, 3) * 4.0) as usize;
        p.fill(x, HORIZON - h, 1, h, tree);
    }
    ground(p, mix(0x1E3320, tint, 0.14), mix(0x121F14, tint, 0.08));
    // Fence along the far edge.
    let wood = mix(0x4A3A2A, tint, 0.12);
    for x in (3..W).step_by(14) {
        p.fill(x, HORIZON - 7, 2, 10, wood);
        p.set(x, HORIZON - 7, mix(wood, 0xFFFFFF, 0.25));
    }
    for y in [HORIZON - 5, HORIZON - 1] {
        p.fill(0, y, W, 1, mix(wood, 0, 0.2));
    }
    // Grass tufts, taller towards the viewer.
    let blade = mix(0x355533, tint, 0.18);
    for y in (HORIZON + 6..H).step_by(4) {
        for x in 0..W {
            if noise(x, y) > 0.982 {
                let h = 1 + (y - HORIZON) / 26;
                p.fill(x, y - h, 1, h, blade);
                p.fill(x + 2, y - h, 1, h, mix(blade, 0, 0.25));
                p.set(x + 1, y - 1, blade);
            }
        }
    }
}

fn arena(p: &mut Picture, tint: u32) {
    let low = mix(0x2A2C38, tint, 0.30);
    sky(p, 0x0B0C12, low);
    // Stands full of spectators: chickens too, some in the foe's colour.
    for (i, y) in (14..HORIZON - 10).step_by(6).enumerate() {
        let row = mix(0x14151C, low, i as f32 / 12.0);
        p.fill(0, y, W, 6, row);
        p.fill(0, y + 5, W, 1, mix(row, 0, 0.35));
        for x in ((i % 2) * 3..W).step_by(6) {
            let n = noise(x, y);
            if n < 0.12 {
                continue;
            }
            let coat = match (n * 100.0) as u32 % 5 {
                0 => mix(tint, 0, 0.45),
                1 => 0x4A443E,
                2 => 0x3A3F4C,
                _ => 0x2E303A,
            };
            // Body, tail, head, comb and beak.
            p.fill(x, y + 3, 5, 2, coat);
            p.set(x, y + 2, coat);
            p.fill(x + 3, y + 1, 2, 2, coat);
            p.set(x + 3, y, 0x7A2C28);
            p.set(x + 5, y + 2, 0x7A6230);
        }
    }
    // Lamps and their glow.
    for cx in [24usize, 88, 152, 216] {
        for y in 0..26 {
            for x in cx.saturating_sub(16)..cx + 16 {
                let d = (x as f32 - cx as f32).hypot((y as f32 - 11.0) * 1.3);
                if d < 16.0 {
                    p.glaze(x, y, 0xFFF0C8, if d < 9.0 { 0.16 } else { 0.07 });
                }
            }
        }
        p.fill(cx - 4, 10, 9, 3, 0xF4E6B8);
        p.fill(cx - 5, 9, 11, 1, 0x3A3C44);
        p.fill(cx, 0, 1, 9, 0x3A3C44);
    }
    // The wall in front with hanging pennants.
    let wall = mix(0x242630, tint, 0.18);
    p.fill(0, HORIZON - 10, W, 10, wall);
    p.fill(0, HORIZON - 10, W, 1, mix(wall, 0xFFFFFF, 0.28));
    p.fill(0, HORIZON - 1, W, 1, mix(wall, 0, 0.5));
    for (i, x) in (6..W).step_by(16).enumerate() {
        let flag = if i % 2 == 0 {
            mix(tint, 0, 0.15)
        } else {
            0xB9BCC8
        };
        for r in 0..5 {
            let color = mix(flag, 0, 0.12 * r as f32);
            p.fill(x + r, HORIZON - 8 + r, 9 - 2 * r, 1, color);
        }
    }
    // Raked sand with the ring marked on it.
    let far = mix(0x4C4030, tint, 0.12);
    ground(p, far, mix(0x2C251C, tint, 0.08));
    let line = mix(0x8E8472, tint, 0.15);
    for x in 0..W {
        for y in HORIZON..H {
            let dx = (x as f32 - W as f32 / 2.0) / 104.0;
            let dy = (y as f32 - 86.0) / 25.0;
            if (0.95..1.03).contains(&(dx * dx + dy * dy)) {
                p.set(x, y, line);
            } else if noise(x, y) > 0.985 {
                p.set(x, y, mix(far, 0, 0.35));
            }
        }
    }
}

/// The patch of ground under a fighter.
pub fn pad(place: Place, tint: u32) -> Image {
    let (top, side) = match place {
        Place::Meadow => (mix(0x4A7440, tint, 0.20), mix(0x3A2C20, tint, 0.10)),
        Place::Arena => (mix(0x9A8460, tint, 0.18), mix(0x544432, tint, 0.12)),
    };
    let mut p = Picture::new(PAD_W, PAD_H);
    // Squared distance from the centre of the ellipse at height `cy` (1 = its edge).
    let from = |x: usize, y: usize, cy: f32| {
        let dx = (x as f32 + 0.5 - PAD_W as f32 / 2.0) / (PAD_W as f32 / 2.0 - 0.5);
        let dy = (y as f32 + 0.5 - cy) / 6.8;
        dx * dx + dy * dy
    };
    for y in 0..PAD_H {
        for x in 0..PAD_W {
            if from(x, y, 10.6) <= 1.0 {
                p.set(x, y, side);
            }
            let d = from(x, y, 7.2);
            if d <= 1.0 {
                // A light rim and the fighter's shadow in the middle.
                let lit = if d > 0.86 {
                    mix(top, 0xFFFFFF, 0.18)
                } else if d < 0.42 {
                    mix(top, 0, 0.22)
                } else {
                    top
                };
                let speck = noise(x, y) > 0.95;
                p.set(x, y, if speck { mix(lit, 0, 0.18) } else { lit });
            }
        }
    }
    p.into_image()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_mix() {
        assert_eq!(mix(0x0080FF, 0xFF8000, 0.0), 0x0080FF);
        assert_eq!(mix(0x0080FF, 0xFF8000, 1.0), 0xFF8000);
        assert_eq!(mix(0x000000, 0x64C80A, 0.5), 0x326405);
    }

    #[test]
    fn scenes_are_opaque_and_follow_the_tint() {
        for place in [Place::Meadow, Place::Arena] {
            let of = |tint| scene(place, tint).to_rgba8().unwrap();
            let (fire, water) = (of(0xF08030), of(0x6890F0));
            assert!(fire.as_slice().iter().all(|p| p.a == 255));
            assert!(fire.as_bytes() != water.as_bytes());
            let pad = pad(place, 0xF08030).to_rgba8().unwrap();
            assert_eq!(pad.as_slice()[0].a, 0, "pads are round");
        }
    }
}
