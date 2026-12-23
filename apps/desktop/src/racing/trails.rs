//! Persistent tire marks. Slint retains the last image it draws, so mutating a
//! shared full-circuit buffer would copy and upload the whole layer on every skid.
//! Only allocate tiles touched by a tire, and publish each changed tile once per tick.
use super::{View, render};
use crate::TrailTile;
use mumina_client_core::racing::{bridge_lift, surface};
use mumina_protocol::racing::*;
use slint::{Image, Model as SlintModel, Rgba8Pixel, SharedPixelBuffer, VecModel};
use std::rc::Rc;

const SIDE: usize = 64;

struct Tile {
    pixels: SharedPixelBuffer<Rgba8Pixel>,
    row: Option<usize>,
    dirty: bool,
}

#[derive(Default)]
pub(super) struct Trails {
    pub(super) model: Rc<VecModel<TrailTile>>,
    tiles: Vec<Option<Tile>>,
    dirty: Vec<usize>,
    bridges: Vec<Object>,
}

/// Tire mark colour for a surface. Fresh stains from a fallen fan print red on any ground.
fn ink(s: Surface, skidding: bool, stained: u16) -> Option<Rgba8Pixel> {
    use Surface::*;
    if stained > 0 && s != Water {
        let fade = f32::from(stained) / f32::from(STAIN_TICKS);
        return Some(Rgba8Pixel::new(
            (120. + 60. * fade) as u8,
            8,
            12,
            (70. + 150. * fade) as u8,
        ));
    }
    let (r, g, b, a) = match s {
        Grass => (50, 73, 28, 150),
        Mud => (43, 22, 12, 190),
        Snow => (110, 139, 157, 150),
        Gravel | Dirt | Sand => (88, 60, 37, 120),
        Asphalt | Concrete | Oil if skidding => (12, 13, 16, 175),
        _ => return None,
    };
    Some(Rgba8Pixel::new(r, g, b, a))
}

/// The rear tires in the car art, in metres from the middle of the car.
const AXLE: f32 = 13.5 / super::art::BODY_PPM;
const TRACK: f32 = 12. / super::art::BODY_PPM;

fn tire(c: &Car, side: f32) -> (f32, f32) {
    let (s, co) = c.heading.sin_cos();
    (c.x - AXLE * co - side * s, c.y - AXLE * s + side * co)
}

impl Trails {
    fn dot(&mut self, columns: usize, x: usize, y: usize, color: Rgba8Pixel) {
        let id = (y / SIDE) * columns + x / SIDE;
        let tile = self.tiles[id].get_or_insert_with(|| Tile {
            pixels: SharedPixelBuffer::new(SIDE as u32, SIDE as u32),
            row: None,
            dirty: false,
        });
        let index = (y % SIDE) * SIDE + x % SIDE;
        if tile.pixels.as_slice()[index] == color {
            return;
        }
        tile.pixels.make_mut_slice()[index] = color;
        if !tile.dirty {
            tile.dirty = true;
            self.dirty.push(id);
        }
    }

    fn publish(&mut self, columns: usize, scale: usize) {
        let span = SIDE as f32 / scale as f32;
        for id in self.dirty.drain(..) {
            let tile = self.tiles[id].as_mut().expect("marked tile");
            tile.dirty = false;
            let data = TrailTile {
                x: (id % columns) as f32 * span,
                y: (id / columns) as f32 * span,
                span,
                pixels: Image::from_rgba8(tile.pixels.clone()),
            };
            if let Some(row) = tile.row {
                self.model.set_row_data(row, data);
            } else {
                tile.row = Some(self.model.row_count());
                self.model.push(data);
            }
        }
    }

    pub(super) fn update(&mut self, prev: Option<&View>, view: &View) {
        let t = &view.track;
        let Some(old) = prev.filter(|v| {
            view.state.phase != Phase::Lobby
                && std::sync::Arc::ptr_eq(&v.track, t)
                && v.state.ticks <= view.state.ticks
        }) else {
            if !self.tiles.is_empty() {
                self.tiles.clear();
                self.model.clear();
                self.bridges.clear();
            }
            return;
        };
        let gap = view.state.ticks - old.state.ticks;
        if gap == 0 || gap > 8 {
            return;
        }
        let scale = if t.layout.is_large() { 1 } else { 4 };
        let stride = t.layout.width() * scale;
        let rows = (t.layout.height() + render::PAD as usize) * scale;
        let columns = stride.div_ceil(SIDE);
        if self.tiles.is_empty() {
            self.tiles
                .resize_with(columns * rows.div_ceil(SIDE), || None);
            self.bridges
                .extend(t.objects.iter().copied().filter(|o| o.kind == Prop::Bridge));
        }
        for c in &view.state.cars {
            if c.sinking > 0 || c.airborne || c.speed < 1. {
                continue;
            }
            let Some(p) = old
                .state
                .cars
                .iter()
                .find(|p| p.id == c.id && p.sinking == 0 && !p.airborne)
            else {
                continue;
            };
            for side in [-TRACK, TRACK] {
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
                    let Some(color) = ink(ground, c.skidding, c.stained) else {
                        continue;
                    };
                    let y = render::project(t, x, y) - render::LIFT * lift.unwrap_or_default();
                    let (x, y) = ((x * scale as f32) as usize, (y * scale as f32) as usize);
                    if x + 1 >= stride || y + 1 >= rows {
                        continue;
                    }
                    self.dot(columns, x, y, color);
                    if scale > 1 {
                        self.dot(columns, x + 1, y, color);
                        self.dot(columns, x, y + 1, color);
                        self.dot(columns, x + 1, y + 1, color);
                    }
                }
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
            (Surface::Asphalt, false, false, false),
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
            assert_eq!(trails.model.row_count() > 0, expected);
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
        assert!(ink(Surface::Asphalt, false, 0).is_none());
        let fresh = ink(Surface::Asphalt, false, STAIN_TICKS).unwrap();
        let old = ink(Surface::Grass, false, 10).unwrap();
        assert!(fresh.r > 150 && fresh.g < 20 && fresh.a > old.a);
        assert!(ink(Surface::Water, false, STAIN_TICKS).is_none());
    }
}
