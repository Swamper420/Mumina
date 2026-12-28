//! Deterministic pixel rasterization (strokes, quadratic capsules, flood fill) for `DrawingSurface`.

use super::*;

impl DrawingSurface {
    pub(super) fn wipe(&mut self) {
        self.px.fill(255);
        self.dirty = true;
    }

    pub(super) fn reset_cover(&mut self) {
        if let Some(b) = self.cover_box.take() {
            for y in b.y0..b.y1 {
                self.cover[y * W + b.x0..y * W + b.x1].fill(0);
            }
        }
    }

    pub(super) fn render_stroke_range(&mut self, idx: usize, from: usize, to: usize) {
        let (color, p) = match &self.actions[idx] {
            Action::Stroke { color, points } => (*color, points.clone()),
            _ => return,
        };
        let r = |k: usize| f64::from(p[k * 3 + 2]) / (2.0 * SUB);
        let x = |k: usize| f64::from(p[k * 3]) / SUB;
        let y = |k: usize| f64::from(p[k * 3 + 1]) / SUB;
        for i in from..to {
            if i == 0 {
                self.capsule(x(0), y(0), r(0), x(0), y(0), r(0), color);
                continue;
            }
            let (sx, sy, sr) = if i == 1 {
                (x(0), y(0), r(0))
            } else {
                (
                    (x(i - 2) + x(i - 1)) / 2.0,
                    (y(i - 2) + y(i - 1)) / 2.0,
                    (r(i - 2) + r(i - 1)) / 2.0,
                )
            };
            let (cx, cy) = (x(i - 1), y(i - 1));
            let ex = (x(i - 1) + x(i)) / 2.0;
            let ey = (y(i - 1) + y(i)) / 2.0;
            let er = (r(i - 1) + r(i)) / 2.0;
            self.quadratic([sx, sy, sr], [cx, cy], [ex, ey, er], color);
        }
    }

    pub(super) fn quadratic(&mut self, s: [f64; 3], c: [f64; 2], e: [f64; 3], color: u32) {
        let [sx, sy, sr] = s;
        let [cx, cy] = c;
        let [ex, ey, er] = e;
        let len = ((cx - sx) * (cx - sx) + (cy - sy) * (cy - sy)).sqrt()
            + ((ex - cx) * (ex - cx) + (ey - cy) * (ey - cy)).sqrt();
        let step = 1f64.max(4f64.min(sr.min(er) * 0.75));
        let steps = 1f64.max((len / step).ceil()) as u64;
        let (mut px, mut py, mut pr) = (sx, sy, sr);
        for k in 1..=steps {
            let t = k as f64 / steps as f64;
            let u = 1.0 - t;
            let qx = u * u * sx + 2.0 * u * t * cx + t * t * ex;
            let qy = u * u * sy + 2.0 * u * t * cy + t * t * ey;
            let qr = sr + (er - sr) * t;
            self.capsule(px, py, pr, qx, qy, qr, color);
            px = qx;
            py = qy;
            pr = qr;
        }
    }

    /// Union-of-coverage anti-aliased capsule: a pixel only gets the coverage it gains over
    /// what this stroke already gave it, so overlapping segments never darken edges.
    #[allow(clippy::too_many_arguments)] // Justification: mirrors the reference rasterizer.
    pub(super) fn capsule(
        &mut self,
        ax: f64,
        ay: f64,
        ar: f64,
        bx: f64,
        by: f64,
        br: f64,
        color: u32,
    ) {
        let pad = ar.max(br) + 1.0;
        let x0 = 0f64.max((ax.min(bx) - pad).floor());
        let y0 = 0f64.max((ay.min(by) - pad).floor());
        let x1 = (W as f64).min((ax.max(bx) + pad).ceil() + 1.0);
        let y1 = (H as f64).min((ay.max(by) + pad).ceil() + 1.0);
        if x0 >= x1 || y0 >= y1 {
            return;
        }
        let (x0, y0, x1, y1) = (x0 as usize, y0 as usize, x1 as usize, y1 as usize);
        let dx = bx - ax;
        let dy = by - ay;
        let len2 = dx * dx + dy * dy;
        let cr = f64::from((color >> 16) & 255);
        let cg = f64::from((color >> 8) & 255);
        let cb = f64::from(color & 255);
        for y in y0..y1 {
            let fy = y as f64 + 0.5 - ay;
            let row = y * W;
            for x in x0..x1 {
                let fx = x as f64 + 0.5 - ax;
                let mut t = if len2 > 0.0 {
                    (fx * dx + fy * dy) / len2
                } else {
                    0.0
                };
                t = t.clamp(0.0, 1.0);
                let ddx = fx - t * dx;
                let ddy = fy - t * dy;
                let radius = ar + (br - ar) * t;
                let c = radius + 0.5 - (ddx * ddx + ddy * ddy).sqrt();
                if c <= 0.0 {
                    continue;
                }
                let cov: u8 = if c >= 1.0 {
                    255
                } else {
                    js_round(c * 255.0) as u8
                };
                let ci = row + x;
                let m = self.cover[ci];
                if cov <= m {
                    continue;
                }
                self.cover[ci] = cov;
                let i = ci * 4;
                if cov == 255 {
                    self.px[i] = cr as u8;
                    self.px[i + 1] = cg as u8;
                    self.px[i + 2] = cb as u8;
                } else {
                    let f = f64::from(cov - m) / f64::from(255 - m);
                    for (k, target) in [cr, cg, cb].into_iter().enumerate() {
                        let cur = f64::from(self.px[i + k]);
                        self.px[i + k] = clamp_u8(js_round(cur + (target - cur) * f));
                    }
                }
            }
        }
        self.cover_box = Some(match self.cover_box {
            None => Rect { x0, y0, x1, y1 },
            Some(b) => Rect {
                x0: b.x0.min(x0),
                y0: b.y0.min(y0),
                x1: b.x1.max(x1),
                y1: b.y1.max(y1),
            },
        });
        self.dirty = true;
    }

    pub(super) fn diff(&self, i: usize, seed: [u8; 3]) -> i32 {
        let j = i * 4;
        (i32::from(self.px[j]) - i32::from(seed[0]))
            .abs()
            .max((i32::from(self.px[j + 1]) - i32::from(seed[1])).abs())
            .max((i32::from(self.px[j + 2]) - i32::from(seed[2])).abs())
    }

    /// Scanline flood fill within `FILL_TOLERANCE` of the seed colour, then a one-pixel
    /// anti-aliased fringe.
    pub(super) fn flood_fill(&mut self, sx: usize, sy: usize, color: u32) {
        let seed = sy * W + sx;
        let s4 = seed * 4;
        let sc = [self.px[s4], self.px[s4 + 1], self.px[s4 + 2]];
        let fc = [
            ((color >> 16) & 255) as u8,
            ((color >> 8) & 255) as u8,
            (color & 255) as u8,
        ];
        if sc == fc {
            return;
        }
        self.region.fill(0);
        let (mut min_x, mut max_x, mut min_y, mut max_y) = (sx, sx, sy, sy);
        self.stack.clear();
        self.stack.push(seed);
        let stack_cap = W * H * 2;
        while let Some(idx) = self.stack.pop() {
            if self.region[idx] != 0 {
                continue;
            }
            let y = idx / W;
            let row = y * W;
            let mut l = idx - row;
            let mut r = l;
            while l > 0
                && self.region[row + l - 1] == 0
                && self.diff(row + l - 1, sc) <= FILL_TOLERANCE
            {
                l -= 1;
            }
            while r < W - 1
                && self.region[row + r + 1] == 0
                && self.diff(row + r + 1, sc) <= FILL_TOLERANCE
            {
                r += 1;
            }
            self.region[row + l..=row + r].fill(1);
            min_x = min_x.min(l);
            max_x = max_x.max(r);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
            for ny in [y.wrapping_sub(1), y + 1] {
                if ny >= H {
                    continue;
                }
                let nrow = ny * W;
                let mut in_run = false;
                for x in l..=r {
                    let n = nrow + x;
                    let ok = self.region[n] == 0 && self.diff(n, sc) <= FILL_TOLERANCE;
                    if ok && !in_run && self.stack.len() < stack_cap {
                        self.stack.push(n);
                    }
                    in_run = ok;
                }
            }
        }
        // Fringe first (reads unfilled colours), then the region itself.
        let x0 = min_x.saturating_sub(1);
        let x1 = (W - 1).min(max_x + 1);
        let y0 = min_y.saturating_sub(1);
        let y1 = (H - 1).min(max_y + 1);
        let mut fringe: Vec<(usize, f64)> = Vec::new();
        for y in y0..=y1 {
            for x in x0..=x1 {
                let i = y * W + x;
                if self.region[i] != 0 {
                    continue;
                }
                let (from_x, from_y): (i64, i64) = if x > 0 && self.region[i - 1] != 0 {
                    (-1, 0)
                } else if x < W - 1 && self.region[i + 1] != 0 {
                    (1, 0)
                } else if y > 0 && self.region[i - W] != 0 {
                    (0, -1)
                } else if y < H - 1 && self.region[i + W] != 0 {
                    (0, 1)
                } else {
                    continue;
                };
                let fx = x as i64 - from_x;
                let fy = y as i64 - from_y;
                let here = self.diff(i, sc);
                let far = if fx >= 0 && fx < W as i64 && fy >= 0 && fy < H as i64 {
                    self.diff(fy as usize * W + fx as usize, sc)
                } else {
                    here
                };
                let denom = here.max(far).max(1);
                let seed_share = 1.0 - f64::from(here) / f64::from(denom);
                if seed_share > 0.0 {
                    fringe.push((i, js_round(seed_share * 255.0)));
                }
            }
        }
        for (i, w) in fringe {
            let j = i * 4;
            let w = w / 255.0;
            for k in 0..3 {
                let delta = f64::from(fc[k]) - f64::from(sc[k]);
                self.px[j + k] = clamp_u8(js_round(f64::from(self.px[j + k]) + delta * w));
            }
        }
        for y in min_y..=max_y {
            let row = y * W;
            for x in min_x..=max_x {
                if self.region[row + x] != 0 {
                    let j = (row + x) * 4;
                    self.px[j..j + 3].copy_from_slice(&fc);
                    self.px[j + 3] = 255;
                }
            }
        }
        self.dirty = true;
    }
}
