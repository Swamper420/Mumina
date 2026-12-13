//! Drawer input for Draw & Guess: stabilized freehand strokes, Shift-constrained shapes, the
//! shape preview path, and the batching queue for outgoing ops. Pure logic (no UI, no I/O).

use mumina_protocol::{DrawOp, MAX_DRAW_OPS_PER_BATCH};

use crate::draw_surface::{H, MAX_OP_POINTS, SUB, W, WHITE, q};

/// How much of the remaining distance the stabilizer moves per input sample (levels 0-3).
const SMOOTHING_FOLLOW: [f64; 4] = [1.0, 0.55, 0.32, 0.18];
/// Minimum spacing between recorded stroke points, in canvas pixels.
const MIN_POINT_SPACING: f64 = 1.25;

/// Drawing tools, in toolbar order.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Brush,
    Eraser,
    Fill,
    Picker,
    Line,
    Rect,
    Ellipse,
    /// Rectangle select / copy / paste (`crate::draw_select`).
    Select,
    /// Magic lasso select / copy / paste (`crate::draw_select`).
    Lasso,
    Polygon,
}

impl Tool {
    pub fn from_index(i: i32) -> Self {
        match i {
            1 => Self::Eraser,
            2 => Self::Fill,
            3 => Self::Picker,
            4 => Self::Line,
            5 => Self::Rect,
            6 => Self::Ellipse,
            7 => Self::Select,
            8 => Self::Lasso,
            9 => Self::Polygon,
            _ => Self::Brush,
        }
    }

    const fn is_shape(self) -> bool {
        matches!(self, Self::Line | Self::Rect | Self::Ellipse)
    }
}

/// Current toolbar settings.
#[derive(Debug, Clone, Copy)]
pub struct Tools {
    pub tool: Tool,
    pub color: u32,
    /// Brush diameter in canvas pixels.
    pub size: f64,
    /// Stabilizer level 0 (off) to 3 (strong).
    pub smoothing: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShapeDrag {
    pub tool: Tool,
    pub x0: f64,
    pub y0: f64,
    pub x1: f64,
    pub y1: f64,
}

struct LiveStroke {
    smooth_x: f64,
    smooth_y: f64,
    last: [u16; 3],
    ok: bool,
}

/// What a pointer event asks the board to do.
#[derive(Debug, Clone, PartialEq)]
pub enum Action {
    /// Apply and send this op.
    Emit(DrawOp),
    /// Eyedropper: pick the canvas colour at this point.
    Pick(f64, f64),
    /// Only the shape preview changed.
    Preview,
    None,
}

#[derive(Default)]
pub struct Input {
    polygon: Vec<(u16, u16)>,
    stroke: Option<LiveStroke>,
    shape: Option<ShapeDrag>,
    shift: bool,
}

fn clamp_point(x: f64, y: f64) -> (f64, f64) {
    #[allow(clippy::cast_precision_loss)] // Canvas size is tiny.
    let (w, h) = (W as f64, H as f64);
    (x.clamp(0.0, w), y.clamp(0.0, h))
}

impl Input {
    /// Drop any gesture in progress (the turn changed).
    pub fn reset(&mut self) {
        self.polygon.clear();
        self.stroke = None;
        self.shape = None;
    }

    pub fn finish_polygon(&mut self, t: &Tools) -> Action {
        if self.polygon.len() < 3 {
            return Action::None;
        }
        let mut vertices = std::mem::take(&mut self.polygon);
        vertices.push(vertices[0]);
        let size = q(t.size);
        let points = vertices
            .into_iter()
            .flat_map(|(x, y)| [x, y, size, x, y, size])
            .collect();
        Action::Emit(DrawOp::Stroke {
            color: t.color,
            points,
        })
    }
    pub fn polygon_path(&self) -> String {
        use std::fmt::Write as _;
        let mut path = String::new();
        for (i, &(x, y)) in self.polygon.iter().enumerate() {
            let _ = write!(
                path,
                "{} {} {} ",
                if i == 0 { "M" } else { "L" },
                f64::from(x) / SUB,
                f64::from(y) / SUB
            );
        }
        if self.polygon.len() > 2 {
            path.push('Z');
        }
        path
    }
    pub fn shape(&self) -> Option<ShapeDrag> {
        self.shape.map(|s| constrain(s, self.shift))
    }

    pub fn down(&mut self, t: &Tools, x: f64, y: f64, shift: bool, alt: bool) -> Action {
        self.shift = shift;
        if t.tool != Tool::Polygon {
            self.polygon.clear();
        }
        if t.tool == Tool::Polygon && !alt {
            let (x, y) = clamp_point(x, y);
            let point = (q(x), q(y));
            if self.polygon.len() >= 3
                && self.polygon.first().is_some_and(|&(px, py)| {
                    px.abs_diff(point.0) <= 24 && py.abs_diff(point.1) <= 24
                })
            {
                return self.finish_polygon(t);
            }
            if self.polygon.len() < MAX_OP_POINTS / 2 - 1 && self.polygon.last() != Some(&point) {
                self.polygon.push(point);
            }
            return Action::Preview;
        }
        if t.tool == Tool::Picker || alt {
            return Action::Pick(x, y);
        }
        if matches!(t.tool, Tool::Select | Tool::Lasso) {
            return Action::None;
        }
        if t.tool == Tool::Fill {
            if !(0.0..W as f64).contains(&x) || !(0.0..H as f64).contains(&y) {
                return Action::None;
            }
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Range-checked.
            return Action::Emit(DrawOp::Fill {
                x: x.floor() as u16,
                y: y.floor() as u16,
                color: t.color,
            });
        }
        let (cx, cy) = clamp_point(x, y);
        if t.tool.is_shape() {
            self.shape = Some(ShapeDrag {
                tool: t.tool,
                x0: cx,
                y0: cy,
                x1: cx,
                y1: cy,
            });
            return Action::Preview;
        }
        let color = if t.tool == Tool::Eraser {
            WHITE
        } else {
            t.color
        };
        let first = [q(cx), q(cy), q(t.size)];
        self.stroke = Some(LiveStroke {
            smooth_x: cx,
            smooth_y: cy,
            last: first,
            ok: true,
        });
        Action::Emit(DrawOp::Stroke {
            color,
            points: first.to_vec(),
        })
    }

    /// Record whether the last emitted stroke op was accepted (a full canvas refuses).
    pub fn stroke_accepted(&mut self, ok: bool) {
        if let Some(s) = self.stroke.as_mut() {
            s.ok &= ok;
        }
    }

    pub fn moved(&mut self, t: &Tools, x: f64, y: f64) -> Action {
        if let Some(s) = self.stroke.as_mut() {
            if !s.ok {
                return Action::None;
            }
            let follow = SMOOTHING_FOLLOW.get(t.smoothing).copied().unwrap_or(1.0);
            s.smooth_x += (x - s.smooth_x) * follow;
            s.smooth_y += (y - s.smooth_y) * follow;
            let (sx, sy) = clamp_point(s.smooth_x, s.smooth_y);
            let dx = sx - f64::from(s.last[0]) / SUB;
            let dy = sy - f64::from(s.last[1]) / SUB;
            if dx * dx + dy * dy < MIN_POINT_SPACING * MIN_POINT_SPACING {
                return Action::None;
            }
            let point = [q(sx), q(sy), q(t.size)];
            s.last = point;
            return Action::Emit(DrawOp::Extend {
                points: point.to_vec(),
            });
        }
        if let Some(d) = self.shape.as_mut() {
            let (x1, y1) = clamp_point(x, y);
            d.x1 = x1;
            d.y1 = y1;
            return Action::Preview;
        }
        Action::None
    }

    pub fn up(&mut self, t: &Tools, shift: bool) -> Action {
        if let Some(s) = self.stroke.take() {
            // Repeat the last point so the smoothed curve reaches the stroke's end.
            return if s.ok {
                Action::Emit(DrawOp::Extend {
                    points: s.last.to_vec(),
                })
            } else {
                Action::None
            };
        }
        if let Some(d) = self.shape.take() {
            let c = constrain(d, shift);
            return Action::Emit(DrawOp::Stroke {
                color: t.color,
                points: shape_points(&c, t.size),
            });
        }
        Action::None
    }
}

/// Shift constraints: 45-degree lines, squares and circles.
pub fn constrain(d: ShapeDrag, shift: bool) -> ShapeDrag {
    if !shift {
        return d;
    }
    let dx = d.x1 - d.x0;
    let dy = d.y1 - d.y0;
    if d.tool == Tool::Line {
        let step = std::f64::consts::FRAC_PI_4;
        let angle = (dy.atan2(dx) / step).round() * step;
        let len = (dx * dx + dy * dy).sqrt();
        return ShapeDrag {
            x1: d.x0 + angle.cos() * len,
            y1: d.y0 + angle.sin() * len,
            ..d
        };
    }
    let side = dx.abs().max(dy.abs());
    let sx = if dx == 0.0 { 1.0 } else { dx.signum() };
    let sy = if dy == 0.0 { 1.0 } else { dy.signum() };
    ShapeDrag {
        x1: d.x0 + sx * side,
        y1: d.y0 + sy * side,
        ..d
    }
}

/// Stroke points (flat triples) for a shape; corners are doubled to stay sharp.
pub fn shape_points(d: &ShapeDrag, diameter: f64) -> Vec<u16> {
    let dq = q(diameter);
    let mut pts = Vec::new();
    let mut add = |x: f64, y: f64, twice: bool| {
        let (cx, cy) = clamp_point(x, y);
        let (px, py) = (q(cx), q(cy));
        pts.extend_from_slice(&[px, py, dq]);
        if twice {
            pts.extend_from_slice(&[px, py, dq]);
        }
    };
    match d.tool {
        Tool::Line => {
            add(d.x0, d.y0, true);
            add(d.x1, d.y1, true);
        }
        Tool::Rect => {
            add(d.x0, d.y0, true);
            add(d.x1, d.y0, true);
            add(d.x1, d.y1, true);
            add(d.x0, d.y1, true);
            add(d.x0, d.y0, true);
        }
        _ => {
            let cx = (d.x0 + d.x1) / 2.0;
            let cy = (d.y0 + d.y1) / 2.0;
            let rx = (d.x1 - d.x0).abs() / 2.0;
            let ry = (d.y1 - d.y0).abs() / 2.0;
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)] // Clamped.
            let n = (std::f64::consts::PI * (rx + ry) / 5.0)
                .round()
                .clamp(24.0, 240.0) as u32;
            for k in 0..=n {
                let a = f64::from(k) / f64::from(n) * std::f64::consts::TAU;
                add(cx + a.cos() * rx, cy + a.sin() * ry, false);
            }
            add(cx + rx, cy, false);
            add(cx + rx, cy, false);
        }
    }
    pts.truncate(MAX_OP_POINTS * 3);
    pts
}

/// SVG path commands (canvas pixel units) previewing a shape.
pub fn preview_path(d: &ShapeDrag, size: f64) -> String {
    let pts = shape_points(d, size);
    let mut out = String::new();
    for (i, p) in pts.as_chunks::<3>().0.iter().enumerate() {
        let x = f64::from(p[0]) / SUB;
        let y = f64::from(p[1]) / SUB;
        out.push_str(if i == 0 { "M " } else { " L " });
        out.push_str(&format!("{x:.2} {y:.2}"));
    }
    out
}

/// Outgoing op queue: consecutive stroke points are merged into one op while that keeps the
/// canvas result identical (Stroke+Extend == Stroke with the points appended).
#[derive(Default)]
pub struct OpQueue {
    ops: Vec<DrawOp>,
}

impl OpQueue {
    pub fn push(&mut self, op: DrawOp) {
        if let DrawOp::Extend { points } = &op
            && let Some(DrawOp::Stroke { points: last, .. } | DrawOp::Extend { points: last }) =
                self.ops.last_mut()
            && (last.len() + points.len()) / 3 <= MAX_OP_POINTS
        {
            last.extend_from_slice(points);
            return;
        }
        self.ops.push(op);
    }

    pub fn is_empty(&self) -> bool {
        self.ops.is_empty()
    }

    /// The next batch to send.
    pub fn take_batch(&mut self) -> Vec<DrawOp> {
        let n = self.ops.len().min(MAX_DRAW_OPS_PER_BATCH);
        self.ops.drain(..n).collect()
    }

    pub fn clear(&mut self) {
        self.ops.clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(tool: Tool) -> Tools {
        Tools {
            tool,
            color: 0x00ff_0000,
            size: 6.0,
            smoothing: 0,
        }
    }

    #[test]
    fn stroke_gesture_emits_stroke_extends_and_final_repeat() {
        let t = tools(Tool::Brush);
        let mut input = Input::default();
        let Action::Emit(DrawOp::Stroke { color, points }) =
            input.down(&t, 10.0, 10.0, false, false)
        else {
            panic!("expected a stroke");
        };
        assert_eq!(color, 0x00ff_0000);
        assert_eq!(points, vec![40, 40, 24]);
        assert_eq!(input.moved(&t, 10.5, 10.0), Action::None, "below spacing");
        let Action::Emit(DrawOp::Extend { points }) = input.moved(&t, 20.0, 10.0) else {
            panic!("expected an extend");
        };
        assert_eq!(points, vec![80, 40, 24]);
        assert_eq!(
            input.up(&t, false),
            Action::Emit(DrawOp::Extend {
                points: vec![80, 40, 24]
            })
        );
    }

    #[test]
    fn eraser_fill_and_picker() {
        let mut input = Input::default();
        let Action::Emit(DrawOp::Stroke { color, .. }) =
            input.down(&tools(Tool::Eraser), 1.0, 1.0, false, false)
        else {
            panic!("expected a stroke");
        };
        assert_eq!(color, WHITE);
        input.reset();
        assert_eq!(
            input.down(&tools(Tool::Fill), 3.7, 9.2, false, false),
            Action::Emit(DrawOp::Fill {
                x: 3,
                y: 9,
                color: 0x00ff_0000
            })
        );
        assert_eq!(
            input.down(&tools(Tool::Brush), 3.0, 4.0, false, true),
            Action::Pick(3.0, 4.0)
        );
    }

    #[test]
    fn shapes_constrain_and_double_corners() {
        let d = ShapeDrag {
            tool: Tool::Rect,
            x0: 10.0,
            y0: 10.0,
            x1: 30.0,
            y1: 50.0,
        };
        let sq = constrain(d, true);
        assert!((sq.x1 - 50.0).abs() < 1e-9 && (sq.y1 - 50.0).abs() < 1e-9);
        assert_eq!(shape_points(&d, 4.0).len(), 10 * 3);
        let line = constrain(
            ShapeDrag {
                tool: Tool::Line,
                x0: 0.0,
                y0: 0.0,
                x1: 10.0,
                y1: 1.0,
            },
            true,
        );
        assert!(line.y1.abs() < 1e-9);
        let e = ShapeDrag {
            tool: Tool::Ellipse,
            ..d
        };
        assert!(shape_points(&e, 4.0).len() >= 24 * 3);
        assert!(preview_path(&e, 4.0).starts_with("M "));
    }

    #[test]
    fn polygon_is_one_closed_action() {
        let mut i = Input::default();
        let t = tools(Tool::Polygon);
        for (x, y) in [(0., 0.), (50., 0.), (30., 50.)] {
            assert_eq!(i.down(&t, x, y, false, false), Action::Preview);
        }
        let Action::Emit(DrawOp::Stroke { points, .. }) = i.finish_polygon(&t) else {
            panic!("stroke")
        };
        assert_eq!(points.len(), 24);
        assert_eq!(points[..6], points[18..]);
        assert!(i.polygon_path().is_empty());
    }
    #[test]
    fn queue_merges_extends() {
        let mut queue = OpQueue::default();
        queue.push(DrawOp::Stroke {
            color: 0,
            points: vec![1, 1, 4],
        });
        queue.push(DrawOp::Extend {
            points: vec![2, 2, 4],
        });
        queue.push(DrawOp::Clear);
        queue.push(DrawOp::Extend {
            points: vec![3, 3, 4],
        });
        let batch = queue.take_batch();
        assert_eq!(batch.len(), 3);
        assert_eq!(
            batch[0],
            DrawOp::Stroke {
                color: 0,
                points: vec![1, 1, 4, 2, 2, 4]
            }
        );
        assert!(queue.is_empty());
    }
}
