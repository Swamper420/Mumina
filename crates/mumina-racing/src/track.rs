//! Geometry shared by the authoritative simulation, editor and course renderer.
use mumina_protocol::racing::*;
use std::f32::consts::FRAC_PI_2;

pub const GATE_RADIUS: f32 = 9.;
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
        Prop::Pit => 0.,
    }
}

pub fn grid(t: &Track, i: usize) -> (f32, f32, f32) {
    let a = t.direction as f32 * FRAC_PI_2;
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
    if t.terrain.len() != WIDTH * HEIGHT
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
    if !(1..=12).contains(&t.laps) || t.direction > 3 {
        return Err("Invalid laps or grid direction");
    }
    if !(2..=MAX_GATES).contains(&t.gates.len()) {
        return Err("Place 2–24 checkpoints in driving order");
    }
    let inside = |p: Point| (p.x as usize) < WIDTH && (p.y as usize) < HEIGHT;
    if t.objects.len() > MAX_OBJECTS
        || t.objects.iter().any(|(p, _)| !inside(*p))
        || !inside(t.start)
    {
        return Err("Invalid start or scenery");
    }
    if !t.objects.iter().any(|(_, k)| *k == Prop::Pit) {
        return Err("Place at least one pit crew");
    }
    let blocked = |x, y| {
        t.objects
            .iter()
            .any(|(p, k)| *k != Prop::Pit && distance(*p, x, y) < radius(*k) + CAR_RADIUS)
    };
    for i in 0..MAX_DRIVERS {
        let (x, y, heading) = grid(t, i);
        if x < 2.
            || x > WIDTH as f32 - 2.
            || y < 2.
            || y > HEIGHT as f32 - 2.
            || axles(heading)
                .iter()
                .any(|(dx, dy)| blocked(x + dx, y + dy))
        {
            return Err("Leave space behind the line for all 16 cars");
        }
    }
    for (i, p) in t.gates.iter().enumerate() {
        let (x, y) = (p.x as f32, p.y as f32);
        if !inside(*p)
            || distance(t.start, x, y) < 20.
            || t.gates[..i]
                .iter()
                .any(|q| distance(*q, x, y) < 2. * GATE_RADIUS)
        {
            return Err("Space checkpoints apart and away from the finish");
        }
    }
    Ok(())
}

pub fn cell(t: &Track, x: f32, y: f32) -> u8 {
    t.terrain[(x as usize).min(WIDTH - 1) + (y as usize).min(HEIGHT - 1) * WIDTH]
}

pub fn surface(t: &Track, x: f32, y: f32) -> Surface {
    SURFACES[(cell(t, x, y) & 15) as usize]
}

pub fn elevation(t: &Track, x: f32, y: f32) -> f32 {
    let h = |a, b| (cell(t, a, b) >> 4) as f32;
    let blend = |a: f32, b: f32, f: f32| a + (b - a) * f;
    let row = |b| blend(h(x, b), h(x + 1., b), x.fract().max(0.));
    blend(row(y), row(y + 1.), y.fract().max(0.))
}

fn p(x: u8, y: u8) -> Point {
    Point { x, y }
}

/// Pine Bay. Rounded spline through the apexes, a concrete service lane, lake and forest.
pub fn pine_bay() -> Track {
    use Prop::*;
    use Surface::*;

    let mut t = Track {
        name: "Pine Bay".into(),
        laps: 3,
        start: p(96, 101),
        direction: 0,
        gates: vec![p(162, 90), p(156, 26), p(96, 51), p(40, 23), p(22, 77)],
        objects: vec![
            (p(92, 117), Pit),
            (p(108, 117), Pit),
            (p(124, 117), Pit),
            (p(81, 84), Stand),
            (p(95, 84), Stand),
            (p(109, 84), Stand),
            (p(127, 75), House),
            (p(139, 69), House),
        ],
        terrain: vec![0; WIDTH * HEIGHT],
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
        t.objects.push((p(x, 111), Barrier));
    }
    forest(&mut t, Grass);
    t
}

/// A clockwise winter circuit with a snowbound pass, gravel hairpin and frozen infield.
pub fn north_pass() -> Track {
    use Prop::*;
    use Surface::*;

    let mut t = Track {
        name: "North Pass".into(),
        laps: 4,
        start: p(96, 24),
        direction: 0,
        gates: vec![
            p(160, 28),
            p(167, 93),
            p(116, 91),
            p(86, 62),
            p(48, 103),
            p(23, 46),
        ],
        objects: vec![
            (p(86, 9), Pit),
            (p(100, 9), Pit),
            (p(114, 9), Pit),
            (p(119, 42), Stand),
            (p(133, 42), Stand),
            (p(42, 59), House),
            (p(53, 54), House),
            (p(58, 65), House),
        ],
        terrain: vec![0; WIDTH * HEIGHT],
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
        t.objects.push((p(x, 15), Barrier));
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
    forest(&mut t, Snow);
    t
}

fn ribbon(t: &mut Track, route: &[(f32, f32)], material: impl Fn(usize) -> Surface) {
    for i in 0..route.len() {
        let at = |j: usize| route[(j + route.len() - 1) % route.len()];
        for step in 0..80 {
            let u = step as f32 / 80.;
            let spline = |a: f32, b: f32, c: f32, d: f32| {
                b + 0.5
                    * u
                    * ((c - a) + u * ((2. * a - 5. * b + 4. * c - d) + u * (3. * (b - c) + d - a)))
            };
            let (a, b, c, d) = (at(i), at(i + 1), at(i + 2), at(i + 3));
            let (x, y) = (spline(a.0, b.0, c.0, d.0), spline(a.1, b.1, c.1, d.1));
            for j in (y as usize).saturating_sub(10)..=(y as usize + 10).min(HEIGHT - 1) {
                for k in (x as usize).saturating_sub(10)..=(x as usize + 10).min(WIDTH - 1) {
                    if (k as f32 - x).hypot(j as f32 - y) < 9.6 {
                        let ground = material(i);
                        let v = &mut t.terrain[j * WIDTH + k];
                        *v = (*v & 240) | ground as u8;
                    }
                }
            }
        }
    }
}

fn forest(t: &mut Track, ground: Surface) {
    let mut seed = 43u32;
    for _ in 0..600 {
        seed = seed.wrapping_mul(1664525).wrapping_add(1013904223);
        let q = p(
            4 + ((seed >> 8) % 184) as u8,
            8 + ((seed >> 20) % 116) as u8,
        );
        let (x, y) = (q.x as f32, q.y as f32);
        if [(0., 0.), (5., 0.), (-5., 0.), (0., -5.), (0., 5.)]
            .iter()
            .all(|(a, b)| surface(t, x + a, y + b) == ground)
            && t.objects
                .iter()
                .all(|(r, k)| distance(*r, x, y) > radius(*k) + 3.)
        {
            t.objects.push((q, Prop::Tree));
        }
    }
}
