//! Point-in-shape tests for design-space sampling.

/// Inside the axis-aligned ellipse centred at `(cx, cy)`.
pub(super) fn ell(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> bool {
    let (a, b) = ((x - cx) / rx, (y - cy) / ry);
    a * a + b * b <= 1.0
}

/// Normalised position inside an ellipse (`None` outside), for ball shading.
pub(super) fn ell_n(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> Option<(f32, f32)> {
    let (a, b) = ((x - cx) / rx, (y - cy) / ry);
    (a * a + b * b <= 1.0).then_some((a, b))
}

/// Inside an ellipse whose `rx` axis points at `angle` degrees (y down).
pub(super) fn rot_ell(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32, angle: f32) -> bool {
    let (sin, cos) = angle.to_radians().sin_cos();
    let (dx, dy) = (x - cx, y - cy);
    ell(dx * cos + dy * sin, -dx * sin + dy * cos, 0.0, 0.0, rx, ry)
}

pub(super) fn rect(x: f32, y: f32, x0: f32, y0: f32, x1: f32, y1: f32) -> bool {
    x >= x0 && x < x1 && y >= y0 && y < y1
}

/// Inside the triangle `a b c` (either winding).
pub(super) fn tri(x: f32, y: f32, a: (f32, f32), b: (f32, f32), c: (f32, f32)) -> bool {
    let edge = |p: (f32, f32), q: (f32, f32)| (q.0 - p.0) * (y - p.1) - (q.1 - p.1) * (x - p.0);
    let (d1, d2, d3) = (edge(a, b), edge(b, c), edge(c, a));
    !((d1 < 0.0 || d2 < 0.0 || d3 < 0.0) && (d1 > 0.0 || d2 > 0.0 || d3 > 0.0))
}

/// Within `r` of the segment `a b`.
pub(super) fn seg(x: f32, y: f32, a: (f32, f32), b: (f32, f32), r: f32) -> bool {
    let (vx, vy) = (b.0 - a.0, b.1 - a.1);
    let t = (((x - a.0) * vx + (y - a.1) * vy) / (vx * vx + vy * vy)).clamp(0.0, 1.0);
    let (dx, dy) = (x - a.0 - vx * t, y - a.1 - vy * t);
    dx * dx + dy * dy <= r * r
}

/// Triangle wave in 0..=1 with the given period (0 at multiples of the period).
pub(super) fn zigzag(x: f32, period: f32) -> f32 {
    let f = (x / period).rem_euclid(1.0);
    1.0 - (2.0 * f - 1.0).abs()
}

/// A cheap deterministic hash of an integer cell, for speckles.
pub(super) fn hash(x: i32, y: i32) -> u32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA77);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^ (h >> 12)
}
