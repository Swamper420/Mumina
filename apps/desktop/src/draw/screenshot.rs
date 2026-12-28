//! Composes and saves a share-ready PNG of a Draw & Guess round: a Dark Aero header banner
//! showing the secret word and drawer above the full 1200×900 canvas.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use ab_glyph::{Font, FontRef, PxScale, ScaleFont, point};
use directories::UserDirs;
use fontique::{Collection, CollectionOptions, FontWeight, GenericFamily, QueryFont};
use image::{ImageBuffer, Rgba, RgbaImage};
use jiff::ZonedDateTime;

use mumina_draw::surface::{H, W};

/// Height of the Dark Aero word banner above the 1200×900 canvas.
const BANNER_H: u32 = 84;

/// Cached system sans-serif font bytes + face index (`None` if no system font was found).
fn system_font() -> Option<(&'static [u8], u32)> {
    static FONT: OnceLock<Option<(Vec<u8>, u32)>> = OnceLock::new();
    FONT.get_or_init(|| {
        let mut collection = Collection::new(CollectionOptions {
            shared: false,
            system_fonts: true,
        });
        let mut source_cache = fontique::SourceCache::default();
        let mut query = collection.query(&mut source_cache);
        query.set_families([fontique::QueryFamily::Generic(GenericFamily::SansSerif)]);
        query.set_attributes(fontique::Attributes {
            weight: FontWeight::BOLD,
            ..Default::default()
        });
        let mut chosen: Option<(Vec<u8>, u32)> = None;
        query.matches_with(|font: &QueryFont| {
            let bytes = font.blob.data().to_vec();
            if FontRef::try_from_slice_and_index(&bytes, font.index).is_ok() {
                chosen = Some((bytes, font.index));
                return fontique::QueryStatus::Stop;
            }
            fontique::QueryStatus::Continue
        });
        chosen
    })
    .as_ref()
    .map(|(b, idx)| (b.as_slice(), *idx))
}

/// Alpha-blend `color` with coverage `alpha` (`0.0..=1.0`) onto `img` at `(x, y)`.
fn blend_px(img: &mut RgbaImage, x: i32, y: i32, color: [u8; 3], alpha: f32) {
    if x < 0 || y < 0 || alpha <= 0.001 {
        return;
    }
    let (ux, uy) = (x as u32, y as u32);
    if ux >= img.width() || uy >= img.height() {
        return;
    }
    let a = alpha.clamp(0.0, 1.0);
    let inv = 1.0 - a;
    let dst = img.get_pixel_mut(ux, uy);
    dst[0] = (f32::from(color[0]) * a + f32::from(dst[0]) * inv).round() as u8;
    dst[1] = (f32::from(color[1]) * a + f32::from(dst[1]) * inv).round() as u8;
    dst[2] = (f32::from(color[2]) * a + f32::from(dst[2]) * inv).round() as u8;
    dst[3] = 255;
}

/// Measure the advance width of `text` at `scale` pixels.
fn measure_text(font: &FontRef<'_>, text: &str, scale: PxScale) -> f32 {
    let scaled = font.as_scaled(scale);
    let mut x = 0.0f32;
    let mut prev = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(p) = prev {
            x += scaled.kern(p, id);
        }
        x += scaled.h_advance(id);
        prev = Some(id);
    }
    x
}

/// Draw anti-aliased `text` with baseline at `(x, baseline_y)`.
fn draw_text(
    img: &mut RgbaImage,
    font: &FontRef<'_>,
    text: &str,
    x: f32,
    baseline_y: f32,
    scale: PxScale,
    color: [u8; 3],
) {
    let scaled = font.as_scaled(scale);
    let mut pen_x = x;
    let mut prev = None;
    for ch in text.chars() {
        let id = scaled.glyph_id(ch);
        if let Some(p) = prev {
            pen_x += scaled.kern(p, id);
        }
        let glyph = id.with_scale_and_position(scale, point(pen_x, baseline_y));
        if let Some(outlined) = font.outline_glyph(glyph) {
            let bounds = outlined.px_bounds();
            let ox = bounds.min.x.floor() as i32;
            let oy = bounds.min.y.floor() as i32;
            outlined.draw(|gx, gy, cov| {
                blend_px(img, ox + gx as i32, oy + gy as i32, color, cov);
            });
        }
        pen_x += scaled.h_advance(id);
        prev = Some(id);
    }
}

/// Compose the 1200×(BANNER_H + 900) RGBA image with a Dark Aero word banner above the canvas.
pub fn compose_round_image(
    canvas_rgba: &[u8],
    word: &str,
    drawer: &str,
) -> Result<RgbaImage, String> {
    let w = W as u32;
    let h = H as u32;
    let expected = W * H * 4;
    if canvas_rgba.len() != expected {
        return Err(format!(
            "unexpected canvas buffer size: {} (expected {expected})",
            canvas_rgba.len()
        ));
    }

    let total_h = BANNER_H + h;
    let mut img: RgbaImage = ImageBuffer::new(w, total_h);

    // 1. Dark Aero header gradient + subtle top gloss + crisp bottom divider.
    for y in 0..BANNER_H {
        let t = y as f32 / (BANNER_H - 1) as f32;
        let r = (30.0 + (16.0 - 30.0) * t).round() as u8;
        let g = (43.0 + (24.0 - 43.0) * t).round() as u8;
        let b = (58.0 + (34.0 - 58.0) * t).round() as u8;
        let row_px = if y == 0 {
            Rgba([46, 62, 82, 255])
        } else if y == 1 {
            Rgba([62, 84, 108, 255])
        } else if y == BANNER_H - 2 {
            Rgba([62, 118, 168, 255])
        } else if y == BANNER_H - 1 {
            Rgba([10, 14, 18, 255])
        } else {
            Rgba([r, g, b, 255])
        };
        for x in 0..w {
            img.put_pixel(x, y, row_px);
        }
    }

    // 2. Render word + metadata onto the banner when a system font is available.
    if let Some((font_bytes, index)) = system_font()
        && let Ok(font) = FontRef::try_from_slice_and_index(font_bytes, index)
    {
        let right_label = if drawer.is_empty() {
            "Mumina · Draw & Guess".to_string()
        } else {
            format!("Drawn by {drawer}")
        };
        let sub_scale = PxScale::from(18.0);
        let brand_scale = PxScale::from(14.0);
        let right_w = measure_text(&font, &right_label, sub_scale).max(measure_text(
            &font,
            "Mumina · Draw & Guess",
            brand_scale,
        ));

        // Fit the word into the available left width, scaling down gracefully for long phrases.
        let left_pad = 28.0f32;
        let right_pad = 28.0f32;
        let max_word_w = (w as f32 - left_pad - right_pad - right_w - 32.0).max(320.0);
        let mut word_px = 38.0f32;
        while word_px > 18.0 && measure_text(&font, word, PxScale::from(word_px)) > max_word_w {
            word_px -= 2.0;
        }
        let word_scale = PxScale::from(word_px);
        let scaled = font.as_scaled(word_scale);
        let word_baseline =
            (BANNER_H as f32 - 2.0) * 0.5 + (scaled.ascent() + scaled.descent()) * 0.5;
        // Subtle drop shadow under the word for crisp legibility.
        draw_text(
            &mut img,
            &font,
            word,
            left_pad,
            word_baseline + 2.0,
            word_scale,
            [6, 10, 16],
        );
        draw_text(
            &mut img,
            &font,
            word,
            left_pad,
            word_baseline,
            word_scale,
            [234, 244, 255],
        );

        if drawer.is_empty() {
            let rx = w as f32 - right_pad - measure_text(&font, &right_label, sub_scale);
            draw_text(
                &mut img,
                &font,
                &right_label,
                rx,
                48.0,
                sub_scale,
                [146, 178, 208],
            );
        } else {
            let rx1 = w as f32 - right_pad - measure_text(&font, &right_label, sub_scale);
            draw_text(
                &mut img,
                &font,
                &right_label,
                rx1,
                37.0,
                sub_scale,
                [168, 206, 238],
            );
            let brand = "Mumina · Draw & Guess";
            let rx2 = w as f32 - right_pad - measure_text(&font, brand, brand_scale);
            draw_text(
                &mut img,
                &font,
                brand,
                rx2,
                60.0,
                brand_scale,
                [118, 144, 168],
            );
        }
    }

    // 3. Copy the 1200×900 canvas below the banner.
    let dst_raw: &mut [u8] = img.as_mut();
    let offset = (BANNER_H as usize) * W * 4;
    dst_raw[offset..offset + expected].copy_from_slice(canvas_rgba);

    Ok(img)
}

/// Sanitize a word for use in a filename (keeps Unicode letters/digits, collapses separators).
fn slugify(word: &str) -> String {
    let mut out = String::new();
    let mut prev_dash = false;
    for ch in word.trim().chars() {
        if ch.is_alphanumeric() {
            for lc in ch.to_lowercase() {
                out.push(lc);
            }
            prev_dash = false;
        } else if !out.is_empty() && !prev_dash {
            out.push('-');
            prev_dash = true;
        }
        if out.chars().count() >= 32 {
            break;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() {
        "drawing".to_string()
    } else {
        out
    }
}

/// Folder where Draw & Guess screenshots are saved (`Pictures/Mumina`, else `Downloads/Mumina`).
fn output_dir() -> PathBuf {
    let base = UserDirs::new()
        .and_then(|u| {
            u.picture_dir()
                .or_else(|| u.download_dir())
                .map(Path::to_path_buf)
        })
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("Mumina")
}

/// Pick a non-colliding `.png` path inside `dir`.
fn unique_path(dir: &Path, stem: &str) -> PathBuf {
    let first = dir.join(format!("{stem}.png"));
    if !first.exists() {
        return first;
    }
    for n in 2..=999 {
        let candidate = dir.join(format!("{stem}-{n}.png"));
        if !candidate.exists() {
            return candidate;
        }
    }
    first
}

/// Compose and write the round screenshot PNG to disk, returning the saved path.
pub fn save_round_png(canvas_rgba: &[u8], word: &str, drawer: &str) -> Result<PathBuf, String> {
    let img = compose_round_image(canvas_rgba, word, drawer)?;
    let dir = output_dir();
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("could not create {}: {e}", dir.display()))?;
    let stamp = ZonedDateTime::now().strftime("%Y%m%d-%H%M%S");
    let stem = format!("draw-{}-{stamp}", slugify(word));
    let path = unique_path(&dir, &stem);
    img.save(&path)
        .map_err(|e| format!("could not save {}: {e}", path.display()))?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn slugify_keeps_letters_and_collapses_separators() {
        assert_eq!(slugify("Rubber Duck!"), "rubber-duck");
        assert_eq!(slugify("  jäätelö auto  "), "jäätelö-auto");
        assert_eq!(slugify("???"), "drawing");
    }

    #[test]
    fn compose_round_image_places_banner_above_canvas() {
        let mut canvas = vec![255u8; W * H * 4];
        // Paint a distinct red pixel at canvas (10, 20).
        let idx = (20 * W + 10) * 4;
        canvas[idx] = 220;
        canvas[idx + 1] = 30;
        canvas[idx + 2] = 40;
        let img = compose_round_image(&canvas, "rubber duck", "Alice").expect("compose");
        assert_eq!(img.width(), W as u32);
        assert_eq!(img.height(), BANNER_H + H as u32);
        assert_eq!(*img.get_pixel(10, BANNER_H + 20), Rgba([220, 30, 40, 255]));
    }
}
