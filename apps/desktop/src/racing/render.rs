//! Pixel art for the course. Bake terrain, markings, shadows and scenery once per
//! track and composite independently rotated car sprites in Slint.
use mumina_client_core::racing::{
    HALF_SPAN, HALF_WIDTH, bridge_lift, cell, elevation, grid, surface,
};
use mumina_protocol::racing::*;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

// Scale the tire-to-tire span to the same diameter as the simulation.
const SPRITE_PIXELS: usize = 68;
pub const SPRITE_SIZE: f32 = SPRITE_PIXELS as f32 * mumina_client_core::racing::CAR_RADIUS / 15.;
const SCALE: i32 = 5;
const PAD: f32 = 8.;
const SWATCH: [u32; 10] = [
    0x76a549, 0x535960, 0xb17950, 0xe7c27f, 0x938e82, 0xe3edf3, 0xa7a8a2, 0x674430, 0x252134,
    0x2995ae,
];

pub fn project(t: &Track, x: f32, y: f32) -> f32 {
    at_height(y, elevation(t, x, y))
}

pub fn at_height(y: f32, z: f32) -> f32 {
    y + PAD - z * 0.48
}

pub fn pick(t: &Track, x: f32, y: f32) -> Point {
    // Match the foremost visible face on steep slopes.
    let x = x.clamp(0., (WIDTH - 1) as f32);
    let mut row = 0;
    for j in 0..HEIGHT {
        if project(t, x, j as f32) <= y {
            row = j;
        }
    }
    Point {
        x: x as u8,
        y: row as u8,
    }
}

struct Canvas(SharedPixelBuffer<Rgba8Pixel>);
fn shade(rgb: u32, d: i32) -> u32 {
    let ch = |shift: u32| ((((rgb >> shift) & 255) as i32 + d).clamp(0, 255) as u32) << shift;
    ch(0) | ch(8) | ch(16)
}
impl Canvas {
    fn new(w: usize, h: usize) -> Self {
        Self(SharedPixelBuffer::new(w as u32, h as u32))
    }
    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, rgb: u32) {
        let stride = self.0.width() as usize;
        let x0 = x.clamp(0, stride as i32) as usize;
        let x1 = (x + w).clamp(0, stride as i32) as usize;
        let pixel = Rgba8Pixel::new((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
        let bottom = (y + h).min(self.0.height() as i32);
        let buf = self.0.make_mut_slice();
        for j in y.max(0)..bottom {
            let start = j as usize * stride;
            buf[start + x0..start + x1].fill(pixel);
        }
    }
    fn oval(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        for j in -h..=h {
            let r = (w as f32 * (1. - (j as f32 / h as f32).powi(2)).sqrt()) as i32;
            self.rect(x - r, y + j, 2 * r + 1, 1, color);
        }
    }

    fn object(&mut self, x: i32, y: i32, k: Prop, seed: i32) {
        use Prop::*;
        match k {
            Bridge => unreachable!("bridge rendered along the road"),
            Tree => {
                self.oval(x + 7, y, 16, 8, 0x496b36);
                self.rect(x - 2, y - 14, 5, 16, 0x614329);
                let tint = seed % 23;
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
                                [((seed + i * 3 + j * 7 + i * j) % 5) as usize],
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
}

pub fn circuit(t: &Track) -> Image {
    let mut canvas = Canvas::new(WIDTH * 5, (HEIGHT + 8) * 5);
    let stride = canvas.0.width() as usize;
    let buf = canvas.0.make_mut_slice();
    let mut seed = 33u32;
    for j in 0..HEIGHT {
        for i in 0..WIDTH {
            let (x, y) = (i as f32, j as f32);
            let ground = surface(t, x, y);
            let h = |a, b| i32::from(cell(t, a, b) >> 4);
            let slope = h(x - 3., y - 3.) - h(x + 3., y + 3.);
            let mut color = SWATCH[ground as usize];
            let curb = ground == Surface::Asphalt
                && [(1., 0.), (-1., 0.), (0., 1.), (0., -1.)]
                    .iter()
                    .any(|(a, b)| {
                        matches!(surface(t, x + a, y + b), Surface::Grass | Surface::Snow)
                    });
            if curb {
                color = if (i / 3 + j / 3).is_multiple_of(2) {
                    0xf3ebd5
                } else {
                    0xdc4430
                };
            }
            let tone = match ground {
                Surface::Grass => {
                    if (i + j / 2) % 12 < 6 {
                        4
                    } else {
                        -3
                    }
                }
                Surface::Water if (j * 7 + i / 4) % 11 == 3 => 26,
                Surface::Concrete if i.is_multiple_of(6) || j.is_multiple_of(6) => -10,
                Surface::Oil if (i + j).is_multiple_of(7) => 21,
                _ => 0,
            };
            let light = (slope * 8).clamp(-44, 42) + h(x, y) * 2 + tone;
            let top = if j == 0 {
                0
            } else {
                (project(t, x, y) * 5.) as usize
            };
            let bottom = if j + 1 == HEIGHT {
                (HEIGHT + 8) * 5
            } else {
                (project(t, x, y + 1.) * 5.) as usize
            };
            for row in top..bottom {
                let start = row * stride + i * 5;
                for pixel in &mut buf[start..start + 5] {
                    seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
                    let noise = (seed >> 27) as i32 - 16;
                    let rgb = shade(
                        color,
                        light
                            + if ground == Surface::Asphalt {
                                noise / 2
                            } else {
                                noise
                            },
                    );
                    *pixel = Rgba8Pixel::new((rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8, 255);
                }
            }
        }
    }
    let pos = |x: f32, y: f32| {
        (
            (x * SCALE as f32) as i32,
            (project(t, x, y) * SCALE as f32) as i32,
        )
    };
    for i in 0..MAX_DRIVERS {
        let (x, y, _) = grid(t, i);
        let (x, y) = pos(x, y);
        let (w, h) = if t.direction.is_multiple_of(2) {
            (10, 6)
        } else {
            (6, 10)
        };
        for d in [-1, 1] {
            canvas.rect(x - w, y + d * h, 2 * w, 1, 0xcac8b5);
            canvas.rect(x + d * w, y - h, 1, 2 * h, 0xcac8b5);
        }
    }
    let (a, b) = pos(t.start.x as f32, t.start.y as f32);
    for i in 0..3 {
        for j in -12..12 {
            let (x, y) = if t.direction.is_multiple_of(2) {
                (i - 1, j)
            } else {
                (j, i - 1)
            };
            canvas.rect(
                a + x * 4,
                b + y * 4,
                4,
                4,
                if (i + j) % 2 == 0 { 0xffffff } else { 0x151819 },
            );
        }
    }
    let mut objects = t.objects.clone();
    objects.sort_by_key(|o| o.at.y);
    for o in objects {
        let (x, y) = pos(o.at.x as f32, o.at.y as f32);
        if o.kind == Prop::Bridge {
            canvas.bridge(o, Some(t));
        } else if o.turns == 0 {
            canvas.object(x, y, o.kind, x + 7 * y);
        } else {
            canvas.stamp(x, y, &rotated(o.kind, o.turns, x + 7 * y));
        }
    }
    Image::from_rgba8(canvas.0)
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

pub fn car(paint: Paint) -> Image {
    Image::from_rgba8(body(paint).0)
}

// Slint's software renderer does not support arbitrary transform rotations.
// Bake the heading into a small sprite so fallback and GPU users see the same steering.
pub fn sprite(paint: Paint, degrees: i32) -> Image {
    let source = body(paint);
    let mut tile = Canvas::new(SPRITE_PIXELS, SPRITE_PIXELS);
    let pixels = tile.0.make_mut_slice();
    let (sin, cos) = (degrees as f32).to_radians().sin_cos();
    let center = (SPRITE_PIXELS - 1) as f32 / 2.;
    for y in 0..SPRITE_PIXELS {
        for x in 0..SPRITE_PIXELS {
            let (dx, dy) = (x as f32 - center, y as f32 - center);
            let u = (dx * cos + dy * sin + 28.).floor() as i32;
            let v = (dy * cos - dx * sin + 15.).floor() as i32;
            if (0..56).contains(&u) && (0..30).contains(&v) {
                let px = source.0.as_slice()[(v * 56 + u) as usize];
                if px.a > 0 {
                    pixels[y * SPRITE_PIXELS + x] = px;
                    if x + 3 < SPRITE_PIXELS && y + 4 < SPRITE_PIXELS {
                        pixels[(y + 4) * SPRITE_PIXELS + x + 3] = Rgba8Pixel::new(12, 18, 24, 128);
                    }
                }
            }
        }
    }
    Image::from_rgba8(tile.0)
}

impl Canvas {
    fn stamp(&mut self, x: i32, y: i32, tile: &Canvas) {
        let size = tile.0.width() as i32;
        let width = self.0.width() as i32;
        let height = self.0.height() as i32;
        let pixels = self.0.make_mut_slice();
        for (i, p) in tile.0.as_slice().iter().enumerate() {
            let u = x + i as i32 % size - size / 2;
            let v = y + i as i32 / size - size / 2;
            if p.a > 0 && (0..width).contains(&u) && (0..height).contains(&v) {
                pixels[(v * width + u) as usize] = *p;
            }
        }
    }

    fn bridge(&mut self, o: Object, track: Option<&Track>) {
        let vertical = o.turns % 2 == 1;
        let (span, width) = (HALF_SPAN as i32, HALF_WIDTH as i32);
        let (w, h) = if vertical {
            (width, span)
        } else {
            (span, width)
        };
        for j in -h..=h {
            for i in -w..=w {
                let (x, y) = (o.at.x as f32 + i as f32, o.at.y as f32 + j as f32);
                let lift = bridge_lift(o, x, y).unwrap_or_default();
                let (a, b) = if vertical { (j, i) } else { (i, j) };
                let (px, py) = if let Some(t) = track {
                    ((x * 5.) as i32, (project(t, x, y) * 5.) as i32)
                } else {
                    (
                        self.0.width() as i32 / 2 + i * 5,
                        self.0.height() as i32 / 2 + j * 5,
                    )
                };
                let top = py - (lift * 2.4) as i32;
                let edge = b.abs() == width;
                let ink = if edge {
                    0x283748
                } else if b.abs() == width - 1 {
                    0xece7cc
                } else {
                    0x737983
                };
                self.rect(px - 2, top - 2, 5, (py - top + 7).max(5), 0x34404b);
                self.rect(
                    px - 2,
                    top - 2,
                    5,
                    7,
                    shade(ink, if a.abs() >= 8 { -12 } else { 0 }),
                );
                if edge {
                    let light = if a % 4 == 0 { 0xffb74b } else { 0xb3cad4 };
                    self.rect(px - 1, top - 1, 3, 4, light);
                } else if b == 0 && a.rem_euclid(5) < 3 {
                    let (dx, dy) = if vertical { (1, 3) } else { (3, 1) };
                    self.rect(px - dx, top - dy, 2 * dx, 2 * dy, 0xffdc7a);
                }
            }
        }
    }
}

fn rotated(kind: Prop, turns: u8, seed: i32) -> Canvas {
    let mut tile = Canvas::new(89, 89);
    tile.object(44, 44, kind, seed);
    for _ in 0..turns {
        let mut next = Canvas::new(89, 89);
        let pixels = next.0.make_mut_slice();
        for (i, p) in tile.0.as_slice().iter().enumerate() {
            pixels[(i % 89) * 89 + 88 - i / 89] = *p;
        }
        tile = next;
    }
    tile
}

pub fn preview(kind: Prop, turns: u8) -> Image {
    let tile = if kind == Prop::Bridge {
        let mut tile = if turns.is_multiple_of(2) {
            Canvas::new(195, 89)
        } else {
            Canvas::new(89, 195)
        };
        tile.bridge(
            Object {
                at: Point { x: 50, y: 50 },
                kind,
                turns,
            },
            None,
        );
        tile
    } else {
        rotated(kind, turns, 11)
    };
    Image::from_rgba8(tile.0)
}
