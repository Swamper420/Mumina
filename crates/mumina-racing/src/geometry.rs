//! Finite checkpoints and raised, two-way crossings.
use mumina_protocol::racing::*;

pub(crate) mod body;

pub fn gate_distance(g: Gate, x: f32, y: f32) -> f32 {
    let (a, b) = (g.a.x as f32, g.a.y as f32);
    let (dx, dy) = (g.b.x as f32 - a, g.b.y as f32 - b);
    let f = (((x - a) * dx + (y - b) * dy) / (dx * dx + dy * dy).max(1.)).clamp(0., 1.);
    (x - a - f * dx).hypot(y - b - f * dy)
}

/// Count arrival at the line, never departure, stationary or collinear travel.
pub(crate) fn crosses(g: Gate, from: (f32, f32), to: (f32, f32)) -> bool {
    let (a, b) = (g.a.x as f32, g.a.y as f32);
    let (dx, dy) = (g.b.x as f32 - a, g.b.y as f32 - b);
    let side = |(x, y): (f32, f32)| (x - a) * dy - (y - b) * dx;
    let (u, v) = (side(from), side(to));
    if u == 0. || u * v > 0. {
        return false;
    }
    let f = u / (u - v);
    let along = (from.0 - a + f * (to.0 - from.0)) * dx + (from.1 - b + f * (to.1 - from.1)) * dy;
    (0. ..=dx * dx + dy * dy).contains(&along)
}

pub(crate) fn gates_overlap(g: Gate, h: Gate) -> bool {
    let xy = |p: Point| (p.x as f32, p.y as f32);
    crosses(g, xy(h.a), xy(h.b))
        || [(g, h), (h, g)].into_iter().any(|(a, b)| {
            [a.a, a.b]
                .iter()
                .any(|p| gate_distance(b, p.x as f32, p.y as f32) < 1.)
        })
}

pub const HALF_SPAN: f32 = 18.;
pub const HALF_WIDTH: f32 = 6.;

pub fn angle(turns: u8) -> f32 {
    turns as f32 * (std::f32::consts::TAU / ROTATIONS as f32)
}

pub fn bridge_axes(o: Object, x: f32, y: f32) -> (f32, f32) {
    let (dx, dy) = (x - o.at.x as f32, y - o.at.y as f32);
    let (s, c) = angle(o.turns).sin_cos();
    ((dx * c + dy * s).abs(), (dy * c - dx * s).abs())
}

pub fn fits(layout: Layout, o: Object) -> bool {
    if o.kind != Prop::Bridge {
        return true;
    }
    let (s, c) = angle(o.turns).sin_cos();
    let inside = |v: u16, max: usize, extent: f32| {
        let v = v as f32;
        v.min(max as f32 - 1. - v) + 0.0001 >= extent
    };
    inside(
        o.at.x,
        layout.width(),
        c.abs() * HALF_SPAN + s.abs() * HALF_WIDTH,
    ) && inside(
        o.at.y,
        layout.height(),
        s.abs() * HALF_SPAN + c.abs() * HALF_WIDTH,
    )
}

/// The concrete deck rises above the terrain with ramps at both ends.
pub fn bridge_lift(o: Object, x: f32, y: f32) -> Option<f32> {
    let (a, b) = bridge_axes(o, x, y);
    (a <= HALF_SPAN && b <= HALF_WIDTH).then(|| ((HALF_SPAN - a) * 0.32).min(3.2))
}

pub fn deck(t: &Track, x: f32, y: f32) -> Option<f32> {
    t.objects
        .iter()
        .filter(|o| o.kind == Prop::Bridge)
        .filter_map(|o| bridge_lift(*o, x, y))
        .reduce(f32::max)
}
