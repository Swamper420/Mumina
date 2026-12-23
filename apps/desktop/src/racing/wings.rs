//! Parts bolted to the car art: front and rear wings and off-road tires. Everything stays
//! inside the 56 × 30 body canvas, because that rectangle is also what collides.
use super::art::{Canvas, shade};
use mumina_protocol::racing::*;

/// `rear`, `front` and the body's top and height come from the model's silhouette.
pub(super) fn draw(
    c: &mut Canvas,
    paint: Paint,
    (rear, front): (i32, i32),
    (body_y, body_h): (i32, i32),
) {
    let (ink, accent) = (paint.rgb, paint.accent);
    let mid_y = body_y + body_h / 2;
    // Spoiler / wing options.
    match paint.spoiler {
        Spoiler::None => {}
        Spoiler::Lip => {
            c.rect(rear - 1, body_y + 1, 3, body_h - 2, shade(accent, -25));
        }
        Spoiler::GtWing => {
            c.rect(rear - 2, body_y - 3, 5, body_h + 6, 0x1c202a);
            c.rect(rear - 1, body_y - 2, 3, body_h + 4, accent);
            c.rect(rear - 2, body_y - 3, 6, 2, 0x151821);
            c.rect(rear - 2, body_y + body_h + 1, 6, 2, 0x151821);
        }
        Spoiler::Ducktail => {
            c.rect(rear - 2, body_y + 1, 4, body_h - 2, shade(ink, 28));
            c.rect(rear - 2, body_y + 2, 2, body_h - 4, accent);
        }
        Spoiler::LowDrag => {
            c.rect(rear - 2, body_y - 1, 2, body_h + 2, accent);
            c.rect(rear, body_y - 1, 1, body_h + 2, shade(accent, -70));
            for y in [body_y - 2, body_y + body_h + 1] {
                c.rect(rear - 2, y, 4, 1, 0x151821);
            }
        }
        Spoiler::SwanNeck => {
            c.rect(rear - 3, 1, 5, 28, 0x1c202a);
            c.rect(rear - 2, 2, 3, 26, accent);
            // The necks reach over the top of the wing from ahead of it.
            for y in [mid_y - 6, mid_y + 4] {
                c.rect(rear - 1, y, 10, 2, 0xbfc7d2);
                c.rect(rear + 7, y - 1, 3, 4, 0x1c202a);
            }
        }
        Spoiler::Biplane => {
            for x in [rear - 3, rear + 3] {
                c.rect(x, 1, 4, 28, 0x1c202a);
                c.rect(x + 1, 1, 2, 28, accent);
            }
            for y in [0, 28] {
                c.rect(rear - 3, y, 11, 2, 0x151821);
                c.rect(rear - 2, y, 9, 1, shade(ink, 28));
            }
        }
    }

    // Front wing, ahead of the wheels and up to their full width.
    match paint.front_wing {
        FrontWing::None => {}
        FrontWing::Splitter => {
            let x = front.min(53);
            c.rect(x, body_y - 1, 3, body_h + 2, 0x1c202a);
            c.rect(x + 2, body_y + 1, 1, body_h - 2, accent);
        }
        FrontWing::Canards => {
            let (lo, hi) = (body_y, body_y + body_h);
            for (y, tip) in [(lo - 2, lo - 4), (hi, hi + 2)] {
                c.rect(front - 3, y, 4, 2, accent);
                c.rect(front - 3, tip, 2, 2, accent);
                c.rect(front - 8, y, 3, 2, shade(accent, -40));
            }
        }
        FrontWing::LowDrag => {
            c.rect(54, 2, 2, 26, accent);
            for y in [1, 28] {
                c.rect(52, y, 4, 1, 0x151821);
            }
        }
        FrontWing::HighDownforce => {
            c.rect(53, 0, 3, 30, 0x1c202a);
            c.rect(54, 1, 1, 28, accent);
            for y in [1, 22] {
                c.rect(49, y, 3, 7, 0x1c202a);
                c.rect(50, y, 1, 7, accent);
            }
            for y in [0, 28] {
                c.rect(48, y, 8, 2, 0x151821);
                c.rect(49, y, 6, 1, shade(ink, 28));
            }
        }
    }
}

/// Off-road tires: longer and wider than road tires, with lugs, in cut-out arches.
pub(super) fn off_road_tires(c: &mut Canvas, ys: [i32; 2], rim: u32) {
    for y in ys {
        let top = y < 15;
        for x in [7, 35] {
            // Everything stays inside the canvas, so the extra width eats into the body.
            let y = if top { y } else { y - 1 };
            c.rect(x - 1, y, 17, 7, 0x0b0d10);
            c.rect(x, y, 15, 7, 0x24272b);
            for lug in 0..5 {
                let x = x + lug * 3;
                c.rect(x, if top { y } else { y + 4 }, 2, 3, 0x4a4640);
                c.rect(x + 1, if top { y + 4 } else { y + 1 }, 2, 2, 0x4a4640);
            }
            let rim_y = if top { y + 3 } else { y + 2 };
            c.rect(x + 4, rim_y, 7, 2, rim);
        }
    }
}
