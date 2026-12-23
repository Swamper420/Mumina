//! A reversible circuit editor. One continuous stroke is one undo step, even across
//! sparse pointer events. Every edit reports the area it changed so the desktop can
//! repaint just that part of the course.
use super::{angle, distance, gate_distance};
use mumina_protocol::racing::*;
use mumina_racing::{bridge_lift, fits, surface};
use std::collections::VecDeque;

const HISTORY: usize = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Paint(Surface),
    /// Flood the connected area of one surface with another.
    Fill(Surface),
    Raise,
    Lower,
    /// Even out bumps toward the local average height.
    Smooth,
    Place(Prop, u8),
    /// Press and drag for a custom line. A click spans the road automatically.
    Gate,
    /// Press on the start line spot, drag to aim the grid.
    Start(u8),
    /// Drag scenery, the start line or a gate end.
    Move,
    Erase,
}

/// World-space rectangle in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Area {
    pub x0: f32,
    pub y0: f32,
    pub x1: f32,
    pub y1: f32,
}

impl Area {
    pub fn around(x: f32, y: f32, r: f32) -> Self {
        Self {
            x0: x - r,
            y0: y - r,
            x1: x + r,
            y1: y + r,
        }
    }
    fn union(self, o: Self) -> Self {
        Self {
            x0: self.x0.min(o.x0),
            y0: self.y0.min(o.y0),
            x1: self.x1.max(o.x1),
            y1: self.y1.max(o.y1),
        }
    }
}

/// What the course image needs after edits.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Repaint {
    None,
    Full,
    Area(Area),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grab {
    Object(usize),
    Start,
    GateEnd(usize, bool),
}

pub struct Draft {
    pub track: Track,
    history: VecDeque<Track>,
    future: Vec<Track>,
    last: Option<Point>,
    /// First end of a checkpoint line, or where a start drag began.
    pub anchor: Option<Point>,
    grab: Option<Grab>,
    damage: Repaint,
}

/// How far a prop's artwork reaches around its base, in metres.
pub fn extent(kind: Prop) -> f32 {
    match kind {
        Prop::Bridge => HALF_SPAN_ART,
        Prop::Stand => 9.,
        Prop::House | Prop::Tree | Prop::Pit => 7.,
        Prop::Barrier => 3.,
        Prop::Spectator => 2.,
    }
}
const HALF_SPAN_ART: f32 = 22.;
/// The grid extends four rows back and two cars to each side.
const GRID_REACH: f32 = 30.;

fn spacing(kind: Prop) -> f32 {
    if kind == Prop::Spectator { 1.6 } else { 3. }
}

impl Draft {
    pub fn new(track: Track) -> Self {
        Self {
            track,
            history: VecDeque::new(),
            future: Vec::new(),
            last: None,
            anchor: None,
            grab: None,
            damage: Repaint::Full,
        }
    }

    pub fn can_undo(&self) -> bool {
        self.anchor.is_some() || !self.history.is_empty()
    }
    pub fn can_redo(&self) -> bool {
        !self.future.is_empty()
    }

    /// Repaint needed since the last call.
    pub fn take_damage(&mut self) -> Repaint {
        std::mem::replace(&mut self.damage, Repaint::None)
    }

    fn damage(&mut self, area: Area) {
        self.damage = match self.damage {
            Repaint::Full => Repaint::Full,
            Repaint::None => Repaint::Area(area),
            Repaint::Area(a) => Repaint::Area(a.union(area)),
        };
    }

    pub fn undo(&mut self) {
        if self.anchor.take().is_some() {
            return;
        }
        if let Some(t) = self.history.pop_back() {
            self.future.push(std::mem::replace(&mut self.track, t));
            self.damage = Repaint::Full;
        }
        self.last = None;
        self.grab = None;
    }

    pub fn redo(&mut self) {
        self.anchor = None;
        if let Some(t) = self.future.pop() {
            self.history
                .push_back(std::mem::replace(&mut self.track, t));
            self.damage = Repaint::Full;
        }
        self.last = None;
        self.grab = None;
    }

    fn remember(&mut self) {
        if self.history.len() >= HISTORY {
            self.history.pop_front();
        }
        self.history.push_back(self.track.clone());
        self.future.clear();
    }

    /// Start over on a blank standard circuit. Undo brings the old one back.
    pub fn clear(&mut self) {
        self.remember();
        self.anchor = None;
        let layout = Layout::default();
        self.track = Track {
            layout,
            terrain: vec![0; layout.cells()],
            hills: Vec::new(),
            objects: vec![],
            gates: vec![],
            name: "New circuit".into(),
            start: Point {
                x: (layout.width() / 2) as u16,
                y: (layout.height() / 2) as u16,
            },
            direction: 0,
            laps: 3,
        };
        self.last = None;
        self.damage = Repaint::Full;
    }

    fn inside(&self, p: Point) -> bool {
        (p.x as usize) < self.track.layout.width() && (p.y as usize) < self.track.layout.height()
    }

    /// Pointer down (`begin`) or drag. Release with [`Draft::release`].
    pub fn stroke(
        &mut self,
        p: Point,
        tool: Tool,
        radius: u8,
        begin: bool,
    ) -> Result<(), &'static str> {
        if !self.inside(p) {
            return Err("Outside track");
        }
        let (x, y) = (p.x as f32, p.y as f32);
        match tool {
            Tool::Gate => {
                if begin {
                    if self.track.gates.len() >= MAX_GATES {
                        return Err("Checkpoint limit reached");
                    }
                    self.anchor = Some(p);
                }
                return Ok(());
            }
            Tool::Start(_) => {
                if begin {
                    self.anchor = Some(p);
                }
                return Ok(());
            }
            Tool::Move => return self.drag(p, begin),
            Tool::Fill(s) => {
                if begin {
                    return self.fill(p, s);
                }
                return Ok(());
            }
            Tool::Place(kind, turns) => return self.place(p, kind, turns, begin),
            _ => {}
        }
        self.anchor = None;
        if begin {
            self.remember();
            self.last = None;
        }
        let prev = self.last.replace(p).unwrap_or(p);
        if tool == Tool::Erase {
            let r = radius.clamp(1, 48) as f32;
            let t = &mut self.track;
            let mut hit = None::<Area>;
            let mut add = |a: Area| hit = Some(hit.map_or(a, |h| h.union(a)));
            t.objects.retain(|o| {
                let gone = distance(o.at, x, y) <= r
                    || (o.kind == Prop::Bridge && bridge_lift(*o, x, y).is_some());
                if gone {
                    add(Area::around(o.at.x as f32, o.at.y as f32, extent(o.kind)));
                }
                !gone
            });
            t.gates.retain(|g| gate_distance(*g, x, y) > r);
            if let Some(a) = hit {
                self.damage(a);
            }
            return Ok(());
        }
        self.terrain(prev, p, tool, radius)
    }

    /// Pointer up. Completes checkpoint lines and start drags.
    pub fn release(&mut self, p: Point, tool: Tool) -> Result<(), &'static str> {
        self.last = None;
        self.grab = None;
        let Some(a) = self.anchor else {
            return Ok(());
        };
        let p = Point {
            x: p.x.min(self.track.layout.width() as u16 - 1),
            y: p.y.min(self.track.layout.height() as u16 - 1),
        };
        let dragged = (a.x as f32 - p.x as f32).hypot(a.y as f32 - p.y as f32) >= 3.;
        match tool {
            Tool::Gate => {
                self.anchor = None;
                let gate = if dragged {
                    Gate { a, b: p }
                } else {
                    auto_gate(&self.track, a)
                        .ok_or("Click on a road to span it, or drag to draw the checkpoint line")?
                };
                self.remember();
                self.track.gates.push(gate);
                Ok(())
            }
            Tool::Start(turns) => {
                self.anchor = None;
                let direction = if dragged {
                    let heading = (p.y as f32 - a.y as f32).atan2(p.x as f32 - a.x as f32);
                    (heading / angle(1)).round().rem_euclid(ROTATIONS as f32) as u8
                } else {
                    turns % ROTATIONS
                };
                self.remember();
                let old = self.track.start;
                self.track.start = a;
                self.track.direction = direction;
                self.damage(Area::around(old.x as f32, old.y as f32, GRID_REACH));
                self.damage(Area::around(a.x as f32, a.y as f32, GRID_REACH));
                Ok(())
            }
            _ => {
                self.anchor = None;
                Ok(())
            }
        }
    }

    fn place(&mut self, p: Point, kind: Prop, turns: u8, begin: bool) -> Result<(), &'static str> {
        self.anchor = None;
        let brush = matches!(kind, Prop::Barrier | Prop::Spectator);
        if !begin && !brush {
            return Ok(());
        }
        let (x, y) = (p.x as f32, p.y as f32);
        let turns = if kind == Prop::Spectator {
            // Every fan gets their own outfit.
            ((p.x as u32 * 7 + p.y as u32 * 13) % ROTATIONS as u32) as u8
        } else {
            turns % ROTATIONS
        };
        let obj = Object { at: p, kind, turns };
        if !fits(self.track.layout, obj) {
            return Err("Leave room for both bridge ramps");
        }
        if self.track.objects.len() >= MAX_OBJECTS {
            return Err("Scenery limit reached");
        }
        let gap = spacing(kind);
        if self
            .track
            .objects
            .iter()
            .any(|o| distance(o.at, x, y) < gap.max(spacing(o.kind)) * 0.99)
        {
            return if begin {
                Err("Too close to another object")
            } else {
                Ok(())
            };
        }
        if begin {
            self.remember();
        }
        self.track.objects.push(obj);
        self.damage(Area::around(x, y, extent(kind)));
        Ok(())
    }

    fn drag(&mut self, p: Point, begin: bool) -> Result<(), &'static str> {
        let (x, y) = (p.x as f32, p.y as f32);
        if begin {
            let t = &self.track;
            let object = t
                .objects
                .iter()
                .enumerate()
                .map(|(i, o)| (i, distance(o.at, x, y)))
                // Big props can be grabbed anywhere on their footprint.
                .filter(|(i, d)| *d <= super::radius(t.objects[*i].kind).max(4.) + 1.)
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let end = t
                .gates
                .iter()
                .enumerate()
                .flat_map(|(i, g)| [(i, true, g.a), (i, false, g.b)])
                .map(|(i, first, q)| (i, first, distance(q, x, y)))
                .filter(|(.., d)| *d <= 3.)
                .min_by(|a, b| a.2.total_cmp(&b.2));
            self.grab = if let Some((i, first, _)) = end {
                Some(Grab::GateEnd(i, first))
            } else if distance(t.start, x, y) <= 4. {
                Some(Grab::Start)
            } else {
                object.map(|(i, _)| Grab::Object(i))
            };
            if self.grab.is_none() {
                return Err("Press on scenery, the start line or a checkpoint end to move it");
            }
            self.remember();
            return Ok(());
        }
        let layout = self.track.layout;
        match self.grab {
            Some(Grab::Object(i)) => {
                let o = self.track.objects[i];
                let moved = Object { at: p, ..o };
                if !fits(layout, moved) {
                    return Ok(());
                }
                self.track.objects[i] = moved;
                let r = extent(o.kind);
                self.damage(Area::around(o.at.x as f32, o.at.y as f32, r));
                self.damage(Area::around(x, y, r));
            }
            Some(Grab::Start) => {
                let old = self.track.start;
                self.track.start = p;
                self.damage(Area::around(old.x as f32, old.y as f32, GRID_REACH));
                self.damage(Area::around(x, y, GRID_REACH));
            }
            Some(Grab::GateEnd(i, first)) => {
                let g = &mut self.track.gates[i];
                let other = if first { g.b } else { g.a };
                if other != p {
                    *(if first { &mut g.a } else { &mut g.b }) = p;
                }
            }
            None => {}
        }
        Ok(())
    }

    fn fill(&mut self, p: Point, s: Surface) -> Result<(), &'static str> {
        let l = self.track.layout;
        let step = l.pitch();
        let (cols, rows) = (l.columns(), l.rows());
        let start = p.x as usize / step + p.y as usize / step * cols;
        let from = self.track.terrain[start] & 15;
        if from == s as u8 {
            return Err("That area already has this surface");
        }
        self.remember();
        let terrain = &mut self.track.terrain;
        let mut stack = vec![start];
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        while let Some(i) = stack.pop() {
            if terrain[i] & 15 != from {
                continue;
            }
            terrain[i] = (terrain[i] & 240) | s as u8;
            let (cx, cy) = (i % cols, i / cols);
            (x0, y0, x1, y1) = (x0.min(cx), y0.min(cy), x1.max(cx), y1.max(cy));
            if cx > 0 {
                stack.push(i - 1);
            }
            if cx + 1 < cols {
                stack.push(i + 1);
            }
            if cy > 0 {
                stack.push(i - cols);
            }
            if cy + 1 < rows {
                stack.push(i + cols);
            }
        }
        let m = step as f32;
        self.damage(Area {
            x0: x0 as f32 * m - 4.,
            y0: y0 as f32 * m - 4.,
            x1: (x1 + 1) as f32 * m + 4.,
            y1: (y1 + 1) as f32 * m + 4.,
        });
        Ok(())
    }

    fn terrain(
        &mut self,
        prev: Point,
        p: Point,
        tool: Tool,
        radius: u8,
    ) -> Result<(), &'static str> {
        let l = self.track.layout;
        let (x, y) = (p.x as f32, p.y as f32);
        let r = radius.clamp(1, 48) as usize;
        let (dx, dy) = (prev.x as f32 - x, prev.y as f32 - y);
        let len = (dx * dx + dy * dy).max(1.);
        let original = self.history.back().ok_or("Begin a stroke first")?;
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
        let t = &mut self.track;
        for j in j0..=j1 {
            for i in i0..=i1 {
                let center = (step - 1) as f32 * 0.5;
                let (a, b) = (
                    (i * step) as f32 + center - x,
                    (j * step) as f32 + center - y,
                );
                let u = ((a * dx + b * dy) / len).clamp(0., 1.);
                let d = (a - u * dx).hypot(b - u * dy);
                if d > r as f32 {
                    continue;
                }
                let idx = j * l.columns() + i;
                let v = &mut t.terrain[idx];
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
        // Slopes shade their neighbours and hills lift the scenery standing on them.
        let m = step as f32;
        self.damage(Area {
            x0: (i0 * step) as f32 - 12.,
            y0: (j0 * step) as f32 - 12.,
            x1: ((i1 + 1) as f32) * m + 12.,
            y1: ((j1 + 1) as f32) * m + 12.,
        });
        Ok(())
    }
}

/// The shortest line across the surface under `p`, extended past both edges.
pub fn auto_gate(t: &Track, p: Point) -> Option<Gate> {
    let (x, y) = (p.x as f32, p.y as f32);
    let s = surface(t, x, y);
    if matches!(s, Surface::Grass | Surface::Water) {
        return None;
    }
    let limit = if t.layout.is_large() { 90. } else { 45. };
    let (w, h) = (t.layout.width() as f32, t.layout.height() as f32);
    let run = |dx: f32, dy: f32| {
        let mut d = 0.;
        while d < limit {
            let (u, v) = (x + dx * (d + 0.5), y + dy * (d + 0.5));
            if u < 0. || v < 0. || u >= w || v >= h || surface(t, u, v) != s {
                break;
            }
            d += 0.5;
        }
        d
    };
    // Try every 3° and keep the narrowest crossing that ends on both sides.
    let (sin, cos, fore, back) = (0..60)
        .map(|k| {
            let (sin, cos) = (k as f32 * std::f32::consts::PI / 60.).sin_cos();
            (sin, cos, run(cos, sin), run(-cos, -sin))
        })
        .filter(|(.., fore, back)| *fore < limit && *back < limit)
        .min_by(|a, b| (a.2 + a.3).total_cmp(&(b.2 + b.3)))?;
    let ends = (fore, back);
    let clamp = |v: f32, max: f32| v.round().clamp(0., max - 1.) as u16;
    let a = Point {
        x: clamp(x + cos * (ends.0 + 1.5), w),
        y: clamp(y + sin * (ends.0 + 1.5), h),
    };
    let b = Point {
        x: clamp(x - cos * (ends.1 + 1.5), w),
        y: clamp(y - sin * (ends.1 + 1.5), h),
    };
    (a != b).then_some(Gate { a, b })
}

/// Every reason the circuit can't be raced yet, in the order a builder would fix them.
pub fn problems(t: &Track) -> Vec<&'static str> {
    let mut list = Vec::new();
    if t.gates.len() < 2 {
        list.push("Add at least two checkpoints");
    }
    if !t.objects.iter().any(|o| o.kind == Prop::Pit) {
        list.push("Place a pit crew");
    }
    if list.is_empty()
        && let Err(e) = super::validate(t)
    {
        list.push(e);
    }
    list
}

#[cfg(test)]
mod tests;
