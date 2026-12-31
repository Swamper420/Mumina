//! What is seen of the picture: all of it, what the crop keeps, or a part to work on up close.

use super::{Editor, Tool};
use crate::document::{Frame, Point, Rect};

const MOST: f32 = 8.0;

impl Editor {
    /// How large the preview may be, in pixels.
    pub fn set_view(&mut self, width: u32, height: u32) {
        self.max = (width.max(1), height.max(1));
    }

    /// 1 when everything fits, more when only a part is seen.
    #[must_use]
    pub fn zoom(&self) -> f32 {
        if self.tool == Tool::Crop {
            1.0
        } else {
            self.zoom
        }
    }

    pub fn reset_zoom(&mut self) {
        self.zoom = 1.0;
    }

    /// Closer or further away. What is at `at` (in fractions of what is seen) stays there.
    pub fn zoom_by(&mut self, factor: f32, at: Point) {
        if self.tool == Tool::Crop || !factor.is_finite() {
            return;
        }
        let before = self.frame();
        let still = self.at(Point::new(at.x.clamp(0.0, 1.0), at.y.clamp(0.0, 1.0)));
        // A small part of a large picture can be seen at four times its size.
        let most = MOST.max(4.0 / self.fit());
        let zoom = (self.zoom * factor).clamp(1.0, most);
        let nearer = self.zoom / zoom;
        let middle = if self.zoom > 1.0 {
            self.middle
        } else {
            before.area.center()
        };
        self.zoom = if zoom < 1.01 { 1.0 } else { zoom };
        self.middle = self.inside(Point::new(
            still.x + (middle.x - still.x) * nearer,
            still.y + (middle.y - still.y) * nearer,
        ));
    }

    /// Move the picture by fractions of what is seen.
    pub fn pan(&mut self, x: f32, y: f32) {
        if self.zoom() <= 1.0 {
            return;
        }
        let (a, b) = (self.at(Point::new(0.0, 0.0)), self.at(Point::new(x, y)));
        let middle = Point::new(self.middle.x - (b.x - a.x), self.middle.y - (b.y - a.y));
        self.middle = self.inside(middle);
    }

    /// Screen pixels for each pixel of the original when everything fits.
    fn fit(&self) -> f32 {
        let (w, h) = Frame::new(self.doc.crop(), self.doc.turns(), 1.0).size();
        (self.max.0 as f32 / w as f32).min(self.max.1 as f32 / h as f32)
    }

    /// Width and height of the part that is seen up close, in pixels of the original.
    fn part(&self) -> (f32, f32) {
        let scale = self.fit() * self.zoom;
        let (across, down) = if self.doc.turns() % 2 == 1 {
            (self.max.1, self.max.0)
        } else {
            self.max
        };
        let crop = self.doc.crop();
        let side = |max: u32, len: f32| (max as f32 / scale).round().clamp(1.0, len.max(1.0));
        (side(across, crop.w), side(down, crop.h))
    }

    /// The nearest middle that shows nothing outside the crop.
    fn inside(&self, p: Point) -> Point {
        let ((w, h), crop) = (self.part(), self.doc.crop());
        let keep = |v: f32, part: f32, at: f32, len: f32| {
            v.min(at + len - part / 2.0).max(at + part / 2.0)
        };
        Point::new(keep(p.x, w, crop.x, crop.w), keep(p.y, h, crop.y, crop.h))
    }

    /// While cropping, everything is seen, otherwise only what stays.
    pub(super) fn frame(&self) -> Frame {
        let area = if self.tool == Tool::Crop {
            self.doc.bounds()
        } else {
            self.doc.crop()
        };
        let turns = self.doc.turns();
        let frame = if self.zoom() <= 1.0 {
            Frame::fitted(area, turns, self.max)
        } else {
            let (w, h) = self.part();
            let middle = self.inside(self.middle);
            let part = Rect {
                x: (middle.x - w / 2.0).round(),
                y: (middle.y - h / 2.0).round(),
                w,
                h,
            };
            Frame::new(part, turns, self.fit() * self.zoom)
        };
        frame.mirrored(self.doc.flip())
    }

    pub(super) fn at(&self, fraction: Point) -> Point {
        let frame = self.frame();
        let (w, h) = frame.size();
        frame.unmap(Point::new(fraction.x * w as f32, fraction.y * h as f32))
    }

    pub(super) fn fraction(&self, p: Point) -> Point {
        let frame = self.frame();
        let (w, h) = frame.size();
        let p = frame.map(p);
        Point::new(p.x / w as f32, p.y / h as f32)
    }

    pub(super) fn fraction_rect(&self, r: Rect) -> Rect {
        let far = Point::new(r.x + r.w, r.y + r.h);
        Rect::between(self.fraction(Point::new(r.x, r.y)), self.fraction(far))
    }
}
