//! The living road surface. Tires lay rubber where they run, and far more where they skid,
//! so the racing line gains grip on asphalt, loose roads pack down along the ruts and soft
//! ground churns up.
//!
//! One `u16` per terrain cell counts from fresh to worn in. Only the cells under the wheels
//! are touched, so a tick costs the same on every map.
use super::Motion;
use mumina_protocol::racing::*;

/// Share of the way to fully worn in that one wheel rolling across a cell covers. Two axles
/// and a handful of cars make a line in a few laps.
const ROLL: f32 = 0.022;
/// A wheel sliding this fast, in m/s, lays `SKID` times as much on top.
const SLIDE: f32 = 6.;
const SKID: f32 = 8.;
/// A car moving further than this in a tick was put there rather than driven.
const JUMP: f32 = 6.;
/// Wheels from the centre of the car, along and across.
const WHEELS: [(f32, f32); 4] = [(1.6, -1.1), (1.6, 1.1), (-1.6, -1.1), (-1.6, 1.1)];

/// Grip gained or lost on completely worn-in ground.
fn worn_in(s: Surface) -> f32 {
    use Surface::*;
    match s {
        Asphalt | Concrete => 0.08,
        Dirt | Gravel | Snow => 0.10,
        Grass | Mud => -0.15,
        Sand | Oil | Water => 0.,
    }
}

#[derive(Default)]
pub(super) struct Rubber {
    cells: Vec<u16>,
}

fn cell(l: Layout, x: f32, y: f32) -> usize {
    let at = |v: f32, n: usize| (v as usize / l.pitch()).min(n - 1);
    at(x, l.columns()) + at(y, l.rows()) * l.columns()
}

impl Rubber {
    /// Fresh ground for the next race. The memory is kept for it.
    pub fn clear(&mut self) {
        self.cells.clear();
    }

    /// Make room for `t`. Does nothing but compare lengths once a race is under way.
    pub fn prepare(&mut self, t: &Track) {
        let n = t.layout.cells();
        if self.cells.len() != n {
            self.cells = Vec::new();
            self.cells.resize(n, 0);
        }
    }

    /// Whether the car's tires are on ground that can wear in.
    fn grounded(c: &Car) -> bool {
        !c.airborne && !c.on_bridge && c.sinking == 0
    }

    /// Grip the ground under the car adds to a fresh surface, as a share.
    pub fn grip(&self, t: &Track, c: &Car) -> f32 {
        if !Self::grounded(c) || self.cells.is_empty() {
            return 0.;
        }
        let (s, co) = c.heading.sin_cos();
        WHEELS
            .iter()
            .map(|(a, b)| {
                let i = cell(t.layout, c.x + a * co - b * s, c.y + a * s + b * co);
                let worn = f32::from(self.cells[i]) / f32::from(u16::MAX);
                worn * worn_in(SURFACES[usize::from(t.terrain[i] & 15)])
            })
            .sum::<f32>()
            / 4.
    }

    /// Wear in the cells the wheels crossed since `old`.
    pub fn lay(&mut self, t: &Track, c: &Car, m: &Motion, old: (f32, f32)) {
        let (dx, dy) = (c.x - old.0, c.y - old.1);
        let far = dx.hypot(dy);
        if !Self::grounded(c) || self.cells.is_empty() || !(0.001..JUMP).contains(&far) {
            return;
        }
        let pitch = t.layout.pitch() as f32;
        let steps = (far / pitch).ceil();
        let slide = (m.scrub / SLIDE).min(1.);
        // Per metre driven, so the line looks the same at any speed and map scale.
        let share = (ROLL * (1. + SKID * slide) * far / (steps * pitch)).min(1.);
        let (s, co) = c.heading.sin_cos();
        for (a, b) in WHEELS {
            let (x, y) = (c.x + a * co - b * s, c.y + a * s + b * co);
            for k in 0..steps as usize {
                let f = k as f32 / steps;
                let w = &mut self.cells[cell(t.layout, x - dx * f, y - dy * f)];
                // Round up, or the last few percent would never fill in.
                *w += (f32::from(u16::MAX - *w) * share).ceil() as u16;
            }
        }
    }

    #[cfg(test)]
    pub fn worn(&self, t: &Track, x: f32, y: f32) -> f32 {
        f32::from(self.cells[cell(t.layout, x, y)]) / f32::from(u16::MAX)
    }

    #[cfg(test)]
    pub fn cells_for_test(&self) -> &[u16] {
        &self.cells
    }
}
