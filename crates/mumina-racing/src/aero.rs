//! Wings, drag and the air behind other cars.
//!
//! Coefficients are accelerations per (m/s)² on a car with half a tank, so `k * v²` adds
//! directly to the other forces in `driving`.
use crate::{driving, elevation};
use mumina_protocol::racing::*;

/// Share of drag a full slipstream removes.
pub(super) const TOW: f32 = 0.37;
/// Share of front and rear downforce lost in the worst turbulence. The nose sits lower in
/// the wake and loses more, so a follower understeers.
pub(super) const DIRTY: (f32, f32) = (0.55, 0.22);
const TOW_LENGTH: f32 = 45.;
const DIRTY_LENGTH: f32 = 25.;
/// How quickly the wake builds and fades around a car, per tick.
const SETTLE: f32 = 0.12;

/// Drag and downforce of a complete build.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Aero {
    pub drag: f32,
    pub front: f32,
    pub rear: f32,
}

/// A wing hangs outside the wheelbase, so it works as a lever: this share of its downforce
/// comes off the axle at the other end. One big wing alone lifts the far axle at speed.
const LEVER: f32 = 0.55;

/// (drag, downforce). More bite always costs more drag, and the last bit costs the most.
fn spoiler(s: Spoiler) -> (f32, f32) {
    match s {
        Spoiler::None => (0., 0.),
        Spoiler::Lip => (0.8e-5, 0.45e-3),
        Spoiler::LowDrag => (1.6e-5, 0.90e-3),
        Spoiler::Ducktail => (2.6e-5, 1.30e-3),
        Spoiler::GtWing => (5.4e-5, 2.40e-3),
        Spoiler::SwanNeck => (7.4e-5, 3.05e-3),
        Spoiler::Biplane => (11.5e-5, 3.90e-3),
    }
}

fn front_wing(w: FrontWing) -> (f32, f32) {
    match w {
        FrontWing::None => (0., 0.),
        FrontWing::LowDrag => (0.9e-5, 0.60e-3),
        FrontWing::Splitter => (1.9e-5, 1.15e-3),
        FrontWing::Canards => (3.3e-5, 1.85e-3),
        FrontWing::HighDownforce => (6.8e-5, 3.60e-3),
    }
}

pub(super) fn package(paint: &Paint) -> Aero {
    // Bodywork alone: drag, front and rear downforce.
    let (drag, front, rear) = match paint.model {
        Model::Korolla => (42.5e-5, 0.40e-3, 0.44e-3),
        Model::Nauris => (44.5e-5, 0.46e-3, 0.52e-3),
        Model::Vipera => (40.5e-5, 0.50e-3, 0.56e-3),
        Model::Brawler => (49.0e-5, 0.38e-3, 0.40e-3),
    };
    let (rear_drag, tail) = spoiler(paint.spoiler);
    let (front_drag, nose) = front_wing(paint.front_wing);
    Aero {
        drag: drag + rear_drag + front_drag,
        front: front + (1. + LEVER) * nose - LEVER * tail,
        rear: rear + (1. + LEVER) * tail - LEVER * nose,
    }
}

/// What a build can do, measured from the same numbers the simulation drives with.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stats {
    /// Flat-out speed on asphalt with half a tank, in m/s.
    pub top_speed: f32,
    /// Seconds from rest to 100 km/h.
    pub sprint: f32,
    /// Peak cornering at 180 km/h in clean air on fresh tires, in m/s².
    pub cornering: f32,
    /// Share of the grip on the front axle at `FAST`, 0–1. Around 0.48 is neutral.
    pub balance: f32,
    /// How readily the tail comes round, 1 being an average car.
    pub drift: f32,
}

/// Speed at which the wings settle whether a car understeers or oversteers, in m/s.
const FAST: f32 = 300. / 3.6;

pub fn stats(paint: Paint) -> Stats {
    let paint = paint.normalized();
    let (front, rear) = driving::grip_at(&paint, 50.);
    let (nose, tail) = driving::grip_at(&paint, FAST);
    Stats {
        top_speed: driving::top_speed(&paint),
        sprint: driving::sprint(&paint, 100. / 3.6),
        // The weaker axle sets the limit.
        cornering: 2. * front.min(rear),
        balance: nose / (nose + tail),
        drift: driving::spec(&paint).drift,
    }
}

/// How much `follower` feels the air behind `leader`, as (slipstream, turbulence).
fn wake(follower: &Car, leader: &Car) -> (f32, f32) {
    let (s, c) = leader.heading.sin_cos();
    let (dx, dy) = (leader.x - follower.x, leader.y - follower.y);
    let gap = dx * c + dy * s;
    if !(1. ..TOW_LENGTH).contains(&gap) || (follower.heading - leader.heading).cos() < 0.86 {
        return (0., 0.);
    }
    let aside = (dy * c - dx * s).abs();
    let moving = ((leader.speed - 18.) / 30.).clamp(0., 1.);
    // Flat in the middle, gone at the edge. The disturbed air spreads as it trails.
    let within = |half: f32| ((1. - aside / half) * 1.6).clamp(0., 1.);
    let fade = |length: f32| (1. - ((gap - 6.) / (length - 6.)).max(0.)).max(0.);
    let a = package(&leader.paint);
    // Bodywork alone stirs up half as much air as the largest wings.
    let wings = 0.5 + 0.5 * ((a.front + a.rear - 0.8e-3) / 7.5e-3).clamp(0., 1.);
    (
        moving * within(2.4 + 0.035 * gap) * fade(TOW_LENGTH),
        moving * wings * within(3.2 + 0.10 * gap) * fade(DIRTY_LENGTH),
    )
}

/// Set every car's `draft` and `dirty_air` from the cars ahead of it.
pub(super) fn wakes(t: &Track, cars: &mut [Car]) {
    // Air follows the hills, so compare heights above the ground.
    let mut above = [0.; MAX_DRIVERS];
    for (h, c) in above.iter_mut().zip(cars.iter()) {
        *h = c.z - elevation(t, c.x, c.y);
    }
    let clear = |c: &Car| {
        c.finished.is_none() && c.sinking == 0 && c.service == 0 && c.pit.is_none() && !c.airborne
    };
    for i in 0..cars.len() {
        let (mut still, mut calm) = (1., 1.);
        if clear(&cars[i]) {
            for (j, leader) in cars.iter().enumerate() {
                if i != j && clear(leader) && (above[i] - above[j]).abs() <= 1.5 {
                    let (tow, dirt) = wake(&cars[i], leader);
                    still *= 1. - tow;
                    calm *= 1. - dirt;
                }
            }
        }
        let c = &mut cars[i];
        let settle = |old: f32, new: f32| {
            let next = old + (new - old) * SETTLE;
            if new == 0. && next < 0.005 { 0. } else { next }
        };
        c.draft = settle(c.draft, 1. - still);
        c.dirty_air = settle(c.dirty_air, 1. - calm);
    }
}
