//! Marks that are already there: finding, moving, resizing and restyling them.

use super::{Editor, Gesture, Slot, Tool};
use crate::document::{Mark, Point, Rect, Series, ShapeKind};

/// What can be chosen for the tool, or for the mark that is selected.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Options {
    pub color: bool,
    pub size: bool,
    pub fill: bool,
}

impl Editor {
    /// The mark that was clicked with [`Tool::Select`], if any.
    #[must_use]
    pub fn selected(&self) -> Option<&Mark> {
        if self.tool == Tool::Select {
            self.doc.mark(self.selected?)
        } else {
            None
        }
    }

    #[must_use]
    pub fn options(&self) -> Options {
        let (color, size, fill) = match self.tool {
            Tool::Pen | Tool::Highlighter | Tool::Arrow | Tool::Line | Tool::Text => {
                (true, true, false)
            }
            Tool::Box | Tool::Ellipse => (true, true, true),
            Tool::Select => match self.selected() {
                Some(Mark::Shape { kind, .. }) => (true, true, *kind != ShapeKind::Line),
                None | Some(Mark::Hide { .. }) => (false, false, false),
                Some(_) => (true, true, false),
            },
            _ => (false, false, false),
        };
        Options { color, size, fill }
    }

    /// The frame around the selected mark, and the points it can be pulled at, in fractions of
    /// what is seen.
    #[must_use]
    pub fn selection(&self) -> Option<(Rect, Vec<Point>)> {
        self.selected()?;
        let index = self.selected?;
        let handles = self.handles(index);
        let handles = handles.into_iter().map(|p| self.fraction(p)).collect();
        Some((self.fraction_rect(self.mark_area(index)?), handles))
    }

    /// Lines are pulled at their ends, everything else at its corners.
    fn handles(&self, index: usize) -> Vec<Point> {
        match self.doc.mark(index) {
            Some(
                Mark::Arrow { from, to, .. }
                | Mark::Shape {
                    kind: ShapeKind::Line,
                    from,
                    to,
                    ..
                },
            ) => vec![*from, *to],
            _ => self.mark_area(index).map_or_else(Vec::new, |r| {
                let (x, y) = (r.x + r.w, r.y + r.h);
                let p = Point::new;
                vec![p(r.x, r.y), p(x, r.y), p(r.x, y), p(x, y)]
            }),
        }
    }

    /// False: nothing was selected.
    pub fn deselect(&mut self) -> bool {
        let had = self.selected().is_some();
        if had {
            self.forget();
        }
        had
    }

    pub(super) fn select(&mut self, index: Option<usize>) {
        self.selected = index;
        self.adopt();
    }

    /// The panel shows how the selected mark looks, and new ones look like it.
    fn adopt(&mut self) {
        let Some(mark) = self.selected.and_then(|i| self.doc.mark(i)).cloned() else {
            return;
        };
        let slot = Slot::of(&mark);
        match mark {
            Mark::Stroke { width, color, .. } | Mark::Arrow { width, color, .. } => {
                self.adopt_style(slot, width, color);
            }
            Mark::Shape {
                width,
                color,
                filled,
                ..
            } => {
                self.adopt_style(slot, width, color);
                self.filled = filled;
            }
            Mark::Text { size, color, .. } => self.adopt_style(slot, size, color),
            Mark::Hide { .. } => {}
        }
    }

    fn adopt_style(&mut self, slot: Slot, width: f32, color: [u8; 3]) {
        let size = slot.size_for(width / self.long_side());
        let style = &mut self.styles[slot as usize];
        style.color = color;
        style.size = size;
    }

    /// The topmost mark at `p`. The inside of a hollow shape only counts if nothing else is there.
    pub(super) fn hit(&self, p: Point, slack: f32) -> Option<usize> {
        let all = || (0..self.doc.mark_count()).rev();
        let hollow = |i: usize| matches!(self.doc.mark(i), Some(Mark::Shape { filled: false, .. }));
        all().find(|&i| self.touches(i, p, slack)).or_else(|| {
            all().find(|&i| hollow(i) && self.mark_area(i).is_some_and(|r| r.contains(p)))
        })
    }

    fn touches(&self, index: usize, p: Point, slack: f32) -> bool {
        let near = |points: &[Point], width: f32| {
            let reach = width / 2.0 + slack;
            match points {
                [only] => only.distance(p) <= reach,
                _ => points.windows(2).any(|w| gap(p, w[0], w[1]) <= reach),
            }
        };
        let around = |r: Rect| grown(r, slack).contains(p);
        match self.doc.mark(index) {
            Some(Mark::Stroke { points, width, .. }) => near(points, *width),
            Some(Mark::Arrow {
                from, to, width, ..
            }) => near(&[*from, *to], *width),
            Some(Mark::Shape {
                kind,
                from,
                to,
                width,
                filled,
                ..
            }) => {
                let r = Rect::between(*from, *to);
                match kind {
                    ShapeKind::Line => near(&[*from, *to], *width),
                    _ if *filled => around(r),
                    ShapeKind::Box => {
                        let (x, y) = (r.x + r.w, r.y + r.h);
                        let c = Point::new;
                        let edge = [c(r.x, r.y), c(x, r.y), c(x, y), c(r.x, y), c(r.x, r.y)];
                        near(&edge, *width)
                    }
                    ShapeKind::Ellipse => {
                        let (m, a, b) = (r.center(), (r.w / 2.0).max(1.0), (r.h / 2.0).max(1.0));
                        let out = ((p.x - m.x) / a).hypot((p.y - m.y) / b);
                        (out - 1.0).abs() * a.min(b) <= width / 2.0 + slack
                    }
                }
            }
            Some(Mark::Text { .. }) => self.mark_area(index).is_some_and(around),
            Some(Mark::Hide { area, .. }) => around(*area),
            None => false,
        }
    }

    pub(super) fn press_select(&mut self, p: Point, slack: f32) {
        if let Some(index) = self.selected {
            let handles = self.handles(index);
            let near = |(_, a): &(usize, Point), (_, b): &(usize, Point)| {
                a.distance(p).total_cmp(&b.distance(p))
            };
            let nearest = handles.into_iter().enumerate().min_by(near);
            if let Some((handle, at)) = nearest
                && at.distance(p) <= slack * 1.3
                && let Some(start) = self.doc.mark(index).cloned()
            {
                self.gesture = Some(Gesture::Resize {
                    handle,
                    start,
                    moved: false,
                });
                return;
            }
        }
        let hit = self.hit(p, slack);
        self.select(hit);
        self.grab(p);
    }

    /// Move the selected mark along with the pointer.
    pub(super) fn grab(&mut self, p: Point) {
        if let Some(start) = self.selected.and_then(|i| self.doc.mark(i)).cloned() {
            self.gesture = Some(Gesture::Move {
                start,
                from: p,
                moved: false,
            });
        }
    }

    pub(super) fn drag_mark(&mut self, start: Mark, from: Point, p: Point, moved: bool) {
        let Some(index) = self.selected else { return };
        let area = self.area_of(&start);
        // Its middle stays in the picture, or it could not be found again.
        let (middle, bounds) = (area.center(), self.doc.crop());
        let keep = |v: f32, by: f32, low: f32, len: f32| (v + by).clamp(low, low + len) - v;
        let by = Point::new(
            keep(middle.x, p.x - from.x, bounds.x, bounds.w),
            keep(middle.y, p.y - from.y, bounds.y, bounds.h),
        );
        // A click that shakes a little moves nothing.
        if !moved && by.distance(Point::default()) < self.long_side() * 0.002 {
            return;
        }
        let mark = mapped(&start, |q| Point::new(q.x + by.x, q.y + by.y));
        self.doc.replace(index, mark, !moved);
        self.gesture = Some(Gesture::Move {
            start,
            from,
            moved: true,
        });
        self.changed();
    }

    pub(super) fn drag_handle(
        &mut self,
        handle: usize,
        start: Mark,
        p: Point,
        moved: bool,
        straight: bool,
    ) {
        let Some(index) = self.selected else { return };
        let mark = match start.clone() {
            Mark::Arrow {
                from,
                to,
                width,
                color,
            } => {
                let (from, to) = pulled(handle, from, to, p, straight);
                Mark::Arrow {
                    from,
                    to,
                    width,
                    color,
                }
            }
            Mark::Shape {
                kind: ShapeKind::Line,
                from,
                to,
                width,
                color,
                filled,
            } => {
                let (from, to) = pulled(handle, from, to, p, straight);
                Mark::Shape {
                    kind: ShapeKind::Line,
                    from,
                    to,
                    width,
                    color,
                    filled,
                }
            }
            _ => self.resized(&start, handle, p, straight),
        };
        self.doc.replace(index, mark, !moved);
        self.gesture = Some(Gesture::Resize {
            handle,
            start,
            moved: true,
        });
        self.changed();
    }

    /// Pulled at one corner while the one across from it stays.
    fn resized(&self, start: &Mark, handle: usize, p: Point, straight: bool) -> Mark {
        let r = self.area_of(start);
        let xs = [r.x, r.x + r.w];
        let ys = [r.y, r.y + r.h];
        let corner = Point::new(xs[handle % 2], ys[handle / 2 % 2]);
        let still = Point::new(xs[1 - handle % 2], ys[1 - handle / 2 % 2]);
        let least = self.long_side() * 0.01;
        // Not through the corner that stays: a mark would vanish on the way.
        let by = |p: f32, corner: f32, still: f32| {
            let whole = corner - still;
            if whole.abs() < 0.5 {
                1.0
            } else {
                ((p - still) / whole).max(least / whole.abs())
            }
        };
        let (mut sx, mut sy) = (by(p.x, corner.x, still.x), by(p.y, corner.y, still.y));
        if straight || matches!(start, Mark::Text { .. }) {
            sx = sx.max(sy);
            sy = sx;
        }
        let mut mark = mapped(start, |q| {
            Point::new(
                still.x + (q.x - still.x) * sx,
                still.y + (q.y - still.y) * sy,
            )
        });
        if let Mark::Text { size, .. } = &mut mark {
            *size *= sx;
        }
        mark
    }

    /// Change how the selected mark looks. Sliding along is one step.
    pub(super) fn restyle(&mut self) {
        let Some(index) = self.selected else { return };
        let Some(mut mark) = self.doc.mark(index).cloned() else {
            return;
        };
        let slot = Slot::of(&mark);
        let style = self.styles[slot as usize];
        let thick = slot.width_for(style.size) * self.long_side();
        match &mut mark {
            Mark::Stroke { width, color, .. } | Mark::Arrow { width, color, .. } => {
                (*width, *color) = (thick, style.color);
            }
            Mark::Shape {
                width,
                color,
                filled,
                ..
            } => (*width, *color, *filled) = (thick, style.color, self.filled),
            Mark::Text { size, color, .. } => (*size, *color) = (thick, style.color),
            Mark::Hide { .. } => return,
        }
        self.doc.replace_in(Series::Style(index), index, mark);
        self.changed();
    }

    /// Move the selected mark by steps of the keyboard, as seen on screen.
    pub fn nudge(&mut self, x: f32, y: f32) {
        let (Some(index), true) = (self.selected, self.tool == Tool::Select) else {
            return;
        };
        let Some(start) = self.doc.mark(index).cloned() else {
            return;
        };
        let frame = self.frame();
        let step = self.long_side() * 0.002 * frame.scale;
        let (a, b) = (
            frame.unmap(Point::new(0.0, 0.0)),
            frame.unmap(Point::new(x * step, y * step)),
        );
        let mark = mapped(&start, |q| Point::new(q.x + b.x - a.x, q.y + b.y - a.y));
        if self.doc.crop().contains(self.area_of(&mark).center()) {
            self.doc.replace_in(Series::Nudge(index), index, mark);
            self.changed();
        }
    }

    pub fn duplicate(&mut self) {
        let Some(mark) = self.selected().cloned() else {
            return;
        };
        let (middle, whole) = (self.area_of(&mark).center(), self.doc.crop().center());
        let by = self.long_side() * 0.03;
        // Towards the middle, where there is room.
        let away = |v: f32, middle: f32| if v > middle { -by } else { by };
        let (dx, dy) = (away(middle.x, whole.x), away(middle.y, whole.y));
        let copy = mapped(&mark, |q| Point::new(q.x + dx, q.y + dy));
        self.doc.add(copy);
        self.select(Some(self.doc.mark_count() - 1));
        self.changed();
    }

    /// Delete the selected mark, or the text being edited.
    pub fn remove(&mut self) {
        if let Some(index) = self.selected {
            self.doc.remove(index);
            self.changed();
        }
        self.forget();
    }

    /// Write on in the selected text. False if it is something else.
    pub fn edit_text(&mut self) -> bool {
        let index = self.selected;
        if !matches!(self.selected(), Some(Mark::Text { .. })) {
            return false;
        }
        self.set_tool(Tool::Text);
        self.select(index);
        true
    }

    pub(super) fn erase(&mut self, p: Point, slack: f32) {
        // Only what is really touched, not the empty middle of a box.
        let hit = (0..self.doc.mark_count()).rev();
        if let Some(index) = hit.into_iter().find(|&i| self.touches(i, p, slack / 2.0)) {
            self.doc.erase(index);
            self.changed();
        }
    }

    /// Nothing is selected or held any more.
    pub(super) fn forget(&mut self) {
        self.selected = None;
        self.new_text_at = None;
        self.gesture = None;
    }

    pub(super) fn mark_area(&self, index: usize) -> Option<Rect> {
        self.doc.mark(index).map(|mark| self.area_of(mark))
    }

    fn area_of(&self, mark: &Mark) -> Rect {
        match mark {
            Mark::Text {
                at,
                text,
                size,
                turns,
                ..
            } => self.text_area(*at, text, *size, *turns),
            Mark::Hide { area, .. } => *area,
            Mark::Arrow { from, to, .. } | Mark::Shape { from, to, .. } => {
                Rect::between(*from, *to)
            }
            Mark::Stroke { points, .. } => {
                let first = points.first().copied().unwrap_or_default();
                let (mut low, mut high) = (first, first);
                for p in points {
                    low = Point::new(low.x.min(p.x), low.y.min(p.y));
                    high = Point::new(high.x.max(p.x), high.y.max(p.y));
                }
                Rect::between(low, high)
            }
        }
    }
}

/// `p`, moved so that a line from `from` is level, upright or diagonal.
pub(super) fn snapped(from: Point, p: Point) -> Point {
    let step = std::f32::consts::FRAC_PI_4;
    let angle = ((p.y - from.y).atan2(p.x - from.x) / step).round() * step;
    let along = (p.x - from.x) * angle.cos() + (p.y - from.y) * angle.sin();
    Point::new(from.x + along * angle.cos(), from.y + along * angle.sin())
}

fn pulled(handle: usize, from: Point, to: Point, p: Point, straight: bool) -> (Point, Point) {
    let end = |still: Point| if straight { snapped(still, p) } else { p };
    if handle == 0 {
        (end(to), to)
    } else {
        (from, end(from))
    }
}

/// The mark with each of its points somewhere else.
fn mapped(mark: &Mark, f: impl Fn(Point) -> Point) -> Mark {
    let mut mark = mark.clone();
    match &mut mark {
        Mark::Stroke { points, .. } => {
            for p in points {
                *p = f(*p);
            }
        }
        Mark::Arrow { from, to, .. } | Mark::Shape { from, to, .. } => {
            (*from, *to) = (f(*from), f(*to));
        }
        Mark::Text { at, .. } => *at = f(*at),
        Mark::Hide { area, .. } => {
            let far = Point::new(area.x + area.w, area.y + area.h);
            *area = Rect::between(f(Point::new(area.x, area.y)), f(far));
        }
    }
    mark
}

fn grown(r: Rect, by: f32) -> Rect {
    Rect {
        x: r.x - by,
        y: r.y - by,
        w: r.w + 2.0 * by,
        h: r.h + 2.0 * by,
    }
}

/// How far `p` is from the line between `a` and `b`.
fn gap(p: Point, a: Point, b: Point) -> f32 {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let long = dx * dx + dy * dy;
    let t = if long > 0.0 {
        (((p.x - a.x) * dx + (p.y - a.y) * dy) / long).clamp(0.0, 1.0)
    } else {
        0.0
    };
    p.distance(Point::new(a.x + dx * t, a.y + dy * t))
}
