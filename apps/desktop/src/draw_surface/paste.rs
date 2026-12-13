//! Selection crop, paste, transparency mask and magic-lasso bounds for `DrawingSurface`.

use super::*;

impl DrawingSurface {
    /// Copy the pixels of a rectangle (clipped to the canvas) so its top-left lands on `to`,
    /// narrowed by `mask` (see [`PasteMask::see_through`]), which is judged on the clipped
    /// source alone so every client computes the same pixels. Source and destination may
    /// overlap: the source is read first.
    #[allow(clippy::too_many_arguments)] // Source rectangle, destination and fixed transform.
    pub(super) fn paste(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        to: (usize, usize),
        mask: &PasteMask,
        transform: mumina_protocol::PasteTransform,
    ) {
        let (to_x, to_y) = to;
        let w = w.min(W.saturating_sub(x));
        let h = h.min(H.saturating_sub(y));
        if w == 0 || h == 0 {
            return;
        }
        let rows = self.rows(x, y, w, h);
        let see = if mask.is_plain() {
            vec![0; w * h]
        } else {
            mask.see_through(&rows, x, y, w, h)
        };
        if transform.cut {
            for (i, k) in see.iter().enumerate() {
                if *k < 255 {
                    let dst = ((y + i / w) * W + x + i % w) * 4;
                    self.px[dst..dst + 3].fill(255);
                }
            }
        }
        let map = Mapping::new(w, h, transform);
        for r in 0..map.height.min(H.saturating_sub(to_y)) {
            for c in 0..map.width.min(W.saturating_sub(to_x)) {
                let i = map.source(c, r);
                let k = see[i];
                if k == 255 {
                    continue;
                }
                let dst = ((to_y + r) * W + to_x + c) * 4;
                for ch in 0..3 {
                    self.px[dst + ch] = over(rows[i * 4 + ch], k, self.px[dst + ch]);
                }
            }
        }
        self.dirty = true;
    }

    /// RGBA pixels of the (already clipped) rectangle `[x, x+w) x [y, y+h)`.
    pub(super) fn rows(&self, x: usize, y: usize, w: usize, h: usize) -> Vec<u8> {
        let mut out = Vec::with_capacity(w * h * 4);
        for r in 0..h {
            let start = ((y + r) * W + x) * 4;
            out.extend_from_slice(&self.px[start..start + w * 4]);
        }
        out
    }

    /// Straight-alpha RGBA pixels of a whole-pixel rectangle (clipped), for the paste preview:
    /// it looks over any backdrop exactly as a paste with `mask` will draw.
    #[must_use]
    pub fn crop(
        &self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        mask: &PasteMask,
    ) -> (Vec<u8>, usize, usize) {
        let w = w.min(W.saturating_sub(x));
        let h = h.min(H.saturating_sub(y));
        let mut out = self.rows(x, y, w, h);
        if !mask.is_plain() {
            let see = mask.see_through(&out, x, y, w, h);
            unblend(&mut out, &see);
        }
        (out, w, h)
    }

    /// [`PasteMask::see_through`] of a whole-pixel rectangle (clipped) of the canvas.
    #[must_use]
    pub fn see_through(&self, x: usize, y: usize, w: usize, h: usize, mask: &PasteMask) -> Vec<u8> {
        let w = w.min(W.saturating_sub(x));
        let h = h.min(H.saturating_sub(y));
        mask.see_through(&self.rows(x, y, w, h), x, y, w, h)
    }

    /// Magic lasso: the smallest rectangle `(x, y, w, h)` holding everything a transparent
    /// paste of `lasso` would draw (the drawing inside it, without the white background), or
    /// `None` when that is nothing.
    #[must_use]
    pub fn lasso_bounds(&self, lasso: &[u16]) -> Option<(usize, usize, usize, usize)> {
        let xs = lasso.iter().step_by(2).map(|&v| usize::from(v));
        let ys = lasso.iter().skip(1).step_by(2).map(|&v| usize::from(v));
        let (x0, x1) = (xs.clone().min()?.min(W), xs.max()?.min(W));
        let (y0, y1) = (ys.clone().min()?.min(H), ys.max()?.min(H));
        let (w, h) = (x1 - x0, y1 - y0);
        let mask = PasteMask {
            transparent: true,
            lasso: lasso.to_vec(),
        };
        let see = self.see_through(x0, y0, w, h, &mask);
        let mut bounds: Option<(usize, usize, usize, usize)> = None;
        for (i, _) in see.iter().enumerate().filter(|(_, k)| **k < 255) {
            let (c, r) = (i % w, i / w);
            let b = bounds.get_or_insert((c, r, c, r));
            *b = (b.0.min(c), b.1.min(r), b.2.max(c), b.3.max(r));
        }
        bounds.map(|(l, t, r, b)| (x0 + l, y0 + t, r - l + 1, b - t + 1))
    }
}
