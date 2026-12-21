//! Course raster. Terrain, markings and scenery are painted for any pixel rectangle,
//! so edits and fallen fans repaint only the area they touch. The whole course is the
//! same call with the full rectangle.
use super::art::{Canvas, NATIVE, grain, pixel, shade, tile};
use mumina_client_core::racing::{
    Area, HALF_SPAN, HALF_WIDTH, bridge_axes, cell, elevation, grid, surface,
};
use mumina_protocol::racing::*;

/// Rows of headroom above the circuit so raised scenery at the top edge stays visible.
pub const PAD: f32 = 8.;
/// Projected height per metre of elevation.
pub const LIFT: f32 = 0.48;
pub const SWATCH: [u32; 10] = [
    0x76a549, 0x535960, 0xb17950, 0xe7c27f, 0x938e82, 0xe3edf3, 0xa7a8a2, 0x674430, 0x252134,
    0x2995ae,
];

/// Course pixels per metre. Grand circuits are large enough at two.
pub fn scale(layout: Layout) -> usize {
    if layout == Layout::Grand {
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

pub fn project(t: &Track, x: f32, y: f32) -> f32 {
    at_height(y, elevation(t, x, y))
}

pub fn at_height(y: f32, z: f32) -> f32 {
    y + PAD - z * LIFT
}

/// The ground point under a board position, matching the foremost visible face on slopes.
pub fn pick(t: &Track, x: f32, y: f32) -> Point {
    let x = x.clamp(0., (t.layout.width() - 1) as f32);
    let mut row = 0;
    for j in 0..t.layout.height() {
        if project(t, x, j as f32) <= y {
            row = j;
        }
    }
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

/// Pixels a world-space edit can change, including art that rises above its base.
pub fn damage(layout: Layout, a: Area) -> Rect {
    let s = scale(layout) as f32;
    let full = Rect::full(layout);
    Rect {
        x0: ((a.x0 * s).floor() as i32).max(0),
        // Raised ground and tall scenery draw up to ~16 m above their base row.
        y0: (((a.y0 + PAD - 16.) * s).floor() as i32).max(0),
        x1: ((a.x1 * s).ceil() as i32).min(full.x1),
        y1: (((a.y1 + PAD + 1.) * s).ceil() as i32).min(full.y1),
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
                    let look = u32::from(o.turns) + i as u32;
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
    let size = scale * step;
    let height = (l.height() + PAD as usize) * scale;
    let (ox, oy) = canvas.origin;
    let stride = canvas.width() as usize;
    let buf = canvas.px.make_mut_slice();
    let i0 = (area.x0.max(0) as usize) / size;
    let i1 = ((area.x1 - 1).max(0) as usize / size).min(l.columns() - 1);
    // A row projects between 0.8 and 9 m below its own y. Paint back to front so
    // steep faces overlap exactly as they do in a full repaint.
    let j0 = ((area.y0 as f32 / s - PAD - 2.) / step as f32)
        .floor()
        .max(0.) as usize;
    let j1 = ((area.y1 as f32 / s / step as f32).ceil() as usize + 1).min(l.rows() - 1);
    for j in j0..=j1 {
        for i in i0..=i1 {
            let (x, y) = ((i * step) as f32, (j * step) as f32);
            let ground = surface(t, x, y);
            let h = |a, b| i32::from(cell(t, a, b) >> 4);
            let slope = h(x - 3., y - 3.) - h(x + 3., y + 3.);
            let mut color = SWATCH[ground as usize];
            let unit = step as f32;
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
            let projected = |b| ((b + PAD - (h(x, b) as f32) * LIFT) * s) as usize;
            let top = if j == 0 { 0 } else { projected(y) };
            let bottom = if j + 1 == l.rows() {
                height
            } else {
                projected(y + unit)
            };
            let rows = (top as i32).max(area.y0)..(bottom as i32).min(area.y1);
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
    use super::*;
    use mumina_client_core::racing::{Draft, harbor_loop};

    #[test]
    fn default_circuit_and_blank_editor_are_1500_by_800_pixels() {
        let mut draft = Draft::new(harbor_loop());
        assert_eq!(size(draft.track.layout), (1500, 800));
        draft.clear();
        assert_eq!(size(draft.track.layout), (1500, 800));
    }

    #[test]
    fn a_region_repaints_exactly_like_the_full_course() {
        let t = harbor_loop();
        let full = paint(&t, &[], Rect::full(t.layout));
        // A window across the hill, the grandstands and some fans.
        let area = Rect {
            x0: 310,
            y0: 40,
            x1: 905,
            y1: 690,
        };
        let part = paint(&t, &[], area);
        let w = full.width() as usize;
        let pw = part.width() as usize;
        for y in area.y0..area.y1 {
            for x in area.x0..area.x1 {
                let a = full.px.as_slice()[y as usize * w + x as usize];
                let b = part.px.as_slice()[(y - area.y0) as usize * pw + (x - area.x0) as usize];
                assert_eq!(a, b, "pixel {x},{y}");
            }
        }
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
        let around = damage(t.layout, Area::around(o.at.x as f32, o.at.y as f32, 3.));
        let red = |c: &Canvas| {
            c.px.as_slice()
                .iter()
                .filter(|p| p.r > 100 && p.g < 40 && p.b < 50)
                .count()
        };
        let standing = paint(&t, &[], around);
        let fallen = paint(&t, &[i as u16], around);
        assert!(red(&fallen) > red(&standing) + 20);
    }
}
