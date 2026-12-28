//! A circuit with synthetic hills, for tests and screenshots here and in the client.
use crate::wire::*;

/// A ring road over a ridge, a dome and a bowl.
pub fn sample(layout: Layout) -> Track {
    let (w, h) = (layout.width() as f32, layout.height() as f32);
    let (columns, rows) = layout.hill_grid();
    let height = |x: f32, y: f32| {
        let bump = |cx: f32, cy: f32, r: f32, top: f32| {
            let d = ((x / w - cx) * w / h).hypot(y / h - cy) / r;
            top * (-d * d * 2.).exp()
        };
        let ridge = 26. * (-((y / h - 0.45 - 0.12 * (x / w * 9.).sin()) * 5.).powi(2)).exp();
        (ridge + bump(0.75, 0.35, 0.45, 34.) + bump(0.2, 0.75, 0.3, 20.) - bump(0.5, 0.6, 0.2, 12.))
            .clamp(0., 63.)
            * (h / 800.).clamp(0.25, 1.)
    };
    let hills = (0..columns * rows)
        .map(|i| {
            let (x, y) = (i % columns * HILL_PITCH, i / columns * HILL_PITCH);
            (height(x as f32, y as f32) / HILL_STEP) as u8
        })
        .collect();
    let step = layout.pitch();
    let half = if layout.is_large() { 10. } else { 8. };
    // Two crossing loops, so roads run along, up and over the slopes.
    let mut terrain = vec![0u8; layout.cells()];
    let mut road = |cx: f32, cy: f32, ax: f32, ay: f32| {
        let n = ((ax + ay) * 8.) as usize;
        for k in 0..n {
            let a = k as f32 / n as f32 * std::f32::consts::TAU;
            let wave = 1. + 0.16 * (a * 5.).sin();
            let (x, y) = (cx + ax * a.cos() * wave, cy + ay * a.sin() * wave);
            let reach = (half / step as f32).ceil() as i32;
            for dy in -reach..=reach {
                for dx in -reach..=reach {
                    let (i, j) = (x as i32 / step as i32 + dx, y as i32 / step as i32 + dy);
                    if ((dx * dx + dy * dy) as f32).sqrt() * step as f32 <= half
                        && (0..layout.columns() as i32).contains(&i)
                        && (0..layout.rows() as i32).contains(&j)
                    {
                        terrain[i as usize + j as usize * layout.columns()] = 1;
                    }
                }
            }
        }
    };
    road(w * 0.5, h * 0.52, w * 0.38, h * 0.34);
    if layout.is_large() {
        road(w * 0.62, h * 0.45, w * 0.18, h * 0.3);
    }
    let count = if layout == Layout::Standard { 60 } else { 700 };
    let objects = (0..count)
        .map(|k| {
            let at = Point {
                x: (k as f32 * 0.618_034 % 1. * (w - 20.) + 10.) as u16,
                y: ((k as f32 + 0.5) / count as f32 * (h - 20.) + 10.) as u16,
            };
            (
                at,
                terrain[at.x as usize / step + at.y as usize / step * layout.columns()],
            )
        })
        .filter(|(_, ground)| *ground == 0)
        .enumerate()
        .map(|(k, (at, _))| Object {
            at,
            kind: [
                Prop::Tree,
                Prop::Tree,
                Prop::Tree,
                Prop::Spectator,
                Prop::House,
            ][k % 5],
            turns: 0,
        })
        .collect();
    Track {
        layout,
        name: "Hills".into(),
        terrain,
        hills,
        objects,
        gates: vec![],
        start: Point {
            x: (w / 2.) as u16,
            y: (h * 0.86) as u16,
        },
        direction: 12,
        laps: 3,
    }
}
