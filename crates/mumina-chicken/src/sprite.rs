//! Deterministic 64×64 pixel-art sprites of chickens and eggs (RGBA8, straight alpha).
//!
//! Shapes are described in a 64×64 "design space" (a level-40 chicken, facing right, feet on
//! the bottom edge) and sampled once per output pixel, so the chicken scales around its feet
//! with crisp pixels. Small details (eyes, legs) are drawn in pixel space so they never vanish,
//! then a pass adds dark lines between overlapping parts and a 1 px outline around everything.

mod breed_art;
mod breed_parts;
mod chicken;
mod egg;
mod egg_styles;
mod hat_art;
mod shape;

use mumina_protocol::coop::{Chicken, HatId};

pub const SPRITE_SIDE: usize = 64;
const SIDE: i32 = SPRITE_SIDE as i32;
const PIXELS: usize = SPRITE_SIDE * SPRITE_SIDE;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Stage {
    /// `progress` is 0..=1 towards hatching.
    Egg {
        progress: f32,
    },
    Chicken {
        level: u8,
    },
}

/// Everything that decides how a chicken looks.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Look<'a> {
    /// Feather colour `0xRRGGBB`.
    pub color: u32,
    /// Empty or `PATTERN_BYTES` (see `look::pattern_pixel`).
    pub pattern: &'a [u8],
    pub hat: Option<HatId>,
    pub stage: Stage,
    pub facing_left: bool,
    /// Body style, an index into `crate::BREEDS` (unknown values draw the classic hen).
    pub breed: u8,
    /// Shell style, an index into `crate::EGG_STYLES` (unknown values draw speckled cream).
    pub egg_style: u8,
}

impl<'a> Look<'a> {
    /// The look of a chicken (facing right).
    #[must_use]
    pub fn of(c: &'a Chicken) -> Self {
        let stage = match c.level() {
            Some(level) => Stage::Chicken { level },
            None => Stage::Egg {
                progress: (c.online_secs as f32 / c.hatch_secs() as f32).min(1.0),
            },
        };
        Self {
            color: c.color & 0xFF_FFFF,
            pattern: &c.pattern,
            hat: c.hat,
            stage,
            facing_left: false,
            breed: c.breed,
            egg_style: c.egg_style,
        }
    }
}

/// Render a `SPRITE_SIDE`² RGBA8 image (row-major, straight alpha, transparent background).
#[must_use]
pub fn render(look: &Look) -> Vec<u8> {
    let mut canvas = Canvas::new();
    match look.stage {
        Stage::Egg { progress } => egg::draw(&mut canvas, look, progress),
        Stage::Chicken { level } => chicken::draw(&mut canvas, look, level),
    }
    canvas.ink_lines();
    if let Stage::Chicken { level } = look.stage {
        chicken::effects(&mut canvas, look, level);
    }
    if look.facing_left {
        canvas.flip();
    }
    canvas.rgba
}

/// Render a hat on its own, in the same format (empty for an unknown hat).
#[must_use]
pub fn render_hat(id: HatId) -> Vec<u8> {
    /// Where the top of the head would be: the brims reach below it, tall crowns far above.
    const HEAD: (f32, f32) = (32.0, 40.0);
    let mut canvas = Canvas::new();
    canvas.fill(1.0, |u, v| {
        let (color, tone) = hat_art::sample(id, u - HEAD.0, v - HEAD.1)?;
        px(color, tone, part::HAT)
    });
    canvas.ink_lines();
    canvas.rgba
}

/// True when a point of the pattern grid (in cells, fractional) lies on the body or head.
pub(crate) fn in_pattern_silhouette(gx: f32, gy: f32) -> bool {
    chicken::in_silhouette(chicken::BOX_X + gx, chicken::BOX_Y + gy)
}

/// Shading band of a pixel. Colours are derived from one base colour, so any colour works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Tone {
    Light,
    Base,
    Shadow,
    Deep,
}

type Rgb = [u8; 3];

fn split(c: u32) -> [f32; 3] {
    [(c >> 16) as u8, (c >> 8) as u8, c as u8].map(f32::from)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t)
}

fn mul(a: [f32; 3], k: f32) -> [f32; 3] {
    a.map(|v| v * k)
}

fn to_rgb(a: [f32; 3]) -> Rgb {
    a.map(|v| v.round().clamp(0.0, 255.0) as u8)
}

/// Blend two `0xRRGGBB` colours.
fn blend(a: u32, b: u32, t: f32) -> u32 {
    let [r, g, b] = to_rgb(mix(split(a), split(b), t));
    u32::from_be_bytes([0, r, g, b])
}

/// One of four hue-shifted shades of `c`: warm highlights, cool purple-ish shadows.
fn shade(c: u32, tone: Tone) -> Rgb {
    let c = split(c);
    let luma = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
    // Lift near-black and dim near-white a little so the shading stays visible.
    let base = if luma < 48.0 {
        mix(c, [66.0, 68.0, 88.0], (48.0 - luma) / 48.0 * 0.45)
    } else if luma > 215.0 {
        mix(c, [196.0, 204.0, 230.0], (luma - 215.0) / 40.0 * 0.2)
    } else {
        c
    };
    to_rgb(match tone {
        Tone::Light => mix(base, [255.0, 251.0, 236.0], 0.42),
        Tone::Base => base,
        Tone::Shadow => mix(mul(base, 0.72), [56.0, 38.0, 108.0], 0.16),
        Tone::Deep => mix(mul(base, 0.48), [38.0, 22.0, 78.0], 0.28),
    })
}

/// The dark line colour drawn next to a pixel of colour `c`.
fn ink(c: Rgb) -> Rgb {
    let c = c.map(f32::from);
    to_rgb(mix(mul(c, 0.3), [20.0, 12.0, 30.0], 0.55))
}

/// Shading of a point on a lit ball: `(nx, ny)` in -1..=1 across its outline.
fn ball(nx: f32, ny: f32) -> Tone {
    const L: [f32; 3] = [0.40, -0.62, 0.67];
    let nz = (1.0 - nx * nx - ny * ny).max(0.0).sqrt();
    let d = nx * L[0] + ny * L[1] + nz * L[2];
    if d > 0.8 {
        Tone::Light
    } else if d > 0.35 {
        Tone::Base
    } else if d > -0.1 {
        Tone::Shadow
    } else {
        Tone::Deep
    }
}

/// Part ids double as depth: a part draws a dark line where it borders a lower part.
mod part {
    pub const EMPTY: u8 = 0;
    pub const LEG: u8 = 1;
    pub const TAIL: u8 = 2;
    pub const SICKLE: u8 = 3;
    pub const COMB: u8 = 4;
    pub const FEATHER: u8 = 6;
    pub const HACKLE: u8 = 7;
    pub const WING: u8 = 8;
    pub const HEAD: u8 = 9;
    pub const WATTLE: u8 = 10;
    pub const BEAK: u8 = 11;
    pub const EGG: u8 = 12;
    pub const HAT: u8 = 13;
    /// Eyes and crack lines: never inked.
    pub const DETAIL: u8 = 14;
    pub const OUTLINE: u8 = 15;
    /// Translucent glow and sparkles: drawn after the outline.
    pub const GLOW: u8 = 16;
}

/// A sampled design-space pixel.
#[derive(Clone, Copy)]
struct Px {
    color: u32,
    tone: Tone,
    part: u8,
}

const fn px(color: u32, tone: Tone, part: u8) -> Option<Px> {
    Some(Px { color, tone, part })
}

struct Canvas {
    rgba: Vec<u8>,
    part: [u8; PIXELS],
}

impl Canvas {
    fn new() -> Self {
        Self {
            rgba: vec![0; PIXELS * 4],
            part: [part::EMPTY; PIXELS],
        }
    }

    fn index(x: i32, y: i32) -> Option<usize> {
        ((0..SIDE).contains(&x) && (0..SIDE).contains(&y)).then(|| (y * SIDE + x) as usize)
    }

    fn part_at(&self, x: i32, y: i32) -> u8 {
        Self::index(x, y).map_or(part::EMPTY, |i| self.part[i])
    }

    fn rgb_at(&self, i: usize) -> Rgb {
        [self.rgba[i * 4], self.rgba[i * 4 + 1], self.rgba[i * 4 + 2]]
    }

    fn put_alpha(&mut self, x: i32, y: i32, c: Rgb, alpha: u8, part: u8) {
        if let Some(i) = Self::index(x, y) {
            self.rgba[i * 4..i * 4 + 4].copy_from_slice(&[c[0], c[1], c[2], alpha]);
            self.part[i] = part;
        }
    }

    fn put(&mut self, x: i32, y: i32, c: Rgb, part: u8) {
        self.put_alpha(x, y, c, 255, part);
    }

    fn put_if_empty(&mut self, x: i32, y: i32, c: Rgb, part: u8) {
        if Self::index(x, y).is_some() && self.part_at(x, y) == part::EMPTY {
            self.put(x, y, c, part);
        }
    }

    /// Fill every pixel from a design-space sampler, scaled by `s` around the feet.
    fn fill(&mut self, s: f32, mut sample: impl FnMut(f32, f32) -> Option<Px>) {
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (u, v) = to_design(x, y, s);
                if let Some(p) = sample(u, v) {
                    self.put(x, y, shade(p.color, p.tone), p.part);
                }
            }
        }
    }

    /// Dark lines where a part overlaps a lower one, then a 1 px outline around the sprite.
    fn ink_lines(&mut self) {
        for y in 0..SIDE {
            for x in 0..SIDE {
                let i = (y * SIDE + x) as usize;
                let me = self.part[i];
                if me == part::EMPTY || me >= part::DETAIL {
                    continue;
                }
                let over = NEIGHBOURS.iter().any(|(dx, dy)| {
                    let n = self.part_at(x + dx, y + dy);
                    n != part::EMPTY && n < me && !(me == part::HEAD && n == part::FEATHER)
                });
                if over {
                    let c = ink(self.rgb_at(i));
                    self.put(x, y, c, me);
                }
            }
        }
        for y in 0..SIDE {
            for x in 0..SIDE {
                if self.part_at(x, y) != part::EMPTY {
                    continue;
                }
                let solid = NEIGHBOURS.iter().find_map(|(dx, dy)| {
                    let n = self.part_at(x + dx, y + dy);
                    (n != part::EMPTY && n < part::OUTLINE)
                        .then(|| Self::index(x + dx, y + dy))
                        .flatten()
                });
                if let Some(n) = solid {
                    let c = ink(self.rgb_at(n));
                    self.put(x, y, c, part::OUTLINE);
                }
            }
        }
    }

    fn flip(&mut self) {
        let (rows, _) = self.rgba.as_chunks_mut::<{ SPRITE_SIDE * 4 }>();
        for row in rows {
            let (pixels, _) = row.as_chunks_mut::<4>();
            pixels.reverse();
        }
    }
}

const NEIGHBOURS: [(i32, i32); 4] = [(1, 0), (-1, 0), (0, 1), (0, -1)];

/// Feet anchor: design and pixel space agree at the bottom centre.
const ANCHOR_X: f32 = 32.0;
const ANCHOR_Y: f32 = 62.0;

/// Design-space coordinates of the centre of pixel `(x, y)` at scale `s`.
fn to_design(x: i32, y: i32, s: f32) -> (f32, f32) {
    (
        ANCHOR_X + (x as f32 + 0.5 - ANCHOR_X) / s,
        ANCHOR_Y + (y as f32 + 0.5 - ANCHOR_Y) / s,
    )
}

/// The pixel containing design-space point `(u, v)` at scale `s`.
fn to_px(u: f32, v: f32, s: f32) -> (i32, i32) {
    (
        (ANCHOR_X + (u - ANCHOR_X) * s).floor() as i32,
        (ANCHOR_Y + (v - ANCHOR_Y) * s).floor() as i32,
    )
}

#[cfg(test)]
mod style_tests;
#[cfg(test)]
mod tests;
