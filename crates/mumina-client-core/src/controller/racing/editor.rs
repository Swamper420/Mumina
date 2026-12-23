//! A reversible circuit editor. One continuous stroke is one undo step, even across
//! sparse pointer events. Every edit reports the area it changed so the desktop can
//! repaint just that part of the course.
use super::{angle, distance, gate_distance};
use mumina_protocol::racing::*;
use mumina_racing::{bridge_lift, fits, surface};

mod ground;
mod history;
pub use ground::{MAX_RADIUS, MIN_HILL_RADIUS};
use history::History;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tool {
    Paint(Surface),
    /// Flood the connected area of one surface with another.
    Fill(Surface),
    /// Raise or lower the terrain in one-metre steps.
    Raise,
    Lower,
    /// Even out bumps toward the local average height.
    Smooth,
    /// Raise the wide smooth hills by this many metres per stroke.
    RaiseHill(u8),
    LowerHill(u8),
    SmoothHill,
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
    fn grow(self, r: f32) -> Self {
        Self {
            x0: self.x0 - r,
            y0: self.y0 - r,
            x1: self.x1 + r,
            y1: self.y1 + r,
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

impl Repaint {
    fn add(&mut self, area: Area) {
        self.join_in(Self::Area(area));
    }
    fn join_in(&mut self, o: Self) {
        *self = self.join(o);
    }
    fn join(self, o: Self) -> Self {
        match (self, o) {
            (Self::Full, _) | (_, Self::Full) => Self::Full,
            (Self::Area(a), Self::Area(b)) => Self::Area(a.union(b)),
            (Self::None, d) | (d, Self::None) => d,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Grab {
    Object(usize),
    Start,
    GateEnd(usize, bool),
}

pub struct Draft {
    pub track: Track,
    history: History,
    /// The track as the edit under way found it.
    before: Option<Track>,
    last: Option<Point>,
    /// First end of a checkpoint line, or where a start drag began.
    pub anchor: Option<Point>,
    /// How far off a click may be, in metres. The view sets it, so that things stay easy to
    /// grab on a big circuit seen from afar.
    pub reach: f32,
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

/// Flat ground has no hill grid.
fn level(hills: &mut Vec<u8>) {
    if hills.iter().all(|h| *h == 0) {
        *hills = Vec::new();
    }
}

impl Draft {
    pub fn new(mut track: Track) -> Self {
        level(&mut track.hills);
        Self {
            track,
            history: History::default(),
            before: None,
            last: None,
            anchor: None,
            reach: 3.,
            grab: None,
            damage: Repaint::Full,
        }
    }

    pub fn can_undo(&self) -> bool {
        self.anchor.is_some() || self.before.is_some() || self.history.can_undo()
    }
    pub fn can_redo(&self) -> bool {
        self.history.can_redo()
    }

    /// Repaint needed since the last call.
    pub fn take_damage(&mut self) -> Repaint {
        std::mem::replace(&mut self.damage, Repaint::None)
    }

    pub fn undo(&mut self) {
        if self.anchor.take().is_some() {
            return;
        }
        self.seal();
        let damage = self.history.undo(&mut self.track);
        self.damage.join_in(damage);
        self.last = None;
        self.grab = None;
    }

    pub fn redo(&mut self) {
        self.anchor = None;
        self.seal();
        let damage = self.history.redo(&mut self.track);
        self.damage.join_in(damage);
        self.last = None;
        self.grab = None;
    }

    /// Everything until [`Self::seal`] is one undo step.
    fn remember(&mut self) {
        self.seal();
        self.before = Some(self.track.clone());
        self.history.drop_future();
    }

    fn seal(&mut self) {
        level(&mut self.track.hills);
        if let Some(before) = self.before.take() {
            self.history.push(before, &self.track);
        }
    }

    /// Start over on a blank circuit. Undo brings the old one back.
    pub fn clear(&mut self, layout: Layout) {
        self.remember();
        self.anchor = None;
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
        self.seal();
    }

    fn inside(&self, p: Point) -> bool {
        (p.x as usize) < self.track.layout.width() && (p.y as usize) < self.track.layout.height()
    }

    /// Pointer down (`begin`) or drag. Release with [`Draft::release`].
    pub fn stroke(
        &mut self,
        p: Point,
        tool: Tool,
        radius: u16,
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
            let r = f32::from(radius.clamp(1, MAX_RADIUS));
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
                self.damage.add(a);
            }
            return Ok(());
        }
        if matches!(
            tool,
            Tool::RaiseHill(_) | Tool::LowerHill(_) | Tool::SmoothHill
        ) {
            return self.hills(prev, p, tool, radius, begin);
        }
        self.cells(prev, p, tool, radius)
    }

    /// Pointer up. Completes checkpoint lines and start drags, and closes the undo step.
    pub fn release(&mut self, p: Point, tool: Tool) -> Result<(), &'static str> {
        let result = self.finish(p, tool);
        self.seal();
        result
    }

    fn finish(&mut self, p: Point, tool: Tool) -> Result<(), &'static str> {
        self.last = None;
        self.grab = None;
        let Some(a) = self.anchor else {
            return Ok(());
        };
        let p = Point {
            x: p.x.min(self.track.layout.width() as u16 - 1),
            y: p.y.min(self.track.layout.height() as u16 - 1),
        };
        let dragged =
            (a.x as f32 - p.x as f32).hypot(a.y as f32 - p.y as f32) >= self.reach.max(3.);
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
                self.damage
                    .add(Area::around(old.x as f32, old.y as f32, GRID_REACH));
                self.damage
                    .add(Area::around(a.x as f32, a.y as f32, GRID_REACH));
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
        self.damage.add(Area::around(x, y, extent(kind)));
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
                .filter(|(i, d)| {
                    *d <= super::radius(t.objects[*i].kind).max(4.).max(self.reach) + 1.
                })
                .min_by(|a, b| a.1.total_cmp(&b.1));
            let end = t
                .gates
                .iter()
                .enumerate()
                .flat_map(|(i, g)| [(i, true, g.a), (i, false, g.b)])
                .map(|(i, first, q)| (i, first, distance(q, x, y)))
                .filter(|(.., d)| *d <= self.reach.max(3.))
                .min_by(|a, b| a.2.total_cmp(&b.2));
            self.grab = if let Some((i, first, _)) = end {
                Some(Grab::GateEnd(i, first))
            } else if distance(t.start, x, y) <= self.reach.max(4.) {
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
                self.damage
                    .add(Area::around(o.at.x as f32, o.at.y as f32, r));
                self.damage.add(Area::around(x, y, r));
            }
            Some(Grab::Start) => {
                let old = self.track.start;
                self.track.start = p;
                self.damage
                    .add(Area::around(old.x as f32, old.y as f32, GRID_REACH));
                self.damage.add(Area::around(x, y, GRID_REACH));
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
