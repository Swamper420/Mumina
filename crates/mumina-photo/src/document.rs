//! What someone did to a picture. Everything is stored in the pixels of the upright original, so
//! the preview and the full-size result come from the same data.

use std::sync::Arc;

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    #[must_use]
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }

    #[must_use]
    pub fn distance(self, other: Self) -> f32 {
        (self.x - other.x).hypot(self.y - other.y)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    /// The rectangle between two opposite corners, whichever they are.
    #[must_use]
    pub fn between(a: Point, b: Point) -> Self {
        Self {
            x: a.x.min(b.x),
            y: a.y.min(b.y),
            w: (a.x - b.x).abs(),
            h: (a.y - b.y).abs(),
        }
    }

    #[must_use]
    pub fn center(self) -> Point {
        Point::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    #[must_use]
    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.y >= self.y && p.x <= self.x + self.w && p.y <= self.y + self.h
    }

    fn corners(self) -> (Point, Point) {
        (
            Point::new(self.x, self.y),
            Point::new(self.x + self.w, self.y + self.h),
        )
    }
}

/// How part of a picture is made unreadable.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HideStyle {
    Blur,
    BlackOut,
}

/// Changes to light and colours, each from -100 to 100. 0 leaves the picture as it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Look {
    pub brightness: i8,
    pub contrast: i8,
    /// -100 is black and white.
    pub saturation: i8,
    pub warmth: i8,
}

/// What a [`Mark::Shape`] looks like between its two points.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShapeKind {
    Line,
    Box,
    Ellipse,
}

/// Something drawn on the picture.
#[derive(Debug, Clone, PartialEq)]
pub enum Mark {
    Stroke {
        points: Vec<Point>,
        width: f32,
        color: [u8; 3],
        /// What is below shines through.
        highlight: bool,
    },
    Shape {
        kind: ShapeKind,
        from: Point,
        to: Point,
        width: f32,
        color: [u8; 3],
        filled: bool,
    },
    Arrow {
        from: Point,
        to: Point,
        width: f32,
        color: [u8; 3],
    },
    Text {
        /// The middle of the line.
        at: Point,
        text: String,
        size: f32,
        color: [u8; 3],
        /// How far the picture was turned when this was written, so that it reads upright then.
        turns: u8,
    },
    Hide {
        area: Rect,
        style: HideStyle,
    },
}

#[derive(Debug, Clone, PartialEq, Default)]
struct State {
    marks: Vec<Arc<Mark>>,
    crop: Option<Rect>,
    /// Clockwise quarter turns.
    turns: u8,
    /// Mirrored left to right, after turning.
    flip: bool,
    look: Look,
}

/// Changes that come in many small parts, such as dragging a slider. Parts of the same kind that
/// follow each other are one step for undo.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Series {
    Style(usize),
    Nudge(usize),
    Look,
    Erase,
}

/// The changes to one picture, with undo.
#[derive(Debug, Clone)]
pub struct Document {
    width: u32,
    height: u32,
    now: State,
    undo: Vec<State>,
    redo: Vec<State>,
    series: Option<Series>,
}

impl Document {
    #[must_use]
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
            now: State::default(),
            undo: Vec::new(),
            redo: Vec::new(),
            series: None,
        }
    }

    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.width, self.height)
    }

    /// The whole original picture.
    #[must_use]
    pub fn bounds(&self) -> Rect {
        Rect {
            x: 0.0,
            y: 0.0,
            w: self.width as f32,
            h: self.height as f32,
        }
    }

    #[must_use]
    pub fn crop(&self) -> Rect {
        self.now.crop.unwrap_or_else(|| self.bounds())
    }

    #[must_use]
    pub fn turns(&self) -> u8 {
        self.now.turns
    }

    #[must_use]
    pub fn flip(&self) -> bool {
        self.now.flip
    }

    #[must_use]
    pub fn look(&self) -> Look {
        self.now.look
    }

    pub fn marks(&self) -> impl Iterator<Item = &Mark> {
        self.now.marks.iter().map(Arc::as_ref)
    }

    #[must_use]
    pub fn mark(&self, index: usize) -> Option<&Mark> {
        self.now.marks.get(index).map(Arc::as_ref)
    }

    #[must_use]
    pub fn mark_count(&self) -> usize {
        self.now.marks.len()
    }

    #[must_use]
    pub fn is_changed(&self) -> bool {
        self.now != State::default()
    }

    /// Both make the same picture, however they came to it.
    #[must_use]
    pub fn looks_like(&self, other: &Self) -> bool {
        self.size() == other.size() && self.now == other.now
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }

    /// Start a change that undo takes back as one step.
    fn begin(&mut self) {
        self.undo.push(self.now.clone());
        self.redo.clear();
        self.series = None;
    }

    /// Like `begin`, unless the change before this one belongs to the same series.
    fn go_on(&mut self, series: Series) {
        if self.series != Some(series) {
            self.begin();
            self.series = Some(series);
        }
    }

    /// Whatever comes next is a step of its own.
    pub fn end_series(&mut self) {
        self.series = None;
    }

    pub fn replace_in(&mut self, series: Series, index: usize, mark: Mark) {
        if self.mark(index).is_some_and(|before| *before != mark) {
            self.go_on(series);
            self.now.marks[index] = Arc::new(mark);
        }
    }

    pub fn erase(&mut self, index: usize) {
        if index < self.now.marks.len() {
            self.go_on(Series::Erase);
            self.now.marks.remove(index);
        }
    }

    pub fn set_look(&mut self, look: Look) {
        if look != self.now.look {
            self.go_on(Series::Look);
            self.now.look = look;
        }
    }

    /// Mirror what is seen, left to right.
    pub fn mirror(&mut self) {
        self.begin();
        self.now.flip = !self.now.flip;
    }

    pub fn add(&mut self, mark: Mark) {
        self.begin();
        self.now.marks.push(Arc::new(mark));
    }

    /// Change a mark. `new_step` is false while the same gesture or typing goes on.
    pub fn replace(&mut self, index: usize, mark: Mark, new_step: bool) {
        if index >= self.now.marks.len() {
            return;
        }
        if new_step {
            self.begin();
        }
        self.now.marks[index] = Arc::new(mark);
    }

    pub fn remove(&mut self, index: usize) {
        if index < self.now.marks.len() {
            self.begin();
            self.now.marks.remove(index);
        }
    }

    /// One quarter turn, as seen on screen.
    pub fn turn(&mut self, clockwise: bool) {
        self.begin();
        // In a mirror, things turn the other way.
        let by = if clockwise == self.now.flip { 3 } else { 1 };
        self.now.turns = (self.now.turns + by) % 4;
    }

    pub fn set_crop(&mut self, crop: Rect, new_step: bool) {
        if new_step {
            self.begin();
        }
        self.now.crop = (crop != self.bounds()).then_some(crop);
    }

    pub fn undo(&mut self) {
        self.series = None;
        if let Some(state) = self.undo.pop() {
            self.redo.push(std::mem::replace(&mut self.now, state));
        }
    }

    pub fn redo(&mut self) {
        self.series = None;
        if let Some(state) = self.redo.pop() {
            self.undo.push(std::mem::replace(&mut self.now, state));
        }
    }

    /// The finished picture at full size.
    #[must_use]
    pub fn frame(&self) -> Frame {
        Frame::new(self.crop(), self.now.turns, 1.0).mirrored(self.now.flip)
    }
}

/// Which part of the original is seen, how far it is turned, and how large.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Frame {
    pub area: Rect,
    pub turns: u8,
    /// Mirrored left to right, after turning.
    pub flip: bool,
    pub scale: f32,
}

impl Frame {
    /// Rounded to whole pixels of the original.
    #[must_use]
    pub fn new(area: Rect, turns: u8, scale: f32) -> Self {
        let x = area.x.round();
        let y = area.y.round();
        Self {
            area: Rect {
                x,
                y,
                w: ((area.x + area.w).round() - x).max(1.0),
                h: ((area.y + area.h).round() - y).max(1.0),
            },
            turns: turns % 4,
            flip: false,
            scale,
        }
    }

    #[must_use]
    pub fn mirrored(self, flip: bool) -> Self {
        Self { flip, ..self }
    }

    /// The same view, as large as fits into `max` pixels but not larger than the original.
    #[must_use]
    pub fn fitted(area: Rect, turns: u8, max: (u32, u32)) -> Self {
        let mut frame = Self::new(area, turns, 1.0);
        let (w, h) = frame.size_f();
        frame.scale = (max.0 as f32 / w).min(max.1 as f32 / h).min(1.0);
        frame
    }

    fn size_f(&self) -> (f32, f32) {
        let (w, h) = (self.area.w * self.scale, self.area.h * self.scale);
        if self.turns % 2 == 1 { (h, w) } else { (w, h) }
    }

    /// Size in pixels after scaling and turning.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        let (w, h) = self.size_f();
        ((w.round() as u32).max(1), (h.round() as u32).max(1))
    }

    /// From the original to this view.
    #[must_use]
    pub fn map(&self, p: Point) -> Point {
        let x = (p.x - self.area.x) * self.scale;
        let y = (p.y - self.area.y) * self.scale;
        let (w, h) = (self.area.w * self.scale, self.area.h * self.scale);
        let p = match self.turns {
            0 => Point::new(x, y),
            1 => Point::new(h - y, x),
            2 => Point::new(w - x, h - y),
            _ => Point::new(y, w - x),
        };
        self.reflect(p)
    }

    fn reflect(&self, p: Point) -> Point {
        if self.flip {
            Point::new(self.size_f().0 - p.x, p.y)
        } else {
            p
        }
    }

    /// From this view back to the original.
    #[must_use]
    pub fn unmap(&self, p: Point) -> Point {
        let p = self.reflect(p);
        let (w, h) = (self.area.w * self.scale, self.area.h * self.scale);
        let (x, y) = match self.turns {
            0 => (p.x, p.y),
            1 => (p.y, h - p.x),
            2 => (w - p.x, h - p.y),
            _ => (w - p.y, p.x),
        };
        Point::new(x / self.scale + self.area.x, y / self.scale + self.area.y)
    }

    #[must_use]
    pub fn map_rect(&self, r: Rect) -> Rect {
        let (a, b) = r.corners();
        Rect::between(self.map(a), self.map(b))
    }

    #[must_use]
    pub fn unmap_rect(&self, r: Rect) -> Rect {
        let (a, b) = r.corners();
        Rect::between(self.unmap(a), self.unmap(b))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn views_map_there_and_back_in_every_turn() {
        let area = Rect {
            x: 10.0,
            y: 20.0,
            w: 300.0,
            h: 200.0,
        };
        for (turns, flip) in (0..4).flat_map(|t| [(t, false), (t, true)]) {
            let frame = Frame::new(area, turns, 0.5).mirrored(flip);
            let (w, h) = frame.size();
            assert_eq!(
                (w, h),
                if turns % 2 == 0 {
                    (150, 100)
                } else {
                    (100, 150)
                }
            );
            for p in [Point::new(10.0, 20.0), Point::new(133.0, 77.0)] {
                assert!(frame.unmap(frame.map(p)).distance(p) < 0.01);
            }
            let whole = frame.map_rect(area);
            assert_eq!((whole.x, whole.y), (0.0, 0.0));
            assert_eq!((whole.w, whole.h), (w as f32, h as f32));
        }
        // One turn clockwise: the top-left corner ends up at the top right.
        let turned = Frame::new(area, 1, 1.0).map(Point::new(10.0, 20.0));
        assert_eq!(turned, Point::new(200.0, 0.0));
    }

    #[test]
    fn undo_takes_back_steps_not_every_movement() {
        let mut doc = Document::new(100, 50);
        assert!(!doc.is_changed() && !doc.can_undo());
        let dot = |x| Mark::Stroke {
            points: vec![Point::new(x, 1.0)],
            width: 2.0,
            color: [0; 3],
            highlight: false,
        };
        doc.add(dot(1.0));
        doc.replace(0, dot(2.0), true);
        doc.replace(0, dot(3.0), false);
        doc.undo();
        assert_eq!(doc.mark(0), Some(&dot(1.0)));
        doc.redo();
        assert_eq!(doc.mark(0), Some(&dot(3.0)));
        doc.undo();
        doc.turn(true);
        assert!(!doc.can_redo(), "a new change replaces what was undone");
        for _ in 0..3 {
            doc.turn(true);
        }
        doc.undo();
        assert_eq!(doc.turns(), 3);
        // Mirrored, a turn still goes the way it looks.
        let corner = Point::new(0.0, 0.0);
        doc.mirror();
        let before = doc.frame();
        doc.turn(true);
        let (at, now) = (before.map(corner), doc.frame().map(corner));
        assert_eq!(now, Point::new(before.size().1 as f32 - at.y, at.x));
        // Cropping to everything is no crop.
        doc.set_crop(doc.bounds(), true);
        assert_eq!(doc.crop(), doc.bounds());
    }
}
