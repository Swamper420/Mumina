//! Landscaping kit for the surveyed circuits.
//!
//! Everything is placed relative to the road: `s` is metres driven from the start line
//! and `side` is metres right (+) or left (-) of the centreline, as the driver sees it.
//! Ranges may wrap past the start line (`4200.0..60.0`). Ground goes down in call order
//! and the road goes over it in `finish`. Props that would touch the road, a pit bay or
//! another prop are skipped, so a row can run past an obstacle without leaving gaps to fix.
use super::p;
use super::survey::Survey;
use crate::geometry::bridge_axes;
use crate::track::{distance, hill, hill_weights, radius, surface};
use mumina_protocol::racing::*;
use std::f32::consts::TAU;
use std::ops::Range;

/// Metres between samples of the driving line.
const STEP: f32 = 2.;
/// Ground this close to the road edge stays clear of solid props.
const VERGE: f32 = 2.2;

#[derive(Clone, Copy)]
pub(crate) struct Spot {
    pub x: f32,
    pub y: f32,
    /// Unit vector in the driving direction.
    pub dx: f32,
    pub dy: f32,
}

pub(crate) struct Kit {
    pub track: Track,
    line: Vec<Spot>,
    half: Vec<f32>,
    /// Road samples by 48 m cell, for quick clearance checks.
    near: Vec<Vec<u32>>,
}

const CELL: f32 = 48.;

fn cell_index(x: f32, y: f32) -> usize {
    let columns = (Layout::Grand.width() as f32 / CELL).ceil() as usize;
    let rows = (Layout::Grand.height() as f32 / CELL).ceil() as usize;
    let i = ((x / CELL).max(0.) as usize).min(columns - 1);
    let j = ((y / CELL).max(0.) as usize).min(rows - 1);
    j * columns + i
}

/// Whether a point lies within a closed outline.
pub(crate) fn inside(outline: &[(f32, f32)], x: f32, y: f32) -> bool {
    let mut inside = false;
    for (i, a) in outline.iter().enumerate() {
        let b = outline[(i + 1) % outline.len()];
        if (a.1 > y) != (b.1 > y) && x < (b.0 - a.0) * (y - a.1) / (b.1 - a.1) + a.0 {
            inside = !inside;
        }
    }
    inside
}

/// A smooth curve through the points of a river or a winding path. The first and last point
/// only set the direction it starts and ends in.
pub(crate) fn curve(points: &[(f32, f32)]) -> Vec<(f32, f32)> {
    (8..(points.len() - 2) * 8)
        .map(|i| super::centerline(points, i / 8, (i % 8) as f32 / 8.))
        .collect()
}

impl Kit {
    /// Open terrain with the surveyed relief, covered in `ground`.
    pub fn new(name: &str, laps: u8, survey: &'static Survey, ground: Surface) -> Self {
        let layout = Layout::Grand;
        let points = survey.points();
        let mut line = Vec::new();
        let mut left = 0.;
        for i in 0..points.len() {
            let (a, b) = (points[i], points[(i + 1) % points.len()]);
            let gap = (b.0 - a.0).hypot(b.1 - a.1);
            while left < gap {
                let (x, y) = super::centerline(&points, i, left / gap);
                line.push((x, y));
                left += STEP;
            }
            left -= gap;
        }
        let n = line.len();
        let line: Vec<_> = (0..n)
            .map(|i| {
                let (a, b) = (line[(i + n - 1) % n], line[(i + 1) % n]);
                let len = (b.0 - a.0).hypot(b.1 - a.1).max(0.001);
                Spot {
                    x: line[i].0,
                    y: line[i].1,
                    dx: (b.0 - a.0) / len,
                    dy: (b.1 - a.1) / len,
                }
            })
            .collect();
        let mut near = vec![Vec::new(); cell_index(f32::MAX, f32::MAX) + 1];
        for (i, q) in line.iter().enumerate() {
            near[cell_index(q.x, q.y)].push(i as u32);
        }
        let start = line[0];
        let turns = start.dy.atan2(start.dx).rem_euclid(TAU) / TAU * ROTATIONS as f32;
        let track = Track {
            layout,
            name: name.into(),
            laps,
            start: p(start.x.round() as u16, start.y.round() as u16),
            direction: turns.round() as u8 % ROTATIONS,
            terrain: vec![ground as u8; layout.cells()],
            hills: survey.heights.to_vec(),
            gates: Vec::new(),
            objects: Vec::new(),
        };
        Self {
            track,
            line,
            half: vec![survey.half; n],
            near,
        }
    }

    /// Lap length in metres.
    pub fn len(&self) -> f32 {
        self.line.len() as f32 * STEP
    }

    pub fn at(&self, s: f32) -> Spot {
        self.line[(s.rem_euclid(self.len()) / STEP) as usize % self.line.len()]
    }

    /// The world point `side` metres right of the line at `s`.
    pub fn beside(&self, s: f32, side: f32) -> (f32, f32) {
        let q = self.at(s);
        (q.x - q.dy * side, q.y + q.dx * side)
    }

    fn span(&self, r: &Range<f32>) -> f32 {
        let d = (r.end - r.start).rem_euclid(self.len());
        if d == 0. { self.len() } else { d }
    }

    /// Metres from the nearest road edge. Negative on the road, `f32::MAX` past about 40 m.
    pub fn clearance(&self, x: f32, y: f32) -> f32 {
        let mut best = f32::MAX;
        for dx in [-CELL, 0., CELL] {
            for dy in [-CELL, 0., CELL] {
                let (u, v) = (x + dx, y + dy);
                if u < 0. || v < 0. || u >= 1500. || v >= 800. {
                    continue;
                }
                for &i in &self.near[cell_index(u, v)] {
                    let q = self.line[i as usize];
                    best = best.min((q.x - x).hypot(q.y - y) - self.half[i as usize]);
                }
            }
        }
        best
    }

    /// Paint one 2 m terrain cell, keeping its height.
    pub fn dab(&mut self, x: f32, y: f32, ground: Surface) {
        let l = self.track.layout;
        if x < 0. || y < 0. || x >= l.width() as f32 || y >= l.height() as f32 {
            return;
        }
        let i = y as usize / l.pitch() * l.columns() + x as usize / l.pitch();
        self.track.terrain[i] = (self.track.terrain[i] & 0xf0) | ground as u8;
    }

    /// Repaint every cell from its position and current surface.
    pub fn ground(&mut self, f: impl Fn(f32, f32, Surface) -> Surface) {
        for j in 0..400 {
            for i in 0..750 {
                let (x, y) = ((i * 2) as f32, (j * 2) as f32);
                let now = surface(&self.track, x, y);
                self.dab(x, y, f(x, y, now));
            }
        }
    }

    /// A strip along the road between two offsets from the centreline: run-off, a gravel
    /// trap, a service road. The ends taper so traps look raked rather than cut.
    pub fn strip(&mut self, r: Range<f32>, from: f32, to: f32, ground: Surface) {
        let taper = (self.span(&r) * 0.25).min(30.);
        self.band(r, from, to, taper, ground);
    }

    fn band(&mut self, r: Range<f32>, from: f32, to: f32, taper: f32, ground: Surface) {
        let span = self.span(&r);
        let (near, far) = if from.abs() < to.abs() {
            (from, to)
        } else {
            (to, from)
        };
        let out = far.signum();
        let (near, far) = (near * out, far * out);
        // Give each cell to its closest point of the stretch, so bends fill evenly.
        let samples = (span / STEP) as usize;
        let pitch = self.track.layout.pitch() as f32;
        let mut closest = std::collections::HashMap::new();
        for k in 0..=samples {
            let q = self.at(r.start + k as f32 * STEP);
            let reach = (far / pitch).ceil() as i32;
            let (ci, cj) = ((q.x / pitch) as i32, (q.y / pitch) as i32);
            for j in cj - reach..=cj + reach {
                for i in ci - reach..=ci + reach {
                    let (x, y) = (i as f32 * pitch + 1. - q.x, j as f32 * pitch + 1. - q.y);
                    let side = (y * q.dx - x * q.dy) * out;
                    let d = x.hypot(y);
                    // Nothing past either end, on the other side or further out.
                    if side <= 0. || d > far || (x * q.dx + y * q.dy).abs() > 3. + d * 0.15 {
                        continue;
                    }
                    let best = closest.entry((i, j)).or_insert((d, k));
                    if d < best.0 {
                        *best = (d, k);
                    }
                }
            }
        }
        for ((i, j), (d, k)) in closest {
            let s = k as f32 * STEP;
            let grow = (s.min(span - s) / taper).clamp(0., 1.).sqrt();
            if d >= near && d < near + (far - near) * grow {
                self.dab(i as f32 * pitch, j as f32 * pitch, ground);
            }
        }
    }

    /// A filled ellipse, for lakes, squares and stray gravel. `turn` is in degrees clockwise.
    pub fn blob(&mut self, at: (f32, f32), size: (f32, f32), turn: f32, ground: Surface) {
        let (sin, cos) = turn.to_radians().sin_cos();
        let reach = size.0.max(size.1);
        let mut v = -reach;
        while v <= reach {
            let mut u = -reach;
            while u <= reach {
                let (a, b) = (u * cos + v * sin, v * cos - u * sin);
                // A little ripple keeps shorelines and gravel from looking stamped.
                let wave = 1. + 0.05 * (a * 0.21).sin() + 0.05 * (b * 0.27 + a * 0.08).cos();
                if (a / size.0).hypot(b / size.1) < wave {
                    self.dab(at.0 + u, at.1 + v, ground);
                }
                u += 1.6;
            }
            v += 1.6;
        }
    }

    /// A polyline road, stream or path of the given width.
    pub fn path(&mut self, points: &[(f32, f32)], width: f32, ground: Surface) {
        for w in points.windows(2) {
            let (dx, dy) = (w[1].0 - w[0].0, w[1].1 - w[0].1);
            let len = dx.hypot(dy).max(0.001);
            let mut s = 0.;
            while s <= len {
                let mut o = -width * 0.5;
                while o <= width * 0.5 {
                    let f = s / len;
                    self.dab(
                        w[0].0 + dx * f - dy / len * o,
                        w[0].1 + dy * f + dx / len * o,
                        ground,
                    );
                    o += 0.8;
                }
                s += 0.8;
            }
        }
    }

    /// Change the road half-width over a stretch, easing in and out over 30 m.
    pub fn width(&mut self, r: Range<f32>, half: f32) {
        let span = self.span(&r);
        let n = self.half.len();
        let first = (r.start.rem_euclid(self.len()) / STEP) as usize;
        for k in 0..=(span / STEP) as usize {
            let end = (k as f32 * STEP).min(span - k as f32 * STEP);
            let v = &mut self.half[(first + k) % n];
            *v += (half - *v) * (end / 30.).clamp(0., 1.);
        }
    }

    /// Checkpoints across the road at each distance, in driving order.
    pub fn gates(&mut self, at: &[f32]) {
        for &s in at {
            let half = self.half[(s.rem_euclid(self.len()) / STEP) as usize % self.half.len()];
            // Reach past the edge for cars running wide, but not onto a neighbouring leg.
            let reach = |side: f32| {
                let mut o = half + 1.;
                while o < half + 9. {
                    let (x, y) = self.beside(s, side * (o + 1.));
                    if self.clearance(x, y) < o + 1. - half - 0.8 {
                        break;
                    }
                    o += 1.;
                }
                let (x, y) = self.beside(s, side * o);
                p(
                    x.round().clamp(0., 1499.) as u16,
                    y.round().clamp(0., 799.) as u16,
                )
            };
            let gate = Gate {
                a: reach(-1.),
                b: reach(1.),
            };
            self.track.gates.push(gate);
        }
    }

    /// Place one prop if it fits: off the road, on dry land and clear of other props.
    /// `turns` is in 15° steps clockwise. Returns whether it was placed.
    pub fn prop(&mut self, x: f32, y: f32, kind: Prop, turns: u8) -> bool {
        let l = self.track.layout;
        let size = if kind == Prop::Pit { 5. } else { radius(kind) };
        let edge = size.max(2.) + 1.;
        if x < edge
            || y < edge
            || x > l.width() as f32 - edge
            || y > l.height() as f32 - edge
            || self.track.objects.len() >= MAX_OBJECTS
            || self.clearance(x, y) < size + if kind == Prop::Spectator { 1.6 } else { VERGE }
            || surface(&self.track, x, y) == Surface::Water
        {
            return false;
        }
        let taken = self.track.objects.iter().any(|o| match (o.kind, kind) {
            (Prop::Bridge, _) => {
                let (a, b) = bridge_axes(*o, x, y);
                a < 19. + size && b < 7. + size
            }
            // Barriers join up into a wall.
            (Prop::Barrier, Prop::Barrier) => distance(o.at, x, y) < 3.,
            (Prop::Spectator, Prop::Spectator) => distance(o.at, x, y) < 1.8,
            (Prop::Pit, Prop::Pit) => distance(o.at, x, y) < 10.,
            (Prop::Pit, _) => distance(o.at, x, y) < 7. + size,
            (other, _) => distance(o.at, x, y) < radius(other) + size + 0.6,
        });
        if taken {
            return false;
        }
        self.track.objects.push(Object {
            at: p(x.round() as u16, y.round() as u16),
            kind,
            turns: turns % ROTATIONS,
        });
        true
    }

    /// Clockwise 15° steps that turn a prop to face along the road.
    pub fn facing(&self, s: f32) -> u8 {
        let q = self.at(s);
        (q.dy.atan2(q.dx).rem_euclid(TAU) / TAU * ROTATIONS as f32).round() as u8 % ROTATIONS
    }

    /// Props every `every` metres beside the road, turned to follow it. Grandstands face it.
    pub fn row(&mut self, r: Range<f32>, side: f32, every: f32, kind: Prop) {
        let span = self.span(&r);
        for k in 0..=(span / every) as usize {
            let s = r.start + k as f32 * every;
            let (x, y) = self.beside(s, side);
            // Trees and buildings are drawn upright. Seating and walls run along the road.
            let turns = match kind {
                Prop::Stand if side > 0. => self.facing(s) + ROTATIONS / 2,
                Prop::Stand | Prop::Barrier => self.facing(s),
                Prop::Spectator => ((x as u32 * 7 + y as u32 * 13) % ROTATIONS as u32) as u8,
                _ => 0,
            };
            self.prop(x, y, kind, turns);
        }
    }

    /// Fans standing two deep from `side` outwards.
    pub fn fans(&mut self, r: Range<f32>, side: f32, every: f32) {
        self.row(r.clone(), side, every, Prop::Spectator);
        let half = r.start + every * 0.5..r.end;
        self.row(half, side + side.signum() * 2.2, every, Prop::Spectator);
    }

    /// A pit lane beside the road: concrete from the road edge outwards, `crews` pit bays
    /// 22 m apart in the middle, and a wall between them and the track. Open at both ends.
    pub fn pits(&mut self, r: Range<f32>, side: f32, crews: usize) {
        let out = side.signum();
        let half = self.half[0];
        let span = self.span(&r);
        self.band(
            r.clone(),
            out * (half - 2.),
            out * (half + 24.),
            14.,
            Surface::Concrete,
        );
        let mid = r.start + span * 0.5;
        let reach = (crews as f32 - 1.) * 11.;
        for k in 0..crews {
            let (x, y) = self.beside(mid - reach + k as f32 * 22., out * (half + 15.));
            self.prop(x, y, Prop::Pit, 0);
        }
        self.row(
            mid - reach - 14.0..mid + reach + 14.,
            out * (half + 4.2),
            3.8,
            Prop::Barrier,
        );
    }

    /// Scatter up to `count` trees wherever `grove(x, y, clearance)` allows, at least `gap`
    /// metres apart. Only grows on grass, dirt and snow.
    pub fn trees(
        &mut self,
        count: usize,
        gap: f32,
        seed: u32,
        grove: impl Fn(f32, f32, f32) -> bool,
    ) {
        let mut state = seed.wrapping_mul(2) | 1;
        let mut next = |span: f32| {
            state ^= state << 13;
            state ^= state >> 17;
            state ^= state << 5;
            (state >> 8) as f32 / (1u32 << 24) as f32 * span
        };
        let mut placed: Vec<(f32, f32)> = Vec::new();
        for _ in 0..count * 40 {
            if placed.len() == count {
                break;
            }
            let (x, y) = (3. + next(1494.), 8. + next(788.));
            let loose = matches!(
                surface(&self.track, x, y),
                Surface::Grass | Surface::Dirt | Surface::Snow
            );
            let clearance = self.clearance(x, y);
            if loose
                && clearance > 5.
                && grove(x, y, clearance)
                && placed.iter().all(|(u, v)| (u - x).hypot(v - y) > gap)
                && self.prop(x, y, Prop::Tree, 0)
            {
                placed.push((x, y));
            }
        }
    }

    /// Paint the inside of a closed outline: a field, a yard, a car park.
    pub fn field(&mut self, outline: &[(f32, f32)], ground: impl Fn(f32, f32) -> Surface) {
        self.ground(|x, y, now| {
            if inside(outline, x, y) {
                ground(x, y)
            } else {
                now
            }
        });
    }

    /// Level the hills under open water. The road keeps the height it was surveyed at, and
    /// streams keep running downhill.
    fn settle(&mut self) {
        let l = self.track.layout;
        let (columns, rows) = (l.columns(), l.rows());
        let wet = |i: usize| self.track.terrain[i] & 15 == Surface::Water as u8;
        let spot = |i: usize| ((i % columns * 2) as f32 + 1., (i / columns * 2) as f32 + 1.);
        let mut seen = vec![false; l.cells()];
        let mut targets = Vec::new();
        for first in 0..l.cells() {
            if seen[first] || !wet(first) {
                continue;
            }
            seen[first] = true;
            let mut lake = vec![first];
            let mut next = 0;
            while next < lake.len() {
                let (x, y) = (lake[next] % columns, lake[next] / columns);
                next += 1;
                for (u, v) in [
                    (x.wrapping_sub(1), y),
                    (x + 1, y),
                    (x, y.wrapping_sub(1)),
                    (x, y + 1),
                ] {
                    let i = v.wrapping_mul(columns).wrapping_add(u);
                    if u < columns && v < rows && !seen[i] && wet(i) {
                        seen[i] = true;
                        lake.push(i);
                    }
                }
            }
            // Only water at least 14 m across, sampled every 6 m.
            lake.retain(|i| {
                let (x, y) = (i % columns, i / columns);
                x % 3 == 0
                    && y % 3 == 0
                    && [(0, 3), (6, 3), (3, 0), (3, 6)].iter().all(|(u, v)| {
                        let (u, v) = ((x + u).max(3) - 3, (y + v).max(3) - 3);
                        wet((v.min(rows - 1)) * columns + u.min(columns - 1))
                    })
            });
            let mut heights: Vec<_> = lake
                .iter()
                .map(|&i| hill(&self.track, spot(i).0, spot(i).1))
                .collect();
            heights.sort_by(f32::total_cmp);
            // Shores are cut into the ground rather than built up from it.
            if let Some(&level) = heights.get(heights.len() / 4) {
                targets.extend(lake.iter().map(|&i| (spot(i), level)));
            }
        }
        if targets.is_empty() {
            return;
        }
        for (i, q) in self.line.iter().enumerate().step_by(3) {
            for side in [-self.half[i], 0., self.half[i]] {
                let (x, y) = (q.x - q.dy * side, q.y + q.dx * side);
                targets.push(((x, y), hill(&self.track, x, y)));
            }
        }
        let mut hills: Vec<f32> = self.track.hills.iter().map(|&h| h.into()).collect();
        // Nudge the grid towards one target at a time. Every round ends with the road.
        for _ in 0..30 {
            for &((x, y), level) in &targets {
                let near = hill_weights(l, x, y);
                let now: f32 = near.iter().map(|(i, w)| w * hills[*i]).sum();
                let share: f32 = near.iter().map(|(_, w)| w * w).sum();
                let miss = (level / HILL_STEP - now) / share * 0.7;
                for (i, w) in near {
                    hills[i] = (hills[i] + miss * w).clamp(0., 255.);
                }
            }
        }
        self.track.hills = hills.iter().map(|h| h.round() as u8).collect();
    }

    /// Lay the road and hand over the finished circuit.
    pub fn finish(mut self) -> Track {
        let pitch = self.track.layout.pitch() as f32;
        for i in 0..self.line.len() {
            let (q, half) = (self.line[i], self.half[i]);
            let reach = (half / pitch).ceil() as i32 + 1;
            let (ci, cj) = ((q.x / pitch) as i32, (q.y / pitch) as i32);
            for j in cj - reach..=cj + reach {
                for i in ci - reach..=ci + reach {
                    let (x, y) = (i as f32 * pitch, j as f32 * pitch);
                    if (x + 1. - q.x).hypot(y + 1. - q.y) < half {
                        self.dab(x, y, Surface::Asphalt);
                    }
                }
            }
        }
        self.settle();
        self.track
    }

    /// The driving line for tests and tools.
    #[cfg(test)]
    pub fn driving_line(survey: &'static Survey) -> Vec<(f32, f32)> {
        let kit = Self::new("Line", 1, survey, Surface::Grass);
        kit.line.iter().map(|q| (q.x, q.y)).collect()
    }
}
