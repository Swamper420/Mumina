//! Pixel art for every hat in `crate::hats::HATS`.
//!
//! Coordinates are design units relative to the top centre of the head (x forward, y down);
//! the head is a circle of radius 7.5 below the origin.

use super::Tone::{self, Base as B, Deep as D, Light as L, Shadow as S};
use super::ball;
use super::shape::{ell, ell_n, hash, rect, rot_ell, seg, tri, zigzag};
use crate::hats::HATS;
use mumina_protocol::coop::HatId;

type Hit = Option<(u32, Tone)>;

pub(super) fn exists(id: HatId) -> bool {
    usize::from(id) < HATS.len()
}

/// Hats that cover the comb and crest (all but the bow and the halo).
pub(super) fn hides_comb(id: HatId) -> bool {
    !matches!(id, 4 | 19)
}

/// Lit side of a vertical cylinder of half width `hw` around `cx`.
fn cyl(x: f32, cx: f32, hw: f32) -> Tone {
    let r = (x - cx) / hw.max(0.5);
    if r > 0.2 && r < 0.75 {
        L
    } else if r < -0.5 {
        S
    } else {
        B
    }
}

/// Upper half of an ellipse (a dome) with ball shading.
fn dome(x: f32, y: f32, cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Tone> {
    if y > cy {
        return None;
    }
    ell_n(x, y, cx, cy, rx, ry).map(|(a, b)| ball(a, b))
}

fn hit(c: u32, t: Tone) -> Hit {
    Some((c, t))
}

pub(super) fn sample(id: HatId, x: f32, y: f32) -> Hit {
    match id {
        0 => party(x, y),
        1 => beanie(x, y),
        2 => cap(x, y),
        3 => bucket(x, y),
        4 => bow(x, y),
        5 => eggshell(x, y),
        6 => top_hat(x, y),
        7 => cowboy(x, y),
        8 => chef(x, y),
        9 => flowers(x, y),
        10 => beret(x, y),
        11 => fez(x, y),
        12 => propeller(x, y),
        13 => sombrero(x, y),
        14 => pirate(x, y),
        15 => viking(x, y),
        16 => wizard(x, y),
        17 => tiara(x, y),
        18 => crown(x, y),
        19 => halo(x, y),
        _ => None,
    }
}

fn party(x: f32, y: f32) -> Hit {
    if let Some((a, b)) = ell_n(x, y, 0.8, -12.8, 2.0, 2.0) {
        return hit(0xFF_E1_4D, ball(a, b));
    }
    if !tri(x, y, (0.8, -12.0), (-5.4, 2.8), (6.2, 2.8)) {
        return None;
    }
    if y > 1.4 {
        return hit(0xFF_E1_4D, if y > 2.2 { S } else { B });
    }
    let hw = (y + 12.0) / 14.8 * 5.8;
    let stripe = ((x * 0.8 - y + 40.0) / 3.0).floor() as i32 % 2 == 0;
    let c = if stripe { 0xFF_5F_A2 } else { 0x4F_C3_F7 };
    hit(c, cyl(x, 0.4, hw))
}

fn beanie(x: f32, y: f32) -> Hit {
    if let Some((a, b)) = ell_n(x, y, 0.0, -5.6, 2.7, 2.5) {
        return hit(0xF4_F4_F4, ball(a, b));
    }
    let t = dome(x, y, 0.0, 3.2, 8.0, 8.4)?;
    if y > 0.0 {
        let rib = (x + 20.0).floor() as i32 % 2 == 0;
        return hit(0xC8_28_3A, if rib { B } else { S });
    }
    hit(0xE0_39_3F, t)
}

fn cap(x: f32, y: f32) -> Hit {
    if ell(x, y, -0.4, -4.4, 1.2, 0.9) {
        return hit(0x23_4F_C0, B);
    }
    if x > 4.0 && ell(x, y, 8.8, 2.4, 5.8, 1.3) {
        return hit(0x1E_3E_96, if y < 2.2 { B } else { S });
    }
    let t = dome(x, y, -0.4, 3.0, 7.6, 7.2)?;
    if (x - 1.6).abs() < 0.45 {
        return hit(0x2F_66_D8, S);
    }
    if x > 2.0 && y > -2.5 {
        return hit(0xF2_F2_F2, if y > 1.8 { S } else { B });
    }
    hit(0x2F_66_D8, t)
}

fn bucket(x: f32, y: f32) -> Hit {
    let khaki = 0xC2_AE_72;
    if (1.2..4.6).contains(&y) {
        let hw = 7.4 + (y - 1.2) * 1.0;
        if x.abs() <= hw {
            let stitch = (y - 3.0).abs() < 0.4 && (x + 20.0).floor() as i32 % 2 == 0;
            return hit(
                khaki,
                if stitch {
                    D
                } else if y > 3.6 {
                    S
                } else {
                    B
                },
            );
        }
    }
    if (-5.0..1.2).contains(&y) {
        let hw = 5.0 + (y + 5.0) * 0.26;
        let corner = y < -4.0 && x.abs() > hw - 1.0;
        if x.abs() <= hw && !corner {
            let c = if y >= -0.8 { 0x6E_54_34 } else { khaki };
            return hit(c, cyl(x, 0.0, hw));
        }
    }
    None
}

fn bow(x: f32, y: f32) -> Hit {
    let pink = 0xFF_4F_8B;
    if ell(x, y, -2.0, -0.6, 1.5, 1.7) {
        return hit(pink, B);
    }
    let tone = |y: f32| {
        if y < -2.0 {
            L
        } else if y > 1.2 {
            S
        } else {
            B
        }
    };
    let left =
        tri(x, y, (-2.0, -0.6), (-8.0, -4.8), (-8.0, 3.6)) || ell(x, y, -7.8, -0.6, 1.5, 4.0);
    let right = tri(x, y, (-2.0, -0.6), (4.0, -4.8), (4.0, 3.6)) || ell(x, y, 3.8, -0.6, 1.5, 4.0);
    if left || right {
        let fold = ell(x, y, -2.0, -0.6, 3.0, 1.0);
        return hit(pink, if fold { S } else { tone(y) });
    }
    if seg(x, y, (-2.6, 0.6), (-4.6, 4.6), 0.75) || seg(x, y, (-1.4, 0.6), (0.4, 4.2), 0.75) {
        return hit(pink, D);
    }
    None
}

fn eggshell(x: f32, y: f32) -> Hit {
    if y > 0.6 + 2.8 * zigzag(x + 0.75, 3.0) {
        return None;
    }
    let (a, b) = ell_n(x, y, 0.0, 3.2, 8.6, 9.4)?;
    let spot = hash(x.floor() as i32 + 100, y.floor() as i32 + 100).is_multiple_of(9);
    hit(if spot { 0xB0_8A_5A } else { 0xF6_ED_D6 }, ball(a, b))
}

fn top_hat(x: f32, y: f32) -> Hit {
    let black = 0x2B_2B_36;
    if ell(x, y, 0.0, 1.6, 9.8, 1.9) {
        return hit(black, if y < 1.2 { B } else { S });
    }
    if !rect(x, y, -5.2, -12.4, 5.2, 1.0) {
        return None;
    }
    let band = (-3.6..-1.0).contains(&y);
    let t = if y < -11.4 { L } else { cyl(x, 0.0, 5.2) };
    hit(if band { 0xC8_28_3A } else { black }, t)
}

fn cowboy(x: f32, y: f32) -> Hit {
    let brown = 0xB2_7A_3E;
    if x.abs() <= 12.6 {
        let curl = ((x.abs() - 6.0) / 6.6).max(0.0);
        let top = 0.6 - 3.6 * curl * curl;
        if y >= top && y < top + 2.1 {
            return hit(brown, if y - top < 0.9 { L } else { S });
        }
    }
    if x.abs() <= 5.4 && y < 1.0 {
        let dent = 1.6 * (1.0 - x.abs() / 2.2).max(0.0);
        let round = (x.abs() - 4.2).max(0.0) * 1.3;
        if y >= -7.4 + dent + round {
            let band = (-1.8..0.6).contains(&y);
            return hit(if band { 0x5A_3A_1E } else { brown }, cyl(x, 0.0, 5.4));
        }
    }
    None
}

fn chef(x: f32, y: f32) -> Hit {
    let white = 0xF6_F7_FA;
    if rect(x, y, -5.8, -3.0, 5.8, 2.6) {
        let pleat = (x + 5.8).rem_euclid(2.4) < 0.6;
        return hit(white, if pleat || y > 1.8 { S } else { B });
    }
    for (cx, cy, rx, ry) in [
        (0.0, -9.6, 4.6, 4.2),
        (-3.7, -7.4, 4.0, 3.9),
        (3.7, -7.4, 4.0, 3.9),
    ] {
        if let Some((a, b)) = ell_n(x, y, cx, cy, rx, ry) {
            return hit(white, ball(a, b));
        }
    }
    rect(x, y, -6.0, -7.4, 6.0, -3.0).then_some((white, S))
}

fn flowers(x: f32, y: f32) -> Hit {
    const COLORS: [u32; 4] = [0xFF_7E_B6, 0xFF_FF_FF, 0x8F_D3_FF, 0xFF_9E_D2];
    let at = |deg: f32, r: f32| {
        let (s, c) = deg.to_radians().sin_cos();
        (c * r, 7.5 + s * r)
    };
    for (i, deg) in [-150.0f32, -110.0, -70.0, -30.0].into_iter().enumerate() {
        let (fx, fy) = at(deg, 7.6);
        let (dx, dy) = (x - fx, y - fy);
        if dx * dx + dy * dy <= 0.9 {
            return hit(0xFF_C0_1A, L);
        }
        let petal = [(1.5, 0.0), (-1.5, 0.0), (0.0, 1.5), (0.0, -1.5)]
            .iter()
            .any(|(ox, oy)| ell(dx, dy, *ox, *oy, 1.3, 1.3));
        if petal {
            return hit(
                COLORS[i],
                if dy < -0.6 {
                    L
                } else if dy > 1.2 {
                    S
                } else {
                    B
                },
            );
        }
    }
    for deg in [-130.0f32, -90.0, -50.0] {
        let (lx, ly) = at(deg, 7.4);
        if rot_ell(x, y, lx, ly, 2.0, 1.0, deg + 90.0) {
            return hit(0x46_B0_4A, if y < ly { L } else { B });
        }
    }
    None
}

fn beret(x: f32, y: f32) -> Hit {
    let maroon = 0xB3_26_3F;
    if seg(x, y, (-1.8, -3.8), (-1.4, -5.6), 0.6) {
        return hit(maroon, S);
    }
    let (a, b) = ell_n(x, y + 0.18 * x, -1.6, -0.6, 9.4, 3.6)?;
    hit(maroon, if b > 0.65 { S } else { ball(a, b) })
}

fn fez(x: f32, y: f32) -> Hit {
    let tassel = 0xF0_B8_28;
    if seg(x, y, (0.2, -8.0), (-4.6, -6.6), 0.55) || seg(x, y, (-4.8, -6.6), (-5.2, -3.0), 0.55) {
        return hit(tassel, B);
    }
    if ell(x, y, -5.2, -2.0, 1.1, 1.8) {
        return hit(tassel, S);
    }
    if !(-8.0..2.4).contains(&y) {
        return None;
    }
    let hw = 3.6 + (y + 8.0) / 10.4 * 1.8;
    (x.abs() <= hw).then(|| (0xC3_26_30, if y < -7.2 { L } else { cyl(x, 0.0, hw) }))
}

fn propeller(x: f32, y: f32) -> Hit {
    let (red, blue, yellow, green) = (0xE5_39_35, 0x1E_88_E5, 0xFF_D5_4F, 0x43_A0_47);
    if ell(x, y, 0.0, -8.0, 1.1, 1.1) {
        return hit(yellow, L);
    }
    if ell(x, y, -3.8, -8.0, 3.4, 0.95) {
        return hit(red, B);
    }
    if ell(x, y, 3.8, -8.0, 3.4, 0.95) {
        return hit(blue, B);
    }
    if rect(x, y, -0.5, -7.5, 0.5, -4.0) {
        return hit(0x8A_8A_92, B);
    }
    if x > 4.0 && ell(x, y, 7.6, 2.5, 4.2, 1.2) {
        return hit(blue, S);
    }
    let t = dome(x, y, 0.0, 3.0, 7.6, 7.2)?;
    let a = (y - 3.0).atan2(x).to_degrees() + 180.0;
    let c = [red, yellow, green, blue][((a / 45.0) as usize).min(3)];
    hit(c, t)
}

fn sombrero(x: f32, y: f32) -> Hit {
    let straw = 0xE6_C4_63;
    if x.abs() <= 15.0 {
        let curl = ((x.abs() - 10.0) / 5.0).max(0.0);
        let top = 0.9 - 3.6 * curl * curl;
        if y >= top && y < top + 2.3 {
            let trim = y - top > 1.5 && (x + 30.0).floor() as i32 % 3 == 0;
            return hit(
                if trim { 0xD8_3A_2E } else { straw },
                if y - top < 1.0 { L } else { B },
            );
        }
    }
    let t = dome(x, y, 0.0, 1.0, 5.6, 10.0)?;
    if (-2.8..0.2).contains(&y) {
        let red = y + 1.3 < 1.6 * (zigzag(x, 2.4) - 0.5);
        return hit(if red { 0xD8_3A_2E } else { 0x2F_9E_44 }, B);
    }
    hit(straw, t)
}

fn pirate(x: f32, y: f32) -> Hit {
    let (black, white) = (0x23_23_2B, 0xF4_F4_F0);
    if ell(x, y, -0.8, -3.7, 0.55, 0.6) || ell(x, y, 0.8, -3.7, 0.55, 0.6) {
        return hit(black, D);
    }
    if ell(x, y, 0.0, -3.6, 2.1, 1.9) || rect(x, y, -1.2, -2.4, 1.2, -1.2) {
        return hit(white, B);
    }
    if seg(x, y, (-3.2, -0.6), (3.2, -5.6), 0.55) || seg(x, y, (-3.2, -5.6), (3.2, -0.6), 0.55) {
        return hit(white, S);
    }
    if y > 3.0 {
        return None;
    }
    if x.abs() <= 11.6 {
        let top = 1.0 - 9.5 * (x.abs() / 11.6).powf(2.5);
        if y >= top {
            let trim = y - top < 1.0 && x.abs() > 6.0;
            return if trim {
                hit(0xE6_B8_4A, L)
            } else {
                hit(black, cyl(x, 0.0, 11.0))
            };
        }
    }
    dome(x, y, 0.0, -0.8, 7.4, 7.0).map(|t| (black, t))
}

fn viking(x: f32, y: f32) -> Hit {
    let bronze = 0xC4_8A_3A;
    if let Some(t) = dome(x, y, 0.0, 3.2, 8.2, 8.6) {
        if y > 0.4 {
            let rivet = (x + 21.0).rem_euclid(3.0) < 1.0 && (y - 1.8).abs() < 0.6;
            return hit(bronze, if rivet { L } else { S });
        }
        if x.abs() < 0.8 {
            return hit(bronze, B);
        }
        return hit(0x9C_A6_B4, t);
    }
    let side = x.signum();
    for k in 0..12 {
        let t = k as f32 / 11.0;
        let (cx, cy) = (side * (6.6 + 5.6 * t), -0.6 - 8.6 * t.powf(1.6));
        let r = 2.2 * (1.0 - t) + 0.45;
        let (dx, dy) = (x - cx, y - cy);
        if dx * dx + dy * dy <= r * r {
            let tone = if dy < -0.3 * r {
                L
            } else if dy > 0.4 * r {
                S
            } else {
                B
            };
            return hit(if t > 0.82 { 0xD6_C2_96 } else { 0xF0_E2_BE }, tone);
        }
    }
    None
}

fn wizard(x: f32, y: f32) -> Hit {
    let purple = 0x4B_3B_AE;
    if ell(x, y, 0.0, 2.0, 10.4, 1.9) {
        return hit(purple, if y < 1.6 { B } else { S });
    }
    if !(-16.0..1.8).contains(&y) {
        return None;
    }
    let t = (1.8 - y) / 17.8;
    let (cx, hw) = (-6.0 * t.powf(2.2), 6.2 * (1.0 - t));
    if (x - cx).abs() > hw {
        return None;
    }
    let star = [(2.0, -3.4), (-2.0, -8.0), (-4.6, -12.4)]
        .iter()
        .any(|(sx, sy)| {
            let (dx, dy) = ((x - sx).abs(), (y - sy).abs());
            (dx < 0.5 && dy < 1.5) || (dy < 0.5 && dx < 1.5)
        });
    if star {
        return hit(0xFF_E0_4D, L);
    }
    if (-0.8..1.0).contains(&y) {
        return hit(0xFF_C8_3A, B);
    }
    hit(purple, cyl(x, cx, hw))
}

fn tiara(x: f32, y: f32) -> Hit {
    let silver = 0xDC_E2_EE;
    if let Some((a, b)) = ell_n(x, y, 0.0, -2.6, 1.5, 1.6) {
        return hit(0xE8_30_6A, ball(a, b));
    }
    for gx in [-3.6f32, 3.6] {
        if ell(x, y, gx, -1.0, 1.0, 1.0) {
            return hit(0x3A_7B_E8, L);
        }
    }
    if ell(x, y, 0.0, -7.0, 0.9, 0.9) {
        return hit(silver, L);
    }
    let spike = tri(x, y, (0.0, -6.6), (-2.8, 1.0), (2.8, 1.0))
        || tri(x, y, (-3.8, -3.8), (-5.8, 1.6), (-1.8, 1.0))
        || tri(x, y, (3.8, -3.8), (1.8, 1.0), (5.8, 1.6));
    if spike {
        return hit(silver, if x > 0.5 { L } else { B });
    }
    if x.abs() > 6.4 {
        return None;
    }
    let surface = 7.5 - (56.25 - x * x).sqrt();
    (y >= surface - 1.6 && y < surface + 1.0).then_some((silver, if y > surface { S } else { B }))
}

fn crown(x: f32, y: f32) -> Hit {
    let gold = 0xF2_C2_30;
    for (bx, by) in [(-5.0, -8.0), (0.0, -9.0), (5.0, -8.0)] {
        if ell(x, y, bx, by, 1.1, 1.1) {
            return hit(gold, L);
        }
    }
    if let Some((a, b)) = ell_n(x, y, 0.0, 0.6, 1.4, 1.4) {
        return hit(0xD8_21_3C, ball(a, b));
    }
    for jx in [-3.8f32, 3.8] {
        if let Some((a, b)) = ell_n(x, y, jx, 0.8, 0.9, 0.9) {
            return hit(0x2E_6B_E0, ball(a, b));
        }
    }
    if x.abs() > 6.0 || y >= 2.6 || y < -7.0 + 4.0 * zigzag(x + 5.0, 5.0) {
        return None;
    }
    hit(gold, if y >= -1.2 { S } else { cyl(x, 0.0, 6.0) })
}

fn halo(x: f32, y: f32) -> Hit {
    (ell(x, y, 0.0, -6.4, 7.4, 2.3) && !ell(x, y, 0.0, -6.4, 5.0, 1.0))
        .then_some((0xFF_E2_7A, if y < -6.4 { L } else { B }))
}
