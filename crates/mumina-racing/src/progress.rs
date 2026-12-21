//! Checkpoints in order, then the line. The whole car body counts, not its centre.
use super::*;
use body::{Placement, sweeps};

/// How far the finish line reaches to each side of the start point.
const LINE_REACH: f32 = 10.;

/// Credit the checkpoints or lap the car reached moving from its `old` pose to this one.
///
/// A checkpoint counts as soon as any part of the body is on it, or swept over it since the
/// last tick, in either direction. Only the next one in order counts, and a car already
/// standing on it gets it straight away. The lap counts once every checkpoint is done and
/// any part of the body is on the line while the car moves forward across it. Counting the
/// lap clears the checkpoints, so rocking back and forth earns nothing.
pub(super) fn progress(t: &Track, c: &mut Car, m: &mut Motion, tick: u32, old: Placement) {
    let now = (c.x, c.y, c.heading);
    if usize::from(c.gates) < t.gates.len() {
        // The body can span two close checkpoints.
        while let Some(g) = t.gates.get(usize::from(c.gates)) {
            let end = |p: Point| (p.x as f32, p.y as f32);
            if !sweeps(old, now, end(g.a), end(g.b)) {
                break;
            }
            c.gates += 1;
        }
        return;
    }
    let (s, co) = angle(t.direction).sin_cos();
    let (x, y) = (t.start.x as f32, t.start.y as f32);
    let forward = (c.x - old.0) * co + (c.y - old.1) * s > 1e-4;
    let end = |side: f32| (x - s * side, y + co * side);
    if forward && sweeps(old, now, end(-LINE_REACH), end(LINE_REACH)) {
        c.gates = 0;
        c.laps += 1;
        let lap = tick - m.lap_start;
        c.best_lap = Some(c.best_lap.map_or(lap, |b| b.min(lap)));
        m.lap_start = tick;
        if c.laps == t.laps {
            c.finished = Some(tick);
            c.speed = 0.;
        }
    }
}
