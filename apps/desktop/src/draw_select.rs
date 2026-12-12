//! Draw & Guess select tool: drag out a rectangle, copy it (Ctrl+C), paste a floating copy
//! (Ctrl+V), drag the copy into place and drop it (click outside it or Enter) as one
//! `DrawOp::Paste`. Pure logic in canvas pixels (no UI, no I/O).

use mumina_protocol::DrawOp;

use crate::draw_surface::{H, W};

/// How far a fresh paste lands from its source (so it is visibly a copy).
const PASTE_OFFSET: f64 = 16.0;
/// Smaller drags are a click that clears the selection.
const MIN_SELECTION: f64 = 2.0;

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
        #[allow(clippy::cast_precision_loss)] // Canvas size is tiny.
        let (cw, ch) = (W as f64, H as f64);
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
}

/// A pasted copy waiting to be dropped.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Floating {
    /// The copied source rectangle.
    pub src: PixelRect,
    /// Top-left of the copy, in canvas pixels.
    pub x: f64,
    pub y: f64,
    /// Pointer offset inside the copy while it is dragged.
    grab: Option<(f64, f64)>,
}

impl Floating {
    fn contains(&self, x: f64, y: f64) -> bool {
        let (w, h) = (f64::from(self.src.w), f64::from(self.src.h));
        (self.x..self.x + w).contains(&x) && (self.y..self.y + h).contains(&y)
    }

    /// Keep at least a corner of the copy on the canvas.
    fn clamp(&mut self) {
        #[allow(clippy::cast_precision_loss)] // Canvas size is tiny.
        let (cw, ch) = (W as f64, H as f64);
        self.x = self.x.clamp(0.0, cw - 1.0).round();
        self.y = self.y.clamp(0.0, ch - 1.0).round();
    }

    /// The op dropping this copy (`None` when it sits on its source).
    fn op(&self) -> Option<DrawOp> {
        // Clamped to the canvas in `clamp`.
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        DrawOp::Paste {
            x: self.src.x,
            y: self.src.y,
            width: self.src.w,
            height: self.src.h,
            to_x: self.x as u16,
            to_y: self.y as u16,
        }
        .sanitized()
    }
}

#[derive(Debug, Default)]
pub struct SelectTool {
    /// Start of the selection drag in progress.
    drag: Option<(f64, f64)>,
    pub selection: Option<PixelRect>,
    pub clipboard: Option<PixelRect>,
    pub floating: Option<Floating>,
}

impl SelectTool {
    /// Forget everything (the turn changed).
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Pointer down. Pressing outside a floating copy drops it (returned op) first.
    pub fn down(&mut self, x: f64, y: f64) -> Option<DrawOp> {
        if let Some(f) = self.floating.as_mut()
            && f.contains(x, y)
        {
            f.grab = Some((x - f.x, y - f.y));
            return None;
        }
        let dropped = self.commit();
        self.drag = Some((x, y));
        self.selection = None;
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
            self.selection = PixelRect::spanning(x0, y0, x, y);
        }
    }

    pub fn up(&mut self, x: f64, y: f64) {
        if let Some(f) = self.floating.as_mut() {
            f.grab = None;
        }
        if let Some((x0, y0)) = self.drag.take() {
            self.selection = PixelRect::spanning(x0, y0, x, y);
        }
    }

    /// Copy the selection. Returns whether there was one.
    pub fn copy(&mut self) -> bool {
        if self.selection.is_some() {
            self.clipboard = self.selection;
        }
        self.selection.is_some()
    }

    /// Float a copy of the clipboard next to its source; drops an earlier copy first.
    pub fn paste(&mut self) -> Option<DrawOp> {
        let src = self.clipboard?;
        let dropped = self.commit();
        let mut f = Floating {
            src,
            x: f64::from(src.x) + PASTE_OFFSET,
            y: f64::from(src.y) + PASTE_OFFSET,
            grab: None,
        };
        f.clamp();
        self.floating = Some(f);
        self.selection = None;
        dropped
    }

    /// Drop the floating copy where it is.
    pub fn commit(&mut self) -> Option<DrawOp> {
        self.floating.take().and_then(|f| f.op())
    }

    /// Discard the floating copy (or else the selection). Returns whether anything went away.
    pub fn cancel(&mut self) -> bool {
        self.drag = None;
        self.floating.take().is_some() || self.selection.take().is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_selects_copy_paste_move_and_drop() {
        let mut t = SelectTool::default();
        assert_eq!(t.down(30.4, 40.6), None);
        t.moved(10.0, 10.0);
        t.up(80.2, 20.0);
        assert_eq!(
            t.selection,
            Some(PixelRect {
                x: 30,
                y: 20,
                w: 51,
                h: 21
            })
        );
        assert!(t.copy());
        assert_eq!(t.paste(), None);
        let f = t.floating.expect("floating copy");
        assert_eq!((f.x, f.y), (46.0, 36.0));
        // Drag the copy by its middle.
        assert_eq!(t.down(50.0, 40.0), None);
        t.moved(510.0, 300.0);
        t.up(510.0, 300.0);
        // Clicking outside drops it as one paste op and starts a new selection.
        assert_eq!(
            t.down(5.0, 5.0),
            Some(DrawOp::Paste {
                x: 30,
                y: 20,
                width: 51,
                height: 21,
                to_x: 506,
                to_y: 296,
            })
        );
        assert!(t.floating.is_none());
        assert!(t.clipboard.is_some(), "the clipboard can be pasted again");
    }

    #[test]
    fn tiny_drags_clear_and_copies_stay_on_canvas() {
        let mut t = SelectTool::default();
        t.down(5.0, 5.0);
        t.up(6.0, 6.0);
        assert_eq!(t.selection, None);
        assert!(!t.copy());
        assert_eq!(t.paste(), None, "nothing copied yet");

        t.down(1_150.0, 880.0);
        t.up(1_200.0, 900.0);
        assert!(t.copy());
        t.paste();
        let f = t.floating.expect("floating");
        assert_eq!((f.x, f.y), (1_166.0, 896.0));
        t.down(1_170.0, 897.0);
        t.moved(5_000.0, 5_000.0);
        let f = t.floating.expect("floating");
        assert_eq!((f.x, f.y), (1_199.0, 899.0));
        assert!(t.cancel());
        assert_eq!(t.commit(), None);
    }
}
