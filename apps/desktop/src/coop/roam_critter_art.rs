//! Pixel art for shed feathers (tinted with the chicken's feather colour), laid eggs (tinted by
//! egg style, with crack frames) and the flies that buzz over old droppings.

use slint::Image;

use super::roam_canvas::{Canvas, shade};

/// `(shell, speckle)` colours per egg style index. Our own small approximation of the coop's
/// egg styles for the overlay; unknown indices wrap around.
const EGG_SHELLS: [(u32, u32); 12] = [
    (0xF4E8CC, 0xB89A6A), // speckled cream
    (0xFFFFFF, 0xD8D8D8), // white
    (0xC89060, 0x8A5A30), // brown
    (0xA8D8C8, 0x6AA090), // mint
    (0x9CC4F0, 0x5A84B8), // sky blue
    (0xF0B8D0, 0xC07898), // pink
    (0xE8D070, 0xB09030), // golden
    (0x6E4A34, 0x3C2618), // chocolate
    (0xC8B8E8, 0x8C78B8), // lavender
    (0x98C878, 0x5C8C44), // olive green
    (0x505868, 0xC8D0E0), // midnight with stars
    (0xF8A060, 0xC06030), // sunset orange
];

/// A feather (16 px), drawn upright; Slint rotates it as it sways down.
pub fn draw_feather(variant: u8, color: u32) -> Image {
    let base = shade(color, 1.0);
    let light = shade(color, 1.35);
    let dark = shade(color, 0.55);
    let mut c = Canvas::new(16);
    let (rx, ry) = if variant == 0 { (3.2, 5.8) } else { (2.6, 6.2) };
    c.ellipse(8.0, 7.0, rx, ry, base);
    // Lighter leading half of the vane.
    for y in 0..16 {
        for x in 0..8 {
            if c.filled(x, y) {
                c.set(x, y, light);
            }
        }
    }
    if variant == 1 {
        // Split notches in the vane.
        for (x, y) in [(10, 5), (10, 6), (9, 6), (5, 9), (6, 9)] {
            c.erase(x, y);
        }
    }
    // Quill.
    c.line((8, 2), (8, 14), dark);
    c.set(8, 15, dark);
    let mut outline = dark;
    outline[3] = 200;
    c.into_image_outlined(outline)
}

/// A laid egg (16 px) in `style`; `frame` 0 = intact, 1 = cracked, 2 = split open.
pub fn draw_egg(style: u8, frame: u8) -> Image {
    let (shell, speck) = EGG_SHELLS[usize::from(style) % EGG_SHELLS.len()];
    let shell_px = shade(shell, 1.0);
    let shell_shadow = shade(shell, 0.82);
    let speck_px = shade(speck, 1.0);
    let crack = [60, 40, 30, 255];
    let mut c = Canvas::new(16);
    match frame {
        0 | 1 => {
            c.ellipse(8.0, 9.0, 4.4, 5.6, shell_shadow);
            c.ellipse(7.6, 8.6, 3.8, 5.0, shell_px);
            c.set(6, 6, [255, 255, 255, 255]);
            c.set(6, 7, [255, 255, 255, 230]);
            for (x, y) in [(9, 7), (7, 11), (10, 11), (8, 5)] {
                c.set(x, y, speck_px);
            }
            if frame == 1 {
                c.line((4, 9), (6, 8), crack);
                c.line((6, 8), (8, 10), crack);
                c.line((8, 10), (10, 8), crack);
                c.line((10, 8), (12, 9), crack);
            }
        }
        _ => {
            // Two shell halves with a sunny yolk spilling out.
            c.ellipse(8.0, 12.0, 5.2, 2.2, [250, 250, 240, 255]);
            c.ellipse(8.0, 11.6, 2.2, 1.6, [252, 196, 48, 255]);
            c.set(7, 11, [255, 232, 140, 255]);
            c.ellipse(3.6, 9.5, 2.4, 3.0, shell_px);
            c.ellipse(12.6, 9.0, 2.4, 3.2, shell_px);
            for x in 2..6 {
                c.erase(x, 7);
            }
            for x in 11..15 {
                c.erase(x, 6);
            }
            c.set(3, 10, speck_px);
            c.set(13, 9, speck_px);
        }
    }
    c.into_image_outlined([58, 40, 30, 230])
}

/// A tiny fly (10 px); `frame` flips the wings.
pub fn draw_fly(frame: u8) -> Image {
    let body = [24, 26, 30, 255];
    let wing = [210, 228, 255, 170];
    let mut c = Canvas::new(10);
    if frame == 0 {
        c.ellipse(3.5, 3.0, 1.8, 1.2, wing);
        c.ellipse(6.5, 3.0, 1.8, 1.2, wing);
    } else {
        c.ellipse(3.0, 5.0, 1.8, 1.0, wing);
        c.ellipse(7.0, 5.0, 1.8, 1.0, wing);
    }
    c.ellipse(5.0, 5.5, 1.3, 1.7, body);
    c.set(5, 3, body);
    c.set(4, 3, [200, 40, 40, 255]);
    c.into_image()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bytes(img: &Image) -> Vec<u8> {
        img.to_rgba8().expect("rgba8").as_bytes().to_vec()
    }

    #[test]
    fn feathers_take_the_chicken_colour() {
        let red = bytes(&draw_feather(0, 0xD03020));
        let blue = bytes(&draw_feather(0, 0x2040D0));
        assert_ne!(red, blue);
        let px = red.as_chunks::<4>().0;
        assert!(px.iter().any(|p| p[3] == 255 && p[0] > p[2]));
        assert!(
            blue.as_chunks::<4>()
                .0
                .iter()
                .any(|p| p[3] == 255 && p[2] > p[0])
        );
    }

    #[test]
    fn egg_styles_and_crack_frames_differ() {
        assert_ne!(bytes(&draw_egg(0, 0)), bytes(&draw_egg(4, 0)));
        assert_ne!(bytes(&draw_egg(0, 0)), bytes(&draw_egg(0, 1)));
        assert_ne!(bytes(&draw_egg(0, 1)), bytes(&draw_egg(0, 2)));
        // Unknown styles wrap instead of panicking.
        assert_eq!(bytes(&draw_egg(12, 0)), bytes(&draw_egg(0, 0)));
    }

    #[test]
    fn fly_wings_flap() {
        assert_ne!(bytes(&draw_fly(0)), bytes(&draw_fly(1)));
    }
}
