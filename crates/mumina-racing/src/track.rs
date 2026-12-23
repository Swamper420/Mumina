//! Geometry shared by the authoritative simulation, editor and course renderer.
use crate::body::{Body, HALF_BEAM, HALF_LENGTH};
use crate::geometry::*;
use mumina_protocol::racing::*;

pub const PIT_RADIUS: f32 = 5.;
/// The whole drawn car, bumper to bumper and tire to tire. Contact, checkpoints and the
/// sprite all use this rectangle.
pub const CAR_LENGTH: f32 = 5.4;
pub const CAR_WIDTH: f32 = 2.9;
/// From the centre to the nearest side of the body.
pub(crate) const CAR_RADIUS: f32 = CAR_WIDTH / 2.;

pub fn distance(p: Point, x: f32, y: f32) -> f32 {
    (p.x as f32 - x).hypot(p.y as f32 - y)
}

pub fn radius(prop: Prop) -> f32 {
    match prop {
        Prop::Tree => 1.3,
        Prop::House => 4.,
        Prop::Stand => 5.,
        Prop::Barrier => 1.7,
        Prop::Pit | Prop::Bridge | Prop::Spectator => 0.,
    }
}

pub fn grid(t: &Track, i: usize) -> (f32, f32, f32) {
    let a = angle(t.direction);
    let (s, c) = a.sin_cos();
    let back = 4. + (i / 4) as f32 * 6.;
    let side = [-1.9, 1.9, -5.7, 5.7][i % 4];
    (
        t.start.x as f32 - back * c - side * s,
        t.start.y as f32 - back * s + side * c,
        a,
    )
}

pub fn validate(t: &Track) -> Result<(), &'static str> {
    if t.terrain.len() != t.layout.cells()
        || t.terrain
            .iter()
            .any(|b| (b & 15) as usize >= SURFACES.len())
    {
        return Err("Invalid terrain");
    }
    let (columns, rows) = t.layout.hill_grid();
    if !t.hills.is_empty() && t.hills.len() != columns * rows {
        return Err("Invalid hills");
    }
    if t.name.trim().is_empty()
        || t.name.chars().count() > 32
        || t.name.chars().any(char::is_control)
    {
        return Err("Use a track name of 1–32 characters");
    }
    if !(1..=12).contains(&t.laps) || t.direction >= ROTATIONS {
        return Err("Invalid laps or grid direction");
    }
    if !(2..=MAX_GATES).contains(&t.gates.len()) {
        return Err("Place 2–48 checkpoints in driving order");
    }
    let inside = |p: Point| (p.x as usize) < t.layout.width() && (p.y as usize) < t.layout.height();
    if t.objects.len() > MAX_OBJECTS
        || t.objects
            .iter()
            .any(|o| !inside(o.at) || o.turns >= ROTATIONS || !fits(t.layout, *o))
        || !inside(t.start)
    {
        return Err("Invalid start or scenery");
    }
    if !t.objects.iter().any(|o| o.kind == Prop::Pit) {
        return Err("Place at least one pit crew");
    }
    // Judge the grid by the middle of each car. Bumpers and tires may brush scenery, which
    // nudges the car clear at the start, so circuits made for smaller cars stay valid.
    let covers =
        |car: &Body, o: &Object, r: f32| car.disc((o.at.x as f32, o.at.y as f32), r).is_some();
    for i in 0..MAX_DRIVERS {
        let (x, y, heading) = grid(t, i);
        let car = Body::sized((x, y, heading), (HALF_LENGTH - 0.75, HALF_BEAM - 0.35));
        let fan =
            |o: &Object| o.kind == Prop::Spectator && covers(&car, o, crate::SPECTATOR_RADIUS);
        if t.objects.iter().any(fan) {
            return Err("Keep spectators off the starting grid");
        }
        if x < 2.
            || x > t.layout.width() as f32 - 2.
            || y < 2.
            || y > t.layout.height() as f32 - 2.
            || (surface(t, x, y) == Surface::Water && deck(t, x, y).is_none())
            || t.objects
                .iter()
                .any(|o| radius(o.kind) > 0. && covers(&car, o, radius(o.kind)))
        {
            return Err("Leave dry space behind the line for all 16 cars");
        }
    }
    for (i, g) in t.gates.iter().enumerate() {
        if !inside(g.a) || !inside(g.b) || g.a == g.b {
            return Err("Choose two distinct checkpoint ends inside the track");
        }
        if gate_distance(*g, t.start.x as f32, t.start.y as f32) < 10.
            || t.gates[..i].iter().any(|q| gates_overlap(*q, *g))
        {
            return Err("Keep checkpoints separate and clear of the finish");
        }
    }
    Ok(())
}

pub fn cell(t: &Track, x: f32, y: f32) -> u8 {
    let l = t.layout;
    t.terrain[(x as usize / l.pitch()).min(l.columns() - 1)
        + (y as usize / l.pitch()).min(l.rows() - 1) * l.columns()]
}

pub fn surface(t: &Track, x: f32, y: f32) -> Surface {
    SURFACES[(cell(t, x, y) & 15) as usize]
}

/// The smooth relief under the terrain steps, as a uniform cubic B-spline over the coarse
/// grid. Slope and curvature are continuous, so hills load the car without shaking it.
pub fn hill(t: &Track, x: f32, y: f32) -> f32 {
    if t.hills.is_empty() {
        return 0.;
    }
    let sum: f32 = hill_weights(t.layout, x, y)
        .iter()
        .map(|&(i, w)| w * f32::from(t.hills[i]))
        .sum();
    sum * HILL_STEP
}

/// The sixteen hill grid points that shape the ground at a position, with their weights.
pub(crate) fn hill_weights(layout: Layout, x: f32, y: f32) -> [(usize, f32); 16] {
    let (columns, rows) = layout.hill_grid();
    let split = |v: f32, n: usize| {
        let v = (v / HILL_PITCH as f32).clamp(0., (n - 1) as f32);
        (v as usize, v.fract())
    };
    let weights = |u: f32| {
        let v = 1. - u;
        [
            v * v * v / 6.,
            (3. * u * u * u - 6. * u * u + 4.) / 6.,
            (3. * v * v * v - 6. * v * v + 4.) / 6.,
            u * u * u / 6.,
        ]
    };
    let ((i, u), (j, v)) = (split(x, columns), split(y, rows));
    let (across, down) = (weights(u), weights(v));
    // The grid repeats its edge outside the map.
    let near = |i: usize, k: usize, n: usize| (i + k).saturating_sub(1).min(n - 1);
    std::array::from_fn(|k| {
        let (a, b) = (k % 4, k / 4);
        let at = near(j, b, rows) * columns + near(i, a, columns);
        (at, across[a] * down[b])
    })
}

/// Height of the ground in metres: the terrain's own steps on top of the hills.
pub fn elevation(t: &Track, x: f32, y: f32) -> f32 {
    steps(t, x, y) + hill(t, x, y)
}

/// The part of the elevation that is stored per terrain cell, 0–15 m.
pub(crate) fn steps(t: &Track, x: f32, y: f32) -> f32 {
    let step = t.layout.pitch() as f32;
    let (x, y) = (x / step, y / step);
    let h = |a, b| (cell(t, a * step, b * step) >> 4) as f32;
    let blend = |a: f32, b: f32, f: f32| a + (b - a) * f;
    let row = |b| blend(h(x, b), h(x + 1., b), x.fract().max(0.));
    blend(row(y), row(y + 1.), y.fract().max(0.))
}
