//! 24×24 pixel-art sprites for roaming yard items (seeds, treat, water bowl, toy ball).
//! Droppings, feathers, eggs and flies live in `roam_mess_art`.

use mumina_client_core::chicken::RoamItemKind;
use slint::Image;

use super::roam_canvas::Canvas;

const SIDE: usize = 24;
const OUTLINE: [u8; 4] = [28, 18, 30, 255];

/// Cached Slint images for the four roam item kinds.
#[derive(Default)]
pub struct RoamArt {
    seeds: Option<Image>,
    treat: Option<Image>,
    water: Option<Image>,
    toy: Option<Image>,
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
}

fn canvas() -> Canvas {
    Canvas::new(SIDE)
}

fn finish(c: Canvas) -> Image {
    c.into_image_outlined(OUTLINE)
}

/// Golden seed pile.
fn draw_seeds() -> Image {
    let mut c = canvas();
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
    finish(c)
}

/// Juicy red/gold berry treat with a tiny leaf and sparkle.
fn draw_treat() -> Image {
    let mut c = canvas();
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
    finish(c)
}

/// Glossy ceramic water bowl.
fn draw_water() -> Image {
    let mut c = canvas();
    // Outer bowl body
    c.ellipse(12.0, 15.8, 8.2, 4.6, [188, 206, 226, 255]);
    c.ellipse(12.0, 14.6, 8.2, 3.8, [224, 236, 248, 255]);
    // Rim highlight
    c.ellipse(12.0, 13.5, 8.2, 2.8, [240, 248, 255, 255]);
    // Water surface
    c.ellipse(12.0, 13.5, 6.4, 2.0, [74, 174, 238, 255]);
    c.ellipse(10.5, 13.1, 3.2, 0.9, [156, 222, 255, 255]);
    c.set(15, 14, [186, 236, 255, 255]);
    finish(c)
}

/// Colourful striped toy ball.
fn draw_toy() -> Image {
    let mut c = canvas();
    for y in 0..c.side() {
        for x in 0..c.side() {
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
    finish(c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn item_sprites_are_24x24_with_transparent_corners() {
        let mut art = RoamArt::default();
        for kind in [
            RoamItemKind::Seeds,
            RoamItemKind::Treat,
            RoamItemKind::Water,
            RoamItemKind::Toy,
        ] {
            let buf = art.item(kind).to_rgba8().expect("rgba8 item");
            assert_eq!((buf.width(), buf.height()), (SIDE as u32, SIDE as u32));
            let px = buf.as_bytes();
            assert_eq!(px[3], 0);
            assert!(px.as_chunks::<4>().0.iter().any(|p| p[3] == 255));
        }
    }
}
