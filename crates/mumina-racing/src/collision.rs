//! Two overlapping discs cover the front and rear of each car. Resolve penetration
//! immediately so fast impacts and stationary queues do not turn into pass-throughs.
use super::{AXLE_OFFSET, CAR_RADIUS, Motion, axles, crowd::Index, elevation, radius};
use mumina_protocol::racing::{Car, Prop, Track};

pub(super) fn resolve(t: &Track, index: &Index, cars: &mut [Car], motion: &mut [Motion]) {
    // A second pass handles compression in a pack or against a wall.
    for _ in 0..2 {
        for i in 0..cars.len() {
            let (left, right) = cars.split_at_mut(i);
            let (before, after) = motion.split_at_mut(i);
            let b = &mut right[0];
            if b.sinking > 0 || b.finished.is_some() {
                continue;
            }
            for (a, ma) in left.iter_mut().zip(before) {
                if (a.z - b.z).abs() > 1.5
                    || a.sinking > 0
                    || a.finished.is_some()
                    || (a.service > 0 && b.service > 0)
                {
                    continue;
                }
                pair(a, ma, b, &mut after[0]);
            }
        }
        for (c, m) in cars.iter_mut().zip(motion.iter_mut()) {
            if c.sinking == 0 && c.finished.is_none() && c.service == 0 {
                scenery(t, index, c, m);
            }
        }
    }
}

fn normal(dx: f32, dy: f32, d: f32) -> (f32, f32) {
    if d < 0.001 {
        (1., 0.)
    } else {
        (dx / d, dy / d)
    }
}

fn pair(a: &mut Car, ma: &mut Motion, b: &mut Car, mb: &mut Motion) {
    let (dx, dy) = (a.x - b.x, a.y - b.y);
    if dx.abs().max(dy.abs()) >= 2. * (AXLE_OFFSET + CAR_RADIUS) {
        return;
    }
    let mut closest = (dx, dy);
    let mut squared = (2. * CAR_RADIUS).powi(2);
    let mut hit = false;
    let other = axles(b.heading);
    for (x, y) in axles(a.heading) {
        for (u, v) in other {
            let (sx, sy) = (dx + x - u, dy + y - v);
            let d2 = sx * sx + sy * sy;
            if d2 < squared {
                squared = d2;
                closest = (sx, sy);
                hit = true;
            }
        }
    }
    if !hit {
        return;
    }
    let d = squared.sqrt();
    let (nx, ny) = normal(closest.0, closest.1, d);
    let depth = 2. * CAR_RADIUS - d;
    let closing = ((mb.vx - ma.vx) * nx + (mb.vy - ma.vy) * ny).max(0.);
    // Equal masses, except that a car on the jacks stays fixed.
    let share = if a.service > 0 {
        0.
    } else if b.service > 0 {
        1.
    } else {
        0.5
    };
    let impulse = 1.36 * closing;
    for (c, m, f) in [(a, ma, share), (b, mb, share - 1.)] {
        m.impact = m.impact.max(closing);
        c.x += f * depth * nx;
        c.y += f * depth * ny;
        m.vx += f * impulse * nx;
        m.vy += f * impulse * ny;
    }
}

fn scenery(t: &Track, index: &Index, c: &mut Car, m: &mut Motion) {
    let offsets = axles(c.heading);
    for &i in index.near(c.x, c.y) {
        let o = &t.objects[i as usize];
        let (p, k) = (&o.at, &o.kind);
        if matches!(k, Prop::Pit | Prop::Bridge | Prop::Spectator) {
            continue;
        }
        let r = radius(*k) + CAR_RADIUS;
        if (c.x - p.x as f32).abs() > r + AXLE_OFFSET {
            continue;
        }
        // Low barriers can be cleared on a jump or crossed on a raised deck.
        if *k == Prop::Barrier && c.z > elevation(t, p.x as f32, p.y as f32) + 1.2 {
            continue;
        }
        for (x, y) in offsets {
            let (dx, dy) = (c.x + x - p.x as f32, c.y + y - p.y as f32);
            if dx * dx + dy * dy < r * r {
                let d = dx.hypot(dy);
                let (nx, ny) = normal(dx, dy, d);
                c.x += (r - d) * nx;
                c.y += (r - d) * ny;
                let impulse = (m.vx * nx + m.vy * ny).min(0.) * 1.35;
                m.impact = m.impact.max(-impulse / 1.35);
                m.vx -= impulse * nx;
                m.vy -= impulse * ny;
            }
        }
    }
    let mut wall = |p: &mut f32, v: &mut f32, bound: usize, offset: f32| {
        let margin = CAR_RADIUS + offset.abs();
        let clamped = p.clamp(margin, bound as f32 - margin);
        if *p != clamped {
            m.impact = m.impact.max(v.abs());
            *v *= -0.35;
            *p = clamped;
        }
    };
    wall(&mut c.x, &mut m.vx, t.layout.width(), offsets[0].0);
    wall(&mut c.y, &mut m.vy, t.layout.height(), offsets[0].1);
}
