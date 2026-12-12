//! Draw & Guess paste masks: which pixels of a copied rectangle a `DrawOp::Paste` draws, and
//! how. Every client replays pastes, so this is integer-only and must give identical pixels
//! everywhere.

/// The masks of one paste (`DrawOp::Paste::{transparent, lasso}`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PasteMask {
    /// Leave out the white background (see [`PasteMask::see_through`]).
    pub transparent: bool,
    /// Flat `[x, y, ...]` polygon in whole canvas pixels; empty for the whole rectangle.
    pub lasso: Vec<u16>,
}

impl PasteMask {
    /// The whole rectangle, as is.
    #[must_use]
    pub fn is_plain(&self) -> bool {
        !self.transparent && self.lasso.is_empty()
    }

    /// How much of the backdrop shows through each pixel of `rows`, the `w * h` RGBA pixels of
    /// the canvas rectangle at `(x, y)`: from 0 (opaque) to 255 (not pasted).
    ///
    /// Pixels outside the lasso are not pasted. With `transparent`, the background is every
    /// pure white pixel 4-connected to the edge of the copied area (the rectangle's border or a
    /// pixel outside the lasso), so white enclosed by the drawing (eyes, letters) stays.
    /// Strokes and fill fringes are anti-aliased against white, so a pixel touching the
    /// background (8-neighbourhood) is treated as its colour blended over white with opacity
    /// `255 - min(r, g, b)`: it shows `min(r, g, b)` of the backdrop.
    #[must_use]
    pub fn see_through(&self, rows: &[u8], x: usize, y: usize, w: usize, h: usize) -> Vec<u8> {
        let inside = (!self.lasso.is_empty()).then(|| lasso_inside(x, y, w, h, &self.lasso));
        let region = |i: usize| inside.as_ref().is_none_or(|m| m[i]);
        if !self.transparent {
            return (0..w * h)
                .map(|i| if region(i) { 0 } else { 255 })
                .collect();
        }
        let white =
            |i: usize| rows[i * 4] == 255 && rows[i * 4 + 1] == 255 && rows[i * 4 + 2] == 255;
        let neighbours = |i: usize| {
            let (r, c) = (i / w, i % w);
            [
                (c > 0).then(|| i - 1),
                (c + 1 < w).then(|| i + 1),
                (r > 0).then(|| i - w),
                (r + 1 < h).then(|| i + w),
            ]
        };
        let mut bg = vec![false; w * h];
        let mut stack: Vec<usize> = (0..w * h)
            .filter(|&i| {
                let on_edge = neighbours(i).iter().any(|n| n.is_none_or(|j| !region(j)));
                region(i) && white(i) && on_edge
            })
            .collect();
        for &i in &stack {
            bg[i] = true;
        }
        while let Some(i) = stack.pop() {
            for j in neighbours(i).into_iter().flatten() {
                if !bg[j] && region(j) && white(j) {
                    bg[j] = true;
                    stack.push(j);
                }
            }
        }
        (0..w * h)
            .map(|i| {
                if bg[i] || !region(i) {
                    return 255;
                }
                let (r, c) = (i / w, i % w);
                let touches_bg = (r.saturating_sub(1)..(r + 2).min(h))
                    .any(|nr| (c.saturating_sub(1)..(c + 2).min(w)).any(|nc| bg[nr * w + nc]));
                if touches_bg {
                    rows[i * 4].min(rows[i * 4 + 1]).min(rows[i * 4 + 2])
                } else {
                    0
                }
            })
            .collect()
    }
}

/// Which pixels of the canvas rectangle `(x, y, w, h)` have their centre inside the even-odd
/// polygon `lasso` (flat `[x, y, ...]` whole pixels). An exact integer scanline: in doubled
/// coordinates pixel centres are odd and vertices even, so no centre is level with a vertex.
#[must_use]
pub fn lasso_inside(x: usize, y: usize, w: usize, h: usize, lasso: &[u16]) -> Vec<bool> {
    let v: Vec<(i64, i64)> = lasso
        .as_chunks::<2>()
        .0
        .iter()
        .map(|p| (2 * i64::from(p[0]), 2 * i64::from(p[1])))
        .collect();
    let mut inside = vec![false; w * h];
    let mut flips = vec![false; w + 1];
    #[allow(clippy::cast_possible_wrap)] // Canvas coordinates.
    let x0 = x as i64;
    for r in 0..h {
        #[allow(clippy::cast_possible_wrap)] // Canvas coordinates.
        let py = 2 * (y + r) as i64 + 1;
        flips.fill(false);
        for (i, &(ax, ay)) in v.iter().enumerate() {
            let (bx, by) = v[(i + 1) % v.len()];
            if (ay > py) == (by > py) {
                continue;
            }
            let (mut num, mut den) = ((py - ay) * (bx - ax), by - ay);
            if den < 0 {
                num = -num;
                den = -den;
            }
            // The edge crosses this row at `ax + num / den`; column `c` (centre `2c + 1`) lies
            // left of it when `(2c + 1) * den < ax * den + num`, i.e. `c < s / (2 * den)`.
            let s = ax * den + num - den;
            let limit = -(-s).div_euclid(2 * den);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Clamped.
            let l = (limit - x0).clamp(0, w as i64) as usize;
            flips[0] ^= true;
            flips[l] ^= true;
        }
        let mut on = false;
        for c in 0..w {
            on ^= flips[c];
            inside[r * w + c] = on;
        }
    }
    inside
}

/// One channel of source `c` pasted over `dst`, letting `k` (of 255) of the backdrop through:
/// `c` un-blended from white and composited over `dst` reduces to `c - (255 - dst) * k / 255`.
/// Callers keep `dst` themselves where `k` is 255.
#[must_use]
pub fn over(c: u8, k: u8, dst: u8) -> u8 {
    let shade = ((255 - u32::from(dst)) * u32::from(k) + 127) / 255;
    // `shade <= k <= c` for every edge pixel `see_through` lets partly through.
    u32::from(c).saturating_sub(shade) as u8
}

/// Turn opaque RGBA pixels into straight alpha with `see` let through, so they look over any
/// backdrop as [`over`] draws them.
pub fn unblend(rgba: &mut [u8], see: &[u8]) {
    for (px, &k) in rgba.as_chunks_mut::<4>().0.iter_mut().zip(see) {
        let alpha = 255 - u32::from(k);
        px[3] = alpha as u8;
        for ch in &mut px[..3] {
            // Un-blend from white: `c = 255 - (255 - fg) * alpha / 255`. Fully transparent
            // pixels get black (any colour would do).
            let lift = (255 - u32::from(*ch)) * 255 + alpha / 2;
            *ch = lift
                .checked_div(alpha)
                .map_or(0, |l| (255 - l.min(255)) as u8);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grey(values: &[u8]) -> Vec<u8> {
        values.iter().flat_map(|&v| [v, v, v, 255]).collect()
    }

    #[test]
    fn see_through_marks_border_white_edges_and_keeps_the_rest() {
        // 5x3 greys: a white border column, an anti-aliased grey column, black, and one white
        // pixel walled in by black.
        let rows = grey(&[
            255, 200, 0, 0, 0, //
            255, 200, 0, 255, 0, //
            255, 200, 0, 0, 0,
        ]);
        let mask = PasteMask {
            transparent: true,
            lasso: Vec::new(),
        };
        assert_eq!(
            mask.see_through(&rows, 0, 0, 5, 3),
            [255, 200, 0, 0, 0].repeat(3),
            "the walled-in white pixel stays opaque"
        );
        assert_eq!(over(255, 255, 17), 17);
        assert_eq!(over(40, 0, 17), 40);
    }

    #[test]
    fn lasso_keeps_pixel_centres_inside_the_polygon() {
        // A right triangle (0,0)-(4,0)-(0,4): centres with x + y < 4 are inside.
        let inside = lasso_inside(0, 0, 4, 4, &[0, 0, 4, 0, 0, 4]);
        let expected: Vec<bool> = (0..16).map(|i| (i % 4) + (i / 4) < 3).collect();
        assert_eq!(inside, expected);
        // The same triangle seen through a rectangle offset into it.
        let part = lasso_inside(1, 1, 2, 2, &[0, 0, 4, 0, 0, 4]);
        assert_eq!(part, vec![true, false, false, false]);
        // Winding direction does not matter.
        assert_eq!(lasso_inside(0, 0, 4, 4, &[0, 4, 4, 0, 0, 0]), expected);
    }

    #[test]
    fn white_cut_off_by_the_lasso_is_background_too() {
        // A white pixel walled in by black on three sides, open towards a lasso cut.
        let rows = grey(&[
            0, 0, 0, 255, //
            0, 255, 255, 255, //
            0, 0, 0, 255,
        ]);
        let mask = PasteMask {
            transparent: true,
            // Columns 0..3 only (x < 3).
            lasso: vec![0, 0, 3, 0, 3, 3, 0, 3],
        };
        let see = mask.see_through(&rows, 0, 0, 4, 3);
        assert_eq!(see, vec![0, 0, 0, 255, 0, 255, 255, 255, 0, 0, 0, 255]);
        let opaque = PasteMask {
            transparent: false,
            ..mask
        };
        assert_eq!(
            opaque.see_through(&rows, 0, 0, 4, 3),
            vec![0, 0, 0, 255, 0, 0, 0, 255, 0, 0, 0, 255]
        );
    }

    #[test]
    fn unblend_previews_what_over_draws() {
        let mut px = grey(&[255, 200, 0]);
        unblend(&mut px, &[255, 200, 0]);
        assert_eq!(px[3], 0);
        assert_eq!(px[7], 55);
        assert_eq!(&px[8..12], &[0, 0, 0, 255]);
        // Grey 200 at alpha 55 is black: over a dark backdrop it darkens a little.
        assert_eq!(px[4], 0);
        assert_eq!(over(200, 200, 100), 200 - 122);
    }
}
