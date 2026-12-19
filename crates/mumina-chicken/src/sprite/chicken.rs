//! The chicken: design-space body parts, pixel-space details and level features.

use super::breed_art::{self, Traits};
use super::shape::{ell, ell_n, rot_ell, tri, zigzag};
use super::{Canvas, Look, Px, Rgb, SIDE, Tone, ball, blend, hat_art, part, px, shade, to_px};
use crate::look::{has, palette_color, pattern_pixel, scale};
use mumina_protocol::coop::HatId;

/// Top-left of the `PATTERN_SIDE`² design-space box the pattern maps onto (1 cell = 1 unit).
pub(super) const BOX_X: f32 = 16.0;
pub(super) const BOX_Y: f32 = 20.0;
/// Head circle and the top-centre point hats sit on.
pub(super) const HEAD: (f32, f32, f32) = (40.5, 27.5, 7.5);
const HEAD_TOP: (f32, f32) = (40.5, 20.0);
pub(super) const BODY: [f32; 4] = [29.5, 42.0, 13.5, 10.0];
pub(super) const RUMP: [f32; 4] = [21.0, 37.5, 6.5, 6.0];
pub(super) const NECK: [f32; 4] = [37.5, 34.5, 5.5, 6.5];
const EYE: (f32, f32) = (43.6, 24.6);
/// The chicken sits this much lower in design space than the pattern box suggests (short legs).
const DROP: f32 = 3.0;

const ORANGE: u32 = 0xF5_9A_23;
const GOLD: u32 = 0xF7_C5_31;
pub(super) const RED: u32 = 0xE0_30_3A;
pub(super) const ROYAL: u32 = 0xF2_C2_30;
const GEM: u32 = 0xE0_20_50;
const HACKLE_GOLD: u32 = 0xF0_B0_30;
const SPUR: u32 = 0xEC_E0_C4;
const EYE_DARK: Rgb = [24, 18, 30];
const WHITE: Rgb = [255, 255, 255];
const GLOW: Rgb = [255, 238, 150];

pub(super) fn on(u: f32, v: f32, e: [f32; 4]) -> Option<(f32, f32)> {
    ell_n(u, v, e[0], e[1], e[2], e[3])
}

/// Body, rump, neck or head: where the pattern can show.
pub(super) fn in_silhouette(u: f32, v: f32) -> bool {
    ell(u, v, HEAD.0, HEAD.1, HEAD.2, HEAD.2)
        || [BODY, RUMP, NECK].iter().any(|e| on(u, v, *e).is_some())
}

pub(super) struct Chick<'a> {
    pub(super) color: u32,
    pattern: &'a [u8],
    pub(super) level: u8,
    hat: Option<HatId>,
    pub(super) comb_hidden: bool,
    /// What the breed changes (all classic for breed 0).
    pub(super) t: &'static Traits,
}

impl Chick<'_> {
    pub(super) fn has(&self, min: u8) -> bool {
        has(self.level, min)
    }

    /// Feather colour at a design point: the pattern cell when painted, else the base colour.
    pub(super) fn feather(&self, u: f32, v: f32) -> Option<u32> {
        let (gx, gy) = (u - BOX_X, v - BOX_Y);
        if gx >= 0.0 && gy >= 0.0 {
            palette_color(pattern_pixel(self.pattern, gx as usize, gy as usize))
        } else {
            None
        }
    }

    fn sample(&self, u: f32, v: f32) -> Option<Px> {
        let v = v - DROP;
        if let Some(id) = self.hat
            && let Some((c, t)) = hat_art::sample(id, u - HEAD_TOP.0, v - HEAD_TOP.1)
        {
            return px(c, t, part::HAT);
        }
        let beak = self
            .t
            .beak
            .unwrap_or(if self.has(40) { GOLD } else { ORANGE });
        if tri(u, v, (46.0, 25.3), (52.6, 28.3), (46.0, 28.3)) {
            let t = if v < 26.6 { Tone::Light } else { Tone::Base };
            return px(beak, t, part::BEAK);
        }
        if tri(u, v, (46.0, 28.3), (51.0, 28.3), (46.0, 30.5)) {
            return px(beak, Tone::Shadow, part::BEAK);
        }
        if let Some(p) = self.front(u, v) {
            return Some(p);
        }
        if self.has(5)
            && let Some((cy, rx, ry)) = breed_art::wattle(self.t, self.has(12))
            && let Some((a, b)) = ell_n(u, v, 47.0, cy, rx, ry)
        {
            return px(self.t.flesh, ball(a, b), part::WATTLE);
        }
        let feather = self.feather(u, v);
        let color = feather.unwrap_or(self.color);
        if let Some((a, b)) = ell_n(u, v, HEAD.0, HEAD.1, HEAD.2, HEAD.2) {
            if self.t.bare_neck && v > 29.6 && u < 45.0 {
                return px(breed_art::SKIN, ball(a, b), part::HEAD);
            }
            return px(color, ball(a, b), part::HEAD);
        }
        if let Some(t) = self.hackle(u, v) {
            let c = feather.unwrap_or_else(|| blend(self.color, HACKLE_GOLD, 0.5));
            return px(c, t, part::HACKLE);
        }
        if let Some(t) = self.wing(u, v) {
            return px(color, self.lace(u, v, t, feather), part::WING);
        }
        for e in [BODY, NECK, RUMP] {
            if let Some((a, b)) = on(u, v, e) {
                if e == NECK && self.t.bare_neck {
                    return px(breed_art::SKIN, ball(a, b), breed_art::SKIN_PART);
                }
                return px(color, self.lace(u, v, ball(a, b), feather), part::FEATHER);
            }
        }
        self.back(u, v)
            .or_else(|| self.crest(u, v))
            .or_else(|| self.comb(u, v))
            .or_else(|| self.sickles(u, v))
            .or_else(|| self.tail(u, v))
    }

    /// Pointed golden neck feathers draped over the shoulders and back.
    fn hackle(&self, u: f32, v: f32) -> Option<Tone> {
        if !self.has(self.t.hackle_level) || !ell(u, v, 35.5, 33.5, 10.0, 7.5) || u > 45.0 {
            return None;
        }
        let z = zigzag(u + 0.6, 2.6);
        let bottom = 37.0 + 2.8 * z;
        if v > bottom {
            return None;
        }
        Some(if v > bottom - 1.2 {
            Tone::Shadow
        } else if z < 0.18 && v > 31.0 {
            Tone::Deep
        } else if v < 31.5 {
            Tone::Light
        } else {
            Tone::Base
        })
    }

    fn wing(&self, u: f32, v: f32) -> Option<Tone> {
        if self.has(16) {
            let tips = [(17.2, 43.2, 8.0), (18.0, 45.9, -3.0), (19.2, 48.4, -16.0)];
            for (i, (cx, cy, angle)) in tips.into_iter().enumerate() {
                if rot_ell(u, v, cx, cy, 5.4, 1.4, angle) {
                    return Some(if i == 1 { Tone::Shadow } else { Tone::Base });
                }
            }
        }
        let inside =
            ell(u, v, 31.0, 41.0, 7.0, 5.0) || tri(u, v, (31.0, 36.0), (31.0, 46.0), (17.5, 45.5));
        if !inside {
            return None;
        }
        Some(
            if super::shape::seg(u, v, (30.0, 43.0), (21.0, 44.6), 0.5) {
                Tone::Deep
            } else if v < 37.8 {
                Tone::Light
            } else if v < 43.0 {
                Tone::Base
            } else {
                Tone::Shadow
            },
        )
    }

    fn crest(&self, u: f32, v: f32) -> Option<Px> {
        if !self.has(self.t.crest_level) || self.comb_hidden {
            return None;
        }
        let plumes = [
            (33.0, 21.6, 24.0, 5.4, Tone::Light),
            (32.4, 24.4, 8.0, 5.6, Tone::Base),
            (33.0, 27.4, -8.0, 5.0, Tone::Shadow),
        ];
        plumes
            .into_iter()
            .find(|&(cx, cy, angle, rx, _)| rot_ell(u, v, cx, cy, rx, 1.7, angle))
            .and_then(|(.., t)| px(self.color, t, part::COMB))
    }

    fn comb(&self, u: f32, v: f32) -> Option<Px> {
        if !self.has(3) || self.comb_hidden {
            return None;
        }
        if let Some(hit) = self.breed_comb(u, v) {
            return hit;
        }
        let royal = self.has(100);
        let color = if royal { ROYAL } else { self.t.flesh };
        if royal && let Some((a, b)) = ell_n(u, v, 40.8, 17.4, 1.3, 1.3) {
            return px(GEM, ball(a, b), part::COMB);
        }
        let lobes: &[[f32; 3]] = if royal {
            &[
                [36.2, 18.2, 2.5],
                [38.6, 15.4, 2.7],
                [41.6, 14.4, 2.9],
                [44.6, 16.0, 2.6],
                [46.8, 18.8, 2.0],
            ]
        } else if self.has(12) {
            &[
                [36.8, 18.6, 2.3],
                [39.2, 16.3, 2.5],
                [42.0, 15.9, 2.5],
                [44.6, 17.6, 2.2],
            ]
        } else {
            &[[39.4, 18.6, 1.7], [41.9, 18.2, 1.7]]
        };
        for &[cx, cy, r] in lobes {
            if let Some((a, b)) = ell_n(u, v, cx, cy, r, r) {
                return px(color, ball(a, b), part::COMB);
            }
        }
        let (rx, ry) = if self.has(12) { (5.2, 2.2) } else { (2.8, 1.3) };
        ell_n(u, v, 40.6, 19.7, rx, ry).and_then(|(a, b)| px(color, ball(a, b), part::COMB))
    }

    /// Long arching rooster plumes over the tail.
    fn sickles(&self, u: f32, v: f32) -> Option<Px> {
        if !self.has(self.t.sickle_level) {
            return None;
        }
        let arcs = [
            (16.0, 32.0, 9.0, 10.6, -55.0, 158.0),
            (16.5, 33.5, 6.6, 8.0, -48.0, 168.0),
        ];
        for (cx, cy, r0, r1, a0, a1) in arcs {
            let (dx, dy) = (u - cx, v - cy);
            let r = dx.hypot(dy);
            let a = dy.atan2(dx).to_degrees();
            if r >= r0 && r <= r1 && (a <= a0 || a >= a1) {
                let t = if r < r0 + 0.8 { Tone::Base } else { Tone::Deep };
                return px(self.color, t, part::SICKLE);
            }
        }
        None
    }

    fn tail(&self, u: f32, v: f32) -> Option<Px> {
        if let Some(hit) = self.breed_tail(u, v) {
            return hit;
        }
        if !self.has(8) {
            let t = if v < 33.0 { Tone::Base } else { Tone::Shadow };
            return tri(u, v, (21.0, 34.0), (13.5, 29.0), (17.5, 39.5))
                .then(|| px(self.color, t, part::TAIL))
                .flatten();
        }
        let fan = [
            (15.6, 27.4, -110.0, Tone::Base),
            (13.0, 30.0, -135.0, Tone::Shadow),
            (12.0, 34.0, -160.0, Tone::Base),
        ];
        fan.into_iter()
            .find(|&(cx, cy, angle, _)| rot_ell(u, v, cx, cy, 7.6, 2.5, angle))
            .and_then(|(.., t)| px(self.color, self.lace(u, v, t, None), part::TAIL))
    }
}

/// Sprite scale of a look at `level` (breeds can be smaller).
fn look_scale(look: &Look, level: u8) -> f32 {
    scale(level) * breed_art::traits(look.breed).size
}

pub(super) fn draw(canvas: &mut Canvas, look: &Look, level: u8) {
    let s = look_scale(look, level);
    let t = breed_art::traits(look.breed);
    let hat = look.hat.filter(|h| hat_art::exists(*h));
    let chick = Chick {
        color: look.color,
        pattern: look.pattern,
        level,
        hat,
        comb_hidden: hat.is_some_and(hat_art::hides_comb),
        t,
    };
    canvas.fill(s, |u, v| chick.sample(u, v));
    legs(canvas, s, level, t);
    if !has(level, 3) && t.tuft {
        tuft(canvas, s, shade(look.color, Tone::Light));
    }
    eye(canvas, s, level);
}

fn legs(canvas: &mut Canvas, s: f32, level: u8, t: &Traits) {
    let color = t.legs.unwrap_or(if has(level, 40) { GOLD } else { ORANGE });
    let width = if s >= 0.8 { 2 } else { 1 };
    let toes = 1 + (3.0 * s).round() as i32;
    let foot = SIDE - 3;
    for (hip, tone) in [(27.0, Tone::Shadow), (33.0, Tone::Base)] {
        let (x, top) = to_px(hip, 49.0 + DROP, s);
        let c = shade(color, tone);
        for y in top..foot {
            for k in 0..width {
                canvas.put_if_empty(x + k, y, c, part::LEG);
            }
        }
        for k in -1..width + toes {
            canvas.put_if_empty(x + k, foot, c, part::LEG);
        }
        if has(level, t.spur_level) {
            let y = top + (foot - top) * 3 / 5;
            canvas.put_if_empty(x - 1, y, shade(SPUR, Tone::Base), part::LEG);
            if t.long_spurs {
                canvas.put_if_empty(x - 2, y - 1, shade(SPUR, Tone::Light), part::LEG);
            }
        }
    }
}

/// Three downy pixels on top of a fresh chick's head.
fn tuft(canvas: &mut Canvas, s: f32, c: Rgb) {
    let (x, _) = to_px(HEAD_TOP.0, HEAD_TOP.1 + DROP, s);
    let Some(top) = (0..SIDE).find(|&y| canvas.part_at(x, y) != part::EMPTY) else {
        return;
    };
    for (dx, dy) in [(0, -1), (-1, -2), (1, -2)] {
        canvas.put_if_empty(x + dx, top + dy, c, part::HEAD);
    }
}

fn eye(canvas: &mut Canvas, s: f32, level: u8) {
    let (x, y) = to_px(EYE.0, EYE.1 + DROP, s);
    let (w, h, glints): (i32, i32, &[(i32, i32, Rgb)]) = if has(level, 50) {
        (
            3,
            3,
            &[(2, 0, WHITE), (1, 0, WHITE), (0, 2, [150, 200, 255])],
        )
    } else if s >= 0.7 {
        (2, 3, &[(1, 0, WHITE)])
    } else {
        (2, 2, &[(1, 0, WHITE)])
    };
    for dy in 0..h {
        for dx in 0..w {
            canvas.put(x + dx - w / 2, y + dy - h / 2, EYE_DARK, part::DETAIL);
        }
    }
    for &(dx, dy, c) in glints {
        canvas.put(x + dx - w / 2, y + dy - h / 2, c, part::DETAIL);
    }
}

/// Glow and sparkles, drawn after the outline.
pub(super) fn effects(canvas: &mut Canvas, look: &Look, level: u8) {
    let s = look_scale(look, level);
    if has(level, 75) {
        aura(canvas);
        for (x, y) in [(7, 12), (57, 9), (5, 46), (59, 38)] {
            star(canvas, x, y);
        }
    }
    if has(level, 50) {
        let (x, y) = to_px(51.0, 18.5 + DROP, s);
        star(canvas, x, y);
    }
}

fn aura(canvas: &mut Canvas) {
    let solid = |c: &Canvas, x: i32, y: i32| {
        let p = c.part_at(x, y);
        p != part::EMPTY && p != part::GLOW
    };
    for y in 0..SIDE {
        for x in 0..SIDE {
            if canvas.part_at(x, y) != part::EMPTY {
                continue;
            }
            let near = |r: i32| (-r..=r).any(|dy| (-r..=r).any(|dx| solid(canvas, x + dx, y + dy)));
            if near(1) {
                canvas.put_alpha(x, y, GLOW, 150, part::GLOW);
            } else if near(2) {
                canvas.put_alpha(x, y, GLOW, 70, part::GLOW);
            }
        }
    }
}

/// A small four-pointed twinkle on empty or glowing pixels.
fn star(canvas: &mut Canvas, x: i32, y: i32) {
    let arm: Rgb = [255, 236, 140];
    for (dx, dy, c) in [
        (0, 0, WHITE),
        (1, 0, arm),
        (-1, 0, arm),
        (0, 1, arm),
        (0, -1, arm),
    ] {
        let p = canvas.part_at(x + dx, y + dy);
        if p == part::EMPTY || p == part::GLOW {
            canvas.put(x + dx, y + dy, c, part::GLOW);
        }
    }
}
