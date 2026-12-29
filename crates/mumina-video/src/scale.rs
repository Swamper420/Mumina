//! Output size of a scaled picture.

/// Compute aspect-ratio-preserving even target dimensions capped by `(max_w, max_h)`.
#[must_use]
pub fn compute_scaled_dimensions(src_w: u32, src_h: u32, max_w: u16, max_h: u16) -> (u16, u16) {
    let sw = src_w.max(2) as f64;
    let sh = src_h.max(2) as f64;
    let mw = f64::from(max_w.max(16));
    let mh = f64::from(max_h.max(16));
    let scale = (mw / sw).min(mh / sh).min(1.0);
    let mut tw = ((sw * scale).round() as u32).clamp(16, u32::from(max_w.max(16)));
    let mut th = ((sh * scale).round() as u32).clamp(16, u32::from(max_h.max(16)));
    // Keep dimensions even for clean 4:2:0 chroma subsampling.
    tw &= !1;
    th &= !1;
    (tw.max(16) as u16, th.max(16) as u16)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scale_preserves_aspect_ratio_and_even_dimensions() {
        assert_eq!(
            compute_scaled_dimensions(1920, 1080, 1280, 720),
            (1280, 720)
        );
        assert_eq!(
            compute_scaled_dimensions(2560, 1440, 1280, 720),
            (1280, 720)
        );
        assert_eq!(compute_scaled_dimensions(800, 600, 1280, 720), (800, 600));
        let (w, h) = compute_scaled_dimensions(1920, 1200, 1280, 720);
        assert!(w <= 1280 && h <= 720);
        assert_eq!(w % 2, 0);
        assert_eq!(h % 2, 0);
    }
}
