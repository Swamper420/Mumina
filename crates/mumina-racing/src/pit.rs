//! Pit stops: park in a free crew's circle, then press ten random buttons to get away.
use super::*;

/// Slow enough to stop in the circle.
const ENTRY_SPEED: f32 = 8.;
/// A wrong button holds the crew up this long, so mashing every key doesn't pay.
const FUMBLE: u8 = (HZ * 2 / 5) as u8;

/// Hold a car being serviced, or start a stop. Returns whether the car is parked this tick.
pub(super) fn service(
    t: &Track,
    c: &mut Car,
    m: &mut Motion,
    occupied: &[Option<Point>],
    tick: u32,
) -> bool {
    if let Some(stop) = &mut c.pit {
        stop.fumble = stop.fumble.saturating_sub(1);
        if usize::from(stop.done) < PIT_KEYS {
            c.service = c.service.saturating_add(1);
        } else {
            c.fuel = 100.;
            c.tires = 100.;
            c.service = 0;
            c.pit = None;
        }
        return true;
    }
    // Suppress repeat stops only while still inside the bay that just served us.
    // Neighbouring pit circles can overlap without becoming a single service zone.
    m.serviced = m.serviced.filter(|p| distance(*p, c.x, c.y) <= PIT_RADIUS);
    if c.airborne || c.on_bridge || m.serviced.is_some() || c.speed >= ENTRY_SPEED {
        return false;
    }
    let Some(bay) = t
        .objects
        .iter()
        .filter(|o| {
            o.kind == Prop::Pit
                && distance(o.at, c.x, c.y) <= PIT_RADIUS
                && !occupied.contains(&Some(o.at))
        })
        .min_by(|a, b| distance(a.at, c.x, c.y).total_cmp(&distance(b.at, c.x, c.y)))
    else {
        return false;
    };
    *m = Motion {
        keys: m.keys,
        serviced: Some(bay.at),
        lap_start: m.lap_start,
        safe: m.safe,
        ..Motion::default()
    };
    c.speed = 0.;
    c.skidding = false;
    c.service = 1;
    c.pit = Some(PitStop {
        keys: sequence(u64::from(tick) << 32 | c.id as u64),
        done: 0,
        fumble: 0,
        repair: 0,
    });
    true
}

/// Count newly pressed buttons toward the sequence. Buttons held on the way in don't count.
pub(super) fn press(c: &mut Car, pressed: u8) {
    let pressed = pressed & (GAS | BRAKE | LEFT | RIGHT);
    let Some(stop) = &mut c.pit else {
        return;
    };
    let Some(&wanted) = stop.keys.get(usize::from(stop.done)) else {
        return;
    };
    if pressed == 0 || stop.fumble > 0 {
        return;
    }
    if pressed == wanted {
        stop.done += 1;
    } else {
        stop.fumble = FUMBLE;
    }
}

/// SplitMix64 over the tick and driver. Different for every stop, with no dependency on an
/// OS random source in this pure crate.
fn sequence(mut seed: u64) -> [u8; PIT_KEYS] {
    std::array::from_fn(|_| {
        seed = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = seed;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        [GAS, LEFT, BRAKE, RIGHT][((z ^ (z >> 31)) & 3) as usize]
    })
}
