//! Pixel art drawn at the native five pixels per metre: scenery, fans, cars and previews.
use mumina_client_core::racing::{CAR_RADIUS, angle, bridge_axes, bridge_lift};
use mumina_protocol::racing::*;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

/// Pixels per metre of the source art.
pub const NATIVE: i32 = 5;
/// The car body art is drawn at its own, finer scale: 15 px from tire to tire.
pub const BODY_PPM: f32 = 15. / (2. * CAR_RADIUS);
// Scale the tire-to-tire span to the same diameter as the simulation.
const SPRITE_PIXELS: usize = 68;
pub const SPRITE_SIZE: f32 = SPRITE_PIXELS as f32 / BODY_PPM;
pub const BODY_W: f32 = 56. / BODY_PPM;
pub const BODY_H: f32 = 30. / BODY_PPM;

pub fn shade(rgb: u32, d: i32) -> u32 {
    let ch = |shift: u32| ((((rgb >> shift) & 255) as i32 + d).clamp(0, 255) as u32) << shift;
    ch(0) | ch(8) | ch(16)
}

pub fn pixel(rgb: u32) -> Rgba8Pixel {
    Rgba8Pixel::new((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255)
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
    pub px: SharedPixelBuffer<Rgba8Pixel>,
    pub origin: (i32, i32),
}

impl Canvas {
    pub fn new(w: usize, h: usize) -> Self {
        Self::at(w, h, (0, 0))
    }
    pub fn at(w: usize, h: usize, origin: (i32, i32)) -> Self {
        Self {
            px: SharedPixelBuffer::new(w as u32, h as u32),
            origin,
        }
    }
    pub fn width(&self) -> i32 {
        self.px.width() as i32
    }
    pub fn height(&self) -> i32 {
        self.px.height() as i32
    }

    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        self.fill(x, y, w, h, pixel(rgb));
    }

    pub fn fill(&mut self, x: i32, y: i32, w: i32, h: i32, px: Rgba8Pixel) {
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        let stride = self.width();
        let x0 = x.clamp(0, stride) as usize;
        let x1 = (x + w).clamp(0, stride) as usize;
        let bottom = (y + h).min(self.height());
        let stride = stride as usize;
        let buf = self.px.make_mut_slice();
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

    pub fn object(&mut self, x: i32, y: i32, k: Prop, seed: i32) {
        use Prop::*;
        match k {
            Bridge => unreachable!("bridge rendered along the road"),
            Spectator => self.fan(x, y, seed as u32),
            Tree => {
                self.oval(x + 7, y, 16, 8, 0x496b36);
                self.rect(x - 2, y - 14, 5, 16, 0x614329);
                let tint = seed.rem_euclid(23);
                for (i, w) in [15, 12, 8].into_iter().enumerate() {
                    let b = y - 5 - i as i32 * 9;
                    self.oval(x, b - 3, w, 6, shade(0x144731, tint));
                    for j in 0..16 {
                        let r = (16 - j) * w / 16;
                        self.rect(x - r, b - j, r + 1, 1, shade(0x358046, tint));
                        self.rect(x + 1, b - j, r, 1, shade(0x1d6038, tint));
                    }
                }
            }
            House => {
                self.rect(x - 16, y - 14, 45, 36, 0x4c6037);
                self.rect(x - 20, y - 12, 40, 28, 0xffe6b9);
                for i in [-14, 6] {
                    self.rect(x + i, y + 4, 8, 7, 0x355473);
                    self.rect(x + i + 3, y + 4, 1, 7, 0xe6dbb9);
                }
                self.rect(x - 3, y + 5, 6, 11, 0x643e34);
                self.rect(x - 22, y - 24, 44, 13, 0xe57444);
                self.rect(x - 22, y - 11, 44, 13, 0xa53d2d);
                self.rect(x - 22, y - 12, 44, 2, 0xffaf68);
                self.rect(x + 10, y - 21, 6, 11, 0x854431);
                self.rect(x + 10, y - 21, 6, 3, 0xf7cb99);
            }
            Stand => {
                self.rect(x - 29, y - 13, 66, 34, 0x465141);
                self.rect(x - 33, y - 16, 66, 32, 0x303f51);
                for j in 0..4 {
                    let b = y - 8 + j * 6;
                    self.rect(x - 31, b, 62, 2, 0x869098);
                    for i in 0..12 {
                        let a = x - 29 + i * 5;
                        self.rect(
                            a,
                            b - 3,
                            3,
                            3,
                            [0xffd64b, 0xd6442b, 0x5086ca, 0xfaf0d7, 0x263346]
                                [(seed + i * 3 + j * 7 + i * j).rem_euclid(5) as usize],
                        );
                        self.rect(a, b - 5, 2, 2, 0xffcb98);
                    }
                }
                self.rect(x - 34, y - 23, 68, 12, 0xb5c4ce);
                for i in 0..8 {
                    self.rect(x - 32 + i * 8, y - 22, 5, 10, 0x58728a);
                }
                self.rect(x - 34, y - 12, 68, 2, 0xe9f1fb);
            }
            Barrier => {
                self.rect(x - 10, y - 6, 21, 15, 0x3c3934);
                self.rect(x - 10, y - 8, 20, 12, 0xfff0d7);
                self.rect(x - 10, y - 8, 10, 12, 0xdb402e);
                self.rect(x - 10, y - 8, 20, 2, 0xffceac);
            }
            Pit => {
                self.rect(x - 24, y - 23, 48, 46, 0x375d59);
                self.rect(x - 22, y - 21, 44, 42, 0x729e82);
                self.rect(x - 17, y - 11, 34, 22, 0xf6e9a1);
                self.rect(x - 15, y - 9, 30, 18, 0x42565a);
                for a in [-10, 10] {
                    for b in [-15, 15] {
                        self.oval(x + a + 3, y + b + 2, 5, 4, 0x20333e);
                        self.oval(x + a, y + b, 5, 4, 0xf24f2e);
                        self.oval(x + a, y + b - 2, 3, 3, 0xfff8df);
                        self.rect(x + a - 2, y + b - 2, 5, 2, 0x273b4d);
                    }
                }
            }
        }
    }

    /// A fan about 1.8 m tall seen from above and in front, in one of many outfits.
    fn fan(&mut self, x: i32, y: i32, look: u32) {
        const SHIRTS: [u32; 8] = [
            0xe23b2e, 0x2f7de1, 0xf2c230, 0x37a85a, 0xf07ac0, 0xf5f2e8, 0x8e5cd9, 0xff8a2b,
        ];
        const SKIN: [u32; 4] = [0xf6cfa4, 0xe0a675, 0xb47447, 0x7a4a2c];
        const HAIR: [u32; 4] = [0x2a1c14, 0x6b4223, 0xd9b45a, 0x8a8a8a];
        let shirt = SHIRTS[(look % 8) as usize];
        let skin = SKIN[(look / 3 % 4) as usize];
        let hair = HAIR[(look / 2 % 4) as usize];
        let pants = if look.is_multiple_of(3) {
            0x2b3550
        } else {
            0x4a4038
        };
        self.oval(x + 1, y + 1, 3, 1, 0x2c4a22);
        self.rect(x - 1, y - 3, 1, 4, pants);
        self.rect(x + 1, y - 3, 1, 4, pants);
        self.rect(x - 2, y - 7, 5, 4, shirt);
        self.rect(x - 2, y - 7, 5, 1, shade(shirt, 40));
        if look % 4 < 2 {
            // Cheering with both arms up.
            self.rect(x - 3, y - 10, 1, 4, skin);
            self.rect(x + 3, y - 10, 1, 4, skin);
        } else {
            self.rect(x - 3, y - 7, 1, 3, shade(shirt, -40));
            self.rect(x + 3, y - 7, 1, 3, shade(shirt, -40));
        }
        self.rect(x - 1, y - 10, 3, 3, skin);
        self.rect(x - 1, y - 10, 3, 1, hair);
    }

    /// What's left after a car runs through a fan: a flattened figure in a red smear.
    pub fn splat(&mut self, x: i32, y: i32, look: u32) {
        let spread = (look % 5) as i32;
        self.oval(x, y, 7, 3, 0x6e0d10);
        self.oval(x + 1, y - 1, 5, 2, 0xa3151a);
        self.oval(x - 2, y, 3, 1, 0xc4232a);
        for (dx, dy) in [(-8, -2), (8, 1), (-5, 3), (6, -3), (9 - spread, 3)] {
            self.rect(x + dx, y + dy, 2, 1, 0x8e1216);
        }
        let shirt = [0xe23b2e, 0x2f7de1, 0xf2c230, 0x37a85a, 0xf07ac0][(look % 5) as usize];
        self.rect(x - 3, y - 1, 5, 2, shade(shirt, -30));
        self.rect(x + 2, y - 1, 2, 2, 0xd9a47c);
    }

    // Inverse mapping keeps the same orientation in the editor ghost and on the circuit.
    pub fn stamp(&mut self, x: i32, y: i32, tile: &Canvas, turns: u8, scale: usize) {
        let size = tile.width();
        let (x, y) = (x - self.origin.0, y - self.origin.1);
        let width = self.width();
        let height = self.height();
        let pixels = self.px.make_mut_slice();
        let (s, c) = angle(turns).sin_cos();
        let ratio = NATIVE as f32 / scale as f32;
        let r = (size as f32 * 0.52 / ratio).ceil() as i32;
        let source = tile.px.as_slice();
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

    /// Draw a bridge deck. `place` maps a world point to its canvas pixel.
    pub fn bridge(&mut self, o: Object, scale: i32, place: impl Fn(f32, f32) -> (i32, i32)) {
        let half = 20 * scale;
        for j in -half..=half {
            for i in -half..=half {
                let x = o.at.x as f32 + i as f32 / scale as f32;
                let y = o.at.y as f32 + j as f32 / scale as f32;
                let Some(lift) = bridge_lift(o, x, y) else {
                    continue;
                };
                let (a, b) = bridge_axes(o, x, y);
                let (px, py) = place(x, y);
                let top = py - (lift * 0.48 * scale as f32).round() as i32;
                let ink = if b > 5.3 {
                    if a % 4. < 0.8 { 0xffb74b } else { 0x283748 }
                } else if b > 4.6 {
                    0xece7cc
                } else if b < 0.35 && a % 5. < 3. {
                    0xffdc7a
                } else if a > 8. {
                    0x656c76
                } else {
                    0x818993
                };
                self.rect(px, top, 1, py - top + 1, 0x34404b);
                self.rect(px, top, 1, 2, ink);
            }
        }
    }
}

/// The scenery tile for `kind`, drawn once and stamped wherever it stands.
pub fn tile(kind: Prop, seed: i32) -> Canvas {
    let mut tile = Canvas::new(89, 89);
    tile.object(44, 44, kind, seed);
    tile
}

fn body(paint: Paint) -> Canvas {
    let mut c = Canvas::new(56, 30);
    let ink = paint.rgb;
    let rear = if paint.model == Model::Korolla { 4 } else { 9 };
    for y in [0, 24] {
        for x in [9, 37] {
            c.rect(x, y, 11, 6, 0x151821);
        }
    }
    c.rect(rear, 3, 53 - rear, 24, 0x172532);
    c.rect(rear - 2, 6, 57 - rear, 18, 0x152436);
    c.rect(rear, 5, 52 - rear, 20, shade(ink, -42));
    c.rect(rear, 5, 52 - rear, 17, ink);
    c.rect(rear + 1, 5, 48 - rear, 2, shade(ink, 62));
    c.rect(15, 5, 24, 20, 0x1c3045);
    c.rect(16, 7, 21, 6, 0x48677f);
    c.rect(20, 6, 11, 18, ink);
    c.rect(21, 8, 9, 3, shade(ink, 60));
    c.rect(34, 7, 2, 14, 0x8db7ce);
    for y in [6, 19] {
        c.rect(49, y, 4, 5, 0xfff5ac);
        c.rect(rear - 1, y, 3, 5, 0xff4526);
    }
    if paint.model == Model::Nauris {
        c.rect(6, 2, 4, 26, 0x232531);
        c.rect(40, 13, 12, 4, 0xf0f0ef);
    }
    c
}

/// The unrotated body, pointing east. GPU renderers rotate it per frame.
pub fn car(paint: Paint) -> Image {
    Image::from_rgba8(body(paint).px)
}

/// The software renderer can't rotate images, so bake each heading into its own sprite.
pub fn sprite(paint: Paint, degrees: i32) -> Image {
    let source = body(paint);
    let mut tile = Canvas::new(SPRITE_PIXELS, SPRITE_PIXELS);
    let pixels = tile.px.make_mut_slice();
    let (sin, cos) = (degrees as f32).to_radians().sin_cos();
    let center = (SPRITE_PIXELS - 1) as f32 / 2.;
    for y in 0..SPRITE_PIXELS {
        for x in 0..SPRITE_PIXELS {
            let (dx, dy) = (x as f32 - center, y as f32 - center);
            let u = (dx * cos + dy * sin + 28.).floor() as i32;
            let v = (dy * cos - dx * sin + 15.).floor() as i32;
            if (0..56).contains(&u) && (0..30).contains(&v) {
                let px = source.px.as_slice()[(v * 56 + u) as usize];
                if px.a > 0 {
                    pixels[y * SPRITE_PIXELS + x] = px;
                    if x + 3 < SPRITE_PIXELS && y + 4 < SPRITE_PIXELS {
                        pixels[(y + 4) * SPRITE_PIXELS + x + 3] = Rgba8Pixel::new(12, 18, 24, 128);
                    }
                }
            }
        }
    }
    Image::from_rgba8(tile.px)
}

/// Editor ghost and palette icon for a prop at a given rotation.
pub fn preview(kind: Prop, turns: u8) -> Image {
    let tile = match kind {
        Prop::Bridge => {
            let mut tile = Canvas::new(201, 201);
            tile.bridge(
                Object {
                    at: Point { x: 50, y: 50 },
                    kind,
                    turns,
                },
                NATIVE,
                |x, y| {
                    (
                        ((x - 50.) * NATIVE as f32).round() as i32 + 100,
                        ((y - 50.) * NATIVE as f32).round() as i32 + 100,
                    )
                },
            );
            tile
        }
        Prop::Spectator => {
            // A small crowd reads better than a single pixel figure.
            let mut tile = Canvas::new(89, 89);
            for (i, (dx, dy)) in [(-6, -2), (0, 0), (6, -1), (-3, 5), (4, 6)]
                .into_iter()
                .enumerate()
            {
                tile.object(44 + dx, 46 + dy, kind, i as i32 * 5 + 1);
            }
            tile
        }
        _ => {
            let original = tile(kind, 11);
            let mut tile = Canvas::new(89, 89);
            tile.stamp(44, 44, &original, turns, NATIVE as usize);
            tile
        }
    };
    Image::from_rgba8(tile.px)
}
