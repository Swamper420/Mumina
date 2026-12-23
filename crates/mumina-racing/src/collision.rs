//! Rigid contact between car bodies, scenery and the edge of the map. Motion is replayed in
//! short sub-steps so closing speeds of several metres per tick neither pass through nor
//! come out on the wrong side.
use super::body::{BODY_REACH, Body, Contact, Vec2, cross, dot};
use super::{
    CAR_LENGTH, CAR_WIDTH, Motion, crowd::Index, damage::crumple, deck, elevation, radius,
};
use mumina_protocol::racing::{Car, HZ, MAX_DRIVERS, Prop, Track};

const DT: f32 = 1. / HZ as f32;
/// Furthest a car moves between contact checks.
const STEP: f32 = 0.25;
/// Contacts share cars in a pack, so go round a few times per sub-step.
const PASSES: usize = 4;
/// Resistance to spinning of a uniform rectangle, per unit of mass.
const INERTIA: f32 = (CAR_LENGTH * CAR_LENGTH + CAR_WIDTH * CAR_WIDTH) / 12.;
/// Sideways grip of bodywork on bodywork, as a share of the impact.
const SCRAPE: f32 = 0.22;
/// Hits slower than this turn the car proportionally less, so a nudge isn't a spin.
const FIRM: f32 = 9.;
/// Contact never spins a car faster than this, in radians per second.
const MAX_SPIN: f32 = 4.5;

fn active(c: &Car) -> bool {
    c.sinking == 0 && c.finished.is_none()
}

pub(super) fn resolve(t: &Track, index: &Index, cars: &mut [Car], motion: &mut [Motion]) {
    // Replay only cars that have something within reach. Everyone else keeps the exact
    // position driving gave them.
    let mut replay = [false; MAX_DRIVERS];
    let mut fastest = 0f32;
    for i in 0..cars.len().min(MAX_DRIVERS) {
        let (c, m) = (&cars[i], &motion[i]);
        if !active(c) || c.service > 0 {
            continue;
        }
        let speed = m.vx.hypot(m.vy);
        let reach = BODY_REACH + speed * DT;
        replay[i] = !index.near(c.x, c.y).is_empty()
            || !index.near(c.x - m.vx * DT, c.y - m.vy * DT).is_empty()
            || c.x.min(c.y) < reach
            || c.x > t.layout.width() as f32 - reach
            || c.y > t.layout.height() as f32 - reach
            || cars
                .iter()
                .zip(motion.iter())
                .enumerate()
                .any(|(j, (o, n))| {
                    let gap = reach + BODY_REACH + n.vx.hypot(n.vy) * DT;
                    j != i && active(o) && (c.x - o.x).hypot(c.y - o.y) < gap
                });
        if replay[i] {
            fastest = fastest.max(speed);
        }
    }
    if !replay.contains(&true) {
        return;
    }
    let steps = (fastest * DT / STEP).ceil().clamp(1., 16.);
    let advance = |cars: &mut [Car], motion: &[Motion], dt: f32| {
        for ((c, m), _) in cars.iter_mut().zip(motion).zip(replay).filter(|(_, r)| *r) {
            c.x += m.vx * dt;
            c.y += m.vy * dt;
        }
    };
    advance(cars, motion, -DT);
    for _ in 0..steps as usize {
        advance(cars, motion, DT / steps);
        for _ in 0..PASSES {
            let mut touched = false;
            for i in 1..cars.len() {
                let (left, right) = cars.split_at_mut(i);
                let (before, after) = motion.split_at_mut(i);
                for (a, ma) in left.iter_mut().zip(before) {
                    touched |= pair(t, a, ma, &mut right[0], &mut after[0]);
                }
            }
            for (c, m) in cars.iter_mut().zip(motion.iter_mut()) {
                if active(c) && c.service == 0 {
                    touched |= scenery(t, index, c, m);
                }
            }
            if !touched {
                break;
            }
        }
    }
}

/// Whether two touching cars are on different levels. Each is measured from the road under
/// it, or a car would drive into the one ahead on a steep hill.
fn stacked(t: &Track, a: &Car, b: &Car) -> bool {
    let level = |c: &Car| {
        let raised = a.on_bridge && b.on_bridge;
        let deck = if raised { deck(t, c.x, c.y) } else { None };
        c.z - elevation(t, c.x, c.y) - deck.unwrap_or_default()
    };
    (level(a) - level(b)).abs() > 1.5
}

fn pair(t: &Track, a: &mut Car, ma: &mut Motion, b: &mut Car, mb: &mut Motion) -> bool {
    let apart = (a.x - b.x).abs().max((a.y - b.y).abs());
    if apart >= 2. * BODY_REACH || !active(a) || !active(b) || (a.service > 0 && b.service > 0) {
        return false;
    }
    let body = |c: &Car| Body::new((c.x, c.y, c.heading));
    let Some(hit) = body(a).body(&body(b)) else {
        return false;
    };
    if stacked(t, a, b) {
        return false;
    }
    let (n, arm) = (hit.normal, hit.arm);
    let other = (arm.0 + a.x - b.x, arm.1 + a.y - b.y);
    // Equal masses, except that a car on the jacks stays fixed.
    let (share, blow) = if a.service > 0 {
        (0., strike(mb, other, None, (-n.0, -n.1)))
    } else if b.service > 0 {
        (1., strike(ma, arm, None, n))
    } else {
        (0.5, strike(ma, arm, Some((mb, other)), n))
    };
    for (c, m, f, n, arm) in [
        (a, ma, share, n, arm),
        (b, mb, 1. - share, (-n.0, -n.1), other),
    ] {
        m.impact = m.impact.max(blow.closing);
        // The crew's jacks and barriers look after the car they work on.
        if c.service == 0 {
            crumple(c, m, blow.push, n, arm);
        }
        c.x += f * hit.depth * n.0;
        c.y += f * hit.depth * n.1;
    }
    true
}

/// How hard a contact was.
#[derive(Default)]
struct Blow {
    /// How fast the two centres were closing.
    closing: f32,
    /// Change of speed it gave each car along the normal. Repeated contact within one crash
    /// adds up to the whole, where the closing speed would count twice.
    push: f32,
}

/// Exchange momentum at a contact point: bounce along the normal `n`, which points into
/// `a`, and scrape across it. `None` is something that doesn't budge.
fn strike(a: &mut Motion, arm: Vec2, b: Option<(&mut Motion, Vec2)>, n: Vec2) -> Blow {
    let at = |m: &Motion, r: Vec2| (m.vx - m.yaw * r.1, m.vy + m.yaw * r.0);
    let (mut rel, mut linear) = (at(a, arm), (a.vx, a.vy));
    if let Some((m, r)) = &b {
        let v = at(m, *r);
        rel = (rel.0 - v.0, rel.1 - v.1);
        linear = (linear.0 - m.vx, linear.1 - m.vy);
    }
    let closing = -dot(rel, n);
    if closing <= 0. {
        return Blow::default();
    }
    let spin = (closing / FIRM).min(1.) / INERTIA;
    // How easily the contact point gives way in one direction.
    let give = |d: Vec2| {
        let one = |r: Vec2| 1. + cross(r, d).powi(2) * spin;
        one(arm) + b.as_ref().map_or(0., |(_, r)| one(*r))
    };
    // Crumpling absorbs hard hits; resting contact shouldn't bounce at all.
    let bounce = if closing < 1. {
        0.
    } else {
        0.4 / (1. + closing / 40.)
    };
    let push = (1. + bounce) * closing / give(n);
    let side = (-n.1, n.0);
    let scrape = (-dot(rel, side) / give(side)).clamp(-SCRAPE * push, SCRAPE * push);
    let impulse = (push * n.0 + scrape * side.0, push * n.1 + scrape * side.1);
    let apply = |m: &mut Motion, r: Vec2, f: f32| {
        m.vx += f * impulse.0;
        m.vy += f * impulse.1;
        let limit = m.yaw.abs().max(MAX_SPIN);
        let kick = f * cross(r, impulse) * spin;
        m.yaw = (m.yaw + kick).clamp(-limit, limit);
        m.shake(kick);
    };
    apply(a, arm, 1.);
    if let Some((m, r)) = b {
        apply(m, r, -1.);
    }
    Blow {
        closing: (-dot(linear, n)).max(0.),
        push,
    }
}

/// Push a car out of something solid.
fn repel(c: &mut Car, m: &mut Motion, hit: Contact) {
    c.x += hit.depth * hit.normal.0;
    c.y += hit.depth * hit.normal.1;
    let blow = strike(m, hit.arm, None, hit.normal);
    m.impact = m.impact.max(blow.closing);
    crumple(c, m, blow.push, hit.normal, hit.arm);
}

fn scenery(t: &Track, index: &Index, c: &mut Car, m: &mut Motion) -> bool {
    let mut touched = false;
    for &i in index.near(c.x, c.y) {
        let o = &t.objects[i as usize];
        if matches!(o.kind, Prop::Pit | Prop::Bridge | Prop::Spectator) {
            continue;
        }
        let (x, y) = (o.at.x as f32, o.at.y as f32);
        let r = radius(o.kind);
        if (c.x - x).abs().max((c.y - y).abs()) > r + BODY_REACH {
            continue;
        }
        // Low barriers can be cleared on a jump or crossed on a raised deck.
        if o.kind == Prop::Barrier && c.z > elevation(t, x, y) + 1.2 {
            continue;
        }
        if let Some(hit) = Body::new((c.x, c.y, c.heading)).disc((x, y), r) {
            repel(c, m, hit);
            touched = true;
        }
    }
    let (w, h) = (t.layout.width() as f32, t.layout.height() as f32);
    if c.x.min(c.y).min(w - c.x).min(h - c.y) >= BODY_REACH {
        return touched;
    }
    // Each side of the map as an inward normal and its offset along it.
    for (normal, edge) in [
        ((1., 0.), 0.),
        ((-1., 0.), -w),
        ((0., 1.), 0.),
        ((0., -1.), -h),
    ] {
        let body = Body::new((c.x, c.y, c.heading));
        let extent = body.extent(normal);
        let depth = edge + extent - dot((c.x, c.y), normal);
        if depth <= 0. {
            continue;
        }
        // Every corner over the edge takes part, so a flat side stays flat.
        let (mut arm, mut n) = ((0., 0.), 0.);
        for p in body.corners() {
            if dot(p, normal) + extent <= depth.max(0.02) {
                arm = (arm.0 + p.0, arm.1 + p.1);
                n += 1.;
            }
        }
        let arm = (arm.0 / f32::max(n, 1.), arm.1 / f32::max(n, 1.));
        repel(c, m, Contact { normal, depth, arm });
        touched = true;
    }
    touched
}
