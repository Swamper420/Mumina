//! The smooth hills as the painter sees them: heights sampled a row at a time, how far the
//! board lifts them, and the light that makes them readable from straight above.
use crate::wire::*;

/// Board metres per metre of hill, away from the top edge. Hills are up to 64 m tall, so this
/// stays below the lift of the terrain's steps: a slope leans without folding over itself.
const HILL_LIFT: f32 = 0.3;
/// The furthest a hill can move the ground up the board, in metres.
pub const HILL_RISE: f32 = 255. * HILL_STEP * HILL_LIFT;
/// Towards the top edge the lift fades to nothing over this many metres. That keeps even the
/// tallest hill on the board without empty headroom above every other circuit.
const FADE: f32 = 32.;
/// Metres between the contours that show on steep faces.
const CONTOUR: f32 = 5.;

/// Board metres per metre of hill at world row `y`.
pub fn hill_lift(y: f32) -> f32 {
    let u = (y / FADE).clamp(0., 1.);
    HILL_LIFT * u * u * (3. - 2. * u)
}

/// `racing::hill` for whole rows of cell corners. The spline's weights are shared by a row or
/// a column, which leaves four products per corner instead of sixteen and their weights.
pub struct Relief<'a> {
    t: &'a Track,
    /// The grid column left of each corner and the weights of the four around it.
    across: Vec<([usize; 4], [f32; 4])>,
    mixed: Vec<f32>,
    rise: f32,
}

/// `a` with `f` of `b` mixed in.
fn blend(a: u32, b: u32, f: f32) -> u32 {
    let channel = |shift: u32| {
        let (a, b) = ((a >> shift & 255) as f32, (b >> shift & 255) as f32);
        ((a + (b - a) * f) as u32) << shift
    };
    channel(0) | channel(8) | channel(16)
}

fn weights(u: f32) -> [f32; 4] {
    let v = 1. - u;
    [
        v * v * v / 6.,
        (3. * u * u * u - 6. * u * u + 4.) / 6.,
        (3. * v * v * v - 6. * v * v + 4.) / 6.,
        u * u * u / 6.,
    ]
}

/// The four grid lines around `v` metres, repeating the edge, and their weights.
fn taps(v: f32, n: usize) -> ([usize; 4], [f32; 4]) {
    let v = (v / HILL_PITCH as f32).clamp(0., (n - 1) as f32);
    let i = v as usize;
    (
        [0, 1, 2, 3].map(|k| (i + k).saturating_sub(1).min(n - 1)),
        weights(v.fract()),
    )
}

impl<'a> Relief<'a> {
    /// For `n` cell corners from column `first`.
    pub fn new(t: &'a Track, first: usize, n: usize) -> Self {
        let columns = t.layout.hill_grid().0;
        let step = t.layout.pitch();
        let peak = t.hills.iter().max().copied().unwrap_or(0);
        Self {
            t,
            across: (first..first + n)
                .map(|i| taps((i * step) as f32, columns))
                .collect(),
            mixed: vec![0.; columns],
            rise: f32::from(peak) * HILL_STEP * HILL_LIFT,
        }
    }

    /// The most any hill of this circuit moves the ground up the board. Zero if it is flat.
    pub fn rise(&self) -> f32 {
        self.rise
    }

    pub fn row(&mut self, y: f32, out: &mut Vec<f32>) {
        out.clear();
        if self.rise == 0. {
            out.resize(self.across.len(), 0.);
            return;
        }
        let (columns, rows) = self.t.layout.hill_grid();
        let (lines, down) = taps(y, rows);
        for (c, mixed) in self.mixed.iter_mut().enumerate() {
            *mixed = (0..4)
                .map(|k| down[k] * f32::from(self.t.hills[lines[k] * columns + c]))
                .sum::<f32>()
                * HILL_STEP;
        }
        out.extend(
            self.across
                .iter()
                .map(|(at, w)| (0..4).map(|k| w[k] * self.mixed[at[k]]).sum::<f32>()),
        );
    }
}

/// Colour of a cell on a hill, with the light in the top left like the shadows of cars and
/// trees. `near` is the height here, one cell right and one cell down.
pub fn hill_shade(ground: Surface, near: [f32; 3], unit: f32, color: u32) -> u32 {
    let [z, right, down] = near;
    let (gx, gy) = ((right - z) / unit, (down - z) / unit);
    // Real gradients are gentle: exaggerate them, then let the normal's length tame cliffs.
    const STEEP: f32 = 5.;
    let (nx, ny) = (-gx * STEEP, -gy * STEEP);
    let lit = (0.72 - 0.42 * nx - 0.55 * ny) / (1. + nx * nx + ny * ny).sqrt() - 0.72;
    let natural = matches!(ground, Surface::Grass | Surface::Snow | Surface::Sand);
    // Meadows dry out towards the tops.
    let dry = if ground == Surface::Grass { 0.6 } else { 0. };
    let color = blend(color, 0xb9b26a, (z / 64.).clamp(0., 1.) * dry);
    let band = |z: f32| (z / CONTOUR).floor();
    let contour = if natural && (band(z) != band(right) || band(z) != band(down)) {
        ((gx.hypot(gy) - 0.03) * 0.8).clamp(0., 0.1)
    } else {
        0.
    };
    // Cool shade and warm light instead of plain darkness keep the ground's own colour. Roads
    // take less of both: cars and tire marks have to stay visible on them.
    let share = if natural { 1. } else { 0.6 };
    let color = if lit > 0. {
        blend(color, 0xfff2c4, (lit * 1.5).min(0.34) * share)
    } else {
        blend(color, 0x16283c, (-lit * 0.62).min(0.46) * share)
    };
    blend(color, 0x16283c, contour)
}

#[cfg(test)]
mod tests {
    use super::super::sample::sample;
    use super::*;
    use crate::hill;

    #[test]
    fn sampled_rows_match_the_ground_the_cars_drive_on() {
        for layout in [Layout::Standard, Layout::Grand, Layout::Huge] {
            let t = sample(layout);
            let step = layout.pitch();
            let first = 7;
            let mut relief = Relief::new(&t, first, layout.columns() - first + 1);
            let mut row = Vec::new();
            for y in (0..=layout.height()).step_by(38) {
                relief.row(y as f32, &mut row);
                for (i, z) in row.iter().enumerate() {
                    let want = hill(&t, ((first + i) * step) as f32, y as f32);
                    assert!((z - want).abs() < 0.001, "{layout:?} {i} {y}: {z} {want}");
                }
            }
        }
    }

    #[test]
    fn the_tallest_ground_stays_on_the_board_and_in_order() {
        let top = 255. * HILL_STEP;
        let row = |y: f32| y - top * hill_lift(y);
        for y in 0..200 {
            assert!(row(y as f32) >= 0. && row(y as f32 + 1.) > row(y as f32));
        }
        assert_eq!(hill_lift(500.) * top, HILL_RISE);
    }
}
