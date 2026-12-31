//! Turns pointer movements into changes. Positions are fractions (0 to 1) of the picture on
//! screen, so the UI needs to know nothing about pixels, zoom or turns.
//!
//! `crop` holds the crop frame, `marks` what is done to marks that are already there, `typing`
//! writes, and `view` knows which part of the picture is seen.

use ab_glyph::FontArc;
use image::RgbaImage;

use crate::document::{Document, Frame, HideStyle, Look, Mark, Point, Rect, ShapeKind};
use crate::{PhotoError, Picture, output, paint};

mod crop;
mod marks;
mod typing;
mod view;

pub use crop::Ratio;
use crop::{Grip, grip};
pub use marks::Options;
use marks::snapped;

/// Sides of the copy the preview is made from. Larger pictures are opened again for the result.
const PROXY_SIDE: u32 = 4096;
/// The smallest crop, in relation to the longer side.
const MIN_CROP: f32 = 0.04;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Tool {
    /// Move, resize and restyle what was drawn.
    Select,
    Crop,
    /// Light and colours.
    Adjust,
    #[default]
    Pen,
    Highlighter,
    Arrow,
    Line,
    Box,
    Ellipse,
    Text,
    Blur,
    BlackOut,
    Eraser,
}

/// Tools that share a colour and a size.
#[derive(Clone, Copy)]
enum Slot {
    Draw,
    Highlight,
    Text,
}

impl Slot {
    fn of(mark: &Mark) -> Self {
        match mark {
            Mark::Stroke {
                highlight: true, ..
            } => Self::Highlight,
            Mark::Text { .. } => Self::Text,
            _ => Self::Draw,
        }
    }

    /// Smallest width of a line or height of letters in relation to the longer side of what is
    /// seen, and how many times that is the largest.
    fn range(self) -> (f32, f32) {
        match self {
            Self::Draw => (0.002, 16.0),
            Self::Highlight => (0.008, 10.0),
            Self::Text => (0.02, 8.0),
        }
    }

    fn width_for(self, size: f32) -> f32 {
        let (least, times) = self.range();
        least * times.powf(size)
    }

    fn size_for(self, width: f32) -> f32 {
        let (least, times) = self.range();
        ((width / least).max(0.01).ln() / times.ln()).clamp(0.0, 1.0)
    }
}

#[derive(Clone, Copy)]
struct Style {
    color: [u8; 3],
    /// 0 to 1.
    size: f32,
}

#[derive(Clone, PartialEq)]
enum Gesture {
    /// Drawing something new from here.
    Draw(Point),
    Move {
        start: Mark,
        from: Point,
        moved: bool,
    },
    Resize {
        handle: usize,
        start: Mark,
        moved: bool,
    },
    Crop {
        grip: Grip,
        from: Point,
        start: Rect,
        moved: bool,
    },
    Erase,
}

pub struct Editor {
    doc: Document,
    picture: RgbaImage,
    picture_scale: f32,
    /// Half as large, to be fast where that is enough. Empty for small pictures.
    half: RgbaImage,
    fonts: Vec<FontArc>,
    tool: Tool,
    /// One for each [`Slot`].
    styles: [Style; 3],
    filled: bool,
    ratio: Ratio,
    max: (u32, u32),
    zoom: f32,
    /// Middle of what is seen up close, in the original.
    middle: Point,
    gesture: Option<Gesture>,
    /// How near counts as touching something, in pixels of the original.
    slack: f32,
    live: Option<Mark>,
    /// The mark being typed, moved or restyled.
    selected: Option<usize>,
    new_text_at: Option<Point>,
    /// The picture alone, and with its colours and all marks, for the current view.
    ground: Option<(Frame, RgbaImage)>,
    marked: Option<RgbaImage>,
}

impl Editor {
    #[must_use]
    pub fn new(pixels: RgbaImage, fonts: Vec<FontArc>) -> Self {
        let (w, h) = pixels.dimensions();
        let (picture, picture_scale) = Picture::proxy(pixels, PROXY_SIDE);
        let half = if picture.width().min(picture.height()) >= 512 {
            let (w, h) = picture.dimensions();
            image::imageops::thumbnail(&picture, w / 2, h / 2)
        } else {
            RgbaImage::default()
        };
        let style = |color| Style { color, size: 0.5 };
        let red = style([0xe8, 0x1c, 0x23]);
        Self {
            doc: Document::new(w, h),
            picture,
            picture_scale,
            half,
            fonts,
            tool: Tool::default(),
            styles: [red, style([0xff, 0xd4, 0x00]), red],
            filled: false,
            ratio: Ratio::Free,
            max: (1280, 800),
            zoom: 1.0,
            middle: Point::default(),
            gesture: None,
            slack: 0.0,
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

    pub fn set_tool(&mut self, tool: Tool) {
        self.end_text();
        self.live = None;
        self.doc.end_series();
        self.tool = tool;
    }

    /// The colour and size being chosen: of the selected mark, or of the next one.
    fn slot(&self) -> Slot {
        match (self.tool, self.selected()) {
            (Tool::Select, Some(mark)) => Slot::of(mark),
            (Tool::Highlighter, _) => Slot::Highlight,
            (Tool::Text, _) => Slot::Text,
            _ => Slot::Draw,
        }
    }

    #[must_use]
    pub fn color(&self) -> [u8; 3] {
        self.styles[self.slot() as usize].color
    }

    pub fn set_color(&mut self, color: [u8; 3]) {
        self.styles[self.slot() as usize].color = color;
        self.restyle();
    }

    /// Thickness of lines and height of letters, 0 to 1.
    #[must_use]
    pub fn size(&self) -> f32 {
        self.styles[self.slot() as usize].size
    }

    pub fn set_size(&mut self, size: f32) {
        self.styles[self.slot() as usize].size = size.clamp(0.0, 1.0);
        self.restyle();
    }

    /// How thick that is on screen, in fractions of the width of what is seen.
    #[must_use]
    pub fn size_on_screen(&self) -> f32 {
        let slot = self.slot();
        let width = slot.width_for(self.size()) * self.long_side();
        let frame = self.frame();
        width * frame.scale / frame.size().0 as f32
    }

    #[must_use]
    pub fn filled(&self) -> bool {
        self.filled
    }

    pub fn set_filled(&mut self, filled: bool) {
        self.filled = filled;
        self.restyle();
    }

    /// The choices made in another editor go on in this one.
    #[must_use]
    pub fn styled_like(mut self, other: &Styles) -> Self {
        (self.styles, self.filled) = (other.0, other.1);
        self
    }

    #[must_use]
    pub fn styles(&self) -> Styles {
        Styles(self.styles, self.filled)
    }

    pub fn set_look(&mut self, look: Look) {
        self.doc.set_look(look);
        self.changed();
    }

    /// A slider or a key was let go: what comes next is a step of its own.
    pub fn settle(&mut self) {
        self.doc.end_series();
    }

    pub fn turn(&mut self, clockwise: bool) {
        self.end_text();
        self.doc.turn(clockwise);
        if let Ratio::Of(w, h) = self.ratio {
            self.ratio = Ratio::Of(h, w);
        }
        self.reset_zoom();
        self.changed();
    }

    /// Mirror it left to right. Text stays readable.
    pub fn mirror(&mut self) {
        self.end_text();
        self.doc.mirror();
        self.changed();
    }

    pub fn undo(&mut self) {
        self.step(Document::undo);
    }

    pub fn redo(&mut self) {
        self.step(Document::redo);
    }

    fn step(&mut self, step: fn(&mut Document)) {
        self.forget();
        self.live = None;
        self.ratio = Ratio::Free;
        step(&mut self.doc);
        self.changed();
    }

    /// Size of the finished picture.
    #[must_use]
    pub fn result_size(&self) -> (u32, u32) {
        self.doc.frame().size()
    }

    fn long_side(&self) -> f32 {
        let crop = self.doc.crop();
        crop.w.max(crop.h)
    }

    /// The colour that is seen there.
    pub fn color_at(&mut self, at: Point) -> [u8; 3] {
        let canvas = self.canvas();
        let (w, h) = canvas.dimensions();
        let pixel = |v: f32, len: u32| ((v * len as f32).max(0.0) as u32).min(len - 1);
        let [r, g, b, _] = canvas.get_pixel(pixel(at.x, w), pixel(at.y, h)).0;
        [r, g, b]
    }

    /// `slack` is how far from something still counts, in fractions of what is seen.
    pub fn press(&mut self, at: Point, slack: Point) {
        let p = self.at(at);
        let frame = self.frame();
        self.slack = slack.x * frame.size().0 as f32 / frame.scale;
        self.doc.end_series();
        match self.tool {
            Tool::Adjust => {}
            Tool::Select => self.press_select(p, self.slack),
            Tool::Eraser => {
                self.gesture = Some(Gesture::Erase);
                self.erase(p, self.slack);
            }
            Tool::Crop => {
                let frame = self.fraction_rect(self.doc.crop());
                self.gesture = grip(frame, at, slack).map(|grip| Gesture::Crop {
                    grip,
                    from: at,
                    start: frame,
                    moved: false,
                });
            }
            Tool::Text => self.press_text(p),
            _ => {
                self.gesture = Some(Gesture::Draw(p));
                self.live = self.drawn(p, p);
            }
        }
    }

    /// `straight` (the Shift key) keeps lines level or diagonal, and boxes square.
    pub fn drag(&mut self, at: Point, straight: bool) {
        let p = self.at(at);
        match self.gesture.clone() {
            Some(Gesture::Draw(from)) => {
                if let Some(Mark::Stroke { points, width, .. }) = &mut self.live {
                    if straight {
                        points.truncate(1);
                        points.push(snapped(from, p));
                    } else if points.last().is_none_or(|l| l.distance(p) > *width * 0.15) {
                        // Closer points only cost time.
                        points.push(p);
                    }
                } else {
                    let to = match self.tool {
                        _ if !straight => p,
                        Tool::Arrow | Tool::Line => snapped(from, p),
                        _ => {
                            let (dx, dy) = (p.x - from.x, p.y - from.y);
                            let side = dx.abs().max(dy.abs());
                            Point::new(from.x + side.copysign(dx), from.y + side.copysign(dy))
                        }
                    };
                    self.live = self.drawn(from, to);
                }
            }
            Some(Gesture::Move { start, from, moved }) => self.drag_mark(start, from, p, moved),
            Some(Gesture::Resize {
                handle,
                start,
                moved,
            }) => self.drag_handle(handle, start, p, moved, straight),
            Some(Gesture::Crop {
                grip,
                from,
                start,
                moved,
            }) => self.drag_crop(grip, from, start, at, !moved),
            Some(Gesture::Erase) => self.erase(p, self.slack),
            None => {}
        }
    }

    pub fn release(&mut self) {
        self.gesture = None;
        self.doc.end_series();
        let Some(mark) = self.live.take() else {
            return;
        };
        let least = self.long_side() * 0.01;
        let nothing = match &mark {
            Mark::Arrow { from, to, .. } | Mark::Shape { from, to, .. } => {
                from.distance(*to) < least
            }
            Mark::Hide { area, .. } => area.w < least && area.h < least,
            _ => false,
        };
        if !nothing {
            self.doc.add(mark);
            self.changed();
        }
    }

    /// The gesture turned out to be something else, such as two fingers: nothing is drawn.
    pub fn cancel_gesture(&mut self) {
        self.live = None;
        self.release();
    }

    fn drawn(&self, from: Point, to: Point) -> Option<Mark> {
        let slot = self.slot();
        let Style { color, size } = self.styles[slot as usize];
        let width = slot.width_for(size) * self.long_side();
        let hide = |style| Mark::Hide {
            area: Rect::between(from, to),
            style,
        };
        let shape = |kind| Mark::Shape {
            kind,
            from,
            to,
            width,
            color,
            filled: self.filled && kind != ShapeKind::Line,
        };
        match self.tool {
            Tool::Pen | Tool::Highlighter => Some(Mark::Stroke {
                points: vec![from],
                width,
                color,
                highlight: self.tool == Tool::Highlighter,
            }),
            Tool::Arrow => Some(Mark::Arrow {
                from,
                to,
                width,
                color,
            }),
            Tool::Line => Some(shape(ShapeKind::Line)),
            Tool::Box => Some(shape(ShapeKind::Box)),
            Tool::Ellipse => Some(shape(ShapeKind::Ellipse)),
            Tool::Blur => Some(hide(HideStyle::Blur)),
            Tool::BlackOut => Some(hide(HideStyle::BlackOut)),
            Tool::Select | Tool::Crop | Tool::Adjust | Tool::Text | Tool::Eraser => None,
        }
    }

    fn changed(&mut self) {
        self.marked = None;
    }

    /// The preview as it is now.
    pub fn canvas(&mut self) -> RgbaImage {
        let frame = self.frame();
        if self.ground.as_ref().is_none_or(|(f, _)| *f != frame) {
            let ground = {
                let scale = self.picture_scale / 2.0;
                if frame.scale <= scale && self.half.width() > 0 {
                    paint::view(&self.half, scale, &frame)
                } else {
                    paint::view(&self.picture, self.picture_scale, &frame)
                }
            };
            self.ground = Some((frame, ground));
            self.marked = None;
        }
        let ground = &self.ground;
        let marked = self.marked.get_or_insert_with(|| {
            let mut canvas = ground.as_ref().map(|g| g.1.clone()).unwrap_or_default();
            paint::apply_look(&mut canvas, self.doc.look());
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

/// Colours and sizes someone chose, to go on with them in the next picture.
#[derive(Clone)]
pub struct Styles([Style; 3], bool);

/// Apply all changes to the full-size picture and compress it.
pub fn finish(
    doc: &Document,
    fonts: &[FontArc],
    picture: Picture,
) -> Result<output::Encoded, PhotoError> {
    if picture.pixels.dimensions() != doc.size() {
        return Err(PhotoError("the picture changed while it was edited".into()));
    }
    let frame = doc.frame();
    let out = paint::render(&picture.pixels, 1.0, &frame, doc.look(), doc.marks(), fonts);
    drop(picture.pixels);
    output::encode(out, picture.icc, picture.lossless)
}

#[cfg(test)]
mod tests;
