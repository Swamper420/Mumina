//! Lines of text as coverage masks.

use ab_glyph::{Font, FontArc, PxScale, ScaleFont, point};

use crate::paint::Mask;

/// The first font that has the character, so that a second font can fill gaps.
fn font_for(fonts: &[FontArc], ch: char) -> Option<&FontArc> {
    fonts.iter().find(|f| f.glyph_id(ch).0 != 0)
}

/// Width and height of a line that is `size` pixels high. Characters no font has take no room.
#[must_use]
pub fn measure(fonts: &[FontArc], text: &str, size: f32) -> (f32, f32) {
    let mut width = 0.0;
    walk(fonts, text, size, |_, _, _, end| width = end);
    (width, size)
}

fn walk(
    fonts: &[FontArc],
    text: &str,
    size: f32,
    mut glyph: impl FnMut(&FontArc, ab_glyph::GlyphId, f32, f32),
) {
    let mut x = 0.0;
    let mut before: Option<(&FontArc, ab_glyph::GlyphId)> = None;
    for ch in text.chars() {
        let Some(font) = font_for(fonts, ch) else {
            continue;
        };
        let scaled = font.as_scaled(PxScale::from(size));
        let id = font.glyph_id(ch);
        if let Some((last_font, last)) = before
            && std::ptr::eq(last_font, font)
        {
            x += scaled.kern(last, id);
        }
        let end = x + scaled.h_advance(id);
        glyph(font, id, x, end);
        x = end;
        before = Some((font, id));
    }
}

/// The line, upright, with `margin` empty pixels around it.
#[must_use]
pub fn rasterize(fonts: &[FontArc], text: &str, size: f32, margin: u32) -> Mask {
    let (width, height) = measure(fonts, text, size);
    let edge = margin as f32;
    let mut mask = Mask::new(
        width.ceil() as u32 + 2 * margin,
        height.ceil() as u32 + 2 * margin,
    );
    walk(fonts, text, size, |font, id, x, _| {
        let scale = PxScale::from(size);
        let baseline = font.as_scaled(scale).ascent();
        let glyph = id.with_scale_and_position(scale, point(x + edge, baseline + edge));
        if let Some(outline) = font.outline_glyph(glyph) {
            let at = outline.px_bounds().min;
            outline.draw(|gx, gy, cover| {
                mask.raise(at.x as i32 + gx as i32, at.y as i32 + gy as i32, cover);
            });
        }
    });
    mask
}
