//! 24×24 pixel-art sprites for roaming yard items (seeds, treat, water bowl, toy ball)
//! and chicken droppings left behind on the screen.

use mumina_client_core::chicken::RoamItemKind;
use slint::{Image, Rgba8Pixel, SharedPixelBuffer};

const SIDE: usize = 24;
const OUTLINE: [u8; 4] = [28, 18, 30, 255];
const STAIN_OUTLINE: [u8; 4] = [44, 30, 18, 240];
pub const STAIN_VARIANTS: usize = 3;

/// Cached Slint images for the four roam item kinds and chicken stain variants.
#[derive(Default)]
pub struct RoamArt {
    seeds: Option<Image>,
    treat: Option<Image>,
    water: Option<Image>,
    toy: Option<Image>,
    stains: [Option<Image>; STAIN_VARIANTS],
}

impl RoamArt {
    pub fn item(&mut self, kind: RoamItemKind) -> Image {
        match kind {
            RoamItemKind::Seeds => self.seeds.get_or_insert_with(draw_seeds).clone(),
            RoamItemKind::Treat => self.treat.get_or_insert_with(draw_treat).clone(),
            RoamItemKind::Water => self.water.get_or_insert_with(draw_water).clone(),
            RoamItemKind::Toy => self.toy.get_or_insert_with(draw_toy).clone(),
        }
    }

    pub fn stain(&mut self, variant: u8) -> Image {
        let idx = usize::from(variant) % STAIN_VARIANTS;
        self.stains[idx]
            .get_or_insert_with(|| draw_stain(idx))
            .clone()
    }
}

struct Canvas {
    px: [u8; SIDE * SIDE * 4],
}

impl Canvas {
    fn new() -> Self {
        Self {
            px: [0; SIDE * SIDE * 4],
        }
    }

    fn set(&mut self, x: i32, y: i32, rgba: [u8; 4]) {
        if (0..SIDE as i32).contains(&x) && (0..SIDE as i32).contains(&y) {
            let i = (y as usize * SIDE + x as usize) * 4;
            self.px[i..i + 4].copy_from_slice(&rgba);
        }
    }

    fn filled(&self, x: i32, y: i32) -> bool {
        if !(0..SIDE as i32).contains(&x) || !(0..SIDE as i32).contains(&y) {
            return false;
        }
        self.px[(y as usize * SIDE + x as usize) * 4 + 3] > 0
    }

    fn ellipse(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, rgba: [u8; 4]) {
        for y in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                let dx = (x as f32 + 0.5 - cx) / rx;
                let dy = (y as f32 + 0.5 - cy) / ry;
                if dx * dx + dy * dy <= 1.0 {
                    self.set(x, y, rgba);
                }
            }
        }
    }

    fn add_outline(&mut self, color: [u8; 4]) {
        let mut to_outline = Vec::new();
        for y in 0..SIDE as i32 {
            for x in 0..SIDE as i32 {
                if self.filled(x, y) {
                    continue;
                }
                if [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .iter()
                    .any(|(dx, dy)| self.filled(x + dx, y + dy))
                {
                    to_outline.push((x, y));
                }
            }
        }
        for (x, y) in to_outline {
            self.set(x, y, color);
        }
    }

    fn into_image(self) -> Image {
        self.into_image_outlined(OUTLINE)
    }

    fn into_image_outlined(mut self, color: [u8; 4]) -> Image {
        self.add_outline(color);
        Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            &self.px,
            SIDE as u32,
            SIDE as u32,
        ))
    }
}

/// Golden seed pile.
fn draw_seeds() -> Image {
    let mut c = Canvas::new();
    // Mound base shadow
    c.ellipse(12.0, 16.5, 8.2, 4.2, [168, 120, 42, 255]);
    // Main pile
    c.ellipse(12.0, 15.0, 7.2, 4.4, [226, 178, 72, 255]);
    // Top warm grains
    for (x, y, col) in [
        (8, 15, [248, 212, 108, 255]),
        (10, 13, [255, 232, 148, 255]),
        (12, 12, [248, 212, 108, 255]),
        (14, 13, [255, 232, 148, 255]),
        (16, 15, [238, 192, 86, 255]),
        (11, 15, [255, 232, 148, 255]),
        (13, 15, [212, 154, 58, 255]),
        (6, 18, [226, 178, 72, 255]),
        (18, 18, [226, 178, 72, 255]),
        (9, 18, [255, 232, 148, 255]),
        (15, 18, [248, 212, 108, 255]),
    ] {
        c.set(x, y, col);
        c.set(x + 1, y, col);
    }
    c.into_image()
}

/// Juicy red/gold berry treat with a tiny leaf and sparkle.
fn draw_treat() -> Image {
    let mut c = Canvas::new();
    // Leaf
    c.ellipse(14.5, 7.5, 3.0, 1.6, [84, 190, 76, 255]);
    c.set(12, 8, [64, 144, 56, 255]);
    c.set(12, 7, [64, 144, 56, 255]);
    // Berry body
    c.ellipse(12.0, 14.0, 5.8, 5.4, [218, 48, 68, 255]);
    c.ellipse(11.0, 12.6, 3.8, 3.4, [244, 78, 86, 255]);
    // Highlight
    c.set(9, 11, [255, 210, 200, 255]);
    c.set(10, 11, [255, 238, 224, 255]);
    c.set(9, 12, [255, 210, 200, 255]);
    // Golden sparkle
    c.set(6, 7, [255, 228, 96, 255]);
    c.set(5, 8, [255, 228, 96, 255]);
    c.set(7, 8, [255, 228, 96, 255]);
    c.set(6, 9, [255, 228, 96, 255]);
    c.into_image()
}

/// Glossy ceramic water bowl.
fn draw_water() -> Image {
    let mut c = Canvas::new();
    // Outer bowl body
    c.ellipse(12.0, 15.8, 8.2, 4.6, [188, 206, 226, 255]);
    c.ellipse(12.0, 14.6, 8.2, 3.8, [224, 236, 248, 255]);
    // Rim highlight
    c.ellipse(12.0, 13.5, 8.2, 2.8, [240, 248, 255, 255]);
    // Water surface
    c.ellipse(12.0, 13.5, 6.4, 2.0, [74, 174, 238, 255]);
    c.ellipse(10.5, 13.1, 3.2, 0.9, [156, 222, 255, 255]);
    c.set(15, 14, [186, 236, 255, 255]);
    c.into_image()
}

/// Colourful striped toy ball.
fn draw_toy() -> Image {
    let mut c = Canvas::new();
    for y in 0..SIDE as i32 {
        for x in 0..SIDE as i32 {
            let dx = x as f32 + 0.5 - 12.0;
            let dy = y as f32 + 0.5 - 12.5;
            if dx * dx + dy * dy <= 7.2 * 7.2 {
                let stripe = (x + y) / 4;
                let col = match stripe % 3 {
                    0 => [244, 92, 92, 255],
                    1 => [252, 214, 78, 255],
                    _ => [78, 174, 246, 255],
                };
                c.set(x, y, col);
            }
        }
    }
    // Glossy specular dot
    c.set(9, 8, [255, 255, 255, 255]);
    c.set(10, 8, [255, 255, 255, 255]);
    c.set(9, 9, [255, 255, 255, 255]);
    c.into_image()
}

/// Three distinct pixel-art chicken droppings: olive-brown splat with a chalky white swirl cap.
fn draw_stain(variant: usize) -> Image {
    const DARK: [u8; 4] = [84, 64, 38, 255];
    const MID: [u8; 4] = [118, 92, 54, 255];
    const LIGHT: [u8; 4] = [150, 122, 74, 255];
    const CAP_SHADOW: [u8; 4] = [184, 178, 156, 255];
    const CAP: [u8; 4] = [226, 222, 202, 255];
    const CAP_SHINE: [u8; 4] = [246, 244, 234, 255];

    let mut c = Canvas::new();
    match variant {
        0 => {
            // Classic compact swirl splat.
            c.ellipse(12.0, 14.5, 6.4, 4.0, DARK);
            c.ellipse(12.0, 13.8, 5.6, 3.2, MID);
            c.ellipse(10.5, 13.0, 2.2, 1.3, LIGHT);
            c.ellipse(12.4, 12.6, 3.2, 2.0, CAP_SHADOW);
            c.ellipse(12.1, 12.0, 2.6, 1.6, CAP);
            c.set(11, 11, CAP_SHINE);
            c.set(12, 11, CAP_SHINE);
            // Tiny stray splatter droplets.
            c.ellipse(5.5, 16.5, 1.4, 1.0, DARK);
            c.set(5, 16, MID);
            c.ellipse(18.5, 15.5, 1.3, 0.9, DARK);
            c.set(18, 15, MID);
        }
        1 => {
            // Wider runny splat with a side lobe.
            c.ellipse(11.0, 14.2, 6.8, 3.5, DARK);
            c.ellipse(15.5, 15.4, 3.6, 2.4, DARK);
            c.ellipse(11.0, 13.6, 5.9, 2.8, MID);
            c.ellipse(15.2, 14.8, 2.9, 1.8, MID);
            c.ellipse(8.8, 13.1, 2.2, 1.2, LIGHT);
            c.ellipse(10.8, 12.9, 3.0, 1.8, CAP_SHADOW);
            c.ellipse(10.5, 12.3, 2.4, 1.3, CAP);
            c.set(9, 12, CAP_SHINE);
            c.set(10, 12, CAP_SHINE);
            c.ellipse(17.8, 11.8, 1.3, 1.0, CAP_SHADOW);
            c.set(17, 11, CAP);
            c.ellipse(4.5, 11.8, 1.2, 1.0, DARK);
            c.set(15, 19, DARK);
            c.set(16, 19, MID);
        }
        _ => {
            // Double-blob smear dropping.
            c.ellipse(9.5, 13.5, 4.6, 3.2, DARK);
            c.ellipse(15.2, 15.2, 4.2, 2.8, DARK);
            c.ellipse(9.5, 13.0, 3.8, 2.5, MID);
            c.ellipse(15.2, 14.6, 3.4, 2.1, MID);
            c.ellipse(14.5, 14.0, 1.6, 1.0, LIGHT);
            c.ellipse(9.6, 11.9, 2.5, 1.7, CAP_SHADOW);
            c.ellipse(9.4, 11.3, 1.9, 1.3, CAP);
            c.set(9, 11, CAP_SHINE);
            c.ellipse(16.0, 13.8, 1.7, 1.1, CAP_SHADOW);
            c.set(15, 13, CAP);
            c.set(16, 13, CAP_SHINE);
            c.ellipse(5.0, 17.0, 1.2, 0.9, DARK);
            c.ellipse(19.5, 12.0, 1.1, 0.9, DARK);
        }
    }
    c.into_image_outlined(STAIN_OUTLINE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stain_variants_are_24x24_with_transparent_corners() {
        let mut art = RoamArt::default();
        for variant in 0..STAIN_VARIANTS as u8 {
            let img = art.stain(variant);
            let buf = img.to_rgba8().expect("stain image should be rgba8");
            assert_eq!(buf.width(), SIDE as u32);
            assert_eq!(buf.height(), SIDE as u32);
            let px = buf.as_bytes();
            let alpha = |x: usize, y: usize| px[(y * SIDE + x) * 4 + 3];
            assert_eq!(alpha(0, 0), 0);
            assert_eq!(alpha(SIDE - 1, 0), 0);
            assert_eq!(alpha(0, SIDE - 1), 0);
            assert_eq!(alpha(SIDE - 1, SIDE - 1), 0);
            assert!(px.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
        }
    }
}
