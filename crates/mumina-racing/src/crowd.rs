//! Spatial lookup for scenery and the trackside crowd.
//!
//! Every object is filed under each 16 m cell its reach overlaps, so one cell lookup
//! returns every candidate for a car centred in that cell. Collisions and spectator
//! checks stay constant time per car on crowded circuits.
use super::{
    Motion,
    body::{BODY_REACH, Body},
    radius,
};
use mumina_protocol::racing::*;

const CELL: f32 = 16.;
/// Spectators stand about a metre wide.
pub const SPECTATOR_RADIUS: f32 = 0.6;
/// A standing fan takes this share of the car's speed.
const KNOCKDOWN: f32 = 0.55;
/// Driving through a fallen fan drags a little every tick.
const SPLAT_DRAG: f32 = 0.975;

#[derive(Default)]
pub(crate) struct Index {
    columns: usize,
    rows: usize,
    cells: Vec<Vec<u16>>,
}

pub(crate) fn reach(kind: Prop) -> f32 {
    radius(kind).max(if kind == Prop::Spectator {
        SPECTATOR_RADIUS
    } else {
        0.
    }) + BODY_REACH
}

impl Index {
    pub(crate) fn new(t: &Track) -> Self {
        let columns = (t.layout.width() as f32 / CELL).ceil() as usize;
        let rows = (t.layout.height() as f32 / CELL).ceil() as usize;
        let mut cells = vec![Vec::new(); columns * rows];
        for (i, o) in t.objects.iter().enumerate() {
            if matches!(o.kind, Prop::Bridge | Prop::Pit) {
                continue;
            }
            let r = reach(o.kind);
            let span = |v: u16, n: usize| {
                let lo = ((v as f32 - r) / CELL).floor().max(0.) as usize;
                let hi = (((v as f32 + r) / CELL).floor() as usize).min(n - 1);
                lo..=hi
            };
            for row in span(o.at.y, rows) {
                for column in span(o.at.x, columns) {
                    cells[row * columns + column].push(i as u16);
                }
            }
        }
        Self {
            columns,
            rows,
            cells,
        }
    }

    /// Indices of solid scenery and spectators that can touch a car centred at (x, y).
    pub(crate) fn near(&self, x: f32, y: f32) -> &[u16] {
        if self.cells.is_empty() {
            return &[];
        }
        let column = ((x / CELL).max(0.) as usize).min(self.columns - 1);
        let row = ((y / CELL).max(0.) as usize).min(self.rows - 1);
        &self.cells[row * self.columns + column]
    }
}

/// Knock over standing fans and smear through fallen ones. Returns true on a new knockdown.
pub(crate) fn trample(
    t: &Track,
    index: &Index,
    c: &mut Car,
    m: &mut Motion,
    downed: &mut Vec<u16>,
) -> bool {
    if c.airborne || c.sinking > 0 || c.finished.is_some() || c.service > 0 {
        return false;
    }
    // Fans can lean on a parked car.
    if m.vx.hypot(m.vy) < 0.5 {
        return false;
    }
    let body = Body::new((c.x, c.y, c.heading));
    let mut knocked = false;
    for &i in index.near(c.x, c.y) {
        let o = t.objects[i as usize];
        if o.kind != Prop::Spectator || c.on_bridge {
            continue;
        }
        let at = (o.at.x as f32, o.at.y as f32);
        if body.disc(at, SPECTATOR_RADIUS).is_none() {
            continue;
        }
        if downed.contains(&i) {
            m.vx *= SPLAT_DRAG;
            m.vy *= SPLAT_DRAG;
            c.stained = c.stained.max(STAIN_TICKS / 2);
            continue;
        }
        downed.push(i);
        knocked = true;
        let speed = m.vx.hypot(m.vy);
        m.vx *= KNOCKDOWN;
        m.vy *= KNOCKDOWN;
        // A glancing blow twists the chassis away from the side that hit.
        let (s, co) = c.heading.sin_cos();
        let side = (o.at.y as f32 - c.y) * co - (o.at.x as f32 - c.x) * s;
        let kick = -side.signum() * (speed * 0.04).min(1.4);
        m.yaw += kick;
        m.shake(kick);
        m.impact = m.impact.max(speed * 0.3);
        c.stained = STAIN_TICKS;
    }
    knocked
}
