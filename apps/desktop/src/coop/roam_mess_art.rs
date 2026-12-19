//! Cached pixel art for roaming-overlay mess: every dropping variant is drawn here, feathers,
//! eggs and flies in `roam_critter_art`. Images are drawn once per (kind, variant, tint, frame)
//! and reused, so per-frame updates only clone refcounted handles.

use std::collections::HashMap;

use slint::Image;

use super::roam_canvas::Canvas;
use super::roam_critter_art::{draw_egg, draw_feather, draw_fly};
use super::roam_mess::MessKind;

const STAIN_OUTLINE: [u8; 4] = [44, 30, 18, 240];

// Brown dropping palette.
const DARK: [u8; 4] = [84, 64, 38, 255];
const MID: [u8; 4] = [118, 92, 54, 255];
const LIGHT: [u8; 4] = [150, 122, 74, 255];
// Chalky white cap.
const CAP_SHADOW: [u8; 4] = [184, 178, 156, 255];
const CAP: [u8; 4] = [226, 222, 202, 255];
const CAP_SHINE: [u8; 4] = [246, 244, 234, 255];
// Wet sheen for runny messes.
const WET: [u8; 4] = [196, 170, 112, 255];

/// Image cache for all mess sprites.
#[derive(Default)]
pub struct MessArt {
    cache: HashMap<(MessKind, u8, u32, u8), Image>,
    flies: [Option<Image>; 2],
}

impl MessArt {
    /// Sprite for a mess; `tint` is the feather colour or egg style, `frame` the egg crack stage.
    pub fn sprite(&mut self, kind: MessKind, variant: u8, tint: u32, frame: u8) -> Image {
        let tint = if matches!(kind, MessKind::Feather | MessKind::Egg) {
            tint
        } else {
            0
        };
        self.cache
            .entry((kind, variant, tint, frame))
            .or_insert_with(|| match kind {
                MessKind::Feather => draw_feather(variant, tint),
                MessKind::Egg => draw_egg(tint as u8, frame),
                _ => draw_dropping(kind, variant),
            })
            .clone()
    }

    pub fn fly(&mut self, frame: u8) -> Image {
        let i = usize::from(frame % 2);
        self.flies[i]
            .get_or_insert_with(|| draw_fly(i as u8))
            .clone()
    }
}

/// Draw one dropping variant at its kind's native size.
pub fn draw_dropping(kind: MessKind, variant: u8) -> Image {
    let mut c = Canvas::new(kind.size_px() as usize);
    match kind {
        MessKind::Splat => splat(&mut c, variant),
        MessKind::Plop => plop(&mut c, variant),
        MessKind::Pile => pile(&mut c, variant),
        MessKind::Runny => runny(&mut c, variant),
        MessKind::Sick => sick(&mut c),
        MessKind::SoftServe => soft_serve(&mut c),
        MessKind::Dot => dot(&mut c, variant),
        MessKind::Burst => burst(&mut c),
        MessKind::Feather | MessKind::Egg => {}
    }
    c.into_image_outlined(STAIN_OUTLINE)
}

/// Chalky white cap blob with a shine pixel.
fn cap(c: &mut Canvas, cx: f32, cy: f32, rx: f32, ry: f32) {
    c.ellipse(cx + 0.3, cy + 0.6, rx + 0.6, ry + 0.4, CAP_SHADOW);
    c.ellipse(cx, cy, rx, ry, CAP);
    c.set((cx - rx * 0.4) as i32, (cy - ry * 0.3) as i32, CAP_SHINE);
}

/// Three classic olive-brown splats with a chalky white swirl cap (24 px).
fn splat(c: &mut Canvas, variant: u8) {
    match variant {
        0 => {
            c.ellipse(12.0, 14.5, 6.4, 4.0, DARK);
            c.ellipse(12.0, 13.8, 5.6, 3.2, MID);
            c.ellipse(10.5, 13.0, 2.2, 1.3, LIGHT);
            c.ellipse(12.4, 12.6, 3.2, 2.0, CAP_SHADOW);
            c.ellipse(12.1, 12.0, 2.6, 1.6, CAP);
            c.set(11, 11, CAP_SHINE);
            c.set(12, 11, CAP_SHINE);
            c.ellipse(5.5, 16.5, 1.4, 1.0, DARK);
            c.ellipse(18.5, 15.5, 1.3, 0.9, DARK);
        }
        1 => {
            c.ellipse(11.0, 14.2, 6.8, 3.5, DARK);
            c.ellipse(15.5, 15.4, 3.6, 2.4, DARK);
            c.ellipse(11.0, 13.6, 5.9, 2.8, MID);
            c.ellipse(15.2, 14.8, 2.9, 1.8, MID);
            c.ellipse(8.8, 13.1, 2.2, 1.2, LIGHT);
            cap(c, 10.5, 12.3, 2.4, 1.3);
            c.ellipse(17.8, 11.8, 1.3, 1.0, CAP_SHADOW);
            c.ellipse(4.5, 11.8, 1.2, 1.0, DARK);
            c.set(15, 19, DARK);
        }
        _ => {
            c.ellipse(9.5, 13.5, 4.6, 3.2, DARK);
            c.ellipse(15.2, 15.2, 4.2, 2.8, DARK);
            c.ellipse(9.5, 13.0, 3.8, 2.5, MID);
            c.ellipse(15.2, 14.6, 3.4, 2.1, MID);
            c.ellipse(14.5, 14.0, 1.6, 1.0, LIGHT);
            cap(c, 9.4, 11.3, 1.9, 1.3);
            cap(c, 16.0, 13.4, 1.4, 0.9);
            c.ellipse(5.0, 17.0, 1.2, 0.9, DARK);
            c.ellipse(19.5, 12.0, 1.1, 0.9, DARK);
        }
    }
}

/// Small tidy plops (24 px canvas, little art).
fn plop(c: &mut Canvas, variant: u8) {
    if variant == 0 {
        c.ellipse(12.0, 15.0, 3.6, 2.4, DARK);
        c.ellipse(12.0, 14.5, 2.9, 1.8, MID);
        cap(c, 12.2, 13.4, 1.5, 1.0);
    } else {
        c.ellipse(11.0, 15.2, 3.0, 2.0, DARK);
        c.ellipse(11.0, 14.8, 2.3, 1.4, MID);
        c.ellipse(15.0, 16.0, 1.6, 1.2, DARK);
        c.set(15, 15, MID);
        c.set(10, 14, LIGHT);
        c.set(11, 13, CAP);
    }
}

/// Big stacked piles (32 px).
fn pile(c: &mut Canvas, variant: u8) {
    let lean = if variant == 0 { 0.0 } else { 1.5 };
    c.ellipse(16.0, 23.0, 10.0, 4.6, DARK);
    c.ellipse(16.0, 22.2, 9.0, 3.8, MID);
    c.ellipse(16.0 + lean * 0.5, 18.6, 7.2, 3.8, DARK);
    c.ellipse(16.0 + lean * 0.5, 18.0, 6.3, 3.1, MID);
    c.ellipse(16.0 + lean, 14.6, 4.8, 3.0, DARK);
    c.ellipse(16.0 + lean, 14.1, 4.0, 2.4, MID);
    c.ellipse(13.0, 21.6, 2.6, 1.2, LIGHT);
    c.ellipse(14.0 + lean * 0.5, 17.4, 2.0, 1.0, LIGHT);
    cap(c, 16.4 + lean, 11.6, 2.6, 1.7);
    if variant == 1 {
        c.ellipse(5.0, 25.0, 1.6, 1.1, DARK);
        c.ellipse(27.0, 24.0, 1.4, 1.0, DARK);
    } else {
        c.ellipse(26.0, 25.5, 1.8, 1.2, DARK);
    }
}

/// Runny wet splats with drips and a glossy sheen (24 px).
fn runny(c: &mut Canvas, variant: u8) {
    let (rx, off) = if variant == 0 { (8.0, 0.0) } else { (7.0, 1.0) };
    c.ellipse(12.0, 15.0, rx, 3.2, DARK);
    c.ellipse(12.0 + off, 14.6, rx - 1.0, 2.5, MID);
    // Runs dribbling outward.
    for (x0, y0, x1, y1) in [
        (5, 15, 2, 17),
        (19, 15, 22, 16),
        (11, 17, 10, 20),
        (15, 17, 17, 19),
    ] {
        c.line((x0, y0), (x1, y1), DARK);
    }
    c.ellipse(10.0 + off, 14.0, 3.2, 1.1, WET);
    c.set(9 + off as i32, 13, CAP_SHINE);
    if variant == 1 {
        cap(c, 14.0, 13.6, 1.8, 1.0);
    }
}

/// Greenish "sick" splat with bubbly highlights (24 px).
fn sick(c: &mut Canvas) {
    const G_DARK: [u8; 4] = [62, 96, 38, 255];
    const G_MID: [u8; 4] = [104, 150, 52, 255];
    const G_LIGHT: [u8; 4] = [160, 204, 84, 255];
    c.ellipse(12.0, 14.8, 7.6, 3.8, G_DARK);
    c.ellipse(16.5, 16.0, 3.4, 2.2, G_DARK);
    c.ellipse(11.6, 14.2, 6.6, 3.0, G_MID);
    c.ellipse(16.2, 15.6, 2.6, 1.5, G_MID);
    c.ellipse(9.5, 13.6, 2.6, 1.1, G_LIGHT);
    for (x, y) in [(13, 13), (7, 15), (15, 16)] {
        c.set(x, y, [214, 240, 150, 255]);
    }
    c.ellipse(4.0, 17.0, 1.2, 1.0, G_DARK);
    c.ellipse(20.5, 12.5, 1.1, 0.9, G_DARK);
}

/// Swirly soft-serve pile with a curled tip (32 px).
fn soft_serve(c: &mut Canvas) {
    c.ellipse(16.0, 24.0, 9.6, 3.8, DARK);
    c.ellipse(16.0, 23.3, 8.8, 3.1, MID);
    c.ellipse(16.0, 20.0, 7.4, 3.0, DARK);
    c.ellipse(16.0, 19.4, 6.6, 2.4, LIGHT);
    c.ellipse(16.0, 16.4, 5.4, 2.6, DARK);
    c.ellipse(16.0, 15.9, 4.6, 2.0, MID);
    c.ellipse(16.0, 13.2, 3.4, 2.2, DARK);
    c.ellipse(16.0, 12.8, 2.6, 1.6, LIGHT);
    // Curled tip.
    c.ellipse(17.5, 10.4, 1.6, 1.4, DARK);
    c.set(18, 9, MID);
    c.set(19, 8, DARK);
    // Swirl grooves.
    c.line((10, 22), (20, 21), DARK);
    c.line((11, 18), (21, 19), MID);
    c.line((12, 15), (19, 16), DARK);
    c.set(12, 19, CAP_SHINE);
}

/// Little running dots (12 px).
fn dot(c: &mut Canvas, variant: u8) {
    match variant {
        0 => {
            c.ellipse(6.0, 6.5, 2.0, 1.4, DARK);
            c.set(5, 6, MID);
        }
        1 => {
            c.ellipse(5.0, 6.0, 1.5, 1.2, DARK);
            c.ellipse(8.0, 7.5, 1.2, 1.0, DARK);
        }
        _ => {
            c.ellipse(6.0, 6.0, 2.4, 1.6, DARK);
            c.ellipse(6.0, 5.8, 1.5, 1.0, MID);
            c.set(6, 5, CAP);
        }
    }
}

/// Explosive post-meal burst: a big splat with radiating spatters (32 px).
fn burst(c: &mut Canvas) {
    c.ellipse(16.0, 18.0, 9.0, 5.6, DARK);
    c.ellipse(16.0, 17.4, 8.0, 4.8, MID);
    for (x, y, r) in [
        (4.0, 12.0, 1.6),
        (27.0, 11.0, 1.8),
        (3.5, 23.0, 1.4),
        (28.0, 24.0, 1.5),
        (10.0, 6.5, 1.3),
        (22.0, 6.0, 1.2),
        (16.0, 28.0, 1.4),
    ] {
        c.ellipse(x, y, r, r * 0.8, DARK);
        c.line((16, 17), (x as i32, y as i32), DARK);
    }
    c.ellipse(16.0, 17.4, 8.0, 4.8, MID);
    c.ellipse(12.5, 16.2, 3.0, 1.6, LIGHT);
    c.ellipse(19.0, 18.2, 2.2, 1.2, LIGHT);
    cap(c, 15.0, 15.4, 3.2, 1.9);
    cap(c, 20.4, 16.6, 1.6, 1.0);
}

#[cfg(test)]
mod tests {
    use super::*;

    const KINDS: [MessKind; 10] = [
        MessKind::Splat,
        MessKind::Plop,
        MessKind::Pile,
        MessKind::Runny,
        MessKind::Sick,
        MessKind::SoftServe,
        MessKind::Dot,
        MessKind::Burst,
        MessKind::Feather,
        MessKind::Egg,
    ];

    #[test]
    fn every_variant_has_native_size_transparent_corners_and_ink() {
        let mut art = MessArt::default();
        for kind in KINDS {
            for variant in 0..kind.variants() {
                let img = art.sprite(kind, variant, 0xC08040, 0);
                let buf = img.to_rgba8().expect("rgba8 sprite");
                let side = kind.size_px() as usize;
                assert_eq!((buf.width() as usize, buf.height() as usize), (side, side));
                let px = buf.as_bytes();
                let alpha = |x: usize, y: usize| px[(y * side + x) * 4 + 3];
                assert_eq!(alpha(0, 0), 0, "{kind:?}/{variant}");
                assert_eq!(alpha(side - 1, side - 1), 0, "{kind:?}/{variant}");
                let inked = px.as_chunks::<4>().0.iter().filter(|p| p[3] > 0).count();
                assert!(inked > side, "{kind:?}/{variant} too empty: {inked}");
            }
        }
        for f in 0..2 {
            assert!(art.fly(f).size().width > 0);
        }
    }

    #[test]
    fn variants_differ_and_are_cached() {
        let mut art = MessArt::default();
        let a = art.sprite(MessKind::Splat, 0, 0, 0).to_rgba8().unwrap();
        let b = art.sprite(MessKind::Splat, 1, 0, 0).to_rgba8().unwrap();
        assert_ne!(a.as_bytes(), b.as_bytes());
        // Tint is ignored for droppings, so both lookups share one cache entry.
        art.sprite(MessKind::Plop, 0, 1, 0);
        art.sprite(MessKind::Plop, 0, 2, 0);
        assert_eq!(art.cache.len(), 3);
    }
}
