//! Chicken pixel art for the window: sprites (cached by look), hat icons and the pattern canvas.

use std::collections::HashMap;
use std::sync::OnceLock;

use mumina_chicken::{
    Chicken, HatId, Look, PATTERN_SIDE, SPRITE_SIDE, Stage, palette_color, pattern_mask,
    pattern_pixel, set_pattern_pixel,
};
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Pattern canvas pixels per grid cell.
const CELL: usize = 8;
const CANVAS: usize = PATTERN_SIDE * CELL;
/// Forget every cached sprite past this many looks.
const MAX_CACHED: usize = 256;
/// Smallest crop side of a portrait: a chick still looks smaller than a grown chicken.
const PORTRAIT_MIN: usize = 36;

#[derive(Clone, PartialEq, Eq, Hash)]
enum StageKey {
    /// Hatching progress in percent.
    Egg(u8),
    Chicken(u8),
}

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    color: u32,
    pattern: Vec<u8>,
    hat: Option<HatId>,
    stage: StageKey,
    left: bool,
    breed: u8,
    egg_style: u8,
    /// Cropped to the bird, for small tiles.
    portrait: bool,
}

/// Rendered sprites and hat icons, uploaded once per distinct look.
#[derive(Default)]
pub struct Art {
    sprites: HashMap<Key, Image>,
    hats: HashMap<HatId, Image>,
}

impl Art {
    /// A chicken as it looks now (`left`: facing left).
    pub fn chicken(&mut self, c: &Chicken, left: bool) -> Image {
        let key = Self::key(c, left);
        self.cached(key)
    }

    /// The same, cropped to the bird so that small tiles show it as large as they can.
    pub fn portrait(&mut self, c: &Chicken, left: bool) -> Image {
        self.cached(Key {
            portrait: true,
            ..Self::key(c, left)
        })
    }

    fn key(c: &Chicken, left: bool) -> Key {
        let look = Look::of(c);
        let stage = match look.stage {
            Stage::Egg { progress } => StageKey::Egg((progress * 100.0).round() as u8),
            Stage::Chicken { level } => StageKey::Chicken(level),
        };
        Key {
            color: look.color,
            pattern: c.pattern.clone(),
            hat: c.hat,
            stage,
            left,
            breed: c.breed,
            egg_style: c.egg_style,
            portrait: false,
        }
    }

    /// A chicken snapshot at a fixed level (battles).
    pub fn at_level(&mut self, c: &Chicken, level: u8, left: bool) -> Image {
        self.cached(Key {
            color: c.color & 0xFF_FFFF,
            pattern: c.pattern.clone(),
            hat: c.hat,
            stage: StageKey::Chicken(level),
            left,
            breed: c.breed,
            egg_style: c.egg_style,
            portrait: false,
        })
    }

    fn cached(&mut self, key: Key) -> Image {
        if let Some(image) = self.sprites.get(&key) {
            return image.clone();
        }
        if self.sprites.len() >= MAX_CACHED {
            self.sprites.clear();
        }
        let stage = match key.stage {
            StageKey::Egg(p) => Stage::Egg {
                progress: f32::from(p) / 100.0,
            },
            StageKey::Chicken(level) => Stage::Chicken { level },
        };
        let look = Look {
            color: key.color,
            pattern: &key.pattern,
            hat: key.hat,
            stage,
            facing_left: key.left,
            breed: key.breed,
            egg_style: key.egg_style,
        };
        let image = if key.portrait {
            let rgba = mumina_chicken::render(&look);
            let (x, y, side) = portrait_box(&rgba);
            crop(&rgba, x, y, side)
        } else {
            sprite(&look)
        };
        self.sprites.insert(key, image.clone());
        image
    }

    /// A hat on its own.
    pub fn hat(&mut self, hat: HatId) -> Image {
        self.hats
            .entry(hat)
            .or_insert_with(|| {
                let rgba = mumina_chicken::render_hat(hat);
                diff_box(&rgba, &vec![0; rgba.len()]).map_or_else(Image::default, |b| {
                    let (x, y, side) = square_around(b, SPRITE_SIDE, 1);
                    crop(&rgba, x, y, side)
                })
            })
            .clone()
    }
}

/// Render a look without caching (the style preview changes with every brush stroke).
pub fn sprite(look: &Look) -> Image {
    let rgba = mumina_chicken::render(look);
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &rgba,
        SPRITE_SIDE as u32,
        SPRITE_SIDE as u32,
    ))
}

/// The square `(x, y, side)` that shows a whole sprite with its feet a tenth above the lower
/// edge, where `SpriteTile` draws the ground.
fn portrait_box(rgba: &[u8]) -> (usize, usize, usize) {
    let Some((x0, y0, x1, y1)) = diff_box(rgba, &vec![0; rgba.len()]) else {
        return (0, 0, SPRITE_SIDE);
    };
    let (w, h) = (x1 + 1 - x0, y1 + 1 - y0);
    let side = (w + 2)
        .max((h + 1) * 10 / 9)
        .clamp(PORTRAIT_MIN, SPRITE_SIDE);
    let max = SPRITE_SIDE - side;
    let x = (x0 + x1).div_ceil(2).saturating_sub(side / 2).min(max);
    let y = (y1 + 1).saturating_sub(side * 9 / 10).min(max);
    (x, y, side)
}

/// Bounding box `(x0, y0, x1, y1)` (inclusive) of the pixels that differ between two sprites.
fn diff_box(a: &[u8], b: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let mut found: Option<(usize, usize, usize, usize)> = None;
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    for (i, (pa, pb)) in a.iter().zip(b).enumerate() {
        if pa != pb {
            let (x, y) = (i % SPRITE_SIDE, i / SPRITE_SIDE);
            found = Some(found.map_or((x, y, x, y), |(x0, y0, x1, y1)| {
                (x0.min(x), y0.min(y), x1.max(x), y1.max(y))
            }));
        }
    }
    found
}

/// A square `(x, y, side)` around a box with `pad` pixels of margin, kept inside `limit`.
fn square_around(
    b: (usize, usize, usize, usize),
    limit: usize,
    pad: usize,
) -> (usize, usize, usize) {
    let (x0, y0, x1, y1) = b;
    let side = ((x1 - x0).max(y1 - y0) + 1 + 2 * pad).min(limit);
    let place = |lo: usize, hi: usize| {
        (lo + hi)
            .div_ceil(2)
            .saturating_sub(side / 2)
            .min(limit - side)
    };
    (place(x0, x1), place(y0, y1), side)
}

fn crop(rgba: &[u8], x: usize, y: usize, side: usize) -> Image {
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(side as u32, side as u32);
    let bytes = out.make_mut_bytes();
    for row in 0..side {
        let from = ((y + row) * SPRITE_SIDE + x) * 4;
        bytes[row * side * 4..(row + 1) * side * 4].copy_from_slice(&rgba[from..from + side * 4]);
    }
    Image::from_rgba8(out)
}

/// Which pattern cells show on the body (computed once).
pub fn mask() -> &'static [bool; PATTERN_SIDE * PATTERN_SIDE] {
    static MASK: OnceLock<[bool; PATTERN_SIDE * PATTERN_SIDE]> = OnceLock::new();
    MASK.get_or_init(pattern_mask)
}

/// The grid cell under a normalized (0..=1) canvas point.
pub fn cell_at(x: f32, y: f32) -> (usize, usize) {
    let cell = |v: f32| ((v * PATTERN_SIDE as f32).floor().max(0.0) as usize).min(PATTERN_SIDE - 1);
    (cell(x), cell(y))
}

/// The cells of a straight stroke from `a` to `b`, both included (Bresenham).
pub fn line_cells(a: (usize, usize), b: (usize, usize)) -> Vec<(usize, usize)> {
    let (mut x, mut y) = (a.0 as i32, a.1 as i32);
    let (x1, y1) = (b.0 as i32, b.1 as i32);
    let (dx, dy) = ((x1 - x).abs(), -(y1 - y).abs());
    let (sx, sy) = ((x1 - x).signum(), (y1 - y).signum());
    let mut err = dx + dy;
    let mut cells = Vec::with_capacity((dx - dy + 1) as usize);
    loop {
        cells.push((x as usize, y as usize));
        if x == x1 && y == y1 {
            return cells;
        }
        let e2 = 2 * err;
        if e2 >= dy {
            err += dy;
            x += sx;
        }
        if e2 <= dx {
            err += dx;
            y += sy;
        }
    }
}

/// Paint `value` (0 erases) along a stroke over the body cells. An all-clear pattern becomes
/// empty. True when anything changed.
pub fn paint(
    pattern: &mut Vec<u8>,
    from: Option<(usize, usize)>,
    to: (usize, usize),
    value: u8,
) -> bool {
    let mask = mask();
    let mut changed = false;
    for (x, y) in line_cells(from.unwrap_or(to), to) {
        if mask[y * PATTERN_SIDE + x] && pattern_pixel(pattern, x, y) != value {
            set_pattern_pixel(pattern, x, y, value);
            changed = true;
        }
    }
    if changed && pattern.iter().all(|&b| b == 0) {
        pattern.clear();
    }
    changed
}

/// The pattern grid: painted cells, the feather colour elsewhere on the body, a dim checker
/// off the body, and cell lines (stronger every eight cells).
pub fn canvas(pattern: &[u8], feathers: u32) -> Image {
    let mask = mask();
    let mut out = SharedPixelBuffer::<Rgba8Pixel>::new(CANVAS as u32, CANVAS as u32);
    let px = out.make_mut_slice();
    for cy in 0..PATTERN_SIDE {
        for cx in 0..PATTERN_SIDE {
            let on_body = mask[cy * PATTERN_SIDE + cx];
            let base = if on_body {
                palette_color(pattern_pixel(pattern, cx, cy)).unwrap_or(feathers)
            } else if (cx + cy) % 2 == 0 {
                0x161616
            } else {
                0x1C1C1C
            };
            for py in 0..CELL {
                for pxx in 0..CELL {
                    let edge = py == 0 || pxx == 0;
                    let major = (py == 0 && cy % 8 == 0) || (pxx == 0 && cx % 8 == 0);
                    let dim = match (edge, major) {
                        (_, true) => 55,
                        (true, false) if on_body => 80,
                        _ => 100,
                    };
                    let [_, r, g, b] = base.to_be_bytes().map(|c| (u16::from(c) * dim / 100) as u8);
                    px[(cy * CELL + py) * CANVAS + cx * CELL + pxx] =
                        Rgba8Pixel { r, g, b, a: 255 };
                }
            }
        }
    }
    Image::from_rgba8(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_chicken::PATTERN_BYTES;

    #[test]
    fn canvas_points_map_to_cells() {
        assert_eq!(cell_at(0.0, 0.0), (0, 0));
        assert_eq!(cell_at(1.0, 1.0), (31, 31));
        assert_eq!(cell_at(-0.5, 2.0), (0, 31));
        assert_eq!(cell_at(0.5, 0.25), (16, 8));
        assert_eq!(cell_at(0.031, 0.032), (0, 1));
    }

    #[test]
    fn strokes_have_no_gaps() {
        assert_eq!(line_cells((3, 3), (3, 3)), vec![(3, 3)]);
        let line = line_cells((0, 0), (5, 2));
        assert_eq!(line.first(), Some(&(0, 0)));
        assert_eq!(line.last(), Some(&(5, 2)));
        assert_eq!(line.len(), 6);
        for w in line.windows(2) {
            assert!(w[0].0.abs_diff(w[1].0) <= 1 && w[0].1.abs_diff(w[1].1) <= 1);
        }
        assert_eq!(line_cells((4, 0), (0, 0)).len(), 5);
    }

    #[test]
    fn painting_stays_on_the_body_and_erasing_empties() {
        let mask = mask();
        let on = (0..PATTERN_SIDE * PATTERN_SIDE).find(|&i| mask[i]).unwrap();
        let off = (0..PATTERN_SIDE * PATTERN_SIDE)
            .find(|&i| !mask[i])
            .unwrap();
        let cell = |i: usize| (i % PATTERN_SIDE, i / PATTERN_SIDE);
        let mut pattern = Vec::new();
        assert!(!paint(&mut pattern, None, cell(off), 3));
        assert!(pattern.is_empty());
        assert!(paint(&mut pattern, None, cell(on), 3));
        assert_eq!(pattern.len(), PATTERN_BYTES);
        assert_eq!(pattern_pixel(&pattern, cell(on).0, cell(on).1), 3);
        assert!(!paint(&mut pattern, None, cell(on), 3));
        assert!(paint(&mut pattern, None, cell(on), 0));
        assert!(pattern.is_empty());
    }

    #[test]
    fn portraits_keep_the_whole_bird() {
        for level in [1, 5, 12, 30, 60, 100] {
            for breed in 0..mumina_chicken::BREEDS.len() as u8 {
                let look = Look {
                    color: 0xD8352A,
                    pattern: &[],
                    hat: Some(6),
                    stage: Stage::Chicken { level },
                    facing_left: true,
                    breed,
                    egg_style: 0,
                };
                let rgba = mumina_chicken::render(&look);
                let (x, y, side) = portrait_box(&rgba);
                assert!((PORTRAIT_MIN..=SPRITE_SIDE).contains(&side));
                let (x0, y0, x1, y1) = diff_box(&rgba, &vec![0; rgba.len()]).unwrap();
                assert!(x <= x0 && x1 < x + side, "level {level}, breed {breed}");
                assert!(y <= y0 && y1 < y + side, "level {level}, breed {breed}");
            }
        }
        assert_eq!(
            portrait_box(&[0; SPRITE_SIDE * SPRITE_SIDE * 4]),
            (0, 0, SPRITE_SIDE)
        );
    }

    #[test]
    fn hat_icons_are_cropped_squares() {
        assert_eq!(square_around((10, 10, 13, 11), 64, 2), (8, 7, 8));
        assert_eq!(square_around((0, 0, 3, 3), 64, 3), (0, 0, 10));
        assert_eq!(square_around((60, 60, 63, 63), 64, 3), (54, 54, 10));
        assert_eq!(square_around((0, 0, 63, 63), 64, 3), (0, 0, 64));
        let a = vec![0u8; SPRITE_SIDE * SPRITE_SIDE * 4];
        let mut b = a.clone();
        b[(5 * SPRITE_SIDE + 7) * 4] = 1;
        b[(9 * SPRITE_SIDE + 2) * 4 + 3] = 1;
        assert_eq!(diff_box(&a, &a), None);
        assert_eq!(diff_box(&a, &b), Some((2, 5, 7, 9)));
    }
}
