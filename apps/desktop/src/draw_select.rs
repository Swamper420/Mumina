//! Draw & Guess select tools: drag out a rectangle (Select) or loop a magic lasso around part of
//! the drawing (Lasso: the selection snaps to what is drawn inside the loop, without the white
//! background). Ctrl+C copies the selection, Ctrl+V floats a copy that is dragged into place
//! and dropped (click outside it or Enter) as one `DrawOp::Paste`, without its white background
//! when every player supports paste masks. Pure logic in canvas pixels (no UI, no I/O).

use mumina_protocol::{DrawOp, MAX_LASSO_POINTS};

use crate::draw_mask::PasteMask;
use crate::draw_surface::{H, W};

/// How far a fresh paste lands from its source (so it is visibly a copy).
const PASTE_OFFSET: f64 = 16.0;
/// Smaller drags are a click that clears the selection.
const MIN_SELECTION: f64 = 2.0;
/// Lasso samples closer than this to the previous one (canvas pixels) are skipped.
const LASSO_SPACING: f64 = 1.5;
/// How far the simplified lasso polygon may stray from the drawn loop (canvas pixels).
const LASSO_TOLERANCE: f64 = 0.75;

#[allow(clippy::cast_precision_loss)] // Canvas size is tiny.
const CANVAS: (f64, f64) = (W as f64, H as f64);

/// A whole-pixel rectangle inside the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PixelRect {
    pub x: u16,
    pub y: u16,
    pub w: u16,
    pub h: u16,
}

impl PixelRect {
    /// The rectangle spanned by two canvas points, clamped to the canvas (`None` if tiny).
    fn spanning(x0: f64, y0: f64, x1: f64, y1: f64) -> Option<Self> {
        let (cw, ch) = CANVAS;
        let left = x0.min(x1).clamp(0.0, cw).floor();
        let top = y0.min(y1).clamp(0.0, ch).floor();
        let right = x0.max(x1).clamp(0.0, cw).ceil();
        let bottom = y0.max(y1).clamp(0.0, ch).ceil();
        if right - left < MIN_SELECTION || bottom - top < MIN_SELECTION {
            return None;
        }
        // Clamped to the 1200x900 canvas above.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        Some(Self {
            x: left as u16,
            y: top as u16,
            w: (right - left) as u16,
            h: (bottom - top) as u16,
        })
    }

    /// A rectangle in canvas pixels, as `DrawingSurface::lasso_bounds` gives it.
    fn from_bounds((x, y, w, h): (usize, usize, usize, usize)) -> Option<Self> {
        Some(Self {
            x: u16::try_from(x).ok()?,
            y: u16::try_from(y).ok()?,
            w: u16::try_from(w).ok()?,
            h: u16::try_from(h).ok()?,
        })
    }
}

/// A selected area: a rectangle, narrowed by a lasso for magic lasso selections.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Selection {
    pub rect: PixelRect,
    pub mask: PasteMask,
}

impl Selection {
    pub fn is_lasso(&self) -> bool {
        !self.mask.lasso.is_empty()
    }
}

/// A pasted copy waiting to be dropped.
#[derive(Debug, Clone, PartialEq)]
pub struct Floating {
    pub transform: mumina_protocol::PasteTransform,
    /// The copied area and how it pastes.
    pub src: Selection,
    /// Top-left of the copy, in canvas pixels.
    pub x: f64,
    pub y: f64,
    /// Pointer offset inside the copy while it is dragged.
    grab: Option<(f64, f64)>,
}

impl Floating {
    fn contains(&self, x: f64, y: f64) -> bool {
        let (w, h) = self.transform.size(self.src.rect.w, self.src.rect.h);
        let (w, h) = (f64::from(w), f64::from(h));
        (self.x..self.x + w).contains(&x) && (self.y..self.y + h).contains(&y)
    }

    /// Keep at least a corner of the copy on the canvas.
    fn clamp(&mut self) {
        let (cw, ch) = CANVAS;
        self.x = self.x.clamp(0.0, cw - 1.0).round();
        self.y = self.y.clamp(0.0, ch - 1.0).round();
    }

    /// The op dropping this copy (`None` when it sits on its source).
    fn op(&self) -> Option<DrawOp> {
        let r = self.src.rect;
        // Clamped to the canvas in `clamp`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        DrawOp::Paste {
            transform: self.transform,
            x: r.x,
            y: r.y,
            width: r.w,
            height: r.h,
            to_x: self.x as u16,
            to_y: self.y as u16,
            transparent: self.src.mask.transparent,
            lasso: self.src.mask.lasso.clone(),
        }
        .sanitized()
    }
}

#[derive(Debug, Default)]
pub struct SelectTool {
    /// Start of the rectangle drag in progress.
    drag: Option<(f64, f64)>,
    /// The lasso loop being drawn (empty when none).
    lasso: Vec<(f64, f64)>,
    pub selection: Option<Selection>,
    pub clipboard: Option<Selection>,
    pub floating: Option<Floating>,
}

impl SelectTool {
    /// Forget everything (the turn changed).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// The lasso loop being drawn, in canvas pixels.
    pub fn lasso_path(&self) -> &[(f64, f64)] {
        &self.lasso
    }

    /// Pointer down with the Select (`lasso == false`) or Lasso tool. Pressing outside a
    /// floating copy drops it (returned op) first.
    pub fn down(&mut self, x: f64, y: f64, lasso: bool) -> Option<DrawOp> {
        if let Some(f) = self.floating.as_mut()
            && f.contains(x, y)
        {
            f.grab = Some((x - f.x, y - f.y));
            return None;
        }
        let dropped = self.commit();
        self.selection = None;
        if lasso {
            self.lasso = vec![clamp_point(x, y)];
        } else {
            self.drag = Some((x, y));
        }
        dropped
    }

    pub fn moved(&mut self, x: f64, y: f64) {
        if let Some(f) = self.floating.as_mut()
            && let Some((gx, gy)) = f.grab
        {
            f.x = x - gx;
            f.y = y - gy;
            f.clamp();
            return;
        }
        if let Some((x0, y0)) = self.drag {
            self.selection = PixelRect::spanning(x0, y0, x, y).map(|rect| Selection {
                rect,
                mask: PasteMask::default(),
            });
        }
        if let Some(&(lx, ly)) = self.lasso.last() {
            let p = clamp_point(x, y);
            if (p.0 - lx).abs().max((p.1 - ly).abs()) >= LASSO_SPACING {
                self.lasso.push(p);
            }
        }
    }

    /// Pointer up. A finished lasso loop asks `magic` (`DrawingSurface::lasso_bounds`) for the
    /// rectangle of what is drawn inside it; nothing drawn there selects nothing.
    pub fn up(
        &mut self,
        x: f64,
        y: f64,
        magic: impl FnOnce(&[u16]) -> Option<(usize, usize, usize, usize)>,
    ) {
        if let Some(f) = self.floating.as_mut() {
            f.grab = None;
        }
        if let Some((x0, y0)) = self.drag.take() {
            self.selection = PixelRect::spanning(x0, y0, x, y).map(|rect| Selection {
                rect,
                mask: PasteMask::default(),
            });
        }
        if !self.lasso.is_empty() {
            self.lasso.push(clamp_point(x, y));
            let polygon = lasso_polygon(&std::mem::take(&mut self.lasso));
            if doubled_area(&polygon) >= 2.0 * MIN_SELECTION * MIN_SELECTION {
                self.selection = magic(&polygon)
                    .and_then(PixelRect::from_bounds)
                    .map(|rect| Selection {
                        rect,
                        mask: PasteMask {
                            transparent: true,
                            lasso: polygon,
                        },
                    });
            }
        }
    }

    /// Copy the selection. Returns whether there was one.
    pub fn copy(&mut self) -> bool {
        if self.selection.is_some() {
            self.clipboard.clone_from(&self.selection);
        }
        self.selection.is_some()
    }

    /// Float a copy of the clipboard next to its source; drops an earlier copy first. The copy
    /// leaves out its white background.
    pub fn paste(&mut self) -> Option<DrawOp> {
        let mut src = self.clipboard.clone()?;
        src.mask.transparent = true;
        let dropped = self.commit();
        let mut f = Floating {
            transform: Default::default(),
            x: f64::from(src.rect.x) + PASTE_OFFSET,
            y: f64::from(src.rect.y) + PASTE_OFFSET,
            src,
            grab: None,
        };
        f.clamp();
        self.floating = Some(f);
        self.selection = None;
        dropped
    }

    /// Lift a selection without changing the shared canvas until commit.
    pub fn transform(&mut self, action: i32) {
        if self.floating.is_none()
            && let Some(src) = self.selection.take()
        {
            self.floating = Some(Floating {
                x: f64::from(src.rect.x),
                y: f64::from(src.rect.y),
                src,
                grab: None,
                transform: mumina_protocol::PasteTransform {
                    cut: true,
                    ..Default::default()
                },
            });
        }
        let Some(f) = &mut self.floating else { return };
        let t = &mut f.transform;
        match action {
            0 => t.cut = true,
            1 => {
                t.quarter_turns = (t.quarter_turns + 1) % 4;
                std::mem::swap(&mut t.width, &mut t.height);
            }
            2 => t.flip = !t.flip,
            3 | 4 => {
                let (w, h) = t.size(f.src.rect.w, f.src.rect.h);
                let resize = |n: u16| {
                    if action == 3 {
                        n.saturating_sub(n.div_ceil(5)).max(1)
                    } else {
                        n + n.div_ceil(4)
                    }
                };
                t.width = resize(w).min(mumina_protocol::DRAW_CANVAS_WIDTH);
                t.height = resize(h).min(mumina_protocol::DRAW_CANVAS_HEIGHT);
            }
            _ => {}
        }
    }
    /// Drop the floating copy where it is.
    pub fn commit(&mut self) -> Option<DrawOp> {
        self.floating.take().and_then(|f| f.op())
    }

    /// Discard the loop being drawn, else the floating copy, else the selection. Returns
    /// whether anything went away.
    pub fn cancel(&mut self) -> bool {
        self.drag = None;
        !std::mem::take(&mut self.lasso).is_empty()
            || self.floating.take().is_some()
            || self.selection.take().is_some()
    }
}

fn clamp_point(x: f64, y: f64) -> (f64, f64) {
    let (cw, ch) = CANVAS;
    (x.clamp(0.0, cw), y.clamp(0.0, ch))
}

/// The drawn loop as a closed polygon of whole canvas pixels (flat `[x, y, ...]`), simplified
/// to at most [`MAX_LASSO_POINTS`] vertices.
fn lasso_polygon(path: &[(f64, f64)]) -> Vec<u16> {
    let mut points: Vec<(f64, f64)> = path.iter().map(|&(x, y)| (x.round(), y.round())).collect();
    points.dedup();
    let mut tolerance = LASSO_TOLERANCE;
    let kept = loop {
        let kept = simplify(&points, tolerance);
        if kept.len() <= MAX_LASSO_POINTS {
            break kept;
        }
        tolerance *= 2.0;
    };
    // Rounded and clamped to the 1200x900 canvas.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    kept.into_iter()
        .flat_map(|(x, y)| [x as u16, y as u16])
        .collect()
}

/// Twice the area enclosed by a flat `[x, y, ...]` polygon (shoelace), so a scribble back and
/// forth along a line encloses nothing.
fn doubled_area(polygon: &[u16]) -> f64 {
    let v = polygon.as_chunks::<2>().0;
    let sum: i64 = (0..v.len())
        .map(|i| {
            let (a, b) = (v[i], v[(i + 1) % v.len()]);
            i64::from(a[0]) * i64::from(b[1]) - i64::from(b[0]) * i64::from(a[1])
        })
        .sum();
    #[allow(clippy::cast_precision_loss)] // At most 2 * 1200 * 900.
    let area = sum.abs() as f64;
    area
}

/// Ramer-Douglas-Peucker: the points of `points` needed to stay within `tolerance` of it.
fn simplify(points: &[(f64, f64)], tolerance: f64) -> Vec<(f64, f64)> {
    if points.len() < 3 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut spans = vec![(0, points.len() - 1)];
    while let Some((a, b)) = spans.pop() {
        let ((ax, ay), (bx, by)) = (points[a], points[b]);
        let (dx, dy) = (bx - ax, by - ay);
        let len = (dx * dx + dy * dy).sqrt();
        let distance = |(px, py): (f64, f64)| {
            if len == 0.0 {
                ((px - ax) * (px - ax) + (py - ay) * (py - ay)).sqrt()
            } else {
                ((px - ax) * dy - (py - ay) * dx).abs() / len
            }
        };
        let far = (a + 1..b)
            .map(|i| (i, distance(points[i])))
            .max_by(|l, r| l.1.total_cmp(&r.1));
        if let Some((i, d)) = far
            && d > tolerance
        {
            keep[i] = true;
            spans.push((a, i));
            spans.push((i, b));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(&p, k)| k.then_some(p))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn no_magic(_: &[u16]) -> Option<(usize, usize, usize, usize)> {
        None
    }

    #[test]
    fn drag_selects_copy_paste_move_and_drop() {
        let mut t = SelectTool::default();
        assert_eq!(t.down(30.4, 40.6, false), None);
        t.moved(10.0, 10.0);
        t.up(80.2, 20.0, no_magic);
        let rect = PixelRect {
            x: 30,
            y: 20,
            w: 51,
            h: 21,
        };
        assert_eq!(t.selection.as_ref().map(|s| s.rect), Some(rect));
        assert!(t.copy());
        assert_eq!(t.paste(), None);
        let f = t.floating.clone().expect("floating copy");
        assert_eq!((f.x, f.y), (46.0, 36.0));
        // Drag the copy by its middle.
        assert_eq!(t.down(50.0, 40.0, false), None);
        t.moved(510.0, 300.0);
        t.up(510.0, 300.0, no_magic);
        // Clicking outside drops it as one paste op and starts a new selection.
        assert_eq!(
            t.down(5.0, 5.0, false),
            Some(DrawOp::Paste {
                transform: Default::default(),
                x: 30,
                y: 20,
                width: 51,
                height: 21,
                to_x: 506,
                to_y: 296,
                transparent: true,
                lasso: Vec::new(),
            })
        );
        assert!(t.floating.is_none());
        assert!(t.clipboard.is_some(), "the clipboard can be pasted again");
    }

    #[test]
    fn tiny_drags_clear_and_copies_stay_on_canvas() {
        let mut t = SelectTool::default();
        t.down(5.0, 5.0, false);
        t.up(6.0, 6.0, no_magic);
        assert_eq!(t.selection, None);
        assert!(!t.copy());
        assert_eq!(t.paste(), None, "nothing copied yet");

        t.down(1_150.0, 880.0, false);
        t.up(1_200.0, 900.0, no_magic);
        assert!(t.copy());
        t.paste();
        let f = t.floating.clone().expect("floating");
        assert!(f.src.mask.transparent);
        assert_eq!((f.x, f.y), (1_166.0, 896.0));
        t.down(1_170.0, 897.0, false);
        t.moved(5_000.0, 5_000.0);
        let f = t.floating.clone().expect("floating");
        assert_eq!((f.x, f.y), (1_199.0, 899.0));
        assert!(t.cancel());
        assert_eq!(t.commit(), None);
    }

    #[test]
    fn lasso_loops_snap_to_the_drawing_and_paste_with_their_polygon() {
        let mut t = SelectTool::default();
        assert_eq!(t.down(10.0, 10.0, true), None);
        // A square loop with many samples along each side.
        for i in 1..=40 {
            t.moved(10.0 + f64::from(i) * 2.0, 10.0);
        }
        for i in 1..=40 {
            t.moved(90.0, 10.0 + f64::from(i) * 2.0);
        }
        for i in 1..=40 {
            t.moved(90.0 - f64::from(i) * 2.0, 90.0);
        }
        assert!(t.lasso_path().len() > 100, "the loop is shown while drawn");
        let mut asked = Vec::new();
        t.up(10.4, 11.0, |polygon| {
            asked = polygon.to_vec();
            Some((30, 40, 20, 10))
        });
        assert!(t.lasso_path().is_empty());
        assert_eq!(asked, vec![10, 10, 90, 10, 90, 90, 10, 90, 10, 11]);
        let sel = t.selection.clone().expect("magic selection");
        assert!(sel.is_lasso());
        assert_eq!(
            sel.rect,
            PixelRect {
                x: 30,
                y: 40,
                w: 20,
                h: 10
            }
        );
        assert!(t.copy());
        t.paste();
        assert_eq!(
            t.commit(),
            Some(DrawOp::Paste {
                transform: Default::default(),
                x: 30,
                y: 40,
                width: 20,
                height: 10,
                to_x: 46,
                to_y: 56,
                transparent: true,
                lasso: asked.clone(),
            })
        );

        // A loop around nothing drawn selects nothing; so does a scribble.
        t.cancel();
        t.down(300.0, 300.0, true);
        t.moved(340.0, 300.0);
        t.moved(320.0, 340.0);
        t.up(300.0, 300.0, |_| None);
        assert_eq!(t.selection, None);
        t.down(300.0, 300.0, true);
        t.moved(340.0, 300.0);
        t.up(300.0, 300.0, |_| panic!("a line is no loop"));
        assert_eq!(t.selection, None);
    }

    #[test]
    fn long_loops_are_simplified_to_the_vertex_cap() {
        // A jagged loop with far more corners than the cap.
        let path: Vec<(f64, f64)> = (0..4_000)
            .map(|i| {
                let x = f64::from(i % 1_000) + 100.0;
                let y = if i % 2 == 0 { 100.0 } else { 140.0 } + f64::from(i / 1_000) * 100.0;
                (x, y)
            })
            .collect();
        let polygon = lasso_polygon(&path);
        assert!(polygon.len() / 2 <= MAX_LASSO_POINTS);
        assert!(polygon.len() / 2 >= 3);
    }
}
