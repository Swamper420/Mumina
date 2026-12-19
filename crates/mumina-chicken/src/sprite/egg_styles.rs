//! Egg shell styles beyond the classic speckled cream (style 0, drawn by `egg`).

use super::egg::{CX, CY, RY, TOP};
use super::shape::{hash, zigzag};
use super::{Canvas, Rgb, Tone, blend, part};

/// Number of egg styles with art (must match `crate::EGG_STYLES`).
pub(super) const COUNT: u8 = 16;

const CHOCOLATE: u8 = 1;
const OLIVE: u8 = 2;
const SKY: u8 = 3;
const STRIPES: u8 = 4;
const POLKA: u8 = 5;
const GOLDEN: u8 = 6;
const DINO: u8 = 7;
const ZIGZAG: u8 = 8;
const GALAXY: u8 = 9;
const MARBLE: u8 = 10;
const ROTTEN: u8 = 11;
const RAINBOW: u8 = 12;
const CHECKS: u8 = 13;
const LAVA: u8 = 14;
const FROSTY: u8 = 15;

const WHITE: u32 = 0xFF_FF_FF;

/// The style to draw: unknown styles fall back to speckled cream.
pub(super) fn known(style: u8) -> u8 {
    if style < COUNT { style } else { 0 }
}

fn luma(c: u32) -> f32 {
    let [_, r, g, b] = c.to_be_bytes();
    0.299 * f32::from(r) + 0.587 * f32::from(g) + 0.114 * f32::from(b)
}

/// The feather colour, or a stand-in when it would vanish on a pale shell.
fn on_pale(feather: u32, stand_in: u32) -> u32 {
    if luma(feather) > 200.0 {
        stand_in
    } else {
        feather
    }
}

/// Small darker speckles: one in `every` 2×2 cells.
fn speckled(u: f32, v: f32, every: u32, base: u32, dot: u32, tone: Tone) -> (u32, Tone) {
    let h = hash(u.floor() as i32 >> 1, v.floor() as i32 >> 1);
    if h.is_multiple_of(every) && (h >> 9) & 1 == (u.floor() as i32 & 1) as u32 {
        (
            dot,
            if tone == Tone::Light {
                Tone::Base
            } else {
                tone
            },
        )
    } else {
        (base, tone)
    }
}

/// Colour and shading of a shell point. `(nx, t)` is the point across the egg in -1..=1.
pub(super) fn shell(
    style: u8,
    u: f32,
    v: f32,
    nx: f32,
    t: f32,
    tone: Tone,
    feather: u32,
) -> (u32, Tone) {
    match style {
        CHOCOLATE => speckled(u, v, 9, 0x7A_4A_2C, 0x48_2A_1A, tone),
        OLIVE => speckled(u, v, 8, 0x9C_A2_5C, 0x66_6C_36, tone),
        SKY => {
            let fleck = hash(u.floor() as i32, v.floor() as i32).is_multiple_of(53);
            if fleck {
                (WHITE, Tone::Light)
            } else {
                (0xA6_D8_F0, tone)
            }
        }
        STRIPES => {
            const BANDS: [u32; 5] = [0xFF_9E_C4, 0xFF_E2_7A, 0x9E_E6_B8, 0xC4_A8_F0, 0x8F_D0_FF];
            let y = (v - TOP) / 5.4 + 0.3 * zigzag(u, 4.0);
            if y.fract() < 0.2 {
                (WHITE, tone)
            } else {
                (BANDS[y as usize % BANDS.len()], tone)
            }
        }
        POLKA => {
            let row = (v / 6.0).floor();
            let shift = if row.rem_euclid(2.0) == 1.0 { 3.2 } else { 0.0 };
            let cx = ((u + shift) / 6.4).floor() * 6.4 + 3.2 - shift;
            let cy = row * 6.0 + 3.0;
            if (u - cx).hypot(v - cy) < 2.1 {
                (on_pale(feather, 0xE0_4A_6A), tone)
            } else {
                (0xFF_F4_EA, tone)
            }
        }
        GOLDEN => {
            let band = nx + t * 0.6;
            if (-0.62..-0.38).contains(&band) || (-0.2..-0.1).contains(&band) {
                (0xFF_F0_A0, Tone::Light)
            } else {
                (0xF0_BE_2C, tone)
            }
        }
        DINO => {
            const W: f32 = 4.2;
            const H: f32 = 3.4;
            let row = (v / H).floor();
            let shift = if row.rem_euclid(2.0) == 1.0 {
                W / 2.0
            } else {
                0.0
            };
            let cx = ((u + shift) / W).floor() * W + W / 2.0 - shift;
            let cy = row * H + 0.4;
            let d = ((u - cx) / (W * 0.6)).hypot((v - cy) / H);
            if d > 0.8 && v > cy - 0.2 {
                (0x3E_6E_2C, Tone::Shadow)
            } else if hash(cx as i32, row as i32).is_multiple_of(5) {
                (0xC8_B0_40, tone)
            } else {
                (0x6E_A8_4C, tone)
            }
        }
        ZIGZAG => {
            let y0 = CY - 1.0 + 3.0 * (2.0 * zigzag(u, 7.0) - 1.0);
            let d = (v - y0).abs();
            let thin = (v - y0 + 8.0).abs().min((v - y0 - 8.0).abs());
            if d < 2.2 {
                (0xE0_4C_4C, tone)
            } else if d < 3.2 || thin < 0.7 {
                (0x2A_5C_C8, tone)
            } else {
                (0xF6_EA_D6, tone)
            }
        }
        GALAXY => {
            if hash(u.floor() as i32, v.floor() as i32).is_multiple_of(29) {
                return (WHITE, Tone::Light);
            }
            let n = (u * 0.35 + (v * 0.27).sin() * 2.0).sin() * (v * 0.22 - u * 0.1).sin();
            let base = if n > 0.42 {
                0x8A_3A_B0
            } else if n < -0.55 {
                0x1E_3C_80
            } else {
                0x30_1A_60
            };
            (base, tone)
        }
        MARBLE => {
            let a = (u * 0.45 + 2.4 * (v * 0.21 + u * 0.08).sin()).sin().abs();
            let b = (v * 0.5 - u * 0.3 + 1.7 * (u * 0.3).sin()).sin().abs();
            if a < 0.2 {
                (0x6A_6A_80, tone)
            } else if b < 0.14 {
                (blend(0xA0_A0_B0, feather, 0.5), tone)
            } else {
                (0xEE_EA_E2, tone)
            }
        }
        ROTTEN => {
            let h = hash(u.floor() as i32 >> 2, v.floor() as i32 >> 2);
            let blotch =
                h.is_multiple_of(4) && !hash(u.floor() as i32, v.floor() as i32).is_multiple_of(3);
            if blotch {
                (0x6A_66_2A, tone)
            } else {
                speckled(u, v, 6, 0x8C_A6_3E, 0x4E_5E_22, tone)
            }
        }
        RAINBOW => {
            const HUES: [u32; 7] = [
                0xE8_3A_3A, 0xFF_8C_1A, 0xFF_E0_3A, 0x4C_C0_4A, 0x2F_8F_E8, 0x5A_48_C8, 0xA0_48_D0,
            ];
            let i = (((v - TOP) / (2.0 * RY)) * HUES.len() as f32) as usize;
            (HUES[i.min(HUES.len() - 1)], tone)
        }
        CHECKS => {
            let cell = (u / 4.0).floor() as i32 + (v / 4.0).floor() as i32;
            if cell.rem_euclid(2) == 0 {
                (on_pale(feather, 0x3A_3A_4A), tone)
            } else {
                (0xFA_FA_F4, tone)
            }
        }
        LAVA => {
            let n = ((u * 0.6 + (v * 0.4).sin() * 1.8).sin()
                * (v * 0.5 + (u * 0.35).sin() * 1.5).sin())
            .abs();
            if n < 0.05 {
                (0xFF_D8_50, Tone::Light)
            } else if n < 0.13 {
                (0xFF_70_18, Tone::Base)
            } else {
                (0x40_30_34, tone)
            }
        }
        FROSTY => {
            let frost = (v - TOP) < 4.0 + 1.5 * zigzag(u, 3.0);
            if frost {
                (WHITE, Tone::Light)
            } else {
                (0xC6_E6_F8, tone)
            }
        }
        _ => (0xF7_EB_CF, tone),
    }
}

/// A lighter crack colour for dark shells (`None`: the default dark brown).
pub(super) fn crack_color(style: u8) -> Option<Rgb> {
    match style {
        CHOCOLATE | GALAXY => Some([246, 232, 206]),
        LAVA => Some([255, 150, 40]),
        _ => None,
    }
}

/// Decorations drawn on top of the shell, before any cracks.
pub(super) fn extras(canvas: &mut Canvas, style: u8) {
    match style {
        GOLDEN => {
            for (x, y) in [(26, 38), (37, 51), (35, 41)] {
                twinkle(canvas, x, y, [255, 255, 255], [255, 244, 180]);
            }
        }
        GALAXY => {
            for (x, y) in [(27, 41), (37, 50), (33, 34)] {
                twinkle(canvas, x, y, [255, 255, 255], [255, 220, 120]);
            }
        }
        FROSTY => {
            for (x, y) in [(27, 40), (37, 47), (29, 53), (37, 37), (33, 58)] {
                snowflake(canvas, x, y);
            }
        }
        ROTTEN => stink(canvas),
        _ => {}
    }
}

/// A four-pointed sparkle on egg pixels.
fn twinkle(canvas: &mut Canvas, x: i32, y: i32, core: Rgb, arm: Rgb) {
    for (dx, dy, c) in [
        (0, 0, core),
        (1, 0, arm),
        (-1, 0, arm),
        (0, 1, arm),
        (0, -1, arm),
    ] {
        if canvas.part_at(x + dx, y + dy) == part::EGG {
            canvas.put(x + dx, y + dy, c, part::DETAIL);
        }
    }
}

fn snowflake(canvas: &mut Canvas, x: i32, y: i32) {
    for dy in -2..=2_i32 {
        for dx in -2..=2_i32 {
            let on = (dx == 0 || dy == 0) || (dx.abs() == 1 && dy.abs() == 1);
            if on && canvas.part_at(x + dx, y + dy) == part::EGG {
                canvas.put(x + dx, y + dy, [255, 255, 255], part::DETAIL);
            }
        }
    }
}

/// Wavy green stink lines rising beside the egg, and a fly.
fn stink(canvas: &mut Canvas) {
    let green: Rgb = [176, 224, 112];
    let side = (CX as i32 - 17, CX as i32 + 16);
    for (i, x0) in [side.0, side.1].into_iter().enumerate() {
        for y in 25..40 {
            let wobble = [0, 1, 1, 0, -1, -1][(y as usize + i * 3) % 6];
            let x = x0 + wobble;
            if canvas.part_at(x, y) == part::EMPTY {
                canvas.put_alpha(x, y, green, 220, part::GLOW);
            }
        }
    }
    for (x, y, c) in [
        (52, 22, [30, 28, 36]),
        (53, 22, [30, 28, 36]),
        (52, 21, [210, 230, 255]),
        (53, 21, [210, 230, 255]),
    ] {
        if canvas.part_at(x, y) == part::EMPTY {
            canvas.put(x, y, c, part::GLOW);
        }
    }
}
