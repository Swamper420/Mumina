//! Tires and weight on two axles, and the hands on the wheel.
//!
//! Each axle makes its own force from its own slip angle and load, and nothing turns the car
//! except those forces. Understeer, oversteer, spins, lift-off rotation and drifts all come
//! out of the balance between the two ends rather than from rules of their own.
use super::driving::{DT, GRAVITY, Ground, Spec};
use super::{Motion, aero::Aero};
use mumina_protocol::racing::Car;

/// Solve the chassis this many times per tick. Stiff tires at low speed need it.
const STEPS: usize = 4;
const H: f32 = DT / STEPS as f32;
/// From the centre of mass to each axle, in metres.
const ARM: f32 = 1.6;
/// Resistance to turning per unit of mass. Close to `ARM²` would be a road car; less is a
/// nimble one.
const INERTIA: f32 = 2.7;
/// Share of the longitudinal acceleration that moves from one axle to the other.
const PITCH: f32 = 0.11;
/// How quickly the springs take up a change of load, per second.
const SPRINGS: f32 = 14.;
/// Slip angle where the tires bite hardest on asphalt, in radians.
const PEAK_SLIP: f32 = 0.115;
/// Grip lost by a tire that is sliding far past its peak.
const FADE: f32 = 0.24;
/// Rear tires are wider, so a car without wings is stable until something upsets it.
const REAR_BIAS: f32 = 1.07;
/// An axle in the air behind its wing still touches the road with this share of its weight.
const FLOOR: f32 = 0.05;
/// A hard hit bounces the tires off the road: how much grip that costs, and how quickly it
/// comes back, per second. The rear loses more, so counter-steering still helps.
const SHAKEN: (f32, f32) = (0.5, 0.92);
const RECOVER: f32 = 1.2;
/// Slip is measured against at least this much rolling speed.
const CREEP: f32 = 3.;

/// The wheels turn this fast, in rad/s.
const HANDS: f32 = 8.5;
/// The front wheels follow the direction of travel by themselves, like any castered axle.
/// This is what gathers a slide up when the driver lets go.
const CASTER: f32 = 0.9;
/// Extra lock, in radians, to get a slow car turning.
const LEAD: f32 = 0.1;
/// How hard a car bent on one side only pulls that way, m/s². The hands soak up most of it.
const CROOKED: f32 = 5.;
/// How firmly the hands resist rotation that the corner doesn't explain.
const CALM: f32 = 0.09;

/// Rolling resistance and engine braking, m/s².
pub(super) const ROLLING: f32 = 0.35;
const LIFT_OFF: f32 = 6.;
/// Share of front and rear grip the brakes use. The nose keeps more for steering, so braking
/// into a corner swings the tail round.
const ABS: (f32, f32) = (0.66, 0.8);
/// Drivers ease off the brakes by this much at full cornering.
const TRAIL: f32 = 0.45;
/// Share of grip the driven wheels may spend on thrust while they roll, and while they slide.
const HOOKUP: f32 = 0.58;
const WHEELSPIN: f32 = 0.8;
/// Spinning wheels keep this little of their grip for holding the tail.
const LOOSE: f32 = 0.55;
/// Driven front wheels save more for steering.
const FRONT_HOOKUP: f32 = 0.4;
/// Friction of locked rear wheels, as a share of their grip.
const LOCKED: f32 = 0.42;

/// How quickly the body leans over, per second.
const ROLL: f32 = 3.;
/// Throwing the car from one side to the other swings its weight past the rear tires: at
/// most this share of rear grip is lost, and this share of front grip gained. This is what
/// a Scandinavian flick lives on.
const PENDULUM: (f32, f32) = (0.32, 0.35);

/// Grip on the front and rear axles in m/s², before surface and tread. `squat` is the load
/// moved to the rear by acceleration.
pub(super) fn axle_grip(
    sp: &Spec,
    a: &Aero,
    mass: f32,
    load: f32,
    speed: f32,
    dirty: f32,
    squat: f32,
) -> (f32, f32) {
    let air = speed * speed / mass;
    // Tires lose some coefficient under a heavier car.
    let mu = sp.grip * mass.powf(-0.3);
    let half = 0.5 * GRAVITY;
    let shift = squat.clamp(-0.5 * half, 0.5 * half);
    let clean = |share: f32| 1. - share * dirty;
    let on = |weight: f32| weight.max(FLOOR * half);
    (
        mu * on(half * load - shift + a.front * air * clean(super::aero::DIRTY.0)),
        mu * REAR_BIAS * on(half * load + shift + a.rear * air * clean(super::aero::DIRTY.1)),
    )
}

/// Load moved to the rear at a steady acceleration.
pub(super) fn squat(accel: f32) -> f32 {
    PITCH * accel
}

/// Thrust that reaches the road through (front, rear), given what the engine offers.
pub(super) fn thrust(sp: &Spec, push: f32, (front, rear): (f32, f32), sliding: f32) -> (f32, f32) {
    let rear_share = HOOKUP + (WHEELSPIN - HOOKUP) * sliding;
    (
        (push * sp.front_drive).min(FRONT_HOOKUP * front),
        (push * (1. - sp.front_drive)).min(rear_share * rear),
    )
}

/// Tire force as a share of its peak, for slip measured in peaks.
fn curve(x: f32) -> f32 {
    if x < 1. {
        x * (1.5 - 0.5 * x * x)
    } else {
        1. - FADE * (1. - 1. / (1. + 0.5 * (x - 1.)))
    }
}

/// What the driver asks for.
pub(super) struct Controls {
    /// −1 left to 1 right.
    pub steer: f32,
    /// −1 brake or reverse to 1 full power.
    pub throttle: f32,
    pub handbrake: bool,
}

/// The car and the road for this tick.
pub(super) struct Setup<'a> {
    pub spec: &'a Spec,
    pub ground: Ground,
    /// Front and rear grip including surface and tread.
    pub grip: (f32, f32),
    /// Front grip over rear grip at this speed, before any pitching.
    pub nose_heavy: f32,
    pub power: f32,
    /// Aerodynamic drag per (m/s)².
    pub drag: f32,
    /// Share of the steering lock that still works.
    pub lock: f32,
    /// Bent suspension steering the car by itself, −1 left to 1 right.
    pub pull: f32,
    /// Pull of the slope in world space.
    pub slope: (f32, f32),
}

/// What the tires went through, averaged over the tick.
#[derive(Default)]
pub(super) struct Effort {
    pub force: f32,
    /// Sliding speed beyond the tires' peak, m/s.
    pub scrub: f32,
    /// Share of the engine's push lost to wheelspin.
    pub spin: f32,
    pub skidding: bool,
}

/// How far the weight has been thrown across the car, 0–1: the body still leans out of the
/// last corner while the car already turns the other way.
fn thrown(m: &Motion, s: &Setup) -> f32 {
    let full = s.grip.0 + s.grip.1;
    // Only the car's own weight leans. Downforce presses straight down and steadies it.
    let weight = (GRAVITY * s.spec.grip * s.ground.grip / full).min(1.);
    (-m.roll * m.yaw.signum() / (0.3 * full)).clamp(0., 1.) * m.yaw.abs().min(1.) * weight
}

/// Where the driver wants the front wheels. `drift` is the direction of travel seen from the
/// nose, negative while the nose points right of it, and `u` the speed along the car.
fn hands(m: &Motion, k: &Controls, s: &Setup, drift: f32, u: f32, thrown: f32) -> f32 {
    let lock = (0.75 * s.spec.drift.powf(0.35)).min(0.95);
    // A slide this deep has the driver's hands straight again, so a held key keeps a drift
    // at an angle instead of winding it up. Wings that load the nose and lift the tail leave
    // nothing to lean on: hold the key and it goes round.
    let deep = 0.85 * s.spec.drift.sqrt() * s.nose_heavy.max(1.).powf(1.5);
    // Enough lock for the tightest line at this speed, plus the slip that makes the force.
    // More than the car is turning already would only scrub the front tires.
    let bend = (4. * ARM * s.grip.0 / (u * u).max(25.))
        .min((ARM * m.yaw * k.steer / u.abs().max(CREEP)).max(0.) + LEAD * s.spec.turn);
    let mut ask = k.steer * (0.9 * peak(s) + bend).min(lock) * s.lock;
    if k.steer * drift < 0. {
        ask *= (1. - drift.abs() / deep).max(0.);
    }
    // Follow the slide, and calm any rotation the corner doesn't explain. A hit knocks the
    // wheel out of the driver's hands, so catching that spin takes a deliberate key.
    let follow = if u > CREEP {
        let calm = CALM * (m.yaw - m.swing / u.max(8.)) * (1. - thrown);
        (CASTER * drift - calm) * (1. - m.loose)
    } else {
        0.
    };
    // Bent suspension holds a gentle curve of its own at any speed.
    let bent = s.pull * CROOKED * 2. * ARM / (u * u).max(400.);
    (ask + follow + bent).clamp(-lock, lock)
}

/// Loose ground lets a tire dig in at a larger angle.
fn peak(s: &Setup) -> f32 {
    PEAK_SLIP / s.ground.grip.sqrt().max(0.4)
}

/// Move the velocity, rotation and heading of a car on the ground by one tick.
pub(super) fn advance(c: &mut Car, m: &mut Motion, k: &Controls, s: &Setup) -> Effort {
    let mut effort = Effort::default();
    let mut slides = 0;
    let peak = peak(s);
    let dig = s.ground.drive / s.ground.grip;
    for _ in 0..STEPS {
        let (sin, cos) = c.heading.sin_cos();
        let u = m.vx * cos + m.vy * sin;
        let v = m.vy * cos - m.vx * sin;
        let speed = u.hypot(v);
        let drift = if u > CREEP { v.atan2(u) } else { 0. };
        let thrown = thrown(m, s);
        let want = hands(m, k, s, drift, u, thrown);
        m.wheel += (want - m.wheel).clamp(-HANDS * H, HANDS * H);

        // Along and across each axle, and how hard each one slips in units of its peak.
        let (ws, wc) = m.wheel.sin_cos();
        let nose = v + ARM * m.yaw;
        let tail = v - ARM * m.yaw;
        let front = (u * wc + nose * ws, nose * wc - u * ws);
        let slip = |along: f32, across: f32| (across / along.abs().max(CREEP)).atan().abs() / peak;
        let (lean_f, lean_r) = (slip(front.0, front.1), slip(u, tail));

        let grip = (
            s.grip.0 * (1. - SHAKEN.0 * m.loose) * (1. + PENDULUM.1 * thrown),
            s.grip.1 * (1. - SHAKEN.1 * m.loose) * (1. - PENDULUM.0 * thrown),
        );
        let rolling = (grip.0 * dig, grip.1 * dig);
        let braking = k.throttle * u < 0. && u.abs() > 0.3;
        // Share of its grip the rear axle has left to hold the tail.
        let mut hold = 1.;
        let (mut fx, mut rx);
        if braking {
            let trail = -(1. - TRAIL * lean_f.min(1.).powi(2)) * u.signum();
            (fx, rx) = (trail * ABS.0 * grip.0, trail * ABS.1 * grip.1);
        } else if k.throttle != 0. {
            let push = s.power / u.abs().max(1.) * if k.handbrake { 0.2 } else { 1. };
            let rear = push * (1. - s.spec.front_drive) / rolling.1.max(0.1);
            // Power keeps sliding wheels spinning, and more of it than they can take gets
            // them there in the first place.
            let slide = ((lean_r - 1.2) / 1.2).clamp(0., 1.) * (rear / 0.3).min(1.);
            let excess = ((rear - 1.) * lean_r).clamp(0., 0.6);
            // Steering out of the slide goes with easing off the power.
            let keep = if k.steer * drift < 0. { 1. } else { 0.3 };
            let sliding = if k.throttle > 0. {
                slide.max(excess) * keep
            } else {
                0.
            };
            hold = 1. - (1. - LOOSE) * sliding;
            let (a, b) = thrust(s.spec, push, rolling, sliding);
            effort.spin += (1. - (a + b) / push) / STEPS as f32;
            (fx, rx) = (a * k.throttle, b * k.throttle);
        } else {
            let drag = (LIFT_OFF * s.ground.drive).min(0.5 * grip.1);
            (fx, rx) = (0., -drag * u.signum());
        }
        // Slowing down must not push past a standstill within one step.
        if braking || k.throttle == 0. {
            let stop = u.abs() / H;
            (fx, rx) = (
                fx.clamp(-0.5 * stop, 0.5 * stop),
                rx.clamp(-0.5 * stop, 0.5 * stop),
            );
        }
        // Force along the tire leaves less for holding it sideways.
        let spare = |force: f32, limit: f32| (1. - (force / limit).powi(2)).max(0.02).sqrt();
        let across = |lean: f32, side: f32, grip: f32| {
            // An axle can at most stop its own sideways motion.
            let stop = side.abs() / (H * (1. + ARM * ARM / INERTIA));
            -side.signum() * (grip * curve(lean)).min(stop)
        };
        let fy = across(lean_f, front.1, grip.0 * spare(fx, rolling.0.max(grip.0)));
        let ry = if k.handbrake && speed > 1. {
            // Locked wheels drag against the way they move, whatever way the car points.
            let slide = LOCKED * grip.1 / u.hypot(tail).max(1.);
            rx = -slide * u;
            -slide * tail
        } else {
            across(
                lean_r,
                tail,
                grip.1 * spare(rx, rolling.1.max(grip.1)).min(hold),
            )
        };

        let nose_push = fx * ws + fy * wc;
        let (along, side) = (fx * wc - fy * ws + rx, nose_push + ry);
        let resist = s.drag * speed + s.ground.drag + ROLLING / speed.max(1.);
        let (ax, ay) = (along - resist * u, side - resist * v);
        m.vx += (cos * ax - sin * ay - s.slope.0) * H;
        m.vy += (sin * ax + cos * ay - s.slope.1) * H;
        m.yaw += ARM * (nose_push - ry) / INERTIA * H;
        c.heading += m.yaw * H;
        m.squat += (squat(along) - m.squat) * SPRINGS * H;
        m.swing += (side - m.swing) * 30. * H;
        m.roll += (side - m.roll) * ROLL * H;
        m.loose = (m.loose - RECOVER * H).max(0.);

        effort.force += (fx.hypot(fy) + rx.hypot(ry)) / STEPS as f32;
        let beyond = |lean: f32, side: f32| side.abs() * (1. - 1. / lean.max(1.));
        effort.scrub += (beyond(lean_f, front.1) + beyond(lean_r, tail)) / STEPS as f32;
        let locked = k.handbrake && speed > 4.;
        slides += usize::from(
            locked || speed > 6. && (lean_r > 1.35 || lean_f > 2. || braking && lean_f > 0.6),
        );
    }
    effort.skidding = slides * 2 > STEPS;
    // A car in gear, or on its handbrake, stays where it stopped unless the hill beats it.
    let hold = if k.handbrake {
        LOCKED * s.grip.1
    } else {
        (LIFT_OFF * s.ground.drive).min(0.5 * s.grip.1)
    };
    if k.throttle == 0.
        && m.vx.hypot(m.vy) < 0.25
        && m.yaw.abs() < 0.25
        && s.slope.0.hypot(s.slope.1) < hold
    {
        (m.vx, m.vy, m.yaw) = (0., 0., 0.);
    }
    effort
}
