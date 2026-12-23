//! Tire marks that build up. Rolling tires leave a trace too faint to see on asphalt until
//! many passes add up to a dark racing line; skids are dark at once and darker each time,
//! and loose ground wears into ruts.
//!
//! Slint retains the last image it draws, so mutating a shared full-circuit buffer would
//! copy and upload the whole layer on every skid. Only tiles touched by a tire are
//! allocated, and a few changed ones are published per update: fresh skids and ruts first,
//! the slow build-up of rubber when it has waited a while.
use super::{View, render};
use crate::TrailTile;
use mumina_client_core::racing::{bridge_lift, surface};
use mumina_protocol::{SessionId, racing::*};
use slint::{Image, Model as SlintModel, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::rc::Rc;

const SIDE: usize = 64;
/// Tiles uploaded per update at most, 16 KiB each.
const UPLOADS: usize = 6;
/// Updates that faint marks wait for more before they are shown.
const PATIENCE: u32 = 12;

struct Tile {
    pixels: SharedPixelBuffer<Rgba8Pixel>,
    row: Option<usize>,
    /// Update it was first changed in since it was last published.
    since: Option<u32>,
    urgent: bool,
}

/// The pixels a tire last printed on, so slow cars and overlapping steps mark them only
/// once per pass.
struct Tread {
    id: SessionId,
    last: [[usize; 4]; 2],
}

const NOWHERE: [[usize; 4]; 2] = [[usize::MAX; 4]; 2];

#[derive(Default)]
pub(super) struct Trails {
    pub(super) model: Rc<VecModel<TrailTile>>,
    tiles: Vec<Option<Tile>>,
    /// Changed tiles, oldest change first.
    dirty: Vec<usize>,
    treads: Vec<Tread>,
    bridges: Vec<Object>,
    updates: u32,
}

/// What one pass of a tire does to the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Ink {
    /// Colour of a first trace and of ground that is worn out.
    fresh: (u8, u8, u8),
    worn: (u8, u8, u8),
    /// Share of the remaining strength one pass adds.
    step: f32,
    /// Strongest opacity repeated passes reach.
    limit: u8,
    urgent: bool,
}

impl Ink {
    /// The same mark where the tire covers only part of a pixel.
    fn part(self, cover: f32) -> Self {
        Self {
            step: self.step * cover,
            ..self
        }
    }

    fn lay(self, px: Rgba8Pixel) -> Rgba8Pixel {
        let room = self.limit.saturating_sub(px.a);
        let a = px.a + ((f32::from(room) * self.step).ceil() as u8).min(room);
        let age = f32::from(a) / f32::from(self.limit);
        // Marks of another colour, such as a red stain, are worn away pass by pass.
        let share = if px.a == 0 { 1. } else { self.step.max(0.12) };
        let mix = |old: u8, fresh: u8, worn: u8| {
            let ink = f32::from(fresh) + (f32::from(worn) - f32::from(fresh)) * age.min(1.);
            (f32::from(old) + (ink - f32::from(old)) * share).round() as u8
        };
        Rgba8Pixel::new(
            mix(px.r, self.fresh.0, self.worn.0),
            mix(px.g, self.fresh.1, self.worn.1),
            mix(px.b, self.fresh.2, self.worn.2),
            a,
        )
    }
}

/// The mark on a surface. Fresh stains from a fallen fan print red on any ground.
fn ink(s: Surface, skidding: bool, stained: u16) -> Option<Ink> {
    use Surface::*;
    if stained > 0 && s != Water {
        let fade = f32::from(stained) / f32::from(STAIN_TICKS);
        let red = ((120. + 60. * fade) as u8, 8, 12);
        return Some(Ink {
            fresh: red,
            worn: red,
            step: 0.9,
            limit: (75. + 160. * fade) as u8,
            urgent: true,
        });
    }
    let (fresh, worn, step, limit) = match s {
        Asphalt | Concrete | Oil => {
            let rubber = (12, 13, 16);
            let (step, limit) = if skidding { (0.5, 205) } else { (0.11, 84) };
            return Some(Ink {
                fresh: rubber,
                worn: rubber,
                step,
                limit,
                urgent: skidding,
            });
        }
        Grass => ((50, 73, 28), (70, 52, 30), 0.3, 190),
        Mud => ((52, 28, 16), (30, 15, 8), 0.35, 215),
        Snow => ((128, 156, 173), (88, 108, 124), 0.3, 190),
        Gravel | Dirt | Sand => ((96, 67, 42), (66, 43, 26), 0.28, 170),
        Water => return None,
    };
    Some(Ink {
        fresh,
        worn,
        step: if skidding { step * 1.7 } else { step },
        limit,
        urgent: true,
    })
}

/// The rear tires in the car art, in metres from the middle of the car.
const AXLE: f32 = 13.5 / super::art::BODY_PPM;
const TRACK: f32 = 12. / super::art::BODY_PPM;

fn tire(c: &Car, side: f32) -> (f32, f32) {
    let (s, co) = c.heading.sin_cos();
    (c.x - AXLE * co - side * s, c.y - AXLE * s + side * co)
}

impl Trails {
    fn dot(&mut self, columns: usize, x: usize, y: usize, ink: Ink) {
        let id = (y / SIDE) * columns + x / SIDE;
        let tile = self.tiles[id].get_or_insert_with(|| Tile {
            pixels: SharedPixelBuffer::new(SIDE as u32, SIDE as u32),
            row: None,
            since: None,
            urgent: false,
        });
        let index = (y % SIDE) * SIDE + x % SIDE;
        let old = tile.pixels.as_slice()[index];
        let new = ink.lay(old);
        if new == old {
            return;
        }
        tile.pixels.make_mut_slice()[index] = new;
        tile.urgent |= ink.urgent;
        if tile.since.is_none() {
            tile.since = Some(self.updates);
            self.dirty.push(id);
        }
    }

    fn publish(&mut self, columns: usize, scale: usize) {
        let span = SIDE as f32 / scale as f32;
        let mut left = UPLOADS;
        let (tiles, model, now) = (&mut self.tiles, &self.model, self.updates);
        self.dirty.retain(|&id| {
            let tile = tiles[id].as_mut().expect("marked tile");
            let waited = now - tile.since.unwrap_or(now);
            if left == 0 || !(tile.urgent || waited >= PATIENCE) {
                return true;
            }
            left -= 1;
            tile.since = None;
            tile.urgent = false;
            let data = TrailTile {
                x: (id % columns) as f32 * span,
                y: (id / columns) as f32 * span,
                span,
                pixels: Image::from_rgba8(tile.pixels.clone()),
            };
            if let Some(row) = tile.row {
                model.set_row_data(row, data);
            } else {
                tile.row = Some(model.row_count());
                model.push(data);
            }
            false
        });
    }

    fn clear(&mut self) {
        if self.tiles.is_empty() {
            return;
        }
        self.tiles.clear();
        self.dirty.clear();
        self.treads.clear();
        self.bridges.clear();
        self.model.clear();
    }

    pub(super) fn update(&mut self, prev: Option<&View>, view: &View) {
        let t = &view.track;
        let Some(old) = prev.filter(|v| {
            view.state.phase != Phase::Lobby
                && std::sync::Arc::ptr_eq(&v.track, t)
                && v.state.ticks <= view.state.ticks
        }) else {
            self.clear();
            return;
        };
        let gap = view.state.ticks - old.state.ticks;
        if gap == 0 || gap > 8 {
            return;
        }
        self.updates = self.updates.wrapping_add(1);
        let scale = if t.layout.is_large() { 1 } else { 4 };
        let stride = t.layout.width() * scale;
        let rows = render::size(t.layout).1 / render::scale(t.layout) * scale;
        let columns = stride.div_ceil(SIDE);
        if self.tiles.is_empty() {
            self.tiles
                .resize_with(columns * rows.div_ceil(SIDE), || None);
            self.bridges
                .extend(t.objects.iter().copied().filter(|o| o.kind == Prop::Bridge));
        }
        for c in &view.state.cars {
            let was = old.state.cars.iter().find(|p| p.id == c.id);
            let i = match self.treads.iter().position(|p| p.id == c.id) {
                Some(i) => i,
                None => {
                    self.treads.push(Tread {
                        id: c.id,
                        last: NOWHERE,
                    });
                    self.treads.len() - 1
                }
            };
            let grounded = |c: &Car| c.sinking == 0 && !c.airborne;
            let Some(p) = was.filter(|p| grounded(p) && grounded(c) && c.speed >= 1.) else {
                self.treads[i].last = NOWHERE;
                continue;
            };
            for (wheel, side) in [-TRACK, TRACK].into_iter().enumerate() {
                let mut last = self.treads[i].last[wheel];
                let (a, b) = tire(p, side);
                let (x, y) = tire(c, side);
                let n = ((x - a).hypot(y - b) * scale as f32).ceil().min(48.) as usize;
                for i in 1..=n {
                    let u = i as f32 / n as f32;
                    let (x, y) = (a + (x - a) * u, b + (y - b) * u);
                    let lift = self
                        .bridges
                        .iter()
                        .filter_map(|o| bridge_lift(*o, x, y))
                        .reduce(f32::max);
                    if !c.on_bridge && lift.is_some() {
                        continue;
                    }
                    let ground = if c.on_bridge {
                        Surface::Concrete
                    } else {
                        surface(t, x, y)
                    };
                    let Some(ink) = ink(ground, c.skidding, c.stained) else {
                        continue;
                    };
                    let y = render::project(t, x, y) - render::LIFT * lift.unwrap_or_default();
                    let (x, y) = (x * scale as f32, y * scale as f32);
                    let (px, py) = (x as usize, y as usize);
                    if px + 1 >= stride || py + 1 >= rows {
                        continue;
                    }
                    let at = |dx: usize, dy: usize| (py + dy) * stride + px + dx;
                    let whole = [1.; 4];
                    let (print, cover) = if scale > 1 {
                        // Half a metre of tread.
                        ([at(0, 0), at(1, 0), at(0, 1), at(1, 1)], whole)
                    } else {
                        // A pixel is wider than the tire here. Share the mark across the
                        // direction of travel, so a slanting line has no steps.
                        let (sin, cos) = c.heading.sin_cos();
                        let (far, off) = if cos.abs() > sin.abs() {
                            (at(0, 1), y.fract())
                        } else {
                            (at(1, 0), x.fract())
                        };
                        ([at(0, 0), far, far, far], [1. - off, off, 0., 0.])
                    };
                    for (k, px) in print.into_iter().enumerate() {
                        if cover[k] > 0.1 && !last.contains(&px) && !print[..k].contains(&px) {
                            self.dot(columns, px % stride, px / stride, ink.part(cover[k]));
                        }
                    }
                    last = print;
                }
                self.treads[i].last[wheel] = last;
            }
        }
        self.publish(columns, scale);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_client_core::racing::Driver;
    use std::sync::Arc;
    #[test]
    fn sustained_skids_only_publish_changed_tiles() {
        let mut d = Driver::practice(Paint::basic(Model::Korolla, 0));
        let mut v = d.poll().unwrap().unwrap();
        v.track = Arc::new(mumina_client_core::racing::coast_run());
        v.state.phase = Phase::Racing;
        let c = &mut v.state.cars[0];
        c.x = 660.25;
        c.y = 674.;
        c.skidding = true;
        c.speed = 45.;
        let mut trails = Trails::default();
        let now = std::time::Instant::now();
        let mut total = 0;
        let mut images = Vec::new();
        for _ in 0..240 {
            let prev = v.clone();
            v.state.ticks += 1;
            v.state.cars[0].x += 0.75;
            trails.update(Some(&prev), &v);
            for (i, tile) in trails.model.iter().enumerate() {
                let img = tile.pixels;
                if images.get(i) != Some(&img) {
                    total += img.size().width as usize * img.size().height as usize * 4;
                    if i == images.len() {
                        images.push(img);
                    } else {
                        images[i] = img;
                    }
                }
            }
        }
        eprintln!(
            "240 skidding updates {:?}, {} bytes submitted",
            now.elapsed(),
            total
        );
        // Both wheels always land in the same tile row, crossing three tile boundaries.
        assert_eq!(images.len(), 4);
        assert_eq!(total, 180 * SIDE * SIDE * 4);
    }

    #[test]
    fn loose_tracks_rubber_and_gaps_in_flight() {
        for (ground, skid, air, expected) in [
            (Surface::Grass, false, false, true),
            (Surface::Mud, false, false, true),
            (Surface::Grass, false, true, false),
            (Surface::Water, true, false, false),
            (Surface::Asphalt, false, false, true),
            (Surface::Concrete, true, false, true),
        ] {
            let mut d = Driver::practice(Paint::basic(Model::Korolla, 0));
            let mut prev = d.poll().unwrap().unwrap();
            Arc::make_mut(&mut prev.track).terrain.fill(ground as u8);
            let mut current = prev.clone();
            current.state.phase = Phase::Racing;
            current.state.ticks = 2;
            let c = &mut current.state.cars[0];
            c.x += 1.;
            c.speed = 30.;
            c.skidding = skid;
            c.airborne = air;
            let mut trails = Trails::default();
            trails.update(Some(&prev), &current);
            assert_eq!(
                trails.dirty.is_empty(),
                trails.model.row_count() > 0 || !expected
            );
            assert_eq!(trails.tiles.iter().any(Option::is_some), expected);
            if expected {
                let marks = trails
                    .tiles
                    .iter()
                    .flatten()
                    .flat_map(|tile| tile.pixels.as_slice())
                    .filter(|px| px.a > 0)
                    .count();
                // Each tire sweeps four samples, with a two-pixel footprint.
                assert_eq!(marks, 2 * 5 * 2);
            }
            trails.update(Some(&current), &prev);
            assert!(trails.tiles.is_empty());
            assert_eq!(trails.model.row_count(), 0);
        }
    }

    #[test]
    fn stained_tires_print_red_even_on_asphalt_and_fade() {
        let clean = Rgba8Pixel::default();
        let fresh = ink(Surface::Asphalt, false, STAIN_TICKS)
            .unwrap()
            .lay(clean);
        let old = ink(Surface::Grass, false, 10).unwrap().lay(clean);
        assert!(fresh.r > 150 && fresh.g < 20 && fresh.a > old.a);
        assert!(ink(Surface::Water, false, STAIN_TICKS).is_none());
        // Red still shows on a worn racing line, and later cars wear it off again.
        let mut px = clean;
        for _ in 0..30 {
            px = ink(Surface::Asphalt, true, 0).unwrap().lay(px);
        }
        px = ink(Surface::Asphalt, false, STAIN_TICKS).unwrap().lay(px);
        assert!(px.r > 150, "{px:?}");
        for _ in 0..30 {
            px = ink(Surface::Asphalt, false, 0).unwrap().lay(px);
        }
        assert!(px.r < 30, "{px:?}");
    }

    #[test]
    fn repeated_passes_build_up_to_a_limit() {
        let after = |s, skid, passes| {
            let ink = ink(s, skid, 0).unwrap();
            (0..passes).fold(Rgba8Pixel::default(), |px, _| ink.lay(px))
        };
        for s in [
            Surface::Asphalt,
            Surface::Grass,
            Surface::Mud,
            Surface::Snow,
        ] {
            for skid in [false, true] {
                let a = [1, 4, 12, 60, 61].map(|n| after(s, skid, n).a);
                assert!(a[0] > 0 && a[0] < a[1] && a[1] < a[2], "{s:?} {a:?}");
                assert_eq!(a[3], a[4], "{s:?} must stop changing");
                assert!(a[3] < 230, "the ground still shows through");
            }
        }
        // One rolling pass on asphalt is next to invisible, a dozen make a racing line, and
        // neither comes close to a skid.
        assert!(after(Surface::Asphalt, false, 1).a < 12);
        assert!(after(Surface::Asphalt, false, 12).a > 50);
        assert!(after(Surface::Asphalt, true, 1).a > after(Surface::Asphalt, false, 60).a);
        // Grass wears from flattened green to bare earth.
        let (new, worn) = (
            after(Surface::Grass, false, 1),
            after(Surface::Grass, false, 40),
        );
        assert!(new.g > new.r && worn.r > worn.g);
    }

    /// Drive `passes` straight lines of 200 updates over `layout`, half a metre each.
    fn drive(layout: Layout, passes: usize, step: f32) -> (Trails, usize) {
        let mut d = Driver::practice(Paint::basic(Model::Korolla, 0));
        let mut v = d.poll().unwrap().unwrap();
        let mut t = (*v.track).clone();
        t.layout = layout;
        t.terrain = vec![Surface::Asphalt as u8; layout.cells()];
        t.objects.clear();
        v.track = Arc::new(t);
        v.state.phase = Phase::Racing;
        let mut trails = Trails::default();
        let mut uploads = 0;
        for _ in 0..passes {
            let c = &mut v.state.cars[0];
            (c.x, c.y, c.speed) = (layout.width() as f32 - 180., 90., 30.);
            for i in 0..200 {
                let prev = v.clone();
                v.state.ticks += 1;
                // The first step of a pass is a jump back to its start.
                if i > 0 {
                    v.state.cars[0].x += step;
                } else {
                    trails.treads.clear();
                    continue;
                }
                let images = |t: &Trails| t.model.iter().map(|t| t.pixels).collect::<Vec<_>>();
                let before = images(&trails);
                trails.update(Some(&prev), &v);
                let after = images(&trails);
                uploads += after
                    .iter()
                    .enumerate()
                    .filter(|(i, img)| before.get(*i) != Some(img))
                    .count();
            }
        }
        (trails, uploads)
    }

    fn darkest(t: &Trails) -> u8 {
        let px = t.tiles.iter().flatten().flat_map(|t| t.pixels.as_slice());
        px.map(|p| p.a).max().unwrap()
    }

    #[test]
    fn a_racing_line_appears_on_every_layout_without_flooding_the_renderer() {
        for layout in [Layout::Standard, Layout::Grand, Layout::Huge] {
            let (once, _) = drive(layout, 1, 0.5);
            let (often, uploads) = drive(layout, 8, 0.5);
            assert!(darkest(&once) < 12, "{layout:?} {}", darkest(&once));
            assert!(darkest(&often) > 40, "{layout:?} {}", darkest(&often));
            // Faint marks are gathered up: far fewer uploads than updates.
            assert!(uploads < 1600 / 3, "{layout:?} {uploads}");
            let used = often.tiles.iter().flatten().count();
            assert!(used <= 16, "{layout:?} {used} tiles");
        }
    }

    #[test]
    fn a_crawling_car_marks_the_ground_once_per_pass() {
        // 5 cm per update stays on the same pixels for many updates.
        let (slow, _) = drive(Layout::Standard, 1, 0.05);
        assert!(darkest(&slow) < 12, "{}", darkest(&slow));
    }

    #[test]
    fn a_full_grid_stays_within_the_upload_budget() {
        let mut d = Driver::practice(Paint::basic(Model::Korolla, 0));
        let mut v = d.poll().unwrap().unwrap();
        v.track = Arc::new(mumina_client_core::racing::coast_run());
        v.state.phase = Phase::Racing;
        let car = v.state.cars[0].clone();
        v.state.cars = (0..16)
            .map(|i| Car {
                id: i + 1,
                x: 80. + 80. * i as f32,
                y: 100. + 40. * (i % 4) as f32,
                speed: 60.,
                skidding: true,
                ..car.clone()
            })
            .collect();
        let mut trails = Trails::default();
        for _ in 0..60 {
            let prev = v.clone();
            v.state.ticks += 1;
            for c in &mut v.state.cars {
                c.x += 1.;
            }
            let rows = |t: &Trails| t.model.iter().map(|t| t.pixels).collect::<Vec<_>>();
            let before = rows(&trails);
            trails.update(Some(&prev), &v);
            let changed = rows(&trails)
                .iter()
                .enumerate()
                .filter(|(i, img)| before.get(*i) != Some(img))
                .count();
            assert!(changed <= UPLOADS);
        }
        assert!(trails.dirty.len() <= 32, "nothing is left behind for long");
    }
}
