//! Writing on the picture.

use super::{Editor, Slot, Tool};
use crate::document::{Mark, Point, Rect};
use crate::text;

impl Editor {
    /// The text being edited, if any.
    #[must_use]
    pub fn selected_text(&self) -> Option<&str> {
        if self.new_text_at.is_some() {
            return Some("");
        }
        if self.tool != Tool::Text {
            return None;
        }
        match self.doc.mark(self.selected?)? {
            Mark::Text { text, .. } => Some(text),
            _ => None,
        }
    }

    /// Where the text being edited is, in fractions of what is seen.
    #[must_use]
    pub fn text_frame(&self) -> Option<Rect> {
        let area = match self.new_text_at {
            Some(at) => self.text_area(at, "", self.letter_size(), self.doc.turns()),
            None if self.tool == Tool::Text => self.mark_area(self.selected?)?,
            None => return None,
        };
        Some(self.fraction_rect(area))
    }

    fn letter_size(&self) -> f32 {
        let style = self.styles[Slot::Text as usize];
        Slot::Text.width_for(style.size) * self.long_side()
    }

    pub(super) fn press_text(&mut self, p: Point) {
        let text_at = |e: &Self, i: usize| {
            matches!(e.doc.mark(i), Some(Mark::Text { .. }))
                && e.mark_area(i).is_some_and(|a| a.contains(p))
        };
        let hit = (0..self.doc.mark_count()).rev().find(|&i| text_at(self, i));
        if hit != self.selected || hit.is_none() {
            self.end_text();
        }
        // Leaving an empty text removes it, which moves the ones after it.
        let hit = hit.filter(|&i| text_at(self, i));
        self.select(hit);
        if hit.is_some() {
            self.grab(p);
        } else {
            self.new_text_at = Some(p);
        }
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
                color: self.styles[Slot::Text as usize].color,
                turns: self.doc.turns(),
            });
            self.changed();
            return;
        }
        let Some(index) = self.selected else { return };
        let Some(mut mark) = self.doc.mark(index).cloned() else {
            return;
        };
        if let Mark::Text { text: before, .. } = &mut mark
            && *before != text
        {
            *before = text;
            self.doc.replace(index, mark, false);
            self.changed();
        }
    }

    /// Done typing.
    pub fn end_text(&mut self) {
        if let Some(index) = self.selected
            && matches!(self.doc.mark(index), Some(Mark::Text { text, .. }) if text.is_empty())
        {
            self.doc.remove(index);
            self.changed();
        }
        self.forget();
    }

    /// Room for a line of text, at least a letter wide so that it can be hit.
    pub(super) fn text_area(&self, at: Point, text: &str, size: f32, turns: u8) -> Rect {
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
}
