//! The egg: a shell (speckled cream, or one of the `egg_styles`) that cracks as hatching nears.

use super::shape::hash;
use super::{Canvas, Look, Rgb, Tone, ball, blend, egg_styles, hat_art, part, px};

pub(super) const CX: f32 = 32.0;
pub(super) const CY: f32 = 45.0;
pub(super) const RX: f32 = 12.5;
pub(super) const RY: f32 = 16.5;
pub(super) const TOP: f32 = CY - RY;
const CREAM: u32 = 0xF7_EB_CF;
const SPECKLE: u32 = 0x96_69_46;
const CRACK: Rgb = [92, 62, 42];
const HOLE: Rgb = [44, 28, 22];

pub(super) fn draw(canvas: &mut Canvas, look: &Look, progress: f32) {
    let hat = look.hat.filter(|h| hat_art::exists(*h));
    let speckle = blend(SPECKLE, look.color, 0.35);
    let style = egg_styles::known(look.egg_style);
    canvas.fill(1.0, |u, v| {
        if let Some(id) = hat
            && let Some((c, t)) = hat_art::sample(id, u - CX, v - TOP)
        {
            return px(c, t, part::HAT);
        }
        let t = (v - CY) / RY;
        let nx = (u - CX) / (RX * (1.0 + 0.13 * t));
        if nx * nx + t * t > 1.0 {
            return None;
        }
        let tone = ball(nx, t);
        if style != 0 {
            let (c, t) = egg_styles::shell(style, u, v, nx, t, tone, look.color);
            return px(c, t, part::EGG);
        }
        let (x, y) = (u.floor() as i32, v.floor() as i32);
        let h = hash(x >> 1, y >> 1);
        let spot = h.is_multiple_of(7) && (h >> 8) & 3 == (((y & 1) << 1) | (x & 1)) as u32;
        if spot || (h.is_multiple_of(31) && (h >> 12) & 1 == (x & 1) as u32) {
            let t = if tone == Tone::Light {
                Tone::Base
            } else {
                tone
            };
            return px(speckle, t, part::EGG);
        }
        px(CREAM, tone, part::EGG)
    });
    egg_styles::extras(canvas, style);
    let crack_rgb = egg_styles::crack_color(style).unwrap_or(CRACK);
    let crack = |canvas: &mut Canvas, points: &[(i32, i32)]| crack(canvas, points, crack_rgb);
    if progress >= 0.5 {
        crack(
            canvas,
            &[
                (21, 41),
                (24, 38),
                (27, 41),
                (30, 37),
                (33, 40),
                (36, 36),
                (39, 39),
                (42, 37),
            ],
        );
    }
    if progress >= 0.85 {
        crack(canvas, &[(30, 37), (29, 34), (31, 32)]);
        crack(canvas, &[(36, 36), (37, 33)]);
        crack(canvas, &[(25, 40), (24, 44), (26, 46)]);
        crack(canvas, &[(39, 39), (40, 43)]);
        for (x, y) in [
            (33, 31),
            (34, 31),
            (35, 31),
            (36, 31),
            (33, 32),
            (34, 32),
            (35, 32),
            (34, 33),
        ] {
            if canvas.part_at(x, y) == part::EGG {
                canvas.put(x, y, HOLE, part::DETAIL);
            }
        }
    }
}

/// A 1 px zigzag crack through the shell (only on egg pixels).
fn crack(canvas: &mut Canvas, points: &[(i32, i32)], color: Rgb) {
    for pair in points.windows(2) {
        let ((x0, y0), (x1, y1)) = (pair[0], pair[1]);
        let steps = (x1 - x0).abs().max((y1 - y0).abs()).max(1);
        for i in 0..=steps {
            let x = x0 + (x1 - x0) * i / steps;
            let y = y0 + (y1 - y0) * i / steps;
            if matches!(canvas.part_at(x, y), part::EGG | part::DETAIL) {
                canvas.put(x, y, color, part::DETAIL);
            }
        }
    }
}
