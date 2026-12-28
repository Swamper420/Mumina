//! Course raster. Terrain, markings and scenery are painted for any pixel rectangle,
//! so edits and fallen fans repaint only the area they touch. The whole course is the
//! same call with the full rectangle. Everything here paints into plain pixel buffers;
//! showing them is up to the client.
pub mod art;
mod canvas;
pub mod dents;
mod relief;
#[doc(hidden)]
pub mod sample;
pub mod smoke;
pub mod tiles;
pub mod trails;
mod wings;

use crate::wire::*;
use crate::{HALF_SPAN, HALF_WIDTH, bridge_axes, cell, elevation, grid, hill, surface};
use art::tile;
pub use canvas::{Canvas, NATIVE, Pixel, grain, pixel, shade};
use relief::{HILL_RISE, Relief, hill_lift, hill_shade};

/// Rows of headroom above the circuit so raised scenery at the top edge stays visible.
pub const PAD: f32 = 8.;
/// Projected height per metre that something stands above the hills: terrain steps, bridge
/// decks and cars in the air. The hills themselves use the smaller `relief::hill_lift`.
pub const LIFT: f32 = 0.48;
pub const SWATCH: [u32; 10] = [
    0x76a549, 0x535960, 0xb17950, 0xe7c27f, 0x938e82, 0xe3edf3, 0xa7a8a2, 0x674430, 0x252134,
    0x2995ae,
];

/// Course pixels per metre. Large circuits have two-metre ground, so two are enough.
pub fn scale(layout: Layout) -> usize {
    if layout.is_large() {
        2
    } else {
        NATIVE as usize
    }
}

/// Course image size in pixels.
pub fn size(layout: Layout) -> (usize, usize) {
    let s = scale(layout);
    (layout.width() * s, (layout.height() + PAD as usize) * s)
}

/// Board row of the ground at (x, y).
pub fn project(t: &Track, x: f32, y: f32) -> f32 {
    at_height(t, x, y, elevation(t, x, y))
}

/// Board row of something `z` metres up at (x, y), such as a car's `z`.
pub fn at_height(t: &Track, x: f32, y: f32, z: f32) -> f32 {
    let hill = hill(t, x, y);
    y + PAD - hill * hill_lift(y) - (z - hill) * LIFT
}

/// The ground point under a board position, matching the foremost visible face on slopes.
pub fn pick(t: &Track, x: f32, y: f32) -> Point {
    let x = x.clamp(0., (t.layout.width() - 1) as f32);
    let last = t.layout.height() as i32 - 1;
    // Ground is never drawn below its flat place, nor higher than this above it.
    let near = ((y - PAD).floor() as i32).clamp(0, last);
    let far = ((y - PAD + 15. * LIFT + HILL_RISE).ceil() as i32).clamp(near, last);
    let row = (near..=far)
        .rev()
        .find(|j| project(t, x, *j as f32) <= y)
        .unwrap_or(near);
    Point {
        x: x as u16,
        y: row as u16,
    }
}

/// Pixel rectangle, half open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect {
    pub x0: i32,
    pub y0: i32,
    pub x1: i32,
    pub y1: i32,
}

impl Rect {
    pub fn full(layout: Layout) -> Self {
        let (w, h) = size(layout);
        Self {
            x0: 0,
            y0: 0,
            x1: w as i32,
            y1: h as i32,
        }
    }
    fn hits(&self, x0: i32, y0: i32, x1: i32, y1: i32) -> bool {
        x0 < self.x1 && x1 > self.x0 && y0 < self.y1 && y1 > self.y0
    }
    pub fn pixels(&self) -> usize {
        ((self.x1 - self.x0).max(0) * (self.y1 - self.y0).max(0)) as usize
    }
    pub fn is_empty(&self) -> bool {
        self.x0 >= self.x1 || self.y0 >= self.y1
    }
    pub fn union(self, o: Self) -> Self {
        Self {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
}

/// Pixels an edit between two world points, `from` the top left, can change, including art
/// that rises above its base.
pub fn damage(layout: Layout, from: (f32, f32), to: (f32, f32)) -> Rect {
    let s = scale(layout) as f32;
    let full = Rect::full(layout);
    Rect {
        x0: ((from.0 * s).floor() as i32).max(0),
        // Terrain steps and tall scenery draw up to ~16 m above their base row, and all of it
        // may stand on a hill, or have stood on one before the edit.
        y0: (((from.1 + PAD - 16. - HILL_RISE) * s).floor() as i32).max(0),
        x1: ((to.0 * s).ceil() as i32).min(full.x1),
        y1: (((to.1 + PAD + 1.) * s).ceil() as i32).min(full.y1),
    }
}

/// Paint `area` of the course. Standing fans are drawn unless listed in `downed`.
pub fn paint(t: &Track, downed: &[u16], area: Rect) -> Canvas {
    let l = t.layout;
    let scale = scale(l);
    let s = scale as f32;
    let mut canvas = Canvas::at(
        (area.x1 - area.x0) as usize,
        (area.y1 - area.y0) as usize,
        (area.x0, area.y0),
    );
    terrain(t, &mut canvas, area);
    let place = |x: f32, y: f32| ((x * s) as i32, (project(t, x, y) * s) as i32);
    // The checkered line tile is the widest marking, 101 source pixels across.
    let reach = (11. * s).ceil() as i32 + 2;
    let visible = |(x, y): (i32, i32), r: i32| area.hits(x - r, y - r, x + r + 1, y + r + 1);
    let mut slot = Canvas::new(23, 23);
    for d in [-1, 1] {
        slot.rect(1, 11 + d * 6, 20, 1, 0xcac8b5);
        slot.rect(11 + d * 10, 5, 1, 12, 0xcac8b5);
    }
    for i in 0..MAX_DRIVERS {
        let (x, y, _) = grid(t, i);
        let at = place(x, y);
        if visible(at, reach) {
            canvas.stamp(at.0, at.1, &slot, t.direction, scale);
        }
    }
    let mut line = Canvas::new(101, 101);
    for i in 0..3 {
        for j in -12..12 {
            line.rect(
                44 + i * 4,
                50 + j * 4,
                4,
                4,
                if (i + j) % 2 == 0 { 0xffffff } else { 0x151819 },
            );
        }
    }
    let at = place(t.start.x as f32, t.start.y as f32);
    if visible(at, reach) {
        canvas.stamp(at.0, at.1, &line, t.direction, scale);
    }
    let mut order: Vec<usize> = (0..t.objects.len()).collect();
    order.sort_by_key(|&i| (t.objects[i].at.y, i));
    for i in order {
        let o = t.objects[i];
        let (x, y) = (o.at.x as f32, o.at.y as f32);
        let at = place(x, y);
        match o.kind {
            Prop::Bridge => {
                if visible(at, (22. * s) as i32) {
                    // Positions are whole metres, so parallel decks may be a little apart.
                    let joined = |x, y| {
                        t.objects.iter().any(|q| {
                            let (a, b) = bridge_axes(*q, x, y);
                            q.kind == Prop::Bridge
                                && q.at != o.at
                                && q.turns % 12 == o.turns % 12
                                && a <= HALF_SPAN + 1.5
                                && b <= HALF_WIDTH + 1.5
                        })
                    };
                    canvas.bridge(o, scale as i32, place, joined);
                }
            }
            Prop::Spectator => {
                if visible(at, (3. * s) as i32 + 2) {
                    // By place, not by index: removing one object must not redress the rest.
                    let look = u32::from(o.turns) + u32::from(o.at.x) * 5 + u32::from(o.at.y) * 3;
                    if downed.contains(&(i as u16)) {
                        let mut art = Canvas::new(31, 31);
                        art.splat(15, 15, look);
                        canvas.stamp(at.0, at.1, &art, 0, scale);
                    } else {
                        let mut art = Canvas::new(31, 31);
                        art.object(15, 18, Prop::Spectator, look as i32);
                        canvas.stamp(at.0, at.1, &art, 0, scale);
                    }
                }
            }
            kind => {
                if visible(at, (9.5 * s) as i32 + 2) {
                    let art = tile(kind, (x + 7. * y) as i32);
                    canvas.stamp(at.0, at.1, &art, o.turns, scale);
                }
            }
        }
    }
    canvas
}

fn terrain(t: &Track, canvas: &mut Canvas, area: Rect) {
    let l = t.layout;
    let scale = scale(l);
    let s = scale as f32;
    let step = l.pitch();
    let unit = step as f32;
    let size = scale * step;
    let height = (l.height() + PAD as usize) * scale;
    let (ox, oy) = canvas.origin;
    let stride = canvas.width() as usize;
    let buf = &mut canvas.px;
    let i0 = (area.x0.max(0) as usize) / size;
    let i1 = ((area.x1 - 1).max(0) as usize / size).min(l.columns() - 1);
    // A row projects between 0.8 and 9 m below its own y, less whatever its hill lifts it.
    // Paint back to front so steep faces overlap exactly as they do in a full repaint.
    let j0 = ((area.y0 as f32 / s - PAD - 2.) / unit).floor().max(0.) as usize;
    let mut relief = Relief::new(t, i0, i1 + 2 - i0);
    let j1 = (((area.y1 as f32 / s + relief.rise()) / unit).ceil() as usize + 1).min(l.rows() - 1);
    // Hill heights at the cells' top and bottom corners.
    let mut upper = Vec::new();
    let mut lower = Vec::new();
    relief.row(j0 as f32 * unit, &mut lower);
    for j in j0..=j1 {
        let y = (j * step) as f32;
        std::mem::swap(&mut upper, &mut lower);
        relief.row(y + unit, &mut lower);
        let (lift, below) = (hill_lift(y), hill_lift(y + unit));
        for i in i0..=i1 {
            let x = (i * step) as f32;
            let ground = surface(t, x, y);
            let h = |a, b| i32::from(cell(t, a, b) >> 4);
            let z = upper[i - i0];
            let projected = |b: f32, z: f32| ((b + PAD - z - (h(x, b) as f32) * LIFT) * s) as usize;
            let top = if j == 0 { 0 } else { projected(y, z * lift) };
            let bottom = if j + 1 == l.rows() {
                height
            } else {
                projected(y + unit, lower[i - i0] * below)
            };
            let rows = (top as i32).max(area.y0)..(bottom as i32).min(area.y1);
            if rows.is_empty() {
                continue;
            }
            // Lit from the top left, like the hills and every shadow on the course.
            let slope = h(x + 3., y + 3.) - h(x - 3., y - 3.);
            let mut color = SWATCH[ground as usize];
            let curb = ground == Surface::Asphalt
                && [(unit, 0.), (-unit, 0.), (0., unit), (0., -unit)]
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
            if relief.rise() > 0. {
                let near = [z, upper[i + 1 - i0], lower[i - i0]];
                color = hill_shade(ground, near, unit, color);
            }
            let cols = ((i * size) as i32).max(area.x0)..(((i + 1) * size) as i32).min(area.x1);
            let fine = if ground == Surface::Asphalt { 2 } else { 1 };
            for row in rows {
                let start = (row - oy) as usize * stride;
                for col in cols.clone() {
                    let noise = grain(col as usize, row as usize) / fine;
                    buf[start + (col - ox) as usize] = pixel(shade(color, light + noise));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::sample::sample;
    use super::*;
    use crate::harbor_loop;

    #[test]
    fn a_standard_circuit_is_1500_by_800_pixels() {
        assert_eq!(size(harbor_loop().layout), (1500, 800));
        assert_eq!(size(Layout::Standard), (1500, 800));
    }

    #[test]
    fn a_region_repaints_exactly_like_the_full_course() {
        // A window across the hill, the grandstands and some fans.
        same_pixels(&harbor_loop(), (310, 40, 905, 690));
    }

    #[test]
    fn hills_repaint_exactly_like_the_full_course() {
        let steep = {
            let mut t = sample(Layout::Standard);
            // As steep as the grid allows, right up to the top edge.
            for (i, h) in t.hills.iter_mut().enumerate() {
                *h = if i / 2 % 2 == 0 { 255 } else { 0 };
            }
            t
        };
        for area in [(310, 0, 905, 90), (0, 400, 333, 800), (700, 201, 1500, 260)] {
            same_pixels(&steep, area);
            same_pixels(&sample(Layout::Grand), area);
        }
        same_pixels(&sample(Layout::Grand), (900, 700, 1900, 1100));
    }

    fn same_pixels(t: &Track, (x0, y0, x1, y1): (i32, i32, i32, i32)) {
        let full = paint(t, &[], Rect::full(t.layout));
        let area = Rect { x0, y0, x1, y1 };
        let part = paint(t, &[], area);
        let w = full.width() as usize;
        let pw = part.width() as usize;
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 {
                let a = full.px[y as usize * w + x as usize];
                let b = part.px[(y - area.y0) as usize * pw + (x - area.x0) as usize];
                assert_eq!(a, b, "pixel {x},{y}");
            }
        }
    }

    #[test]
    fn a_click_lands_on_the_ground_drawn_under_it() {
        for t in [
            sample(Layout::Standard),
            sample(Layout::Grand),
            harbor_loop(),
        ] {
            let (w, h) = (t.layout.width() as f32, t.layout.height() as f32);
            for k in 0..400 {
                let (x, y) = (k as f32 * 37.3 % w, k as f32 * 13.7 % (h + PAD));
                let p = pick(&t, x, y);
                let row = |j: usize| project(&t, x.min(w - 1.), j as f32);
                // The search over every row that `pick` narrows down.
                let all = (0..t.layout.height()).rfind(|j| row(*j) <= y).unwrap_or(0);
                assert_eq!(p.y as usize, all, "{x} {y}");
            }
        }
    }

    #[test]
    fn a_car_on_the_ground_stands_on_its_road_and_a_jump_rises() {
        let t = sample(Layout::Grand);
        let (x, y) = (1125., 300.);
        let z = elevation(&t, x, y);
        assert!(hill(&t, x, y) > 20.);
        assert_eq!(at_height(&t, x, y, z), project(&t, x, y));
        assert!((project(&t, x, y) - at_height(&t, x, y, z + 2.) - 2. * LIFT).abs() < 0.001);
    }

    #[test]
    fn fallen_fans_turn_into_red_splats() {
        let t = harbor_loop();
        let i = t
            .objects
            .iter()
            .position(|o| o.kind == Prop::Spectator)
            .unwrap();
        let o = t.objects[i];
        let (x, y) = (o.at.x as f32, o.at.y as f32);
        let around = damage(t.layout, (x - 3., y - 3.), (x + 3., y + 3.));
        let red = |c: &Canvas| {
            c.px.iter()
                .filter(|p| p.r > 100 && p.g < 40 && p.b < 50)
                .count()
        };
        let standing = paint(&t, &[], around);
        let fallen = paint(&t, &[i as u16], around);
        assert!(red(&fallen) > red(&standing) + 20);
    }
}
