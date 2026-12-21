//! Engine, tires and flight for one car.
use super::{aero::Aero, *};

const DT: f32 = 1. / HZ as f32;
/// Game gravity. The circuits are scaled down, so tires hold and jumps fall at this rate.
/// Downforce, not weight, is what plants a fast car.
const GRAVITY: f32 = 38.;
/// Hills pull at close to real gravity, which the engine has to overcome.
const SLOPE_G: f32 = 11.;
/// The floor holds the chassis down before any wing helps.
const GROUND_EFFECT: f32 = 0.0022;
/// Mass relative to a car with half a tank.
const DRY_MASS: f32 = 0.9;
const FULL_TANK: f32 = 0.2;
/// Slip angle where the tires bite hardest, in radians.
const PEAK_SLIP: f32 = 0.1;
/// Rolling resistance and engine braking, m/s².
const ROLLING: f32 = 0.35;
const LIFT_OFF: f32 = 5.;
/// An empty tank limps on this much power.
const LIMP: f32 = 25.;
/// Brakes leave this share of grip unused so the front wheels can still steer.
const ABS: f32 = 0.86;

// Average the contact patch so the one-metre terrain steps don't act as launch ramps.
pub(super) fn road(t: &Track, x: f32, y: f32, bridge: bool) -> f32 {
    let strip = |y| elevation(t, x - 1., y) + 2. * elevation(t, x, y) + elevation(t, x + 1., y);
    (strip(y - 1.) + 2. * strip(y) + strip(y + 1.)) / 16.
        + if bridge {
            deck(t, x, y).unwrap_or_default()
        } else {
            0.
        }
}

/// What the ground does to a tire.
#[derive(Clone, Copy)]
pub(super) struct Ground {
    /// Cornering and braking bite relative to asphalt.
    pub grip: f32,
    /// Drive grip. Treads dig into loose ground, so it falls off less.
    pub drive: f32,
    /// Resistance per m/s of speed. It sets how fast a car can go here.
    pub drag: f32,
}

pub(super) fn handling(s: Surface) -> Ground {
    use Surface::*;
    let (grip, drive, drag) = match s {
        Asphalt => (1., 1., 0.),
        Concrete => (0.95, 0.96, 0.004),
        Grass => (0.44, 0.62, 0.17),
        Dirt => (0.64, 0.80, 0.03),
        Sand => (0.60, 0.70, 0.29),
        Gravel => (0.53, 0.70, 0.055),
        Snow => (0.33, 0.52, 0.075),
        Mud => (0.36, 0.60, 0.29),
        Oil => (0.09, 0.45, 0.012),
        Water => (0.28, 0.45, 0.45),
    };
    Ground { grip, drive, drag }
}

/// Everything about a build except its wings.
#[derive(Clone, Copy)]
pub(super) struct Spec {
    /// Engine power per unit of mass, m²/s³.
    power: f32,
    /// Share of the tires' grip that reaches the road as thrust.
    traction: f32,
    /// Steering rate at parking speed, rad/s.
    turn: f32,
    grip: f32,
    pub drift: f32,
}

pub(super) fn spec(paint: &Paint) -> Spec {
    let (power, traction, turn, grip, drift) = match paint.model {
        Model::Korolla => (411., 0.35, 3.3, 1., 1.),
        Model::Nauris => (378., 0.41, 3.8, 1.03, 1.05),
        Model::Vipera => (442., 0.36, 3.5, 1.02, 0.9),
        Model::Brawler => (440., 0.38, 3.4, 0.97, 1.25),
    };
    let tune = paint.normalized().tune;
    let step = |points: u8| points as f32 - 4.;
    Spec {
        power: power * (1. + 0.05 * step(tune.engine)),
        traction: traction * (1. + 0.015 * step(tune.engine)),
        turn: turn + 0.16 * step(tune.handling),
        grip: grip * (1. + 0.03 * step(tune.handling)),
        drift: drift * (1. + 0.07 * step(tune.drift)),
    }
}

/// Burning fuel only ever makes the car lighter.
fn mass(fuel: f32) -> f32 {
    DRY_MASS + FULL_TANK * fuel / 100.
}

/// Worn tires keep a little over half their grip, and lose most of it near the end.
fn tread(tires: f32) -> f32 {
    let worn = 1. - tires / 100.;
    1. - 0.25 * worn - 0.2 * worn * worn
}

/// Grip on the front and rear axles in m/s², before surface and tread.
fn axle_grip(sp: &Spec, a: &Aero, mass: f32, load: f32, speed: f32, dirty: f32) -> (f32, f32) {
    let air = speed * speed / mass;
    // Tires lose some coefficient under a heavier car.
    let mu = sp.grip * mass.powf(-0.3);
    let half = 0.5 * GRAVITY * load;
    (
        mu * (half + a.front * air * (1. - aero::DIRTY.0 * dirty)),
        mu * (half + a.rear * air * (1. - aero::DIRTY.1 * dirty)),
    )
}

/// Flat-out acceleration on level asphalt with fresh tires and half a tank.
fn pull(sp: &Spec, a: &Aero, speed: f32) -> f32 {
    let (front, rear) = axle_grip(sp, a, 1., 1., speed, 0.);
    (sp.power / speed.max(1.)).min(sp.traction * (front + rear)) - ROLLING - a.drag * speed * speed
}

pub(super) fn top_speed(paint: &Paint) -> f32 {
    let (sp, a) = (spec(paint), aero::package(paint));
    let (mut low, mut high) = (20., 200.);
    for _ in 0..20 {
        let v = (low + high) / 2.;
        if pull(&sp, &a, v) > 0. {
            low = v;
        } else {
            high = v;
        }
    }
    low
}

/// Seconds from rest to `speed`.
pub(super) fn sprint(paint: &Paint, speed: f32) -> f32 {
    let (sp, a) = (spec(paint), aero::package(paint));
    let step = speed / 64.;
    (0..64)
        .map(|i| step / pull(&sp, &a, (i as f32 + 0.5) * step).max(0.01))
        .sum()
}

/// Steady cornering. The weaker axle sets the limit.
pub(super) fn cornering(paint: &Paint, speed: f32) -> f32 {
    let (front, rear) = axle_grip(&spec(paint), &aero::package(paint), 1., 1., speed, 0.);
    2. * front.min(rear)
}

pub(super) fn drive(t: &Track, c: &mut Car, m: &mut Motion) {
    c.skidding = false;
    if c.airborne {
        // Keep launch momentum. Turning the wheels cannot redirect a jump.
        m.yaw *= 0.96;
        c.heading += m.yaw * DT;
    } else {
        traction(t, c, m);
    }
    let old_z = c.z;
    c.x += m.vx * DT;
    c.y += m.vy * DT;
    c.speed = m.vx.hypot(m.vy);
    let base = road(t, c.x, c.y, false);
    let lift = deck(t, c.x, c.y);
    // End-on traffic climbs the ramps. Side entries stay underneath unless
    // the car crosses the deck from above (including landing on a bridge).
    c.on_bridge = lift.is_some_and(|h| c.on_bridge || h <= 0.45 || old_z >= base + h);
    let floor = base
        + if c.on_bridge {
            lift.unwrap_or_default()
        } else {
            0.
        };
    // Downforce glues fast cars to undulations while still allowing steep jumps.
    let wings = aero::package(&c.paint);
    let downforce =
        GRAVITY + (GROUND_EFFECT + 0.5 * (wings.front + wings.rear)) * c.speed * c.speed;
    let next = old_z + m.vz * DT - 0.5 * downforce * DT * DT;
    let detach = if c.airborne {
        next > floor
    } else {
        (next > floor + 0.24 && m.vz > 1.8) || next > floor + 0.42
    };
    if detach {
        c.z = next;
        m.vz -= downforce * DT;
        c.airborne = true;
        c.skidding = false;
    } else {
        let rise = ((floor - old_z) / DT).clamp(-24., 8.5);
        if c.airborne {
            let impact = ((rise - m.vz).max(0.) * 0.008).min(0.22);
            m.vx *= 1. - impact;
            m.vy *= 1. - impact;
            c.speed = m.vx.hypot(m.vy);
            m.vz = 0.;
        } else {
            m.vz += (rise - m.vz) * 0.35;
        }
        c.z = floor;
        c.airborne = false;
    }
}

fn traction(t: &Track, c: &mut Car, m: &mut Motion) {
    let ground = handling(if c.on_bridge {
        Surface::Concrete
    } else {
        surface(t, c.x, c.y)
    });
    let sp = spec(&c.paint);
    let wings = aero::package(&c.paint);
    let mass = mass(c.fuel);
    let key = |bit| if m.keys & bit != 0 { 1. } else { 0. };
    let steer = key(RIGHT) - key(LEFT);
    let throttle = key(GAS) - key(BRAKE);
    let handbrake = m.keys & HANDBRAKE != 0;

    // Read the ground over a longer stretch at speed, as the suspension does, so one-metre
    // terrain steps don't shake the car.
    let reach = (0.1 * c.speed).max(2.);
    let height = |x, y| road(t, c.x + x, c.y + y, c.on_bridge);
    let slope = |x: f32, y: f32| {
        ((height(x, y) - height(-x, -y)) / (2. * reach)).clamp(-0.75, 0.75) * SLOPE_G
    };
    let (gx, gy) = (slope(reach, 0.), slope(0., reach));
    // Estimate normal load from curvature along actual travel. Crests unload
    // the tires, compressions increase bite, both scale with speed squared.
    let scale = reach / c.speed.max(1.);
    let (a, b) = (m.vx * scale, m.vy * scale);
    let curve = (height(a, b) + height(-a, -b) - 2. * height(0., 0.)) / (reach * reach);
    let load = (1. + curve * c.speed * c.speed / GRAVITY).clamp(0.35, 1.35);

    let (s, co) = c.heading.sin_cos();
    let forward = m.vx * co + m.vy * s;
    let braking = throttle * forward < 0.;
    let slip = (m.vy * co - m.vx * s).atan2(forward.abs().max(4.));
    let (mut front, mut rear) = axle_grip(&sp, &wings, mass, load, c.speed, c.dirty_air);
    let bite = tread(c.tires);
    front *= ground.grip * bite;
    rear *= ground.grip * bite;
    let dig = (front + rear) * ground.drive / ground.grip;
    // Braking pitches weight onto the nose, which turns in harder and swings the rear.
    if braking {
        let shift = rear * 0.14;
        front += shift;
        rear -= shift;
    }
    let grip = front + rear;

    // Digital steering asks for the tightest line the front tires can hold.
    let hold = 2. * front / c.speed.max(1.);
    let counter = slip.abs() > PEAK_SLIP * 1.2 && steer * slip > 0.;
    let flick = hold * 1.95 * sp.drift;
    let limit = if handbrake && c.speed > 5. {
        flick
    } else if counter {
        hold * 1.7
    } else {
        hold * 1.02
    };
    let mut target = steer * limit.min(sp.turn) * (forward / 6.).clamp(-1., 1.);
    // Past the peak the tires pull the nose back toward the direction of travel, so a
    // slide settles at an angle instead of spinning.
    let slide = (slip.abs() - PEAK_SLIP).max(0.) * slip.signum();
    if forward > 4. {
        target += slide
            * if braking {
                5.
            } else if handbrake || throttle > 0. && !counter {
                // Power keeps the tail out for as long as the driver steers into the slide.
                1.4 / sp.drift
            } else {
                3.5 / sp.drift
            };
    }
    // A crash spins the car faster than any steering could. The tires are sliding, so the
    // spin dies slowly unless the driver steers against it.
    let against = steer * m.yaw < 0.;
    let response = if m.yaw.abs() > 1.1 * flick.min(sp.turn) + 0.2 {
        if against { 5. } else { 1.8 }
    } else if handbrake || against || counter {
        18.
    } else {
        13.
    };
    m.yaw += (target - m.yaw) * DT * response;
    c.heading += m.yaw * DT;

    let (s, co) = c.heading.sin_cos();
    let forward = m.vx * co + m.vy * s;
    let skid = m.vy * co - m.vx * s;
    // Bite rises to the peak slip angle, then fades as the tires slide.
    let lean = skid.abs() / (PEAK_SLIP * c.speed.max(12.));
    let hook = if lean < 1. {
        lean * (1.5 - 0.5 * lean * lean)
    } else {
        1. - 0.22 * (1. - 1. / (1. + 0.35 * sp.drift * (lean - 1.)))
    };

    // Along the car: engine, brakes and everything that resists.
    let power = if c.fuel <= 0. {
        LIMP
    } else if forward < -0.5 && throttle < 0. {
        // Reverse gear.
        60.
    } else {
        sp.power
    } / mass;
    let cornering = hook.min(1.);
    let (mut drive, mut brake, mut spin) = (0., 0., 0.);
    if braking {
        brake = grip * ABS * (1. - 0.35 * cornering * cornering).sqrt();
    } else if throttle != 0. {
        let push = power / forward.abs().max(1.);
        let hookup = sp.traction * dig * (1. - 0.6 * cornering * cornering).sqrt();
        spin = ((push - hookup) / push).max(0.);
        drive = throttle * push.min(hookup) * if handbrake { 0.2 } else { 1. };
    } else {
        brake = LIFT_OFF * ground.drive;
    }
    if handbrake {
        brake = brake.max(0.45 * grip);
    }
    // Sharing the tires: thrust and braking leave less for the corner.
    let used = ((brake + drive.abs() * 1.4) / grip.max(0.1)).min(0.92);
    let lateral = grip * hook * (1. - used * used).sqrt() * if handbrake { 0.45 } else { 1. };
    let air = wings.drag * (1. - aero::TOW * c.draft) / mass * c.speed * c.speed;
    let resist = (brake + ROLLING + ground.drag * forward.abs() + air).min(forward.abs() / DT);
    let along = drive - forward.signum() * resist;
    let across = -skid.signum() * lateral.min(skid.abs() / DT);
    m.vx += (co * along - s * across - gx) * DT;
    m.vy += (s * along + co * across - gy) * DT;

    let locked = handbrake && c.speed > 4.;
    c.skidding = locked || (c.speed > 6. && (lean > 1.25 || (braking && cornering > 0.75)));

    let wear = if t.layout == Layout::Grand {
        DT
    } else {
        DT * 2.5
    };
    c.fuel = (c.fuel - wear * (0.12 + 0.36 * throttle.max(0.))).max(0.);
    let effort = (lateral.hypot(brake + drive.abs()) / GRAVITY).min(2.);
    let scrub = (skid.abs() - PEAK_SLIP * c.speed).max(0.) + if locked { 4. } else { 0. };
    c.tires = (c.tires
        - wear * (0.0015 * c.speed + 0.42 * effort * effort + 0.05 * scrub + 0.5 * spin))
        .max(0.);
}

/// Bleed off the entry momentum while the chassis settles below the surface.
/// A narrow puddle must not let a sinking car slide onto land or through a gate.
pub(super) fn submerge(t: &Track, c: &mut Car, m: &mut Motion) {
    let (x, y) = (c.x + m.vx * DT, c.y + m.vy * DT);
    if x >= CAR_RADIUS
        && x < t.layout.width() as f32 - CAR_RADIUS
        && y >= CAR_RADIUS
        && y < t.layout.height() as f32 - CAR_RADIUS
        && surface(t, x, y) == Surface::Water
    {
        c.x = x;
        c.y = y;
    }
    m.vx *= 0.86;
    m.vy *= 0.86;
    let depth = ((SINK_TICKS - c.sinking) as f32 * DT * 1.6).min(2.);
    c.z = road(t, c.x, c.y, false) - depth;
}
