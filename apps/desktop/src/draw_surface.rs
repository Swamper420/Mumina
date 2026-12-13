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
mod paste;
mod raster;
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
mod tests;
