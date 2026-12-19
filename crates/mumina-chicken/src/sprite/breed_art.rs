//! Breeds: what each body style changes about the classic hen, and the breed-only parts.
//!
//! The head, body, neck and rump stay where they are for every breed (so patterns, hats and
//! the eye line up); breeds vary the comb, crest, wattle, tail, neck skin, fluff and feet.

use std::f32::consts::TAU;

use super::chicken::{Chick, HEAD, RED};
use super::shape::{ell, ell_n, rot_ell, zigzag};
use super::{Px, Tone, ball, blend, part, px};

/// Bare skin (naked neck) and the part id it draws with (below the body, so the body inks it).
pub(super) const SKIN: u32 = 0xE8_7C_82;
pub(super) const SKIN_PART: u8 = part::TAIL;
/// Crests, pom-poms and ear tufts sit over the head.
const CREST_PART: u8 = part::WATTLE;
/// A level nothing reaches: the feature never shows.
const NEVER: u8 = u8::MAX;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Comb {
    /// The classic single comb (growing, royal at 100).
    Single,
    /// Tall, serrated rooster comb.
    Tall,
    Walnut,
    Rose,
    Pea,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tail {
    Classic,
    /// Big cascading sickles over the classic fan.
    Cascade,
    /// A fan pointing straight up.
    Upright,
    /// A round fluffy cushion.
    Puff,
    /// Classic fan plus very long streamers sweeping to the ground.
    Streamers,
    /// Feathers curling into little rings.
    Curly,
    /// Rumpless: no tail at all.
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Body {
    Plain,
    /// A scalloped puff of fluff around the body and neck.
    Fluff,
    /// Spiky outward-curling feathers around the body and neck.
    Frizz,
    /// A puffed-out breast.
    Chest,
    /// A fluffy skirt over the legs.
    Skirt,
    /// Every feather edged with a dark line.
    Laced,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Crown {
    None,
    /// Silkie pom-pom.
    Pom,
    /// Polish: a huge pom-pom crest and a beard.
    Polish,
    /// Araucana: feather tufts sprouting from the cheeks.
    EarTufts,
    /// Ayam Cemani: dark face skin.
    DarkFace,
    /// Frizzle: a messy curl behind the head.
    Curls,
}

/// What a breed changes. `CLASSIC` draws the original hen.
#[derive(Clone, Copy, Debug)]
pub(super) struct Traits {
    /// Size factor on top of the level growth.
    pub size: f32,
    pub comb: Comb,
    pub tail: Tail,
    pub body: Body,
    pub crown: Crown,
    /// Comb and wattle colour.
    pub flesh: u32,
    /// Fixed beak / leg colours (`None`: orange, golden from level 40).
    pub beak: Option<u32>,
    pub legs: Option<u32>,
    /// Wattle shape `(small, big)` as `(cy, rx, ry)`, `None` for no wattle.
    pub wattle: Option<([f32; 3], [f32; 3])>,
    pub hackle_level: u8,
    pub sickle_level: u8,
    pub crest_level: u8,
    pub spur_level: u8,
    pub long_spurs: bool,
    pub bare_neck: bool,
    pub slippers: bool,
    /// The three downy pixels on a fresh chick's head.
    pub tuft: bool,
}

const CLASSIC_WATTLE: Option<([f32; 3], [f32; 3])> = Some(([31.0, 1.5, 2.2], [31.8, 1.9, 3.0]));

const CLASSIC: Traits = Traits {
    size: 1.0,
    comb: Comb::Single,
    tail: Tail::Classic,
    body: Body::Plain,
    crown: Crown::None,
    flesh: RED,
    beak: None,
    legs: None,
    wattle: CLASSIC_WATTLE,
    hackle_level: 60,
    sickle_level: 25,
    crest_level: 30,
    spur_level: 20,
    long_spurs: false,
    bare_neck: false,
    slippers: false,
    tuft: true,
};

const DARK: u32 = 0x4A_2A_52;

/// Index = `Chicken::breed` (see `crate::BREEDS`).
static TRAITS: [Traits; 12] = [
    CLASSIC,
    // Silkie
    Traits {
        comb: Comb::Walnut,
        tail: Tail::Puff,
        body: Body::Fluff,
        crown: Crown::Pom,
        flesh: 0x8A_30_5C,
        beak: Some(0x8C_94_B0),
        legs: Some(0x7B_86_A6),
        wattle: None,
        hackle_level: NEVER,
        sickle_level: NEVER,
        crest_level: NEVER,
        tuft: false,
        ..CLASSIC
    },
    // Rooster
    Traits {
        comb: Comb::Tall,
        tail: Tail::Cascade,
        body: Body::Chest,
        wattle: Some(([31.6, 1.7, 2.9], [32.9, 2.2, 4.3])),
        hackle_level: 12,
        sickle_level: NEVER,
        crest_level: NEVER,
        spur_level: 8,
        long_spurs: true,
        ..CLASSIC
    },
    // Bantam
    Traits {
        size: 0.78,
        tail: Tail::Upright,
        body: Body::Chest,
        ..CLASSIC
    },
    // Frizzle
    Traits {
        tail: Tail::Curly,
        body: Body::Frizz,
        crown: Crown::Curls,
        crest_level: NEVER,
        ..CLASSIC
    },
    // Naked Neck
    Traits {
        bare_neck: true,
        hackle_level: NEVER,
        crest_level: NEVER,
        ..CLASSIC
    },
    // Polish
    Traits {
        comb: Comb::None,
        crown: Crown::Polish,
        wattle: None,
        crest_level: NEVER,
        tuft: false,
        ..CLASSIC
    },
    // Cochin
    Traits {
        tail: Tail::Puff,
        body: Body::Skirt,
        sickle_level: NEVER,
        slippers: true,
        ..CLASSIC
    },
    // Phoenix
    Traits {
        tail: Tail::Streamers,
        ..CLASSIC
    },
    // Araucana
    Traits {
        comb: Comb::Pea,
        tail: Tail::None,
        crown: Crown::EarTufts,
        sickle_level: NEVER,
        crest_level: NEVER,
        ..CLASSIC
    },
    // Sebright
    Traits {
        comb: Comb::Rose,
        tail: Tail::Upright,
        body: Body::Laced,
        ..CLASSIC
    },
    // Ayam Cemani
    Traits {
        crown: Crown::DarkFace,
        flesh: DARK,
        beak: Some(0x3C_36_46),
        legs: Some(0x30_2C_3A),
        ..CLASSIC
    },
];

/// The traits of a breed (unknown breeds are classic).
pub(super) fn traits(breed: u8) -> &'static Traits {
    TRAITS.get(usize::from(breed)).unwrap_or(&TRAITS[0])
}

/// Number of breeds with art (must match `crate::BREEDS`).
#[cfg(test)]
pub(super) const ART_COUNT: usize = TRAITS.len();

/// Wattle ellipse `(cy, rx, ry)` at the current size.
pub(super) fn wattle(t: &Traits, big: bool) -> Option<(f32, f32, f32)> {
    t.wattle
        .map(|(small, large)| if big { large } else { small })
        .map(|[cy, rx, ry]| (cy, rx, ry))
}

/// Inside an ellipse whose edge is `lobes` round scallops `amp` deep. Returns the ball
/// coordinates for shading and which lobe the point is in.
pub(super) fn scallop(
    u: f32,
    v: f32,
    e: [f32; 4],
    lobes: f32,
    amp: f32,
) -> Option<(f32, f32, i32)> {
    edged(u, v, e, lobes, amp, |w| {
        (1.0 - (2.0 * w - 1.0).powi(2)).sqrt()
    })
}

/// Like `scallop` with pointed spikes.
fn spiky(u: f32, v: f32, e: [f32; 4], lobes: f32, amp: f32) -> Option<(f32, f32, i32)> {
    edged(u, v, e, lobes, amp, |w| zigzag(w, 1.0))
}

fn edged(
    u: f32,
    v: f32,
    [cx, cy, rx, ry]: [f32; 4],
    lobes: f32,
    amp: f32,
    bump: impl Fn(f32) -> f32,
) -> Option<(f32, f32, i32)> {
    let (a, b) = ((u - cx) / rx, (v - cy) / ry);
    let r = a.hypot(b);
    if r > 1.0 {
        return None;
    }
    let turn = (b.atan2(a) / TAU).rem_euclid(1.0) * lobes;
    let limit = 1.0 - amp + amp * bump(turn.fract());
    (r <= limit).then_some((a, b, turn as i32))
}

/// 0.55 at level 1 growing to 1 at `full`.
fn grow(level: u8, full: u8) -> f32 {
    0.55 + 0.45 * f32::from(level.clamp(1, full) - 1) / f32::from(full - 1)
}

impl Chick<'_> {
    /// Breed parts drawn over the head (after the beak).
    pub(super) fn front(&self, u: f32, v: f32) -> Option<Px> {
        match self.t.crown {
            Crown::None | Crown::Curls => None,
            Crown::Pom => {
                if self.comb_hidden && v < 20.5 {
                    return None;
                }
                let k = grow(self.level, 30);
                let e = [37.6, 24.6 - 5.0 * k, 6.4 * k, 5.2 * k];
                let (a, b, _) = scallop(u, v, e, 11.0, 0.22)?;
                px(self.color, ball(a, b), CREST_PART)
            }
            Crown::Polish => self.polish(u, v),
            Crown::EarTufts => {
                let k = grow(self.level, 20);
                let tufts = [(196.0, 9.0, Tone::Light), (172.0, 7.6, Tone::Base)];
                tufts.into_iter().find_map(|(angle, len, tone)| {
                    let len = len * k;
                    let (sin, cos) = f32::to_radians(angle).sin_cos();
                    let (cx, cy) = (36.6 + cos * len * 0.5, 29.4 + sin * len * 0.5);
                    rot_ell(u, v, cx, cy, len * 0.55, 1.6, angle)
                        .then(|| px(blend(self.color, 0xFF_F8_E8, 0.5), tone, CREST_PART))
                        .flatten()
                })
            }
            Crown::DarkFace => {
                if !ell(u, v, HEAD.0, HEAD.1, HEAD.2, HEAD.2) {
                    return None;
                }
                let (a, b) = ell_n(u, v, 44.8, 27.6, 3.8, 3.4)?;
                px(self.t.flesh, ball(a * 0.6, b * 0.6), part::HEAD)
            }
        }
    }

    fn polish(&self, u: f32, v: f32) -> Option<Px> {
        let color = blend(self.color, 0xFF_F6_E0, 0.45);
        if self.has(5)
            && let Some((a, b, _)) = scallop(u, v, [45.4, 32.4, 3.2, 2.4], 6.0, 0.3)
        {
            return px(color, ball(a, b), CREST_PART);
        }
        if self.comb_hidden && v < 21.0 {
            return None;
        }
        let k = grow(self.level, 30);
        let (rx, ry) = (8.6 * k, 6.9 * k);
        let e = [39.6, 24.6 - ry * 0.95, rx, ry];
        let (a, b, _) = scallop(u, v, e, 13.0, 0.15)?;
        let streak = zigzag(a * 4.0 + b * 1.5, 1.0) < 0.16 && b > -0.4;
        let tone = match ball(a, b) {
            Tone::Light if streak => Tone::Base,
            Tone::Base if streak => Tone::Shadow,
            t => t,
        };
        px(color, tone, CREST_PART)
    }

    /// Breed parts behind everything else (after the body, before the comb and tail).
    pub(super) fn back(&self, u: f32, v: f32) -> Option<Px> {
        let fluff = |e: [f32; 4], lobes, amp| {
            scallop(u, v, e, lobes, amp)
                .and_then(|(a, b, _)| px(self.color, ball(a, b), part::FEATHER))
        };
        let hit = match self.t.body {
            Body::Plain | Body::Laced => None,
            Body::Fluff => fluff([36.4, 31.6, 8.6, 8.2], 10.0, 0.16)
                .or_else(|| fluff([28.6, 42.6, 16.2, 12.6], 16.0, 0.12)),
            Body::Frizz => self.frizz(u, v),
            Body::Chest => ell_n(u, v, 40.2, 40.4, 5.8, 6.6)
                .and_then(|(a, b)| px(self.color, ball(a, b), part::FEATHER)),
            Body::Skirt => fluff([29.0, 46.2, 15.8, 7.2], 14.0, 0.14),
        };
        if hit.is_some() {
            return hit;
        }
        if self.t.slippers {
            for cx in [28.2, 34.2] {
                if let Some(p) = fluff([cx, 56.4, 4.4, 2.7], 6.0, 0.28) {
                    return Some(p);
                }
            }
        }
        if self.t.bare_neck {
            if let Some((a, b, _)) = spiky(u, v, [43.4, 37.4, 2.9, 2.0], 6.0, 0.45) {
                return px(self.color, ball(a, b), part::FEATHER);
            }
            if let Some((a, b)) = ell_n(u, v, 37.6, 32.6, 6.8, 7.2) {
                return px(SKIN, ball(a, b), SKIN_PART);
            }
        }
        if self.t.crown == Crown::Curls
            && let Some((a, b, i)) = spiky(u, v, [35.4, 21.8, 4.3, 3.5], 7.0, 0.5)
        {
            let tone = if i % 2 == 0 { ball(a, b) } else { Tone::Shadow };
            return px(self.color, tone, part::TAIL);
        }
        None
    }

    fn frizz(&self, u: f32, v: f32) -> Option<Px> {
        let curl = |hit: Option<(f32, f32, i32)>| {
            hit.and_then(|(a, b, i)| {
                let tone = match (i % 2 == 0, ball(a * 0.8, b * 0.8)) {
                    (true, t) => t,
                    (false, Tone::Light) => Tone::Base,
                    (false, _) => Tone::Shadow,
                };
                px(self.color, tone, part::FEATHER)
            })
        };
        curl(spiky(u, v, [37.6, 32.0, 10.6, 10.2], 12.0, 0.42)).or_else(|| {
            if v > 46.5 {
                return None;
            }
            curl(spiky(u, v, [29.0, 41.2, 18.4, 14.2], 22.0, 0.36))
        })
    }

    /// Dark feather edges for laced breeds (unpainted feathers only).
    pub(super) fn lace(&self, u: f32, v: f32, tone: Tone, feather: Option<u32>) -> Tone {
        if self.t.body != Body::Laced || feather.is_some() || !self.has(3) {
            return tone;
        }
        const W: f32 = 3.8;
        const H: f32 = 3.0;
        let row = (v / H).floor();
        let shift = if row.rem_euclid(2.0) == 1.0 {
            W / 2.0
        } else {
            0.0
        };
        let col = ((u + shift) / W).floor();
        let (cx, cy) = (col * W + W / 2.0 - shift, row * H + 0.4);
        let d = ((u - cx) / (W * 0.62)).hypot((v - cy) / (H * 0.95));
        if d > 0.8 && v > cy - 0.2 {
            Tone::Deep
        } else {
            tone
        }
    }
}
