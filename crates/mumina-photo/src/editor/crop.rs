//! The crop frame: which part of it is held, and shapes it can be locked to.

use super::{Editor, Gesture, MIN_CROP, Tool};
use crate::document::{Frame, Point, Rect};

/// The shape a crop is locked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Ratio {
    #[default]
    Free,
    /// Like the whole picture.
    Original,
    /// Width to height, as seen.
    Of(u8, u8),
}

/// Which sides of the crop frame are held. All of them: the frame moves.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Grip {
    left: bool,
    top: bool,
    right: bool,
    bottom: bool,
}

impl Editor {
    #[must_use]
    pub fn ratio(&self) -> Ratio {
        self.ratio
    }

    /// Lock the crop to a shape, as large as fits around the middle of what is kept now.
    pub fn set_ratio(&mut self, ratio: Ratio) {
        self.ratio = ratio;
        let Some(shape) = self.shape() else { return };
        let frame = self.whole();
        let middle = frame.map(self.doc.crop().center());
        let (w, h) = frame.size();
        let (w, h) = (w as f32, h as f32);
        let (cw, ch) = if w / h > shape {
            (h * shape, h)
        } else {
            (w, w / shape)
        };
        let r = Rect {
            x: (middle.x - cw / 2.0).clamp(0.0, (w - cw).max(0.0)),
            y: (middle.y - ch / 2.0).clamp(0.0, (h - ch).max(0.0)),
            w: cw,
            h: ch,
        };
        let crop = Frame::new(frame.unmap_rect(r), 0, 1.0).area;
        if crop != self.doc.crop() {
            self.doc.set_crop(crop, true);
        }
    }

    /// Keep all of it again.
    pub fn reset_crop(&mut self) {
        self.ratio = Ratio::Free;
        if self.doc.crop() != self.doc.bounds() {
            self.doc.set_crop(self.doc.bounds(), true);
        }
    }

    /// Width divided by height, as seen.
    fn shape(&self) -> Option<f32> {
        match self.ratio {
            Ratio::Free => None,
            Ratio::Original => {
                let (w, h) = self.whole().size();
                Some(w as f32 / h as f32)
            }
            Ratio::Of(w, h) => Some(f32::from(w.max(1)) / f32::from(h.max(1))),
        }
    }

    fn whole(&self) -> Frame {
        Frame::new(self.doc.bounds(), self.doc.turns(), 1.0).mirrored(self.doc.flip())
    }

    /// The crop frame while cropping, in fractions of what is seen.
    #[must_use]
    pub fn crop_frame(&self) -> Option<Rect> {
        (self.tool == Tool::Crop).then(|| self.fraction_rect(self.doc.crop()))
    }

    pub(super) fn drag_crop(&mut self, grip: Grip, from: Point, start: Rect, at: Point, new: bool) {
        let frame = self.frame();
        let (w, h) = frame.size();
        let (w, h) = (w as f32, h as f32);
        let least = MIN_CROP * w.max(h);
        let least = Point::new(least / w, least / h);
        let by = Point::new(at.x - from.x, at.y - from.y);
        let r = match self.shape() {
            // In fractions, a square is only square if the picture is.
            Some(shape) if !grip.moves() => grip.dragged_locked(start, by, least, shape * h / w),
            _ => grip.dragged(start, by, least),
        };
        let crop = frame.unmap_rect(Rect {
            x: r.x * w,
            y: r.y * h,
            w: r.w * w,
            h: r.h * h,
        });
        self.doc.set_crop(Frame::new(crop, 0, 1.0).area, new);
        self.gesture = Some(Gesture::Crop {
            grip,
            from,
            start,
            moved: true,
        });
    }
}

pub(super) fn grip(frame: Rect, at: Point, slack: Point) -> Option<Grip> {
    let (right, bottom) = (frame.x + frame.w, frame.y + frame.h);
    let outside = at.x < frame.x - slack.x
        || at.x > right + slack.x
        || at.y < frame.y - slack.y
        || at.y > bottom + slack.y;
    if outside {
        return None;
    }
    // In a small frame the nearer side wins.
    let near = |low: f32, high: f32, v: f32, slack: f32| {
        let (to_low, to_high) = ((v - low).abs(), (v - high).abs());
        (
            to_low <= slack && to_low <= to_high,
            to_high <= slack && to_high < to_low,
        )
    };
    let (left, right) = near(frame.x, right, at.x, slack.x);
    let (top, bottom) = near(frame.y, bottom, at.y, slack.y);
    let none = !(left || right || top || bottom);
    Some(Grip {
        left: left || none,
        top: top || none,
        right: right || none,
        bottom: bottom || none,
    })
}

impl Grip {
    fn dragged(self, r: Rect, by: Point, least: Point) -> Rect {
        let axis = |low: bool, high: bool, at: f32, len: f32, by: f32, least: f32| {
            let least = least.min(1.0);
            match (low, high) {
                (true, true) => ((at + by).clamp(0.0, (1.0 - len).max(0.0)), len),
                (true, false) => {
                    let end = at + len;
                    let at = (at + by).clamp(0.0, (end - least).max(0.0));
                    (at, end - at)
                }
                (false, true) => {
                    let end = (at + len + by).clamp((at + least).min(1.0), 1.0);
                    (at, end - at)
                }
                (false, false) => (at, len),
            }
        };
        let (x, w) = axis(self.left, self.right, r.x, r.w, by.x, least.x);
        let (y, h) = axis(self.top, self.bottom, r.y, r.h, by.y, least.y);
        Rect { x, y, w, h }
    }
    fn moves(self) -> bool {
        self.left && self.right
    }

    /// Like `dragged`, keeping `shape` (width to height, both in fractions). The corner or side
    /// across from the held one stays.
    fn dragged_locked(self, r: Rect, by: Point, least: Point, shape: f32) -> Rect {
        let grow = |low: bool, high: bool, len: f32, by: f32| {
            if low {
                len - by
            } else if high {
                len + by
            } else {
                0.0
            }
        };
        let wanted = grow(self.left, self.right, r.w, by.x)
            .max(grow(self.top, self.bottom, r.h, by.y) * shape);
        let middle = r.center();
        let room = |low: bool, high: bool, at: f32, len: f32, middle: f32| {
            if low {
                at + len
            } else if high {
                1.0 - at
            } else {
                2.0 * middle.min(1.0 - middle)
            }
        };
        let most = room(self.left, self.right, r.x, r.w, middle.x)
            .min(room(self.top, self.bottom, r.y, r.h, middle.y) * shape);
        let w = wanted.max(least.x.max(least.y * shape)).min(most);
        let h = w / shape;
        let place = |low: bool, high: bool, at: f32, old: f32, new: f32| {
            if low {
                at + old - new
            } else if high {
                at
            } else {
                at + (old - new) / 2.0
            }
        };
        Rect {
            x: place(self.left, self.right, r.x, r.w, w),
            y: place(self.top, self.bottom, r.y, r.h, h),
            w,
            h,
        }
    }
}
