//! The built-in circuits. The fantasy ones are hand-drawn splines below. The real ones
//! live in `circuits/`, one file each, built from survey data with the landscaping kit.
use crate::track::*;
use mumina_protocol::racing::*;

mod bathurst;
mod interlagos;
mod kemora;
mod kirkkotie;
mod kit;
mod kyalami;
mod laguna_seca;
mod le_mans;
mod monaco;
mod monza;
mod nordschleife;
mod shanghai;
mod silverstone;
mod spa;
mod survey;
mod suzuka;
pub use bathurst::bathurst;
pub use interlagos::interlagos;
pub use kemora::kemora;
pub use kirkkotie::kirkkotie;
#[cfg(test)]
pub(crate) use kit::Kit;
pub use kyalami::kyalami;
pub use laguna_seca::laguna_seca;
pub use le_mans::le_mans;
pub use monaco::monaco;
pub use monza::monza;
pub use nordschleife::nordschleife;
pub use shanghai::shanghai;
pub use silverstone::silverstone;
pub use spa::spa;
pub use suzuka::suzuka;

/// Every built-in circuit in menu order. The first is the default.
pub const CIRCUITS: &[fn() -> Track] = &[
    harbor_loop,
    pine_bay,
    north_pass,
    coast_run,
    spa,
    nordschleife,
    monza,
    le_mans,
    monaco,
    suzuka,
    silverstone,
    interlagos,
    bathurst,
    laguna_seca,
    kyalami,
    shanghai,
    kemora,
    kirkkotie,
];

#[cfg(test)]
type Surveyed = (fn() -> Track, &'static survey::Survey);

/// The surveyed circuits with their driving line data.
#[cfg(test)]
pub(crate) const SURVEYED: &[Surveyed] = &[
    (spa, &survey::spa::DATA),
    (nordschleife, &survey::nordschleife::DATA),
    (monza, &survey::monza::DATA),
    (le_mans, &survey::le_mans::DATA),
    (monaco, &survey::monaco::DATA),
    (suzuka, &survey::suzuka::DATA),
    (silverstone, &survey::silverstone::DATA),
    (interlagos, &survey::interlagos::DATA),
    (bathurst, &survey::bathurst::DATA),
    (laguna_seca, &survey::laguna_seca::DATA),
    (kyalami, &survey::kyalami::DATA),
    (shanghai, &survey::shanghai::DATA),
    (kemora, &survey::kemora::DATA),
    (kirkkotie, &survey::kirkkotie::DATA),
];

pub(crate) fn gate(x: u16, y: u16, u: u16, v: u16) -> Gate {
    Gate {
        a: p(x, y),
        b: p(u, v),
    }
}

pub(crate) fn object(x: u16, y: u16, kind: Prop) -> Object {
    Object {
        at: p(x, y),
        kind,
        turns: 0,
    }
}

pub(crate) fn p(x: u16, y: u16) -> Point {
    Point { x, y }
}

/// Pine Bay. Rounded spline through the apexes, a concrete service lane, lake and forest.
pub fn pine_bay() -> Track {
    use Prop::*;
    use Surface::*;

    let mut t = Track {
        layout: Layout::Classic,
        name: "Pine Bay".into(),
        laps: 3,
        start: p(96, 101),
        direction: 0,
        gates: vec![
            gate(154, 84, 170, 96),
            gate(151, 34, 161, 18),
            gate(96, 42, 96, 60),
            gate(43, 32, 37, 14),
            gate(30, 73, 14, 81),
        ],
        objects: vec![
            object(92, 117, Pit),
            object(108, 117, Pit),
            object(124, 117, Pit),
            object(81, 84, Stand),
            object(95, 84, Stand),
            object(109, 84, Stand),
            object(127, 75, House),
            object(139, 69, House),
        ],
        terrain: vec![0; WIDTH * HEIGHT],
        hills: Vec::new(),
    };
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (a, b) = (x as f32, y as f32);
            let d = ((a - 101.) * 0.55).hypot(b + 3.);
            let mut s = if d < 28. + (a * 0.35).sin() {
                Water
            } else if d < 30. {
                Sand
            } else {
                Grass
            };
            if (69..147).contains(&x)
                && (98..=122).contains(&y)
                && (x as i32 - 108).abs() + (y as i32 - 100).abs() < 47
            {
                s = Concrete;
            }
            let h = (14. - (a - 45.).hypot(b - 19.) * 0.31).max(0.) as u8;
            t.terrain[y * WIDTH + x] = (h << 4) | s as u8;
        }
    }
    let route = [
        (65., 101.),
        (123., 101.),
        (162., 90.),
        (170., 54.),
        (156., 26.),
        (131., 29.),
        (96., 51.),
        (66., 29.),
        (40., 23.),
        (20., 44.),
        (22., 77.),
    ];
    ribbon(&mut t, &route, |i| {
        if (6..8).contains(&i) { Dirt } else { Asphalt }
    });
    // The full four-wide grid sits on a level starting straight.
    for y in 92..=109 {
        t.terrain[y * WIDTH + 62..y * WIDTH + 124].fill(Asphalt as u8);
    }
    for x in (74..=134).step_by(4) {
        t.objects.push(object(x, 111, Barrier));
    }
    crowds(&mut t, &route);
    forest(&mut t, Grass);
    t
}

/// A clockwise winter circuit with a snowbound pass, gravel hairpin and frozen infield.
pub fn north_pass() -> Track {
    use Prop::*;
    use Surface::*;

    let mut t = Track {
        layout: Layout::Classic,
        name: "North Pass".into(),
        laps: 4,
        start: p(96, 24),
        direction: 0,
        gates: vec![
            gate(156, 36, 164, 20),
            gate(159, 88, 175, 98),
            gate(110, 98, 122, 84),
            gate(86, 53, 86, 71),
            gate(45, 94, 51, 112),
            gate(15, 42, 31, 50),
        ],
        objects: vec![
            object(86, 9, Pit),
            object(100, 9, Pit),
            object(114, 9, Pit),
            object(119, 42, Stand),
            object(133, 42, Stand),
            object(42, 59, House),
            object(53, 54, House),
            object(58, 65, House),
        ],
        terrain: vec![0; WIDTH * HEIGHT],
        hills: Vec::new(),
    };
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let (a, b) = (x as f32, y as f32);
            let d = (a - 134.).hypot((b - 68.) * 1.17);
            let ground = if d < 15. {
                Water
            } else if d < 17. {
                Sand
            } else if (7..25).contains(&y) && (58..128).contains(&x) {
                Concrete
            } else {
                Snow
            };
            let h = (15. - (a - 26.).hypot(b - 90.) * 0.32).max(0.) as u8;
            t.terrain[y * WIDTH + x] = (h << 4) | ground as u8;
        }
    }
    let route = [
        (57., 24.),
        (125., 24.),
        (160., 28.),
        (173., 56.),
        (167., 93.),
        (139., 105.),
        (116., 91.),
        (86., 62.),
        (48., 103.),
        (21., 91.),
        (23., 46.),
    ];
    ribbon(&mut t, &route, |i| match i {
        3..=4 => Gravel,
        6 => Dirt,
        8 => Concrete,
        _ => Asphalt,
    });
    for y in 15..=33 {
        t.terrain[y * WIDTH + 60..y * WIDTH + 124].fill(Asphalt as u8);
    }
    for x in (78..=116).step_by(4) {
        t.objects.push(object(x, 15, Barrier));
    }
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            let a = x as f32;
            let b = y as f32;
            let tile = &mut t.terrain[y * WIDTH + x];
            if (a - 116.).hypot(b - 84.) < 5. {
                *tile = Mud as u8;
            }
            if (a - 161.).hypot(b - 39.) < 4. {
                *tile = Oil as u8;
            }
        }
    }
    crowds(&mut t, &route);
    forest(&mut t, Snow);
    // Keep a clear run at both ramps across the infield lake.
    t.objects
        .retain(|o| o.kind != Tree || o.at.x.abs_diff(134) > 26 || o.at.y.abs_diff(68) > 9);
    t.objects.push(object(134, 68, Bridge));
    t
}

pub(crate) fn centerline(route: &[(f32, f32)], i: usize, u: f32) -> (f32, f32) {
    let at = |j: usize| route[(j + route.len() - 1) % route.len()];
    let spline = |a: f32, b: f32, c: f32, d: f32| {
        b + 0.5 * u * ((c - a) + u * ((2. * a - 5. * b + 4. * c - d) + u * (3. * (b - c) + d - a)))
    };
    let (a, b, c, d) = (at(i), at(i + 1), at(i + 2), at(i + 3));
    (spline(a.0, b.0, c.0, d.0), spline(a.1, b.1, c.1, d.1))
}

pub(crate) fn ribbon(t: &mut Track, route: &[(f32, f32)], material: impl Fn(usize) -> Surface) {
    let pitch = t.layout.pitch() as f32;
    let radius = if t.layout == Layout::Grand { 18. } else { 9.6 };
    for i in 0..route.len() {
        for step in 0..80 {
            let u = step as f32 / 80.;
            let (x, y) = centerline(route, i, u);
            let (x, y) = (x / pitch, y / pitch);
            for j in (y as usize).saturating_sub(10)..=(y as usize + 10).min(t.layout.rows() - 1) {
                for k in
                    (x as usize).saturating_sub(10)..=(x as usize + 10).min(t.layout.columns() - 1)
                {
                    if (k as f32 - x).hypot(j as f32 - y) < radius / pitch {
                        let ground = material(i);
                        let v = &mut t.terrain[j * t.layout.columns() + k];
                        *v = (*v & 240) | ground as u8;
                    }
                }
            }
        }
    }
}

/// Line the outside of each bend with fans in two staggered rows past the curb.
/// Running wide through them costs speed and leaves red tire marks.
pub(crate) fn crowds(t: &mut Track, route: &[(f32, f32)]) {
    let road = if t.layout == Layout::Grand { 18. } else { 9.6 };
    let n = route.len();
    let line: Vec<_> = (0..n * 40)
        .map(|k| centerline(route, k / 40, (k % 40) as f32 / 40.))
        .collect();
    let fan = |t: &mut Track, x: f32, y: f32| {
        let clear = line.iter().all(|(u, v)| (u - x).hypot(v - y) > road + 1.5);
        if clear {
            fan(t, x, y);
        }
    };
    for (i, &(x, y)) in route.iter().enumerate() {
        let a = centerline(route, (i + n - 1) % n, 0.8);
        let b = centerline(route, i, 0.2);
        let (ox, oy) = (x - (a.0 + b.0) * 0.5, y - (a.1 + b.1) * 0.5);
        let bend = ox.hypot(oy);
        if bend >= 1.5 {
            let (ox, oy) = (ox / bend, oy / bend);
            // Most fans gather where cars run wide, a few watch from the apex.
            for (side, span) in [(1., 3i32), (-1., 1)] {
                for k in -span..=span {
                    let row = side * (road + if k % 2 == 0 { 2.8 } else { 4.2 });
                    let along = k as f32 * 2.3;
                    fan(t, x + ox * row - oy * along, y + oy * row + ox * along);
                }
            }
        }
        // And a small group on each side halfway down the following straight.
        let (mx, my) = centerline(route, i, 0.5);
        let (nx, ny) = centerline(route, i, 0.52);
        let (dx, dy) = (nx - mx, ny - my);
        let len = dx.hypot(dy).max(0.001);
        let (dx, dy) = (dx / len, dy / len);
        for side in [-1., 1.] {
            let (sx, sy) = (-dy * side * (road + 3.2), dx * side * (road + 3.2));
            for k in -1..=1 {
                let along = k as f32 * 2.4;
                fan(t, mx + sx + dx * along, my + sy + dy * along);
            }
        }
    }
}

fn fan(t: &mut Track, x: f32, y: f32) {
    use Surface::*;
    let l = t.layout;
    if x < 3.
        || y < 3.
        || x > l.width() as f32 - 3.
        || y > l.height() as f32 - 3.
        || t.objects.len() >= MAX_OBJECTS
        || ![-1., 0., 1.].iter().all(|dx| {
            [-1., 0., 1.]
                .iter()
                .all(|dy| !matches!(surface(t, x + dx, y + dy), Water | Asphalt | Concrete | Oil))
        })
        || t.objects
            .iter()
            .any(|o| distance(o.at, x, y) < radius(o.kind) + 1.8)
    {
        return;
    }
    let look = (x as u32 * 7 + y as u32 * 13) % ROTATIONS as u32;
    t.objects.push(Object {
        at: p(x.round() as u16, y.round() as u16),
        kind: Prop::Spectator,
        turns: look as u8,
    });
}

pub(crate) fn forest(t: &mut Track, ground: Surface) {
    let mut seed = 43u32;
    let grand = t.layout == Layout::Grand;
    // Fans don't count against the tree budget.
    let limit = 275
        + t.objects
            .iter()
            .filter(|o| o.kind == Prop::Spectator)
            .count();
    for _ in 0..600 {
        if t.objects.len() >= limit {
            break;
        }
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let q = p(
            4 + ((seed >> 8) % (t.layout.width() as u32 - 8)) as u16,
            8 + ((seed >> 20) % (t.layout.height() as u32 - 12)) as u16,
        );
        let (x, y) = (q.x as f32, q.y as f32);
        if grand && (y - 674.).abs() < 55. && (420. ..1000.).contains(&x) {
            continue;
        }
        if [(0., 0.), (5., 0.), (-5., 0.), (0., -5.), (0., 5.)]
            .iter()
            .all(|(a, b)| surface(t, x + a, y + b) == ground)
            && t.objects
                .iter()
                .all(|o| distance(o.at, x, y) > radius(o.kind) + 3.)
        {
            t.objects.push(object(q.x, q.y, Prop::Tree));
        }
    }
}

pub(crate) const COAST: &[(f32, f32)] = &[
    (450., 674.),
    (750., 674.),
    (960., 674.),
    (1200., 580.),
    (1390., 330.),
    (1340., 122.),
    (1090., 110.),
    (970., 260.),
    (830., 350.),
    (690., 290.),
    (550., 140.),
    (330., 82.),
    (150., 160.),
    (195., 320.),
    (110., 480.),
    (210., 625.),
];

/// The mountain the dirt road of Coast Run climbs over, clear of the bay and the start.
fn headland(layout: Layout) -> Vec<u8> {
    let (columns, rows) = layout.hill_grid();
    (0..columns * rows)
        .map(|i| {
            let (x, y) = ((i % columns * HILL_PITCH), (i / columns * HILL_PITCH));
            let d = (x as f32 - 300.).hypot(y as f32 - 270.) / 300.;
            let height = 36. * (1. - d * d).max(0.).powi(2);
            (height / HILL_STEP).round() as u8
        })
        .collect()
}

/// Long straights along the coast with a dirt switchback through the hills.
pub fn coast_run() -> Track {
    use Prop::*;
    use Surface::*;
    let layout = Layout::Grand;
    let mut t = Track {
        layout,
        name: "Coast Run".into(),
        laps: 2,
        start: p(750, 674),
        direction: 0,
        terrain: vec![0; layout.cells()],
        hills: headland(layout),
        gates: vec![
            gate(1180, 556, 1220, 604),
            gate(1360, 326, 1420, 334),
            gate(1090, 78, 1090, 142),
            gate(806, 331, 854, 369),
            gate(530, 165, 570, 115),
            gate(170, 186, 130, 134),
            gate(80, 480, 140, 480),
            gate(444, 704, 456, 644),
        ],
        objects: vec![
            object(710, 716, Pit),
            object(750, 716, Pit),
            object(790, 716, Pit),
        ],
    };
    for j in 0..layout.rows() {
        for i in 0..layout.columns() {
            let (x, y) = ((2 * i) as f32, (2 * j) as f32);
            let d = ((x - 794.) * 0.62).hypot(y + 50.) + 7. * (x * 0.04).sin();
            let shore = (y - 690.) + 0.8 * (x - 1220.) + 9. * (x * 0.06).sin();
            let s = if d < 202. || shore > 100. && x > 1000. {
                Water
            } else if d < 224. || shore > 75. && x > 1000. {
                Sand
            } else if (625. ..880.).contains(&x) && (670. ..732.).contains(&y) {
                Concrete
            } else {
                Grass
            };
            let h = (15. - (x - 350.).hypot(y - 160.) * 0.055).max(0.) as u8;
            t.terrain[j * layout.columns() + i] = (h << 4) | s as u8;
        }
    }
    ribbon(&mut t, COAST, |i| match i {
        9..=11 => Dirt,
        13 => Gravel,
        _ => Asphalt,
    });
    for x in (668..=831).step_by(4) {
        t.objects.push(object(x, 697, Barrier));
    }
    for x in (650..850).step_by(16) {
        t.objects.push(object(x, 638, Stand));
    }
    crowds(&mut t, COAST);
    forest(&mut t, Grass);
    t
}

/// The default circuit. A coastal straight opens onto two sweeping bends,
/// then a dirt climb and a short gravel section on the return to the harbor.
pub fn harbor_loop() -> Track {
    use Prop::*;
    use Surface::*;
    let layout = Layout::Standard;
    let mut t = Track {
        layout,
        name: "Harbor Loop".into(),
        laps: 3,
        start: p(150, 124),
        direction: 0,
        terrain: vec![0; layout.cells()],
        hills: Vec::new(),
        gates: vec![
            gate(222, 92, 238, 116),
            gate(262, 58, 290, 62),
            gate(224, 8, 224, 36),
            gate(166, 53, 166, 81),
            gate(90, 37, 100, 11),
            gate(45, 50, 17, 54),
            gate(47, 114, 67, 94),
        ],
        objects: vec![
            object(134, 141, Pit),
            object(150, 141, Pit),
            object(166, 141, Pit),
            object(125, 106, Stand),
            object(140, 106, Stand),
            object(155, 106, Stand),
            object(172, 103, House),
            object(181, 100, House),
        ],
    };
    for (i, tile) in t.terrain.iter_mut().enumerate() {
        let (x, y) = ((i % layout.width()) as f32, (i / layout.width()) as f32);
        let bay = ((x - 161.) * 0.67).hypot(y + 9.) + 2. * (x * 0.28).sin();
        let coast = 170. - y - (x - 225.) * 0.83 + 1.8 * (x * 0.2).sin();
        let ground = if bay < 43. || coast < 0. {
            Water
        } else if bay < 48. || coast < 5. {
            Sand
        } else if (104. ..196.).contains(&x) && (124. ..148.).contains(&y) {
            Concrete
        } else {
            Grass
        };
        let hill = (12. - (x - 72.).hypot(y - 18.) * 0.22).max(0.) as u8;
        *tile = (hill << 4) | ground as u8;
    }
    let route = [
        (90., 124.),
        (178., 124.),
        (230., 104.),
        (276., 60.),
        (265., 25.),
        (224., 22.),
        (195., 46.),
        (166., 67.),
        (136., 56.),
        (95., 24.),
        (52., 19.),
        (31., 52.),
        (34., 81.),
        (57., 104.),
    ];
    ribbon(&mut t, &route, |i| match i {
        8..=10 => Dirt,
        12 => Gravel,
        _ => Asphalt,
    });
    for x in (126..=174).step_by(4) {
        t.objects.push(object(x, 134, Barrier));
    }
    crowds(&mut t, &route);
    forest(&mut t, Grass);
    t
}
