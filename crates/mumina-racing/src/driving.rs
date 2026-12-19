use super::*;
const DT: f32 = 1. / HZ as f32;
/// Higher vertical gravity keeps cars planted and dense while slope resistance stays natural.
const GRAVITY: f32 = 58.;
const SLOPE_G: f32 = 28.;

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
    // Speed-based downforce keeps fast cars glued to undulations while still allowing steep jumps.
    let downforce = GRAVITY + 0.0045 * c.speed * c.speed;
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
    let material = if c.on_bridge {
        Surface::Concrete
    } else {
        surface(t, c.x, c.y)
    };
    let (factor, grip) = handling(material);
    let (mut top, mut accel, mut turn, drift_bias) = match c.paint.model {
        Model::Korolla => (67., 39., 2.90, 1.00),
        Model::Nauris => (61., 47., 3.45, 1.05),
        Model::Vipera => (72., 42., 3.15, 0.92),
        Model::Brawler => (65., 44., 3.05, 1.22),
    };
    let tune = c.paint.normalized().tune;
    let engine_d = tune.engine as f32 - 4.;
    let handling_d = tune.handling as f32 - 4.;
    let drift_d = tune.drift as f32 - 4.;
    top += engine_d * 1.6;
    accel += engine_d * 1.4;
    turn += handling_d * 0.14;
    let grip_mult = 1.0 + handling_d * 0.045;
    let drift_mult = drift_bias * (1.0 + drift_d * 0.06);

    let (s, co) = c.heading.sin_cos();
    let forward = m.vx * co + m.vy * s;
    let key = |bit| if m.keys & bit != 0 { 1. } else { 0. };
    let steer = key(RIGHT) - key(LEFT);
    let raw_throttle = key(GAS) - key(BRAKE);
    let handbrake = m.keys & HANDBRAKE != 0;
    let throttle = if handbrake && raw_throttle > 0. {
        raw_throttle * 0.2
    } else {
        raw_throttle
    };
    let braking = raw_throttle * forward < 0.;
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
    let prev_skid = m.vy * co - m.vx * s;
    let slip = prev_skid.abs() / c.speed.max(2.);
    let counter_steer = slip > 0.16 && raw_throttle > 0. && forward > 8. && steer * prev_skid < 0.;
    let drift_relief = 1. / (1. + (slip * 1.65).powf(1.5) * drift_mult);
    let hb_yaw = if handbrake && c.speed > 5. {
        1.45 * drift_mult
    } else {
        1.
    };
    let oversteer = pace * (0.45 * slip * drift_mult + if braking { 0.36 } else { 0.10 });
    let target =
        steer * turn * (1. + oversteer) * hb_yaw * (forward / 7.).clamp(-1., 1.) * load.sqrt();
    let yaw_resp = if counter_steer {
        18.
    } else if steer * m.yaw < 0. {
        16.
    } else if handbrake {
        13.
    } else {
        11. - 4. * pace
    };
    m.yaw += (target - m.yaw) * DT * yaw_resp;
    c.heading += m.yaw * DT;
    let (s, co) = c.heading.sin_cos();
    let skid = m.vy * co - m.vx * s;
    let lateral_factor = if handbrake {
        0.34
    } else if braking {
        0.72
    } else {
        1.
    };
    let friction =
        skid * grip * grip_mult * bite * drift_relief * (1. - 0.28 * pace) * lateral_factor;
    c.skidding = (handbrake && c.speed > 4.) || skid.abs() > 4.2 || (braking && c.speed > 15.);
    let power = if braking {
        62.
    } else if c.fuel <= 0. {
        6.
    } else {
        accel
    };
    let limit = top * factor * if forward < 0. { 0.45 } else { 1. };
    let drift_drag = if slip > 0.16 && raw_throttle > 0. && !handbrake {
        -0.08 * slip.min(0.5)
    } else {
        0.
    };
    let drag = (0.34
        + ((c.speed - limit) * 0.65).max(0.)
        + if raw_throttle == 0. { 0.55 } else { 0. }
        + drift_drag)
        .max(0.15);
    let mut force = throttle * power * bite.min(1.);
    if !handbrake && slip > 0.16 && raw_throttle > 0. && forward > 8. {
        force *= 1. + (slip.min(0.55) * 0.14 * drift_mult);
    }
    let hb_brake = if handbrake && forward > 0.5 {
        22. * bite.min(1.)
    } else {
        0.
    };
    m.vx += (co * (force - hb_brake) + s * friction - m.vx * drag - gx * SLOPE_G) * DT;
    m.vy += (s * (force - hb_brake) - co * friction - m.vy * drag - gy * SLOPE_G) * DT;
    let wear = if t.layout == Layout::Grand {
        DT * 0.32
    } else {
        DT
    };
    c.fuel = (c.fuel - wear * (0.012 * c.speed + 0.96 * raw_throttle.abs())).max(0.);
    c.tires = (c.tires
        - wear * (0.019 * c.speed + 0.10 * skid.abs() + if handbrake { 0.25 } else { 0. }))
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
