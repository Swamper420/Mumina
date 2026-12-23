//! Ground tools: painting and flooding surfaces, the one-metre terrain steps under a small
//! brush, and the wide smooth hills on their own coarse grid.
use super::{Area, Draft, Repaint, Tool};
use mumina_protocol::racing::*;

/// Slopes shade their neighbours, and raised ground lifts the scenery standing on it.
pub(super) const SHADE: f32 = 12.;
/// A hill point shapes the ground two grid cells away in every direction.
const HILL_REACH: f32 = 2. * HILL_PITCH as f32 + SHADE;
/// The hill grid can't hold anything narrower.
pub const MIN_HILL_RADIUS: u16 = 30;
pub const MAX_RADIUS: u16 = 300;

/// The repaint for two states of one layout's hills.
pub(super) fn hill_damage(layout: Layout, a: &[u8], b: &[u8]) -> Repaint {
    let mut damage = Repaint::None;
    if a == b {
        return damage;
    }
    let (columns, rows) = layout.hill_grid();
    let at = |hills: &[u8], i: usize| hills.get(i).copied().unwrap_or(0);
    for i in (0..columns * rows).filter(|&i| at(a, i) != at(b, i)) {
        let (x, y) = point(i, columns);
        damage.add(Area::around(x, y, HILL_REACH));
    }
    damage
}

fn point(i: usize, columns: usize) -> (f32, f32) {
    (
        (i % columns * HILL_PITCH) as f32,
        (i / columns * HILL_PITCH) as f32,
    )
}

/// The stretch between two pointer positions, so fast strokes leave no gaps.
struct Sweep {
    x: f32,
    y: f32,
    dx: f32,
    dy: f32,
    len: f32,
}

impl Sweep {
    fn new(prev: Point, p: Point) -> Self {
        let (x, y) = (p.x as f32, p.y as f32);
        let (dx, dy) = (prev.x as f32 - x, prev.y as f32 - y);
        Self {
            x,
            y,
            dx,
            dy,
            len: (dx * dx + dy * dy).max(1.),
        }
    }
    fn distance(&self, x: f32, y: f32) -> f32 {
        let (a, b) = (x - self.x, y - self.y);
        let u = ((a * self.dx + b * self.dy) / self.len).clamp(0., 1.);
        (a - u * self.dx).hypot(b - u * self.dy)
    }
}

impl Draft {
    /// Flood the connected area of one surface, a whole row span at a time.
    pub(super) fn fill(&mut self, p: Point, s: Surface) -> Result<(), &'static str> {
        let l = self.track.layout;
        let step = l.pitch();
        let (cols, rows) = (l.columns(), l.rows());
        let (i, j) = (p.x as usize / step, p.y as usize / step);
        let from = self.track.terrain[i + j * cols] & 15;
        if from == s as u8 {
            return Err("That area already has this surface");
        }
        self.remember();
        let terrain = &mut self.track.terrain;
        let mut seeds = vec![(i, j)];
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        while let Some((i, j)) = seeds.pop() {
            let row = &mut terrain[j * cols..][..cols];
            if row[i] & 15 != from {
                continue;
            }
            let a = row[..i]
                .iter()
                .rposition(|c| c & 15 != from)
                .map_or(0, |k| k + 1);
            let b = row[i..]
                .iter()
                .position(|c| c & 15 != from)
                .map_or(cols, |k| k + i);
            for c in &mut row[a..b] {
                *c = (*c & 240) | s as u8;
            }
            (x0, y0, x1, y1) = (x0.min(a), y0.min(j), x1.max(b), y1.max(j + 1));
            // One seed for each stretch of the neighbouring rows that touches this span.
            for n in [j.wrapping_sub(1), j + 1] {
                if n < rows {
                    let row = &terrain[n * cols..][..cols];
                    seeds.extend(
                        (a..b)
                            .filter(|&k| row[k] & 15 == from && (k == a || row[k - 1] & 15 != from))
                            .map(|k| (k, n)),
                    );
                }
            }
        }
        let m = step as f32;
        self.damage.add(
            Area {
                x0: x0 as f32 * m,
                y0: y0 as f32 * m,
                x1: x1 as f32 * m,
                y1: y1 as f32 * m,
            }
            .grow(4.),
        );
        Ok(())
    }

    /// Paint, raise, lower or even out the terrain cells along a sweep.
    pub(super) fn cells(
        &mut self,
        prev: Point,
        p: Point,
        tool: Tool,
        radius: u16,
    ) -> Result<(), &'static str> {
        let l = self.track.layout;
        let r = usize::from(radius.clamp(1, MAX_RADIUS));
        let sweep = Sweep::new(prev, p);
        let original = self.before.as_ref().ok_or("Begin a stroke first")?;
        let step = l.pitch();
        let j0 = (prev.y.min(p.y) as usize).saturating_sub(r) / step;
        let j1 = (prev.y.max(p.y) as usize + r).min(l.height() - 1) / step;
        let i0 = (prev.x.min(p.x) as usize).saturating_sub(r) / step;
        let i1 = (prev.x.max(p.x) as usize + r).min(l.width() - 1) / step;
        // Sample the local average before changing anything.
        let level = if tool == Tool::Smooth {
            let mut sum = 0.;
            let mut n = 0.;
            for j in j0..=j1 {
                for i in i0..=i1 {
                    sum += f32::from(self.track.terrain[j * l.columns() + i] >> 4);
                    n += 1.;
                }
            }
            sum / n
        } else {
            0.
        };
        let center = (step - 1) as f32 * 0.5;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let d = sweep.distance((i * step) as f32 + center, (j * step) as f32 + center);
                if d > r as f32 {
                    continue;
                }
                let idx = j * l.columns() + i;
                let v = &mut self.track.terrain[idx];
                match tool {
                    Tool::Paint(s) => *v = (*v & 240) | s as u8,
                    Tool::Smooth => {
                        let h = f32::from(*v >> 4);
                        let pull = 0.5 * (1. - d / r as f32);
                        let next = (h + (level - h) * pull).round().clamp(0., 15.) as u8;
                        *v = (*v & 15) | (next << 4);
                    }
                    _ => {
                        let delta = (3. * (1. - d / r as f32)).ceil() as u8 * 16;
                        let base = original.terrain[idx] & 240;
                        let h = if tool == Tool::Raise {
                            (*v & 240).max(base.saturating_add(delta) & 240)
                        } else {
                            (*v & 240).min(base.saturating_sub(delta))
                        };
                        *v = (*v & 15) | h;
                    }
                }
            }
        }
        let m = step as f32;
        self.damage.add(
            Area {
                x0: (i0 * step) as f32,
                y0: (j0 * step) as f32,
                x1: ((i1 + 1) as f32) * m,
                y1: ((j1 + 1) as f32) * m,
            }
            .grow(SHADE),
        );
        Ok(())
    }

    /// Shape the smooth hills along a sweep. However long it takes, one stroke raises or
    /// lowers the middle of the brush by the tool's height and no more.
    pub(super) fn hills(
        &mut self,
        prev: Point,
        p: Point,
        tool: Tool,
        radius: u16,
        begin: bool,
    ) -> Result<(), &'static str> {
        let l = self.track.layout;
        let (columns, rows) = l.hill_grid();
        let r = f32::from(radius.clamp(MIN_HILL_RADIUS, MAX_RADIUS));
        let sweep = Sweep::new(prev, p);
        let original = self.before.as_ref().ok_or("Begin a stroke first")?;
        let hills = &mut self.track.hills;
        hills.resize(columns * rows, 0);
        let old = hills.clone();
        // The spline rounds off a peak, and a narrow one more than a wide one.
        let gain = (1. + 1100. / (r * r)).min(2.) / HILL_STEP;
        let mut reached = false;
        for (i, v) in hills.iter_mut().enumerate() {
            let (x, y) = point(i, columns);
            let d = sweep.distance(x, y);
            if d >= r {
                continue;
            }
            let weight = 0.5 + 0.5 * (std::f32::consts::PI * d / r).cos();
            let base = original.hills.get(i).copied().unwrap_or(0);
            reached |= base > 0;
            let delta = |metres: u8| (f32::from(metres) * gain * weight).round() as u8;
            match tool {
                Tool::RaiseHill(m) => *v = (*v).max(base.saturating_add(delta(m))),
                Tool::LowerHill(m) => *v = (*v).min(base.saturating_sub(delta(m))),
                _ => {
                    let (c, j) = (i % columns, i / columns);
                    let near = [
                        (c.saturating_sub(1), j),
                        ((c + 1).min(columns - 1), j),
                        (c, j.saturating_sub(1)),
                        (c, (j + 1).min(rows - 1)),
                    ];
                    let mean = near
                        .iter()
                        .map(|(c, j)| f32::from(old[j * columns + c]))
                        .sum::<f32>()
                        / 4.;
                    let h = f32::from(old[i]);
                    *v = (h + (mean - h) * 0.6 * weight).round() as u8;
                }
            }
        }
        let damage = hill_damage(l, &old, hills);
        self.damage.join_in(damage);
        if begin && !reached && !matches!(tool, Tool::RaiseHill(_)) {
            return Err("There is no hill here yet. Raise the land around it instead.");
        }
        Ok(())
    }
}
