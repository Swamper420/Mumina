use super::*;
const DT: f32 = 1. / HZ as f32;
const GRAVITY: f32 = 32.;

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

// Speed multiplier and lateral grip. Loose ground trades speed for longer slides.
pub(super) fn handling(s: Surface) -> (f32, f32) {
    use Surface::*;
    match s {
        Asphalt => (1., 8.5),
        Concrete => (0.96, 8.),
        Grass => (0.56, 4.),
        Dirt => (0.86, 5.4),
        Sand => (0.42, 7.),
        Gravel => (0.76, 4.5),
        Snow => (0.69, 2.7),
        Mud => (0.38, 3.2),
        Oil => (0.92, 0.65),
        Water => (0.24, 2.4),
    }
}

pub(super) fn drive(t: &Track, c: &mut Car, m: &mut Motion, occupied: &[Option<Point>]) {
    c.skidding = false;
    if c.service > 0 {
        c.service -= 1;
        if c.service == 0 {
            c.fuel = 100.;
            c.tires = 100.;
        }
        return;
    }
    // Suppress repeat stops only while still inside the bay that just served us.
    // Neighbouring pit circles can overlap without becoming a single service zone.
    m.serviced = m.serviced.filter(|p| distance(*p, c.x, c.y) <= PIT_RADIUS);
    if !c.airborne
        && !c.on_bridge
        && m.serviced.is_none()
        && c.speed < 8.
        && let Some(bay) = t
            .objects
            .iter()
            .filter(|o| {
                o.kind == Prop::Pit
                    && distance(o.at, c.x, c.y) <= PIT_RADIUS
                    && !occupied.contains(&Some(o.at))
            })
            .min_by(|a, b| distance(a.at, c.x, c.y).total_cmp(&distance(b.at, c.x, c.y)))
    {
        c.service = 2 * HZ as u16;
        m.serviced = Some(bay.at);
        m.yaw = 0.;
        m.vz = 0.;
        m.vx = 0.;
        m.vy = 0.;
        c.speed = 0.;
        return;
    }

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
    let next = old_z + m.vz * DT - 0.5 * GRAVITY * DT * DT;
    // Allow the suspension to follow small undulations at low speeds.
    if next > floor + if c.airborne { 0. } else { 0.095 } {
        c.z = next;
        m.vz -= GRAVITY * DT;
        c.airborne = true;
        c.skidding = false;
    } else {
        let rise = ((floor - old_z) / DT).clamp(-18., 13.);
        if c.airborne {
            let impact = ((rise - m.vz).max(0.) * 0.006).min(0.18);
            m.vx *= 1. - impact;
            m.vy *= 1. - impact;
            c.speed = m.vx.hypot(m.vy);
            m.vz = 0.;
        } else {
            m.vz += (rise - m.vz) * 0.45;
        }
        c.z = floor;
        c.airborne = false;
    }
}

fn traction(t: &Track, c: &mut Car, m: &mut Motion) {
    let material = if c.on_bridge {
        Surface::Concrete
    } else {
        surface(t, c.x, c.y)
    };
    let (factor, grip) = handling(material);
    let (top, accel, turn) = match c.paint.model {
        Model::Korolla => (68., 38., 2.85),
        Model::Nauris => (60., 46., 3.45),
    };
    let (s, co) = c.heading.sin_cos();
    let forward = m.vx * co + m.vy * s;
    let key = |bit| if m.keys & bit != 0 { 1. } else { 0. };
    let steer = key(RIGHT) - key(LEFT);
    let throttle = key(GAS) - key(BRAKE);
    let braking = throttle * forward < 0.;
    let pace = (c.speed / top).min(1.2);
    let height = |x, y| road(t, c.x + x, c.y + y, c.on_bridge);
    let slope = |x: f32, y: f32| ((height(x, y) - height(-x, -y)) * 0.5).clamp(-0.75, 0.75);
    let (gx, gy) = (slope(1., 0.), slope(0., 1.));
    // Estimate normal load from curvature along actual travel. Crests unload
    // the tires, compressions increase bite, both scale with speed squared.
    let scale = 2. / c.speed.max(1.);
    let (a, b) = (m.vx * scale, m.vy * scale);
    let curve = (height(a, b) + height(-a, -b) - 2. * height(0., 0.)) * 0.25;
    let load = (1. + curve * c.speed * c.speed / GRAVITY).clamp(0.32, 1.35);
    let bite = load * (0.45 + 0.0055 * c.tires);
    let slip = (m.vy * co - m.vx * s).abs() / c.speed.max(1.);
    let oversteer = pace * (0.45 * slip + if braking { 0.36 } else { 0.10 });
    let target = steer * turn * (1. + oversteer) * (forward / 7.).clamp(-1., 1.) * load.sqrt();
    m.yaw += (target - m.yaw)
        * DT
        * if steer * m.yaw < 0. {
            16.
        } else {
            11. - 4. * pace
        };
    c.heading += m.yaw * DT;
    let (s, co) = c.heading.sin_cos();
    let skid = m.vy * co - m.vx * s;
    let friction = skid * grip * bite * (1. - 0.33 * pace) * if braking { 0.72 } else { 1. };
    c.skidding = skid.abs() > 5. || (braking && c.speed > 15.);
    let power = if braking {
        62.
    } else if c.fuel <= 0. {
        6.
    } else {
        accel
    };
    let limit = top * factor * if forward < 0. { 0.45 } else { 1. };
    let drag = 0.34 + ((c.speed - limit) * 0.65).max(0.) + if throttle == 0. { 0.55 } else { 0. };
    let force = throttle * power * bite.min(1.);
    m.vx += (co * force + s * friction - m.vx * drag - gx * GRAVITY) * DT;
    m.vy += (s * force - co * friction - m.vy * drag - gy * GRAVITY) * DT;
    let wear = if t.layout == Layout::Grand {
        DT * 0.32
    } else {
        DT
    };
    c.fuel = (c.fuel - wear * (0.012 * c.speed + 0.96 * throttle.abs())).max(0.);
    c.tires = (c.tires - wear * (0.019 * c.speed + 0.10 * skid.abs())).max(0.);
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
