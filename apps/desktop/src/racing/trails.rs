//! Two rear tire tracks per car. One bounded transparent layer per race,
//! updated from successive authoritative snapshots, including remote cars.
use super::{View, render};
use mumina_client_core::racing::{deck, surface};
use mumina_protocol::racing::*;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const SCALE: usize = 4;
const STRIDE: usize = WIDTH * SCALE;
const ROWS: usize = (HEIGHT + 8) * SCALE;

#[derive(Default)]
pub(super) struct Trails(Option<SharedPixelBuffer<Rgba8Pixel>>);

fn ink(s: Surface, skidding: bool) -> Option<Rgba8Pixel> {
    use Surface::*;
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

fn tire(c: &Car, side: f32) -> (f32, f32) {
    let (s, co) = c.heading.sin_cos();
    (c.x - co - side * s, c.y - s + side * co)
}

impl Trails {
    pub fn update(&mut self, prev: Option<&View>, view: &View) -> Option<Image> {
        let t = &view.track;
        let Some(old) = prev
            .filter(|v| std::sync::Arc::ptr_eq(&v.track, t) && v.state.ticks <= view.state.ticks)
        else {
            return self.0.take().map(|_| Image::default());
        };
        let gap = view.state.ticks - old.state.ticks;
        if view.state.phase == Phase::Lobby {
            return self.0.take().map(|_| Image::default());
        }
        if gap == 0 || gap > 8 {
            return None;
        }
        let mut dirty = false;
        for c in &view.state.cars {
            if c.airborne || c.speed < 1. {
                continue;
            }
            let Some(p) = old.state.cars.iter().find(|p| p.id == c.id && !p.airborne) else {
                continue;
            };
            for side in [-0.88, 0.88] {
                let (a, b) = tire(p, side);
                let (x, y) = tire(c, side);
                let n = ((x - a).hypot(y - b) * SCALE as f32).ceil().min(48.) as usize;
                for i in 1..=n {
                    let u = i as f32 / n as f32;
                    let (x, y) = (a + (x - a) * u, b + (y - b) * u);
                    let lift = deck(t, x, y);
                    if !c.on_bridge && lift.is_some() {
                        continue;
                    }
                    let ground = if c.on_bridge {
                        Surface::Concrete
                    } else {
                        surface(t, x, y)
                    };
                    let Some(color) = ink(ground, c.skidding) else {
                        continue;
                    };
                    let y = render::project(t, x, y) - 0.48 * lift.unwrap_or_default();
                    let (x, y) = ((x * SCALE as f32) as usize, (y * SCALE as f32) as usize);
                    if x + 1 >= STRIDE || y + 1 >= ROWS {
                        continue;
                    }
                    let buf = self
                        .0
                        .get_or_insert_with(|| SharedPixelBuffer::new(STRIDE as u32, ROWS as u32))
                        .make_mut_slice();
                    for at in [y * STRIDE + x, (y + 1) * STRIDE + x] {
                        buf[at..at + 2].fill(color);
                    }
                    dirty = true;
                }
            }
        }
        if dirty {
            self.0.clone().map(Image::from_rgba8)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_client_core::racing::Driver;
    use std::sync::Arc;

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
            let mut d = Driver::practice(Paint {
                model: Model::Korolla,
                rgb: 0,
            });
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
            assert_eq!(trails.update(Some(&prev), &current).is_some(), expected);
            if expected {
                let buf = trails.0.as_ref().unwrap();
                let rows = buf
                    .as_slice()
                    .chunks(STRIDE)
                    .filter(|row| row.iter().any(|p| p.a != 0))
                    .count();
                assert_eq!(rows, 4);
            }
            trails.update(Some(&current), &prev);
            assert!(trails.0.is_none());
        }
    }
}
