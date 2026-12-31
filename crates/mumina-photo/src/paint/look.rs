//! Light and colours of the whole picture.

use image::RgbaImage;

use crate::document::Look;

/// Change every pixel. Black and white stay what they are when only the brightness changes.
pub fn apply(canvas: &mut RgbaImage, look: Look) {
    if look == Look::default() {
        return;
    }
    let part = |v: i8| f32::from(v.clamp(-100, 100)) / 100.0;
    let gamma = 2f32.powf(-part(look.brightness));
    let contrast = 2f32.powf(part(look.contrast));
    let warm = part(look.warmth) * 0.18;
    let table = |gain: f32| -> [f32; 256] {
        std::array::from_fn(|i| {
            let v = (i as f32 / 255.0).powf(gamma);
            (((v - 0.5) * contrast + 0.5) * gain).clamp(0.0, 1.0) * 255.0
        })
    };
    let tables = [table(1.0 + warm), table(1.0), table(1.0 - warm)];
    let saturation = 1.0 + part(look.saturation);
    for px in canvas.pixels_mut() {
        let [r, g, b] = std::array::from_fn(|i| tables[i][usize::from(px[i])]);
        let grey = 0.299 * r + 0.587 * g + 0.114 * b;
        for (i, v) in [r, g, b].into_iter().enumerate() {
            px[i] = (grey + (v - grey) * saturation).round().clamp(0.0, 255.0) as u8;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::Rgba;

    fn changed(from: [u8; 4], look: Look) -> [u8; 4] {
        let mut img = RgbaImage::from_pixel(1, 1, Rgba(from));
        apply(&mut img, look);
        img.get_pixel(0, 0).0
    }

    #[test]
    fn each_slider_does_what_it_says() {
        let set = |f: fn(&mut Look)| {
            let mut look = Look::default();
            f(&mut look);
            look
        };
        let grey = [100, 100, 100, 40];
        assert_eq!(changed(grey, Look::default()), grey);
        let bright = changed(grey, set(|l| l.brightness = 60));
        assert!(bright[0] > 120 && bright[3] == 40, "{bright:?}");
        for end in [[0, 0, 0, 255], [255, 255, 255, 255]] {
            assert_eq!(changed(end, set(|l| l.brightness = -60)), end);
        }
        assert!(changed(grey, set(|l| l.contrast = 50))[0] < 90);
        let [r, g, b, _] = changed([200, 40, 90, 255], set(|l| l.saturation = -100));
        assert!(r == g && g == b);
        let [r, _, b, _] = changed(grey, set(|l| l.warmth = 50));
        assert!(r > 100 && b < 100);
    }
}
