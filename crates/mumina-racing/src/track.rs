//! Geometry shared by the authoritative simulation, editor and course renderer.
use crate::geometry::*;
use mumina_protocol::racing::*;

pub const PIT_RADIUS: f32 = 5.;
/// Two overlapping discs along the chassis. The sprite spans 30 source pixels across the tires.
pub const CAR_RADIUS: f32 = 1.1;
pub const AXLE_OFFSET: f32 = 0.85;

pub(crate) fn axles(heading: f32) -> [(f32, f32); 2] {
    let (sin, cos) = heading.sin_cos();
    let (x, y) = (AXLE_OFFSET * cos, AXLE_OFFSET * sin);
    [(x, y), (-x, -y)]
}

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
        return Err("Place 2–24 checkpoints in driving order");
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
    let blocked = |x, y| {
        t.objects
            .iter()
            .any(|o| radius(o.kind) > 0. && distance(o.at, x, y) < radius(o.kind) + CAR_RADIUS)
    };
    let fan = |x, y| {
        t.objects.iter().any(|o| {
            o.kind == Prop::Spectator
                && distance(o.at, x, y) < crate::SPECTATOR_RADIUS + CAR_RADIUS + AXLE_OFFSET
        })
    };
    for i in 0..MAX_DRIVERS {
        let (x, y, heading) = grid(t, i);
        if fan(x, y) {
            return Err("Keep spectators off the starting grid");
        }
        if x < 2.
            || x > t.layout.width() as f32 - 2.
            || y < 2.
            || y > t.layout.height() as f32 - 2.
            || (surface(t, x, y) == Surface::Water && deck(t, x, y).is_none())
            || axles(heading)
                .iter()
                .any(|(dx, dy)| blocked(x + dx, y + dy))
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

pub fn elevation(t: &Track, x: f32, y: f32) -> f32 {
    let step = t.layout.pitch() as f32;
    let (x, y) = (x / step, y / step);
    let h = |a, b| (cell(t, a * step, b * step) >> 4) as f32;
    let blend = |a: f32, b: f32, f: f32| a + (b - a) * f;
    let row = |b| blend(h(x, b), h(x + 1., b), x.fract().max(0.));
    blend(row(y), row(y + 1.), y.fract().max(0.))
}
