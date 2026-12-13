//! Deterministic Draw & Guess canvas: the `DrawCanvas` action rules of `mumina-protocol`
//! (mirrored exactly) plus an anti-aliased software rasterizer.
//!
//! This is a line-for-line port of the former TypeScript surface, keeping its f64 arithmetic
//! and JavaScript rounding (`Math.round` = round half up), so flood fills, undo and late-join
//! replays produce identical pixels on every client.
//!
//! Strokes are smoothed with midpoint quadratic curves: piece `i` runs from
//! `mid(P[i-2], P[i-1])` to `mid(P[i-1], P[i])` through control `P[i-1]`, so a stroke can be
//! rendered incrementally as points stream in.

use std::collections::BTreeMap;

use crate::draw_mask::{PasteMask, over, unblend};

use mumina_protocol::{
    DRAW_CANVAS_HEIGHT, DRAW_CANVAS_WIDTH, DRAW_SUBPIXEL, DrawOp, MAX_BRUSH_DIAMETER_PX,
    MAX_CANVAS_POINTS, MAX_POINTS_PER_OP,
};

mod mapping;
use mapping::Mapping;
pub const W: usize = DRAW_CANVAS_WIDTH as usize;
pub const H: usize = DRAW_CANVAS_HEIGHT as usize;
pub const SUB: f64 = DRAW_SUBPIXEL as f64;
pub const WHITE: u32 = 0x00FF_FFFF;

/// Fill tolerance: max per-channel difference from the seed colour.
const FILL_TOLERANCE: i32 = 72;
/// Keep a raster checkpoint before every Nth action (fast undo).
const CHECKPOINT_EVERY: usize = 12;
const MAX_CHECKPOINTS: usize = 10;

#[derive(Debug, Clone)]
enum Action {
    Stroke {
        color: u32,
        points: Vec<u16>,
    },
    Fill {
        x: u16,
        y: u16,
        color: u32,
    },
    /// Copy a whole-pixel rectangle `[x, x+w) x [y, y+h)` to `(to_x, to_y)` (clipped),
    /// narrowed by `mask`.
    Paste {
        x: u16,
        y: u16,
        w: u16,
        h: u16,
        to_x: u16,
        to_y: u16,
        mask: PasteMask,
        transform: mumina_protocol::PasteTransform,
    },
    Clear,
}

impl Action {
    fn point_count(&self) -> usize {
        match self {
            Self::Stroke { points, .. } => points.len() / 3,
            Self::Paste { mask, .. } => mask.lasso.len() / 2,
            _ => 0,
        }
    }
}

/// JavaScript `Math.round`: halves round towards +infinity.
fn js_round(v: f64) -> f64 {
    (v + 0.5).floor()
}

fn clamp_u8(v: f64) -> u8 {
    v.clamp(0.0, 255.0) as u8
}

/// Same clamping as `DrawOp::sanitized`. `None` for an empty op.
#[must_use]
pub fn sanitize_op(op: DrawOp) -> Option<DrawOp> {
    op.sanitized()
}

#[derive(Clone, Copy)]
struct Rect {
    x0: usize,
    y0: usize,
    x1: usize,
    y1: usize,
}

pub struct DrawingSurface {
    /// RGBA pixels, always opaque.
    px: Vec<u8>,
    cover: Vec<u8>,
    cover_box: Option<Rect>,
    region: Vec<u8>,
    stack: Vec<usize>,
    actions: Vec<Action>,
    redo: Vec<Action>,
    stroke_open: bool,
    points: usize,
    replaying: bool,
    checkpoints: BTreeMap<usize, Vec<u8>>,
    dirty: bool,
}

impl Default for DrawingSurface {
    fn default() -> Self {
        Self::new()
    }
}

impl DrawingSurface {
    #[must_use]
    pub fn new() -> Self {
        let mut s = Self {
            px: vec![255; W * H * 4],
            cover: vec![0; W * H],
            cover_box: None,
            region: vec![0; W * H],
            stack: Vec::with_capacity(4096),
            actions: Vec::new(),
            redo: Vec::new(),
            stroke_open: false,
            points: 0,
            replaying: false,
            checkpoints: BTreeMap::new(),
            dirty: true,
        };
        s.wipe();
        s
    }

    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        &self.px
    }

    #[must_use]
    pub const fn point_count(&self) -> usize {
        self.points
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.actions.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Whether pixels changed since the last call.
    pub fn take_dirty(&mut self) -> bool {
        std::mem::take(&mut self.dirty)
    }

    pub fn reset(&mut self) {
        self.actions.clear();
        self.redo.clear();
        self.stroke_open = false;
        self.points = 0;
        self.checkpoints.clear();
        self.cover.fill(0);
        self.cover_box = None;
        self.wipe();
    }

    /// Rebuild from a replay op list (`DrawCanvas::replay_ops`).
    pub fn load(&mut self, ops: &[DrawOp]) {
        self.reset();
        // Materialize action history first. A late join only needs to rasterize the
        // visible suffix after the last clear, even with a long redo stack.
        self.replaying = true;
        for op in ops {
            self.apply(op.clone());
        }
        self.replaying = false;
        self.rebuild();
    }

    /// Use the same inverse mapping for preview and committed pixels.
    pub fn transformed_crop(
        &self,
        r: crate::draw_select::PixelRect,
        mask: &PasteMask,
        t: mumina_protocol::PasteTransform,
    ) -> (Vec<u8>, usize, usize) {
        let (px, w, h) = self.crop(r.x.into(), r.y.into(), r.w.into(), r.h.into(), mask);
        let m = Mapping::new(w, h, t);
        let mut out = Vec::with_capacity(m.width * m.height * 4);
        for y in 0..m.height {
            for x in 0..m.width {
                let i = m.source(x, y) * 4;
                out.extend_from_slice(&px[i..i + 4]);
            }
        }
        (out, m.width, m.height)
    }
    /// RGB at a whole pixel.
    #[must_use]
    pub fn color_at(&self, x: f64, y: f64) -> u32 {
        let xi = (x.floor() as i64).clamp(0, W as i64 - 1) as usize;
        let yi = (y.floor() as i64).clamp(0, H as i64 - 1) as usize;
        let i = (yi * W + xi) * 4;
        (u32::from(self.px[i]) << 16) | (u32::from(self.px[i + 1]) << 8) | u32::from(self.px[i + 2])
    }

    fn redo_points(&self) -> usize {
        self.redo.iter().map(Action::point_count).sum()
    }

    /// Apply one op with exactly the server's `DrawCanvas::apply` rules. Returns `false` when
    /// the op is refused (canvas full / nothing to act on).
    pub fn apply(&mut self, op: DrawOp) -> bool {
        match op {
            DrawOp::Stroke { .. } | DrawOp::Fill { .. } | DrawOp::Paste { .. } => {
                let is_stroke = matches!(op, DrawOp::Stroke { .. });
                let added = op.point_count();
                let redo_points = self.redo_points();
                if self.points - redo_points + added > MAX_CANVAS_POINTS {
                    self.stroke_open = false;
                    return false;
                }
                self.points -= redo_points;
                self.redo.clear();
                let action = match op {
                    DrawOp::Stroke { color, points } => Action::Stroke { color, points },
                    DrawOp::Fill { x, y, color } => Action::Fill { x, y, color },
                    DrawOp::Paste {
                        transform,
                        x,
                        y,
                        width,
                        height,
                        to_x,
                        to_y,
                        transparent,
                        lasso,
                    } => Action::Paste {
                        transform,
                        x,
                        y,
                        w: width,
                        h: height,
                        to_x,
                        to_y,
                        mask: PasteMask { transparent, lasso },
                    },
                    _ => unreachable!("matched above"),
                };
                self.push(action);
                self.points += added;
                self.stroke_open = is_stroke;
                if self.replaying {
                    return true;
                }
                let idx = self.actions.len() - 1;
                if is_stroke {
                    self.reset_cover();
                    let n = self.actions[idx].point_count();
                    self.render_stroke_range(idx, 0, n);
                } else {
                    self.render_action(idx);
                }
                true
            }
            DrawOp::Extend { points } => {
                let Some(Action::Stroke { .. }) = self.actions.last() else {
                    return false;
                };
                if !self.stroke_open {
                    return false;
                }
                let added = points.len() / 3;
                if self.points + added > MAX_CANVAS_POINTS {
                    return false;
                }
                let idx = self.actions.len() - 1;
                let from = self.actions[idx].point_count();
                if let Action::Stroke {
                    points: existing, ..
                } = &mut self.actions[idx]
                {
                    existing.extend_from_slice(&points);
                }
                self.points += added;
                if !self.replaying {
                    self.render_stroke_range(idx, from, from + added);
                }
                true
            }
            DrawOp::Clear => {
                if matches!(self.actions.last(), None | Some(Action::Clear)) {
                    return false;
                }
                self.points -= self.redo_points();
                self.redo.clear();
                self.push(Action::Clear);
                self.stroke_open = false;
                if self.replaying {
                    return true;
                }
                self.wipe();
                true
            }
            DrawOp::Undo => {
                let Some(action) = self.actions.pop() else {
                    return false;
                };
                self.redo.push(action);
                self.stroke_open = false;
                let len = self.actions.len();
                self.checkpoints.retain(|k, _| *k <= len);
                if self.replaying {
                    return true;
                }
                self.rebuild();
                true
            }
            DrawOp::Redo => {
                let Some(action) = self.redo.pop() else {
                    return false;
                };
                self.push(action);
                self.stroke_open = false;
                if self.replaying {
                    return true;
                }
                let idx = self.actions.len() - 1;
                self.render_action(idx);
                true
            }
        }
    }

    fn push(&mut self, action: Action) {
        let n = self.actions.len();
        if !self.replaying
            && n > 0
            && n.is_multiple_of(CHECKPOINT_EVERY)
            && !self.checkpoints.contains_key(&n)
        {
            self.checkpoints.insert(n, self.px.clone());
            while self.checkpoints.len() > MAX_CHECKPOINTS {
                let first = *self.checkpoints.keys().next().expect("non-empty");
                self.checkpoints.remove(&first);
            }
        }
        self.actions.push(action);
    }

    fn rebuild(&mut self) {
        let mut start = 0;
        for i in (0..self.actions.len()).rev() {
            if matches!(self.actions[i], Action::Clear) {
                start = i + 1;
                break;
            }
        }
        let best = self
            .checkpoints
            .keys()
            .copied()
            .filter(|k| *k >= start && *k <= self.actions.len())
            .max();
        if let Some(best) = best {
            self.px.copy_from_slice(&self.checkpoints[&best]);
            start = best;
        } else {
            self.wipe();
        }
        for i in start..self.actions.len() {
            self.render_action(i);
        }
        self.dirty = true;
    }

    fn render_action(&mut self, idx: usize) {
        match self.actions[idx].clone() {
            Action::Stroke { .. } => {
                self.reset_cover();
                let n = self.actions[idx].point_count();
                self.render_stroke_range(idx, 0, n);
            }
            Action::Fill { x, y, color } => self.flood_fill(usize::from(x), usize::from(y), color),
            Action::Paste {
                transform,
                x,
                y,
                w,
                h,
                to_x,
                to_y,
                mask,
            } => self.paste(
                usize::from(x),
                usize::from(y),
                usize::from(w),
                usize::from(h),
                (usize::from(to_x), usize::from(to_y)),
                &mask,
                transform,
            ),
            Action::Clear => self.wipe(),
        }
    }

    /// Copy the pixels of a rectangle (clipped to the canvas) so its top-left lands on `to`,
    /// narrowed by `mask` (see [`PasteMask::see_through`]), which is judged on the clipped
    /// source alone so every client computes the same pixels. Source and destination may
    /// overlap: the source is read first.
    #[allow(clippy::too_many_arguments)] // Source rectangle, destination and fixed transform.
    fn paste(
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
    fn rows(&self, x: usize, y: usize, w: usize, h: usize) -> Vec<u8> {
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

    fn wipe(&mut self) {
        self.px.fill(255);
        self.dirty = true;
    }

    fn reset_cover(&mut self) {
        if let Some(b) = self.cover_box.take() {
            for y in b.y0..b.y1 {
                self.cover[y * W + b.x0..y * W + b.x1].fill(0);
            }
        }
    }

    fn render_stroke_range(&mut self, idx: usize, from: usize, to: usize) {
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

    fn quadratic(&mut self, s: [f64; 3], c: [f64; 2], e: [f64; 3], color: u32) {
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
    fn capsule(&mut self, ax: f64, ay: f64, ar: f64, bx: f64, by: f64, br: f64, color: u32) {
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

    fn diff(&self, i: usize, seed: [u8; 3]) -> i32 {
        let j = i * 4;
        (i32::from(self.px[j]) - i32::from(seed[0]))
            .abs()
            .max((i32::from(self.px[j + 1]) - i32::from(seed[1])).abs())
            .max((i32::from(self.px[j + 2]) - i32::from(seed[2])).abs())
    }

    /// Scanline flood fill within `FILL_TOLERANCE` of the seed colour, then a one-pixel
    /// anti-aliased fringe.
    fn flood_fill(&mut self, sx: usize, sy: usize, color: u32) {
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

/// Quantize canvas pixels to protocol sub-pixel units.
#[must_use]
pub fn q(v: f64) -> u16 {
    js_round(v * SUB).clamp(0.0, f64::from(u16::MAX)) as u16
}

/// Largest brush diameter in pixels.
pub const MAX_DIAMETER_PX: u16 = MAX_BRUSH_DIAMETER_PX;
/// Most points one op may carry.
pub const MAX_OP_POINTS: usize = MAX_POINTS_PER_OP;

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::DrawCanvas;

    fn stroke(color: u32, pts: &[(f64, f64, f64)]) -> DrawOp {
        DrawOp::Stroke {
            color,
            points: pts
                .iter()
                .flat_map(|&(x, y, d)| [q(x), q(y), q(d)])
                .collect(),
        }
    }

    #[test]
    fn cut_rotate_and_resize_are_one_replayable_action() {
        let mut s = DrawingSurface::new();
        let dot = stroke(0x0000ff, &[(12., 12., 4.)]);
        let cut = DrawOp::Paste {
            transform: mumina_protocol::PasteTransform {
                cut: true,
                quarter_turns: 1,
                width: 20,
                height: 20,
                flip: false,
            },
            x: 10,
            y: 10,
            width: 10,
            height: 10,
            to_x: 100,
            to_y: 100,
            transparent: false,
            lasso: vec![],
        };
        s.apply(dot.clone());
        s.apply(cut.clone());
        assert_eq!(s.color_at(12., 12.), WHITE);
        assert_eq!(s.color_at(114., 104.), 0xff);
        let mut late = DrawingSurface::new();
        late.load(&[dot, cut, DrawOp::Undo]);
        assert_eq!(late.color_at(12., 12.), 0xff);
        late.apply(DrawOp::Redo);
        assert_eq!(s.pixels(), late.pixels());
    }
    #[test]
    fn strokes_fill_and_undo_follow_protocol_rules() {
        let mut s = DrawingSurface::new();
        let mut reference = DrawCanvas::new();
        let ops = vec![
            stroke(
                0x000000,
                &[
                    (100.0, 100.0, 6.0),
                    (300.0, 100.0, 6.0),
                    (300.0, 100.0, 6.0),
                ],
            ),
            DrawOp::Extend {
                points: vec![q(300.0), q(300.0), q(6.0), q(300.0), q(300.0), q(6.0)],
            },
            DrawOp::Fill {
                x: 10,
                y: 10,
                color: 0xff0000,
            },
            DrawOp::Undo,
            DrawOp::Redo,
            DrawOp::Clear,
            DrawOp::Clear, // refused: already clear
            DrawOp::Undo,
        ];
        for op in ops {
            let a = s.apply(op.clone());
            let b = reference.apply(op).is_ok();
            assert_eq!(a, b);
        }
        assert_eq!(s.point_count(), reference.point_count());
        // After undoing the clear, the red fill is visible again in the corner.
        assert_eq!(s.color_at(10.0, 10.0), 0xff0000);
        // The stroke itself stays black.
        assert_eq!(s.color_at(200.0, 100.0), 0x000000);
    }

    #[test]
    fn replay_reproduces_identical_pixels() {
        let mut a = DrawingSurface::new();
        let mut canvas = DrawCanvas::new();
        let ops = vec![
            stroke(
                0x00ff00,
                &[(50.0, 50.0, 20.0), (400.0, 380.0, 30.0), (800.0, 90.0, 4.0)],
            ),
            DrawOp::Fill {
                x: 600,
                y: 600,
                color: 0x0000ff,
            },
            stroke(0xffffff, &[(10.0, 800.0, 60.0), (1190.0, 10.0, 60.0)]),
            DrawOp::Undo,
        ];
        for op in ops {
            a.apply(op.clone());
            let _ = canvas.apply(op);
        }
        let mut b = DrawingSurface::new();
        b.load(&canvas.replay_ops());
        assert!(a.pixels() == b.pixels(), "replay must be pixel-identical");
        assert!(a.can_redo() && b.can_redo());
    }

    #[test]
    fn paste_copies_pixels_undoes_and_replays() {
        let mut a = DrawingSurface::new();
        let mut canvas = DrawCanvas::new();
        let ops = vec![
            stroke(0xff0000, &[(20.0, 20.0, 10.0), (60.0, 20.0, 10.0)]),
            DrawOp::Paste {
                transform: Default::default(),
                x: 10,
                y: 10,
                width: 60,
                height: 20,
                to_x: 1_180,
                to_y: 500,
                transparent: false,
                lasso: Vec::new(),
            },
        ];
        for op in ops {
            assert!(a.apply(op.clone()));
            canvas.apply(op).unwrap();
        }
        assert_eq!(a.color_at(40.0, 20.0), 0xff0000);
        assert_eq!(a.color_at(1_190.0, 510.0), 0xff0000, "clipped copy landed");
        assert_eq!(a.color_at(1_190.0, 530.0), WHITE);
        let mut b = DrawingSurface::new();
        b.load(&canvas.replay_ops());
        assert!(a.pixels() == b.pixels(), "paste replays pixel-identically");
        assert!(a.apply(DrawOp::Undo));
        assert_eq!(a.color_at(1_190.0, 510.0), WHITE);
        assert_eq!(a.point_count(), 2, "a paste costs no points");
    }

    #[test]
    fn transparent_paste_leaves_out_the_white_background() {
        let mut a = DrawingSurface::new();
        let mut canvas = DrawCanvas::new();
        // A black square outline (white inside) at 100..140, and a red patch at 400..520.
        let outline = stroke(
            0,
            &[
                (100.0, 100.0, 4.0),
                (140.0, 100.0, 4.0),
                (140.0, 140.0, 4.0),
                (100.0, 140.0, 4.0),
                (100.0, 100.0, 4.0),
                // Smoothing ends halfway along the last segment: repeat it to close the square.
                (100.0, 100.0, 4.0),
            ],
        );
        let patch = stroke(0xff0000, &[(410.0, 460.0, 100.0), (510.0, 460.0, 100.0)]);
        let paste = DrawOp::Paste {
            transform: Default::default(),
            x: 90,
            y: 90,
            width: 60,
            height: 60,
            to_x: 420,
            to_y: 430,
            transparent: true,
            lasso: Vec::new(),
        };
        let preview = {
            let mut s = DrawingSurface::new();
            s.apply(outline.clone());
            let mask = PasteMask {
                transparent: true,
                lasso: Vec::new(),
            };
            s.crop(90, 90, 60, 60, &mask).0
        };
        for op in [outline, patch] {
            assert!(a.apply(op.clone()));
            canvas.apply(op).unwrap();
        }
        let before = a.pixels().to_vec();
        assert!(a.apply(paste.clone()));
        canvas.apply(paste).unwrap();
        assert_eq!(a.color_at(422.0, 432.0), 0xff0000, "background left out");
        assert_eq!(a.color_at(450.0, 460.0), WHITE, "enclosed white kept");
        assert_eq!(a.color_at(430.0, 440.0), 0, "outline pasted");

        // Every pixel matches the straight-alpha preview composited over the old canvas.
        for r in 0..60 {
            for c in 0..60 {
                let p = (r * 60 + c) * 4;
                let alpha = u32::from(preview[p + 3]);
                let d = ((430 + r) * W + 420 + c) * 4;
                for ch in 0..3 {
                    let want = (u32::from(preview[p + ch]) * alpha
                        + u32::from(before[d + ch]) * (255 - alpha)
                        + 127)
                        / 255;
                    let got = u32::from(a.pixels()[d + ch]);
                    assert!(want.abs_diff(got) <= 2, "({c}, {r}): {want} vs {got}");
                }
            }
        }
        let mut b = DrawingSurface::new();
        b.load(&canvas.replay_ops());
        assert!(
            a.pixels() == b.pixels(),
            "transparent paste replays pixel-identically"
        );
    }

    #[test]
    fn magic_lasso_picks_only_the_drawing_it_loops_around() {
        let mut a = DrawingSurface::new();
        // A blue dot and a red dot side by side; the lasso loops loosely around the blue one
        // and cuts into the red one.
        a.apply(stroke(0x0000ff, &[(100.0, 100.0, 20.0)]));
        a.apply(stroke(0xff0000, &[(140.0, 100.0, 20.0)]));
        let lasso = vec![60, 60, 132, 60, 132, 140, 60, 140];
        assert_eq!(a.lasso_bounds(&lasso), Some((90, 90, 42, 20)));
        assert_eq!(
            a.lasso_bounds(&[300, 300, 340, 300, 320, 340]),
            None,
            "nothing drawn"
        );
        let paste = DrawOp::Paste {
            transform: Default::default(),
            x: 90,
            y: 90,
            width: 42,
            height: 20,
            to_x: 500,
            to_y: 500,
            transparent: true,
            lasso,
        };
        let mut canvas = DrawCanvas::new();
        for op in [
            stroke(0x0000ff, &[(100.0, 100.0, 20.0)]),
            stroke(0xff0000, &[(140.0, 100.0, 20.0)]),
            stroke(0x00ff00, &[(520.0, 520.0, 100.0)]),
            paste,
        ] {
            canvas.apply(op).unwrap();
        }
        let mut b = DrawingSurface::new();
        b.load(&canvas.replay_ops());
        assert_eq!(b.color_at(511.0, 511.0), 0x0000ff, "the blue dot landed");
        assert_eq!(b.color_at(535.0, 502.0), 0x00ff00, "background left out");
        assert_eq!(
            b.color_at(541.0, 511.0),
            0xff0000,
            "the red dot's cut-in slice"
        );
        assert_eq!(b.color_at(545.0, 511.0), 0x00ff00, "outside the lasso");
        assert_eq!(b.point_count(), 3 + 4, "lasso vertices count as points");
    }

    #[test]
    fn js_rounding_matches_math_round() {
        assert_eq!(js_round(2.5), 3.0);
        assert_eq!(js_round(-2.5), -2.0);
        assert_eq!(js_round(0.49), 0.0);
    }
}
