//! Turns pointer movements into changes. Positions are fractions (0 to 1) of the picture on
//! screen, so the UI needs to know nothing about pixels, zoom or turns.

use ab_glyph::FontArc;
use image::RgbaImage;

use crate::document::{Document, Frame, HideStyle, Mark, Point, Rect};
use crate::{PhotoError, Picture, output, paint, text};

/// Sides of the copy the preview is made from. Larger pictures are opened again for the result.
const PROXY_SIDE: u32 = 4096;
/// Pen widths and letter heights, in relation to the longer side of what is seen.
const WIDTHS: [f32; 3] = [0.004, 0.008, 0.016];
const LETTERS: [f32; 3] = [0.035, 0.055, 0.09];
/// The smallest crop, in relation to the longer side.
const MIN_CROP: f32 = 0.04;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    Crop,
    #[default]
    Pen,
    Arrow,
    Text,
    Blur,
    BlackOut,
}

#[derive(Clone, Copy, PartialEq)]
enum Gesture {
    /// Drawing something new from here.
    Draw(Point),
    /// Moving text by keeping this distance to its middle.
    MoveText { grab: Point, moved: bool },
    Crop {
        grip: Grip,
        from: Point,
        start: Rect,
        moved: bool,
    },
}

/// Which sides of the crop frame are held. All of them: the frame moves.
#[derive(Clone, Copy, PartialEq)]
struct Grip {
    left: bool,
    top: bool,
    right: bool,
    bottom: bool,
}

pub struct Editor {
    doc: Document,
    picture: RgbaImage,
    picture_scale: f32,
    fonts: Vec<FontArc>,
    tool: Tool,
    color: [u8; 3],
    thickness: usize,
    max: (u32, u32),
    gesture: Option<Gesture>,
    live: Option<Mark>,
    /// The text being typed or moved: its place in the document, or where a new one goes.
    selected: Option<usize>,
    new_text_at: Option<Point>,
    /// The picture alone, and with all marks, for the current view.
    ground: Option<(Frame, RgbaImage)>,
    marked: Option<RgbaImage>,
}

impl Editor {
    #[must_use]
    pub fn new(pixels: RgbaImage, fonts: Vec<FontArc>) -> Self {
        let (w, h) = pixels.dimensions();
        let (picture, picture_scale) = Picture::proxy(pixels, PROXY_SIDE);
        Self {
            doc: Document::new(w, h),
            picture,
            picture_scale,
            fonts,
            tool: Tool::default(),
            color: [0xe8, 0x1c, 0x23],
            thickness: 1,
            max: (1280, 800),
            gesture: None,
            live: None,
            selected: None,
            new_text_at: None,
            ground: None,
            marked: None,
        }
    }

    /// Go on with changes made earlier to the same picture.
    #[must_use]
    pub fn resume(mut self, doc: Document) -> Self {
        if doc.size() == self.doc.size() {
            self.doc = doc;
        }
        self
    }

    #[must_use]
    pub fn document(&self) -> &Document {
        &self.doc
    }

    #[must_use]
    pub fn fonts(&self) -> &[FontArc] {
        &self.fonts
    }

    #[must_use]
    pub fn tool(&self) -> Tool {
        self.tool
    }

    /// How large the preview may be, in pixels.
    pub fn set_view(&mut self, width: u32, height: u32) {
        self.max = (width.max(1), height.max(1));
    }

    pub fn set_tool(&mut self, tool: Tool) {
        self.end_text();
        self.gesture = None;
        self.live = None;
        self.tool = tool;
    }

    pub fn set_color(&mut self, color: [u8; 3]) {
        self.color = color;
        self.restyle_text();
    }

    /// 0 thin, 1 normal, 2 thick. Letters follow it as well.
    pub fn set_thickness(&mut self, thickness: usize) {
        self.thickness = thickness.min(2);
        self.restyle_text();
    }

    pub fn turn(&mut self) {
        self.end_text();
        self.doc.turn();
        self.changed();
    }

    pub fn undo(&mut self) {
        self.forget_text();
        self.doc.undo();
        self.changed();
    }

    pub fn redo(&mut self) {
        self.forget_text();
        self.doc.redo();
        self.changed();
    }

    /// While cropping, everything is seen, otherwise only what stays.
    fn frame(&self) -> Frame {
        let area = if self.tool == Tool::Crop {
            self.doc.bounds()
        } else {
            self.doc.crop()
        };
        Frame::fitted(area, self.doc.turns(), self.max)
    }

    /// Size of the finished picture.
    #[must_use]
    pub fn result_size(&self) -> (u32, u32) {
        self.doc.frame().size()
    }

    fn at(&self, fraction: Point) -> Point {
        let frame = self.frame();
        let (w, h) = frame.size();
        frame.unmap(Point::new(fraction.x * w as f32, fraction.y * h as f32))
    }

    fn fraction_rect(&self, r: Rect) -> Rect {
        let frame = self.frame();
        let (w, h) = frame.size();
        let r = frame.map_rect(r);
        Rect {
            x: r.x / w as f32,
            y: r.y / h as f32,
            w: r.w / w as f32,
            h: r.h / h as f32,
        }
    }

    fn long_side(&self) -> f32 {
        let crop = self.doc.crop();
        crop.w.max(crop.h)
    }

    /// The crop frame while cropping, in fractions of what is seen.
    #[must_use]
    pub fn crop_frame(&self) -> Option<Rect> {
        (self.tool == Tool::Crop).then(|| self.fraction_rect(self.doc.crop()))
    }

    /// The text being edited, if any.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        if self.new_text_at.is_some() {
            return Some("");
        }
        match self.doc.mark(self.selected?)? {
            Mark::Text { text, .. } => Some(text),
            _ => None,
        }
    }

    /// Where the text being edited is, in fractions of what is seen.
    #[must_use]
    pub fn text_frame(&self) -> Option<Rect> {
        let size = self.letter_size();
        let area = match self.new_text_at {
            Some(at) => self.text_area(at, "", size, self.doc.turns()),
            None => self.mark_area(self.selected?)?,
        };
        Some(self.fraction_rect(area))
    }

    /// `slack` is how far from a handle still counts, in fractions of what is seen.
    pub fn press(&mut self, at: Point, slack: Point) {
        let p = self.at(at);
        match self.tool {
            Tool::Crop => {
                let frame = self.fraction_rect(self.doc.crop());
                self.gesture = grip(frame, at, slack).map(|grip| Gesture::Crop {
                    grip,
                    from: at,
                    start: frame,
                    moved: false,
                });
            }
            Tool::Text => {
                let hit = (0..self.doc.mark_count())
                    .rev()
                    .find(|&i| self.mark_area(i).is_some_and(|a| a.contains(p)));
                if hit != self.selected || hit.is_none() {
                    self.end_text();
                }
                // Leaving an empty text removes it, which moves the ones after it.
                let hit = hit.filter(|&i| self.mark_area(i).is_some_and(|a| a.contains(p)));
                self.selected = hit;
                if let Some(Mark::Text { at: middle, .. }) = hit.and_then(|i| self.doc.mark(i)) {
                    self.gesture = Some(Gesture::MoveText {
                        grab: Point::new(middle.x - p.x, middle.y - p.y),
                        moved: false,
                    });
                } else {
                    self.new_text_at = Some(p);
                }
            }
            _ => {
                self.gesture = Some(Gesture::Draw(p));
                self.live = self.drawn(p, p);
            }
        }
    }

    pub fn drag(&mut self, at: Point) {
        let p = self.at(at);
        match self.gesture {
            Some(Gesture::Draw(from)) => {
                if let Some(Mark::Stroke { points, width, .. }) = &mut self.live {
                    // Closer points only cost time.
                    if points.last().is_none_or(|l| l.distance(p) > *width * 0.15) {
                        points.push(p);
                    }
                } else {
                    self.live = self.drawn(from, p);
                }
            }
            Some(Gesture::MoveText { grab, moved }) => {
                let Some(index) = self.selected else { return };
                let Some(Mark::Text {
                    text,
                    size,
                    color,
                    turns,
                    ..
                }) = self.doc.mark(index).cloned()
                else {
                    return;
                };
                let bounds = self.doc.crop();
                let at = Point::new(
                    (p.x + grab.x).clamp(bounds.x, bounds.x + bounds.w),
                    (p.y + grab.y).clamp(bounds.y, bounds.y + bounds.h),
                );
                let mark = Mark::Text {
                    at,
                    text,
                    size,
                    color,
                    turns,
                };
                self.doc.replace(index, mark, !moved);
                self.gesture = Some(Gesture::MoveText { grab, moved: true });
                self.changed();
            }
            Some(Gesture::Crop {
                grip,
                from,
                start,
                moved,
            }) => {
                let frame = self.frame();
                let (w, h) = frame.size();
                let (w, h) = (w as f32, h as f32);
                let least = MIN_CROP * w.max(h);
                let by = Point::new(at.x - from.x, at.y - from.y);
                let r = grip.dragged(start, by, Point::new(least / w, least / h));
                let crop = frame.unmap_rect(Rect {
                    x: r.x * w,
                    y: r.y * h,
                    w: r.w * w,
                    h: r.h * h,
                });
                self.doc.set_crop(Frame::new(crop, 0, 1.0).area, !moved);
                self.gesture = Some(Gesture::Crop {
                    grip,
                    from,
                    start,
                    moved: true,
                });
            }
            None => {}
        }
    }

    pub fn release(&mut self) {
        self.gesture = None;
        let Some(mark) = self.live.take() else {
            return;
        };
        let least = self.long_side() * 0.01;
        let nothing = match &mark {
            Mark::Arrow { from, to, .. } => from.distance(*to) < least,
            Mark::Hide { area, .. } => area.w < least && area.h < least,
            _ => false,
        };
        if !nothing {
            self.doc.add(mark);
            self.changed();
        }
    }

    fn drawn(&self, from: Point, to: Point) -> Option<Mark> {
        let width = WIDTHS[self.thickness] * self.long_side();
        let color = self.color;
        let hide = |style| Mark::Hide {
            area: Rect::between(from, to),
            style,
        };
        match self.tool {
            Tool::Pen => Some(Mark::Stroke {
                points: vec![from],
                width,
                color,
            }),
            Tool::Arrow => Some(Mark::Arrow {
                from,
                to,
                width,
                color,
            }),
            Tool::Blur => Some(hide(HideStyle::Blur)),
            Tool::BlackOut => Some(hide(HideStyle::BlackOut)),
            Tool::Crop | Tool::Text => None,
        }
    }

    fn letter_size(&self) -> f32 {
        LETTERS[self.thickness] * self.long_side()
    }

    /// Replaces the text being edited. One undo step takes back all the typing.
    pub fn set_text(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        if let Some(at) = self.new_text_at {
            if text.is_empty() {
                return;
            }
            self.new_text_at = None;
            self.selected = Some(self.doc.mark_count());
            self.doc.add(Mark::Text {
                at,
                text,
                size: self.letter_size(),
                color: self.color,
                turns: self.doc.turns(),
            });
            self.changed();
            return;
        }
        let Some(index) = self.selected else { return };
        if let Some(Mark::Text {
            at,
            size,
            color,
            turns,
            text: before,
        }) = self.doc.mark(index).cloned()
            && before != text
        {
            let mark = Mark::Text {
                at,
                text,
                size,
                color,
                turns,
            };
            self.doc.replace(index, mark, false);
            self.changed();
        }
    }

    fn restyle_text(&mut self) {
        let Some(index) = self.selected else { return };
        if let Some(Mark::Text {
            at, text, turns, ..
        }) = self.doc.mark(index).cloned()
        {
            let mark = Mark::Text {
                at,
                text,
                size: self.letter_size(),
                color: self.color,
                turns,
            };
            self.doc.replace(index, mark, true);
            self.changed();
        }
    }

    /// Delete the text being edited.
    pub fn remove_text(&mut self) {
        if let Some(index) = self.selected {
            self.doc.remove(index);
            self.changed();
        }
        self.forget_text();
    }

    /// Done typing.
    pub fn end_text(&mut self) {
        if let Some(index) = self.selected
            && matches!(self.doc.mark(index), Some(Mark::Text { text, .. }) if text.is_empty())
        {
            self.doc.remove(index);
            self.changed();
        }
        self.forget_text();
    }

    fn forget_text(&mut self) {
        self.selected = None;
        self.new_text_at = None;
        self.gesture = None;
    }

    fn mark_area(&self, index: usize) -> Option<Rect> {
        match self.doc.mark(index)? {
            Mark::Text {
                at,
                text,
                size,
                turns,
                ..
            } => Some(self.text_area(*at, text, *size, *turns)),
            _ => None,
        }
    }

    /// Room for a line of text, at least a letter wide so that it can be hit.
    fn text_area(&self, at: Point, text: &str, size: f32, turns: u8) -> Rect {
        let (w, h) = text::measure(&self.fonts, text, size);
        let w = w.max(size) + size * 0.3;
        let (w, h) = if turns % 2 == 1 { (h, w) } else { (w, h) };
        Rect {
            x: at.x - w / 2.0,
            y: at.y - h / 2.0,
            w,
            h,
        }
    }

    fn changed(&mut self) {
        self.marked = None;
    }

    /// The preview as it is now.
    pub fn canvas(&mut self) -> RgbaImage {
        let frame = self.frame();
        if self.ground.as_ref().is_none_or(|(f, _)| *f != frame) {
            let ground = paint::render(
                &self.picture,
                self.picture_scale,
                &frame,
                std::iter::empty(),
                &[],
            );
            self.ground = Some((frame, ground));
            self.marked = None;
        }
        let ground = &self.ground;
        let marked = self.marked.get_or_insert_with(|| {
            let mut canvas = ground.as_ref().map(|g| g.1.clone()).unwrap_or_default();
            for mark in self.doc.marks() {
                paint::draw(&mut canvas, &frame, mark, &self.fonts);
            }
            canvas
        });
        let mut canvas = marked.clone();
        if let Some(live) = &self.live {
            paint::draw(&mut canvas, &frame, live, &self.fonts);
        }
        canvas
    }
}

/// Apply all changes to the full-size picture and compress it.
pub fn finish(
    doc: &Document,
    fonts: &[FontArc],
    picture: Picture,
) -> Result<output::Encoded, PhotoError> {
    if picture.pixels.dimensions() != doc.size() {
        return Err(PhotoError("the picture changed while it was edited".into()));
    }
    let out = paint::render(&picture.pixels, 1.0, &doc.frame(), doc.marks(), fonts);
    drop(picture.pixels);
    output::encode(out, picture.icc, picture.lossless)
}

fn grip(frame: Rect, at: Point, slack: Point) -> Option<Grip> {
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
}

#[cfg(test)]
mod tests;
