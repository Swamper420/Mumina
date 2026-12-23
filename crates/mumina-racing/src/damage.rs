//! Bent bodywork: which side of the car a blow lands on, what broken bodywork costs, and how
//! long the pit crew needs to straighten it.
use super::{
    Motion,
    body::{HALF_BEAM, HALF_LENGTH, Vec2, cross, dot},
};
use mumina_protocol::racing::{Car, Damage, HZ};

/// A blow that changes the car's speed by less than this, in m/s, only rubs paint.
const NUDGE: f32 = 3.;
/// Percent of one side broken per m/s beyond that. Head-on into a wall at 100 m/s is a wreck.
const CRUMPLE: f32 = 1.;
/// A hit on a corner also reaches round it: at most this share breaks the other side too.
const CORNER: f32 = 0.45;
/// The springs swallow a landing up to this fall speed, about four metres of drop.
const SPRINGS: f32 = 18.;
/// Percent of nose and tail broken per m/s of fall beyond that.
const BELLY: f32 = 1.6;
/// Damage below this many percent is only cosmetic.
const COSMETIC: f32 = 8.;
/// Repairing a complete wreck takes this long.
const WRECK_TICKS: u32 = 3 * HZ;

fn sides(d: &mut Damage) -> [&mut u8; 4] {
    [&mut d.front, &mut d.rear, &mut d.left, &mut d.right]
}

/// Break `percent` of each side. Fractions wait in `Motion` for the next blow.
fn dent(c: &mut Car, m: &mut Motion, percent: [f32; 4]) {
    for ((side, chip), more) in sides(&mut c.damage)
        .into_iter()
        .zip(&mut m.chips)
        .zip(percent)
    {
        *chip += more;
        *side = (f32::from(*side) + chip.floor()).min(100.) as u8;
        *chip = chip.fract();
    }
}

/// A blow of `push` m/s along the unit direction `n` into the car, at `arm` from its centre.
pub(super) fn crumple(c: &mut Car, m: &mut Motion, push: f32, n: Vec2, arm: Vec2) {
    let hurt = (push - NUDGE) * CRUMPLE;
    if hurt <= 0. {
        return;
    }
    let (s, co) = c.heading.sin_cos();
    let u = (co, s);
    let (along, across) = (dot(n, u), cross(u, n));
    let reach = |arm: f32, half: f32| (arm / half).clamp(-1., 1.);
    let (nose, right) = (
        reach(dot(arm, u), HALF_LENGTH),
        reach(cross(u, arm), HALF_BEAM),
    );
    // How square the blow is to the ends and to the flanks adds up to one.
    let (ends, flanks) = (along * along, across * across);
    let spill = |square: f32, at: f32| CORNER * square * at.max(0.).powi(3);
    let on = |hit: bool, square: f32| if hit { square } else { 0. };
    dent(
        c,
        m,
        [
            on(along < 0., ends) + spill(flanks, nose),
            on(along > 0., ends) + spill(flanks, -nose),
            on(across > 0., flanks) + spill(ends, -right),
            on(across < 0., flanks) + spill(ends, right),
        ]
        .map(|share| share * hurt),
    );
}

/// Come down on the wheels at `fall` m/s relative to the ground.
pub(super) fn land(c: &mut Car, m: &mut Motion, fall: f32) {
    let hurt = (fall - SPRINGS) * BELLY;
    if hurt > 0. {
        m.impact = m.impact.max(fall * 0.5);
        dent(c, m, [hurt, hurt, 0., 0.]);
    }
}

/// What the damage leaves of a healthy car. Shares are 1 on a straight one.
#[derive(Clone, Copy, Debug)]
pub(super) struct Toll {
    /// Engine power, through a leaking radiator.
    pub power: f32,
    /// Grip of the front and rear axle on bent suspension.
    pub grip: (f32, f32),
    /// Front and rear downforce.
    pub wings: (f32, f32),
    /// Steering lock.
    pub lock: f32,
    pub drag: f32,
    /// Sideways pull toward the more damaged flank, −1 left to 1 right.
    pub pull: f32,
}

/// Bad enough to want the pits, but even a wreck drives there at about 60 % pace.
pub(super) fn toll(d: Damage) -> Toll {
    let hurt = |v: u8| (f32::from(v) - COSMETIC).max(0.) / (100. - COSMETIC);
    let (front, rear) = (hurt(d.front), hurt(d.rear));
    let (left, right) = (hurt(d.left), hurt(d.right));
    Toll {
        power: (1. - 0.45 * front) * (1. - 0.2 * rear),
        grip: (1. - 0.14 * front, 1. - 0.10 * rear),
        wings: (1. - 0.7 * front, 1. - 0.55 * rear),
        lock: 1. - 0.25 * front,
        drag: 1. + 0.1 * (front + rear + left + right),
        pull: right - left,
    }
}

/// How long the crew works on this much damage. A straight car needs no time at all.
pub(super) fn repair_ticks(d: Damage) -> u16 {
    // Half for the worst side, half for how many there are.
    let work = u32::from(d.worst()) + u32::from(d.total());
    (WRECK_TICKS * work).div_ceil(200) as u16
}

/// What is left of the damage a car came in with, with `left` ticks of repairs to go.
pub(super) fn mended(mut came_in: Damage, left: u16) -> Damage {
    let all = u32::from(repair_ticks(came_in)).max(1);
    for side in sides(&mut came_in) {
        *side = (u32::from(*side) * u32::from(left)).div_ceil(all).min(100) as u8;
    }
    came_in
}
