//! Engine, ground and flight for one car. `chassis` turns what they allow into motion.
use super::{
    aero::Aero,
    chassis::{self, Controls, ROLLING, Setup, axle_grip},
    damage, *,
};

pub(super) const DT: f32 = 1. / HZ as f32;
/// Game gravity. The circuits are scaled down, so tires hold and jumps fall at this rate.
pub(super) const GRAVITY: f32 = 38.;
/// Hills pull harder than real gravity, so a climb is felt at racing speed, but less than the
/// tires hold, so nobody is stranded on one.
const SLOPE_G: f32 = 16.;
/// The floor holds the chassis down before any wing helps.
const GROUND_EFFECT: f32 = 0.0022;
/// Mass relative to a car with half a tank.
const DRY_MASS: f32 = 0.9;
const FULL_TANK: f32 = 0.2;
/// An empty tank limps on this much power.
const LIMP: f32 = 25.;
/// The springs follow ground that falls away this fast, in m/s.
const DESCENT: f32 = 40.;
/// Engine power in reverse gear.
const REVERSE: f32 = 260.;

// Average the contact patch so the one-metre terrain steps don't act as launch ramps. Hills
// are smooth already, so they need only one look.
pub(super) fn road(t: &Track, x: f32, y: f32, bridge: bool) -> f32 {
    let strip = |y| steps(t, x - 1., y) + 2. * steps(t, x, y) + steps(t, x + 1., y);
    (strip(y - 1.) + 2. * strip(y) + strip(y + 1.)) / 16.
        + hill(t, x, y)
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

/// Off-road blocks squirm on hard ground and wear away faster there.
const SQUIRM: f32 = 1.6;

pub(super) fn handling(s: Surface, tires: Tires) -> Ground {
    use Surface::*;
    let (grip, drive, drag) = match tires {
        Tires::OffRoad => match s {
            Asphalt => (0.87, 0.90, 0.004),
            Concrete => (0.83, 0.86, 0.008),
            Grass => (0.58, 0.74, 0.12),
            Dirt => (0.79, 0.92, 0.022),
            Sand => (0.67, 0.78, 0.24),
            Gravel => (0.67, 0.82, 0.045),
            Snow => (0.45, 0.63, 0.06),
            Mud => (0.51, 0.71, 0.23),
            Oil => (0.09, 0.42, 0.018),
            Water => (0.30, 0.46, 0.60),
        },
        Tires::Road => match s {
            Asphalt => (1., 1., 0.),
            Concrete => (0.95, 0.96, 0.004),
            Grass => (0.40, 0.55, 0.26),
            Dirt => (0.62, 0.76, 0.045),
            Sand => (0.54, 0.62, 0.46),
            Gravel => (0.50, 0.65, 0.085),
            Snow => (0.31, 0.46, 0.11),
            Mud => (0.33, 0.52, 0.46),
            Oil => (0.09, 0.40, 0.018),
            Water => (0.28, 0.42, 0.70),
        },
    };
    Ground { grip, drive, drag }
}

/// Everything about a build except its wings.
#[derive(Clone, Copy)]
pub(super) struct Spec {
    /// Engine power per unit of mass, m²/s³.
    pub power: f32,
    /// Share of the power that goes to the front wheels.
    pub front_drive: f32,
    /// How much lock the driver may use in slow bends, 1 being an average car.
    pub turn: f32,
    /// Tire force per unit of load.
    pub grip: f32,
    /// How deep a slide the car can hold, 1 being an average car.
    pub drift: f32,
}

pub(super) fn spec(paint: &Paint) -> Spec {
    let (power, front_drive, turn, grip, drift) = match paint.model {
        Model::Korolla => (1040., 0., 1., 2.25, 1.05),
        // All-wheel drive: the best launch, and it pulls itself out of slides.
        Model::Nauris => (980., 0.38, 1.12, 2.30, 0.95),
        Model::Vipera => (1090., 0., 1.04, 2.34, 0.9),
        Model::Brawler => (1130., 0., 1., 2.15, 1.25),
    };
    let tune = paint.normalized().tune;
    // A default build is neutral.
    let step = |points: u8| f32::from(points) - f32::from(Tune::default().engine);
    Spec {
        power: power * (1. + 0.05 * step(tune.engine)),
        front_drive,
        turn: turn * (1. + 0.05 * step(tune.handling)),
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

/// Flat-out acceleration on level asphalt with fresh tires and half a tank.
fn pull(sp: &Spec, a: &Aero, road: Ground, speed: f32) -> f32 {
    let mut accel = 0.;
    // Accelerating loads the driven wheels, which lets them push harder.
    for _ in 0..8 {
        let grip = axle_grip(sp, a, 1., 1., speed, 0., chassis::squat(accel));
        let grip = (grip.0 * road.drive, grip.1 * road.drive);
        let (front, rear) = chassis::thrust(sp, sp.power / speed.max(1.), grip, 0.);
        accel = front + rear;
    }
    accel - ROLLING - (road.drag + a.drag * speed) * speed
}

pub(super) fn top_speed(paint: &Paint) -> f32 {
    let (sp, a) = (spec(paint), aero::package(paint));
    let road = handling(Surface::Asphalt, paint.tires);
    let (mut low, mut high) = (20., 200.);
    for _ in 0..20 {
        let v = (low + high) / 2.;
        if pull(&sp, &a, road, v) > 0. {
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
    let road = handling(Surface::Asphalt, paint.tires);
    let step = speed / 64.;
    (0..64)
        .map(|i| step / pull(&sp, &a, road, (i as f32 + 0.5) * step).max(0.01))
        .sum()
}

/// Front and rear grip at a steady speed in clean air.
pub(super) fn grip_at(paint: &Paint, speed: f32) -> (f32, f32) {
    let (front, rear) = axle_grip(&spec(paint), &aero::package(paint), 1., 1., speed, 0., 0.);
    let road = handling(Surface::Asphalt, paint.tires);
    (front * road.grip, rear * road.grip)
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
    let (old_x, old_y, old_z) = (c.x, c.y, c.z);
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
        let rise = ((floor - old_z) / DT).clamp(-DESCENT, 8.5);
        if c.airborne {
            let impact = ((rise - m.vz).max(0.) * 0.008).min(0.22);
            m.vx *= 1. - impact;
            m.vy *= 1. - impact;
            c.speed = m.vx.hypot(m.vy);
            let ground = ((base - road(t, old_x, old_y, false)) / DT).clamp(-DESCENT, 8.5);
            damage::land(c, m, ground - m.vz);
            m.vz = 0.;
        } else {
            m.vz += (rise - m.vz) * 0.35;
        }
        c.z = floor;
        c.airborne = false;
    }
}

fn traction(t: &Track, c: &mut Car, m: &mut Motion) {
    let under = if c.on_bridge {
        Surface::Concrete
    } else {
        surface(t, c.x, c.y)
    };
    let ground = handling(under, c.paint.tires);
    let toll = damage::toll(c.damage);
    let sp = spec(&c.paint);
    let mut wings = aero::package(&c.paint);
    // Lift from a lopsided pair of wings stays; a broken wing never helps.
    wings.front *= if wings.front > 0. { toll.wings.0 } else { 1. };
    wings.rear *= if wings.rear > 0. { toll.wings.1 } else { 1. };
    let mass = mass(c.fuel);
    let key = |bit| if m.keys & bit != 0 { 1. } else { 0. };
    let controls = Controls {
        steer: key(RIGHT) - key(LEFT),
        throttle: key(GAS) - key(BRAKE),
        handbrake: m.keys & HANDBRAKE != 0,
    };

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

    let forward = m.vx * c.heading.cos() + m.vy * c.heading.sin();
    // Wings only work on air from ahead, so a sideways car loses its downforce.
    let clean = forward.max(0.);
    let grip = |squat| axle_grip(&sp, &wings, mass, load, clean, c.dirty_air, squat);
    let (front, rear) = grip(m.squat);
    let level = grip(0.);
    let bite = ground.grip * tread(c.tires) * (1. + m.line);
    let power = if c.fuel <= 0. {
        LIMP
    } else if forward < 0.5 && controls.throttle < 0. {
        REVERSE
    } else {
        sp.power * toll.power
    } / mass;
    let setup = Setup {
        spec: &sp,
        ground,
        grip: (front * bite * toll.grip.0, rear * bite * toll.grip.1),
        nose_heavy: level.0 / level.1,
        power,
        drag: wings.drag * (1. - aero::TOW * c.draft) * toll.drag / mass,
        lock: toll.lock,
        pull: toll.pull,
        slope: (gx, gy),
    };
    let effort = chassis::advance(c, m, &controls, &setup);
    c.skidding = effort.skidding;
    m.scrub = effort.scrub + effort.spin * 3.;

    let wear = if t.layout.is_large() { DT } else { DT * 2.5 };
    c.fuel = (c.fuel - wear * (0.12 + 0.36 * controls.throttle.max(0.))).max(0.);
    // Blocks made for loose ground don't last on a hard road.
    let hard = matches!(under, Surface::Asphalt | Surface::Concrete);
    let wear = if hard && c.paint.tires == Tires::OffRoad {
        wear * SQUIRM
    } else {
        wear
    };
    let load = (effort.force / (GRAVITY * sp.grip)).min(2.5);
    c.tires = (c.tires
        - wear * (0.0015 * c.speed + 0.42 * load * load + 0.05 * effort.scrub + 0.3 * effort.spin))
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
