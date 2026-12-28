//! The canvas of one turn: drawing ops, their limits and the undo rules.
//!
//! Only the current drawer may send [`DrawOp`]s; the server validates them against its own
//! [`DrawCanvas`] and forwards the accepted ops to every other player. Every client applies
//! exactly the same ops to the same [`DrawCanvas`] model, so undo/redo and late-join canvas
//! snapshots stay identical everywhere (the clients' rasterizer is deterministic too).
//!
//! Points are fixed-point: canvas pixel coordinates and brush diameters times
//! [`DRAW_SUBPIXEL`], packed as flat `[x, y, diameter, x, y, diameter, ...]` triples.

use serde::{Deserialize, Serialize};

/// Logical canvas width in pixels (every client rasterizes at exactly this size).
pub const DRAW_CANVAS_WIDTH: u16 = 1200;
/// Logical canvas height in pixels.
pub const DRAW_CANVAS_HEIGHT: u16 = 900;
/// Sub-pixel steps per canvas pixel for point coordinates and brush diameters.
pub const DRAW_SUBPIXEL: u16 = 4;
/// Largest brush diameter, in canvas pixels.
pub const MAX_BRUSH_DIAMETER_PX: u16 = 100;
/// Most points (stroke vertices) one turn's canvas may hold, counting the redo stack. Keeps the
/// late-join canvas snapshot well below `MAX_FRAME_BYTES`.
pub const MAX_CANVAS_POINTS: usize = 60_000;
/// Most ops in one `DrawGameRequest::Draw` batch.
pub const MAX_DRAW_OPS_PER_BATCH: usize = 64;
/// Most points in one `Stroke`/`Extend` op.
pub const MAX_POINTS_PER_OP: usize = 1024;
/// Most vertices in a `Paste` lasso polygon.
pub const MAX_LASSO_POINTS: usize = 512;

/// A single undoable cut/copy, rotation, reflection and resize. Zero dimensions
/// keep the rotated source size.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasteTransform {
    pub cut: bool,
    pub quarter_turns: u8,
    pub flip: bool,
    pub width: u16,
    pub height: u16,
}
impl PasteTransform {
    #[must_use]
    pub fn size(self, w: u16, h: u16) -> (u16, u16) {
        let (w, h) = if self.quarter_turns % 2 == 1 {
            (h, w)
        } else {
            (w, h)
        };
        (
            if self.width == 0 { w } else { self.width }.min(DRAW_CANVAS_WIDTH),
            if self.height == 0 { h } else { self.height }.min(DRAW_CANVAS_HEIGHT),
        )
    }
}
/// One drawing operation. `Stroke`, `Fill` and `Clear` are undoable actions.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum DrawOp {
    /// Start a new opaque freehand stroke (`0xRRGGBB`) with its first points.
    Stroke {
        color: u32,
        points: Vec<u16>,
    },
    /// Append points to the stroke started last (ignored when no stroke is open).
    Extend {
        points: Vec<u16>,
    },
    /// Flood-fill the region around the whole-pixel `(x, y)`.
    Fill {
        x: u16,
        y: u16,
        color: u32,
    },
    /// Wipe the canvas to white.
    Clear,
    Undo,
    Redo,
    /// Copy the whole-pixel rectangle `(x, y, width, height)` of the current canvas to
    /// `(to_x, to_y)` (clipped to the canvas).
    ///
    /// Two masks narrow what is copied (see [`crate::surface`]). A non-empty `lasso`, a
    /// flat `[x, y, ...]` polygon in whole canvas pixels, keeps only pixels whose centre lies
    /// inside it (even-odd). With `transparent`, the white background is left out too: white
    /// pixels connected to the edge of the copied area keep the destination, and the
    /// anti-aliased pixels touching them are blended as if drawn over it. Lasso vertices count
    /// towards [`MAX_CANVAS_POINTS`].
    Paste {
        transform: PasteTransform,
        x: u16,
        y: u16,
        width: u16,
        height: u16,
        to_x: u16,
        to_y: u16,
        #[serde(default, skip_serializing_if = "is_false")]
        transparent: bool,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        lasso: Vec<u16>,
    },
}

// serde's `skip_serializing_if` passes a reference.
#[allow(clippy::trivially_copy_pass_by_ref)]
fn is_false(b: &bool) -> bool {
    !*b
}

/// Clamp a flat point list in place: whole triples, coordinates inside the canvas, diameters in
/// `[1, MAX_BRUSH_DIAMETER_PX]` pixels, at most [`MAX_POINTS_PER_OP`] points.
fn sanitize_points(points: &mut Vec<u16>) {
    let max_x = DRAW_CANVAS_WIDTH * DRAW_SUBPIXEL;
    let max_y = DRAW_CANVAS_HEIGHT * DRAW_SUBPIXEL;
    let max_d = MAX_BRUSH_DIAMETER_PX * DRAW_SUBPIXEL;
    let keep = (points.len() / 3).min(MAX_POINTS_PER_OP) * 3;
    points.truncate(keep);
    for triple in points.as_chunks_mut::<3>().0 {
        triple[0] = triple[0].min(max_x);
        triple[1] = triple[1].min(max_y);
        triple[2] = triple[2].clamp(DRAW_SUBPIXEL, max_d);
    }
}

impl DrawOp {
    /// The op with every field clamped into range, or `None` when nothing valid remains.
    #[must_use]
    pub fn sanitized(self) -> Option<Self> {
        match self {
            Self::Stroke { color, mut points } => {
                sanitize_points(&mut points);
                (!points.is_empty()).then_some(Self::Stroke {
                    color: color & 0x00FF_FFFF,
                    points,
                })
            }
            Self::Extend { mut points } => {
                sanitize_points(&mut points);
                (!points.is_empty()).then_some(Self::Extend { points })
            }
            Self::Fill { x, y, color } => Some(Self::Fill {
                x: x.min(DRAW_CANVAS_WIDTH - 1),
                y: y.min(DRAW_CANVAS_HEIGHT - 1),
                color: color & 0x00FF_FFFF,
            }),
            Self::Paste {
                mut transform,
                x,
                y,
                width,
                height,
                to_x,
                to_y,
                transparent,
                mut lasso,
            } => {
                lasso.truncate((lasso.len() / 2).min(MAX_LASSO_POINTS) * 2);
                for xy in lasso.as_chunks_mut::<2>().0 {
                    xy[0] = xy[0].min(DRAW_CANVAS_WIDTH);
                    xy[1] = xy[1].min(DRAW_CANVAS_HEIGHT);
                }
                if (1..3).contains(&(lasso.len() / 2)) {
                    return None;
                }
                let x = x.min(DRAW_CANVAS_WIDTH - 1);
                let y = y.min(DRAW_CANVAS_HEIGHT - 1);
                let width = width.min(DRAW_CANVAS_WIDTH - x);
                let height = height.min(DRAW_CANVAS_HEIGHT - y);
                let to_x = to_x.min(DRAW_CANVAS_WIDTH - 1);
                let to_y = to_y.min(DRAW_CANVAS_HEIGHT - 1);
                transform.quarter_turns %= 4;
                transform.width = transform.width.min(DRAW_CANVAS_WIDTH);
                transform.height = transform.height.min(DRAW_CANVAS_HEIGHT);
                (width > 0
                    && height > 0
                    && ((x, y) != (to_x, to_y)
                        || transform.flip
                        || transform.quarter_turns != 0
                        || transform.size(width, height) != (width, height)))
                    .then_some(Self::Paste {
                        transform,
                        x,
                        y,
                        width,
                        height,
                        to_x,
                        to_y,
                        transparent,
                        lasso,
                    })
            }
            other => Some(other),
        }
    }

    /// What the op costs of [`MAX_CANVAS_POINTS`]: stroke points and lasso vertices.
    #[must_use]
    pub fn point_count(&self) -> usize {
        match self {
            Self::Stroke { points, .. } | Self::Extend { points } => points.len() / 3,
            Self::Paste { lasso, .. } => lasso.len() / 2,
            _ => 0,
        }
    }
}

/// Why [`DrawCanvas::apply`] refused an op.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CanvasReject {
    /// The canvas reached [`MAX_CANVAS_POINTS`].
    Full,
    /// `Extend` without an open stroke, or an undo/redo/clear with nothing to act on.
    NoEffect,
}

/// The ordered action list of one turn's drawing, with its redo stack.
///
/// Every client keeps an identical copy.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DrawCanvas {
    actions: Vec<DrawOp>,
    redo: Vec<DrawOp>,
    stroke_open: bool,
    points: usize,
}

impl DrawCanvas {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Points held by the actions and the redo stack.
    #[must_use]
    pub const fn point_count(&self) -> usize {
        self.points
    }

    #[must_use]
    pub fn actions(&self) -> &[DrawOp] {
        &self.actions
    }

    fn clear_redo(&mut self) {
        let dropped: usize = self.redo.iter().map(DrawOp::point_count).sum();
        self.points -= dropped;
        self.redo.clear();
    }

    /// Apply one (already sanitized) op.
    ///
    /// # Errors
    /// [`CanvasReject`] when the op must be dropped (by every peer alike).
    pub fn apply(&mut self, op: DrawOp) -> Result<(), CanvasReject> {
        match op {
            DrawOp::Stroke { .. } | DrawOp::Fill { .. } | DrawOp::Paste { .. } => {
                let is_stroke = matches!(op, DrawOp::Stroke { .. });
                let redo_points: usize = self.redo.iter().map(DrawOp::point_count).sum();
                if self.points - redo_points + op.point_count() > MAX_CANVAS_POINTS {
                    // A refused stroke must not let its extensions grow the previous one.
                    self.stroke_open = false;
                    return Err(CanvasReject::Full);
                }
                self.clear_redo();
                self.points += op.point_count();
                self.actions.push(op);
                self.stroke_open = is_stroke;
            }
            DrawOp::Extend { points } => {
                if !self.stroke_open {
                    return Err(CanvasReject::NoEffect);
                }
                let added = points.len() / 3;
                if self.points + added > MAX_CANVAS_POINTS {
                    return Err(CanvasReject::Full);
                }
                let Some(DrawOp::Stroke {
                    points: existing, ..
                }) = self.actions.last_mut()
                else {
                    return Err(CanvasReject::NoEffect);
                };
                existing.extend_from_slice(&points);
                self.points += added;
            }
            DrawOp::Clear => {
                if matches!(self.actions.last(), None | Some(DrawOp::Clear)) {
                    return Err(CanvasReject::NoEffect);
                }
                self.clear_redo();
                self.actions.push(DrawOp::Clear);
                self.stroke_open = false;
            }
            DrawOp::Undo => {
                let action = self.actions.pop().ok_or(CanvasReject::NoEffect)?;
                self.redo.push(action);
                self.stroke_open = false;
            }
            DrawOp::Redo => {
                let action = self.redo.pop().ok_or(CanvasReject::NoEffect)?;
                self.actions.push(action);
                self.stroke_open = false;
            }
        }
        Ok(())
    }

    /// Ops that rebuild this exact canvas (actions *and* redo stack) on an empty one.
    #[must_use]
    pub fn replay_ops(&self) -> Vec<DrawOp> {
        let mut ops = Vec::with_capacity(self.actions.len() + self.redo.len() * 2);
        ops.extend(self.actions.iter().cloned());
        // Pushing the redo stack top-last-first then undoing it restores it in order.
        ops.extend(self.redo.iter().rev().cloned());
        ops.extend(std::iter::repeat_n(DrawOp::Undo, self.redo.len()));
        ops
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn stroke(n: usize) -> DrawOp {
        DrawOp::Stroke {
            color: 0x12_3456,
            points: vec![40; n * 3],
        }
    }

    fn rebuilt(canvas: &DrawCanvas) -> DrawCanvas {
        let mut copy = DrawCanvas::new();
        for op in canvas.replay_ops() {
            copy.apply(op).expect("replay op applies");
        }
        copy
    }

    #[test]
    fn sanitize_clamps_points_colors_and_drops_empty_ops() {
        let op = DrawOp::Stroke {
            color: 0xFF12_3456,
            points: vec![60_000, 60_000, 0, 1, 2, 9_999, 7],
        }
        .sanitized()
        .expect("valid stroke");
        assert_eq!(
            op,
            DrawOp::Stroke {
                color: 0x12_3456,
                points: vec![4_800, 3_600, 4, 1, 2, 400],
            }
        );
        assert_eq!(DrawOp::Extend { points: vec![1, 2] }.sanitized(), None);
        assert_eq!(
            DrawOp::Fill {
                x: 5_000,
                y: 5_000,
                color: 0xFFFF_FFFF
            }
            .sanitized(),
            Some(DrawOp::Fill {
                x: 1_199,
                y: 899,
                color: 0xFF_FFFF
            })
        );
    }

    #[test]
    fn extend_needs_an_open_stroke_and_undo_redo_round_trip() {
        let mut c = DrawCanvas::new();
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![1; 3] }),
            Err(CanvasReject::NoEffect)
        );
        c.apply(stroke(2)).unwrap();
        c.apply(DrawOp::Extend { points: vec![1; 6] }).unwrap();
        assert_eq!(c.point_count(), 4);
        c.apply(DrawOp::Fill {
            x: 1,
            y: 1,
            color: 0,
        })
        .unwrap();
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![1; 3] }),
            Err(CanvasReject::NoEffect)
        );
        c.apply(DrawOp::Undo).unwrap();
        c.apply(DrawOp::Undo).unwrap();
        assert_eq!(c.apply(DrawOp::Undo), Err(CanvasReject::NoEffect));
        c.apply(DrawOp::Redo).unwrap();
        assert_eq!(c.actions().len(), 1);
        assert_eq!(c.point_count(), 4);
        // A new action drops the redo stack.
        c.apply(DrawOp::Clear).unwrap();
        assert_eq!(c.apply(DrawOp::Redo), Err(CanvasReject::NoEffect));
        assert_eq!(c.apply(DrawOp::Clear), Err(CanvasReject::NoEffect));
    }

    #[test]
    fn replay_ops_restore_actions_and_redo_stack() {
        let mut c = DrawCanvas::new();
        c.apply(stroke(1)).unwrap();
        c.apply(stroke(2)).unwrap();
        c.apply(DrawOp::Clear).unwrap();
        c.apply(stroke(3)).unwrap();
        c.apply(DrawOp::Undo).unwrap();
        c.apply(DrawOp::Undo).unwrap();
        let mut copy = rebuilt(&c);
        assert_eq!(copy, rebuilt(&copy));
        assert_eq!(copy.actions(), c.actions());
        assert_eq!(copy.point_count(), c.point_count());
        for canvas in [&mut c, &mut copy] {
            canvas.apply(DrawOp::Redo).unwrap();
            canvas.apply(DrawOp::Redo).unwrap();
        }
        assert_eq!(copy.actions(), c.actions());
        assert_eq!(copy.actions().len(), 4);
    }

    #[test]
    fn canvas_refuses_points_past_the_cap() {
        let mut c = DrawCanvas::new();
        c.apply(stroke(MAX_CANVAS_POINTS - 1)).unwrap();
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![1; 6] }),
            Err(CanvasReject::Full)
        );
        c.apply(DrawOp::Extend { points: vec![1; 3] }).unwrap();
        assert_eq!(c.apply(stroke(1)), Err(CanvasReject::Full));
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![] }),
            Err(CanvasReject::NoEffect),
            "the refused stroke closed the open one"
        );
        // Fills and clears cost no points; undoing frees nothing until the redo stack drops.
        c.apply(DrawOp::Undo).unwrap();
        c.apply(stroke(1)).unwrap();
        assert_eq!(c.point_count(), 1);
    }

    #[test]
    fn paste_is_clamped_undoable_and_point_free() {
        let op = DrawOp::Paste {
            transform: Default::default(),
            x: 1_150,
            y: 10,
            width: 500,
            height: 0,
            to_x: 0,
            to_y: 0,
            transparent: false,
            lasso: Vec::new(),
        };
        assert_eq!(op.sanitized(), None, "empty rectangle");
        let op = DrawOp::Paste {
            transform: Default::default(),
            x: 1_150,
            y: 880,
            width: 500,
            height: 500,
            to_x: 5_000,
            to_y: 3,
            transparent: true,
            lasso: vec![1_150, 880, 5_000, 880, 1_190, 9_999, 7, 7, 8],
        }
        .sanitized()
        .expect("valid paste");
        assert_eq!(
            op,
            DrawOp::Paste {
                transform: Default::default(),
                x: 1_150,
                y: 880,
                width: 50,
                height: 20,
                to_x: 1_199,
                to_y: 3,
                transparent: true,
                lasso: vec![1_150, 880, 1_200, 880, 1_190, 900, 7, 7],
            }
        );
        let two_vertices = DrawOp::Paste {
            transform: Default::default(),
            x: 1,
            y: 1,
            width: 5,
            height: 5,
            to_x: 9,
            to_y: 9,
            transparent: false,
            lasso: vec![1, 1, 5, 5],
        };
        assert_eq!(
            two_vertices.sanitized(),
            None,
            "a lasso needs three vertices"
        );
        let mut c = DrawCanvas::new();
        c.apply(stroke(2)).unwrap();
        c.apply(op).unwrap();
        assert_eq!(c.point_count(), 6, "lasso vertices count as points");
        assert_eq!(
            c.apply(DrawOp::Extend { points: vec![1; 3] }),
            Err(CanvasReject::NoEffect),
            "a paste closes the open stroke"
        );
        c.apply(DrawOp::Undo).unwrap();
        assert_eq!(c.actions().len(), 1);
        assert_eq!(rebuilt(&c).actions(), c.actions());
    }
}
