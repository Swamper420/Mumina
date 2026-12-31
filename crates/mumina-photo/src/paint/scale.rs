//! Scaling that keeps up with a finger.

use image::RgbaImage;

/// The part `(x, y, w, h)` of a picture in another size, mixing the four pixels around each spot.
/// Several times faster than `imageops::resize`, but good only down to half the size: below that
/// it skips pixels.
pub fn between(
    picture: &RgbaImage,
    (x, y, w, h): (u32, u32, u32, u32),
    (across, down): (u32, u32),
) -> RgbaImage {
    let stride = picture.width() as usize * 4;
    let raw = picture.as_raw();
    let columns: Vec<_> = spots(w, across)
        .map(|(a, b, t)| ((x + a) as usize * 4, (x + b) as usize * 4, t))
        .collect();
    let mut out = RgbaImage::new(across, down);
    let line = across as usize * 4;
    for (row, (a, b, ty)) in out.as_mut().chunks_exact_mut(line).zip(spots(h, down)) {
        let upper = &raw[(y + a) as usize * stride..][..stride];
        let lower = &raw[(y + b) as usize * stride..][..stride];
        for (px, &(l, r, tx)) in row.as_chunks_mut::<4>().0.iter_mut().zip(&columns) {
            for (i, v) in px.iter_mut().enumerate() {
                let mix =
                    |row: &[u8]| u32::from(row[l + i]) * (256 - tx) + u32::from(row[r + i]) * tx;
                *v = ((mix(upper) * (256 - ty) + mix(lower) * ty + (1 << 15)) >> 16) as u8;
            }
        }
    }
    out
}

/// For each of `to` places: the two neighbours among `from`, and how much the second counts, of
/// 256.
fn spots(from: u32, to: u32) -> impl Iterator<Item = (u32, u32, u32)> {
    let step = from as f32 / to as f32;
    (0..to).map(move |i| {
        let at = ((i as f32 + 0.5) * step - 0.5).clamp(0.0, (from - 1) as f32);
        let low = at as u32;
        let part = ((at - low as f32) * 256.0) as u32;
        (low, (low + 1).min(from - 1), part)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{GenericImageView, Rgba, imageops};

    #[test]
    fn looks_like_the_slow_way() {
        let img = RgbaImage::from_fn(200, 120, |x, y| {
            Rgba([x as u8, (y * 2) as u8, (x / 2 + y) as u8, 255])
        });
        for size in [(90, 50), (70, 45), (300, 210)] {
            let fast = between(&img, (20, 10, 120, 80), size);
            let part = img.view(20, 10, 120, 80);
            let slow = imageops::resize(&*part, size.0, size.1, imageops::FilterType::Triangle);
            for (a, b) in fast.pixels().zip(slow.pixels()) {
                assert!((0..4).all(|i| a[i].abs_diff(b[i]) <= 3), "{a:?} {b:?}");
            }
        }
    }
}
