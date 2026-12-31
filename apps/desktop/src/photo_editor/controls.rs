//! The photo editor's tools, colours and sliders.

use std::rc::Rc;

use mumina_photo::{Editor, Look, Options, Point, Ratio, Tool};
use slint::{Color, ComponentHandle, Model, ModelRc, VecModel};

use super::{change, close, finish, keys, show_soon, show_text, with};
use crate::app::MainPresenter;
use crate::{PhotoEditState, PhotoTool};

/// Red first: it is what people mark things with.
pub(super) const COLORS: [[u8; 3]; 10] = [
    [0xe8, 0x1c, 0x23],
    [0xff, 0x8a, 0x1f],
    [0xff, 0xd4, 0x00],
    [0x2f, 0xb3, 0x44],
    [0x1f, 0xb8, 0xb0],
    [0x2b, 0x8c, 0xf0],
    [0x7a, 0x4d, 0xe0],
    [0xf0, 0x5a, 0xb4],
    [0xff, 0xff, 0xff],
    [0x10, 0x10, 0x10],
];
/// One row of colours that were mixed before.
const USED: usize = 5;
const RATIOS: [Ratio; 7] = [
    Ratio::Free,
    Ratio::Original,
    Ratio::Of(1, 1),
    Ratio::Of(4, 3),
    Ratio::Of(3, 4),
    Ratio::Of(16, 9),
    Ratio::Of(9, 16),
];

const TOOLS: [(PhotoTool, Tool); 13] = [
    (PhotoTool::Select, Tool::Select),
    (PhotoTool::Crop, Tool::Crop),
    (PhotoTool::Adjust, Tool::Adjust),
    (PhotoTool::Pen, Tool::Pen),
    (PhotoTool::Highlighter, Tool::Highlighter),
    (PhotoTool::Arrow, Tool::Arrow),
    (PhotoTool::Line, Tool::Line),
    (PhotoTool::Box, Tool::Box),
    (PhotoTool::Ellipse, Tool::Ellipse),
    (PhotoTool::Text, Tool::Text),
    (PhotoTool::Blur, Tool::Blur),
    (PhotoTool::BlackOut, Tool::BlackOut),
    (PhotoTool::Eraser, Tool::Eraser),
];

fn color([r, g, b]: [u8; 3]) -> Color {
    Color::from_rgb_u8(r, g, b)
}

fn bytes(color: Color) -> [u8; 3] {
    [color.red(), color.green(), color.blue()]
}

pub fn palette() -> ModelRc<Color> {
    ModelRc::new(VecModel::from(COLORS.map(color).to_vec()))
}

pub fn install(app: &Rc<MainPresenter>) {
    let state = app.ui.global::<PhotoEditState>();
    state.set_colors(palette());
    state.set_used_colors(ModelRc::new(VecModel::default()));
    state.set_keys(keys::rows());

    install_canvas(app, &state);
    install_choices(app, &state);
    let act = |act: fn(&mut Editor)| {
        let a = Rc::clone(app);
        move || {
            change(&a, act);
            show_text(&a);
        }
    };
    state.on_undo(act(Editor::undo));
    state.on_redo(act(Editor::redo));
    state.on_mirror(act(Editor::mirror));
    state.on_reset_crop(act(Editor::reset_crop));
    state.on_reset_zoom(act(Editor::reset_zoom));
    state.on_settle(act(Editor::settle));
    state.on_reset_look(act(|e| {
        e.settle();
        e.set_look(Look::default());
        e.settle();
    }));
    state.on_duplicate(act(Editor::duplicate));
    state.on_remove(act(Editor::remove));
    state.on_end_text(act(Editor::end_text));
    let a = Rc::clone(app);
    state.on_edit_text(move || edit_text(&a));
    let a = Rc::clone(app);
    state.on_turn(move |clockwise| {
        change(&a, |e| e.turn(clockwise));
        show_text(&a);
    });
    let a = Rc::clone(app);
    state.on_text_edited(move |text| change(&a, |e| e.set_text(&text)));
    let a = Rc::clone(app);
    state.on_key(move |text, control, shift, alt| keys::press(&a, &text, control, shift, alt));
    let a = Rc::clone(app);
    state.on_done(move || finish(&a));
    let a = Rc::clone(app);
    state.on_let_go(move || {
        let state = a.ui.global::<PhotoEditState>();
        if state.get_picking() {
            state.set_picking(false);
            return true;
        }
        let had = with(&a, |s| s.editor.deselect()).unwrap_or(false);
        super::show(&a);
        had
    });
    let a = Rc::clone(app);
    state.on_cancel(move || {
        let changed = with(&a, |s| !s.editor.document().looks_like(&s.before)).unwrap_or(false);
        let state = a.ui.global::<PhotoEditState>();
        if state.get_saving() {
        } else if changed {
            state.set_confirm_open(true);
        } else {
            close(&a);
        }
    });
    let a = Rc::clone(app);
    state.on_discard(move || close(&a));
}

fn install_canvas(app: &Rc<MainPresenter>, state: &PhotoEditState) {
    let a = Rc::clone(app);
    state.on_view_sized(move |w, h| {
        change(&a, |e| e.set_view(w.unsigned_abs(), h.unsigned_abs()));
    });
    let a = Rc::clone(app);
    state.on_press(move |x, y, sx, sy| {
        let at = Point::new(x, y);
        let state = a.ui.global::<PhotoEditState>();
        if state.get_picking() {
            state.set_picking(false);
            change(&a, |e| {
                let seen = e.color_at(at);
                e.set_color(seen);
                e.settle();
            });
            keep_color(&a);
            return;
        }
        change(&a, |e| e.press(at, Point::new(sx, sy)));
        show_text(&a);
    });
    let a = Rc::clone(app);
    state.on_double_press(move |_, _| edit_text(&a));
    let a = Rc::clone(app);
    state.on_drag(move |x, y, straight| {
        with(&a, |s| s.editor.drag(Point::new(x, y), straight));
        show_soon(&a);
    });
    let a = Rc::clone(app);
    state.on_release(move || change(&a, Editor::release));
    let a = Rc::clone(app);
    state.on_cancel_gesture(move || change(&a, Editor::cancel_gesture));
    let a = Rc::clone(app);
    state.on_zoom_by(move |factor, x, y| {
        with(&a, |s| s.editor.zoom_by(factor, Point::new(x, y)));
        show_soon(&a);
    });
    let a = Rc::clone(app);
    state.on_pan(move |x, y| {
        with(&a, |s| s.editor.pan(x, y));
        show_soon(&a);
    });
}

fn install_choices(app: &Rc<MainPresenter>, state: &PhotoEditState) {
    let a = Rc::clone(app);
    state.on_pick_tool(move |tool| pick_tool(&a, tool));
    let a = Rc::clone(app);
    state.on_pick_color(move |color| {
        with(&a, |s| s.editor.set_color(bytes(color)));
        show_soon(&a);
        // The field follows its knob at once.
        a.ui.global::<PhotoEditState>().set_color(color);
    });
    let a = Rc::clone(app);
    state.on_keep_color(move || {
        change(&a, Editor::settle);
        keep_color(&a);
    });
    let a = Rc::clone(app);
    state.on_enter_hex(move |text| {
        if let Some(color) = from_hex(&text) {
            change(&a, |e| {
                e.set_color(color);
                e.settle();
            });
            keep_color(&a);
        } else {
            // Back to what it was: a change of text that is none would not be noticed.
            let state = a.ui.global::<PhotoEditState>();
            let before = state.get_hex();
            state.set_hex(text);
            state.set_hex(before);
        }
    });
    let a = Rc::clone(app);
    state.on_take_color(move || {
        let state = a.ui.global::<PhotoEditState>();
        state.set_picking(!state.get_picking() && state.get_has_color());
        state.set_field_open(false);
    });
    let a = Rc::clone(app);
    state.on_pick_size(move |size| {
        with(&a, |s| s.editor.set_size(size));
        show_soon(&a);
        a.ui.global::<PhotoEditState>().set_size(size);
    });
    let a = Rc::clone(app);
    state.on_pick_filled(move |filled| change(&a, |e| e.set_filled(filled)));
    let a = Rc::clone(app);
    state.on_pick_ratio(move |i| {
        if let Some(&ratio) = usize::try_from(i).ok().and_then(|i| RATIOS.get(i)) {
            change(&a, |e| e.set_ratio(ratio));
        }
    });
    let a = Rc::clone(app);
    state.on_set_look(move |i, value| {
        let value = value.clamp(-100, 100) as i8;
        with(&a, |s| {
            let mut look = s.editor.document().look();
            match i {
                0 => look.brightness = value,
                1 => look.contrast = value,
                2 => look.saturation = value,
                _ => look.warmth = value,
            }
            s.editor.set_look(look);
        });
        show_soon(&a);
    });
}

pub(super) fn pick_tool(app: &Rc<MainPresenter>, tool: PhotoTool) {
    let state = app.ui.global::<PhotoEditState>();
    state.set_picking(false);
    state.set_field_open(false);
    if let Some((_, tool)) = TOOLS.into_iter().find(|(t, _)| *t == tool) {
        change(app, |e| e.set_tool(tool));
    }
    show_text(app);
}

/// Write on in the text that is selected.
fn edit_text(app: &Rc<MainPresenter>) {
    if with(app, |s| s.editor.edit_text()) == Some(true) {
        super::show(app);
        show_text(app);
    }
}

/// Offer a colour that was mixed again, unless it is there already.
fn keep_color(app: &MainPresenter) {
    let state = app.ui.global::<PhotoEditState>();
    let used = state.get_used_colors();
    let now = state.get_color();
    if COLORS.contains(&bytes(now)) || used.iter().any(|c| c == now) {
        return;
    }
    let colors: Vec<Color> = std::iter::once(now).chain(used.iter()).take(USED).collect();
    state.set_used_colors(ModelRc::new(VecModel::from(colors)));
}

/// `#e81c23`, `E81C23` or `#fff`.
fn from_hex(text: &str) -> Option<[u8; 3]> {
    let digits: Option<Vec<u8>> = text
        .trim()
        .trim_start_matches('#')
        .chars()
        .map(|c| c.to_digit(16).map(|d| d as u8))
        .collect();
    match *digits?.as_slice() {
        [r, g, b] => Some([r * 17, g * 17, b * 17]),
        [a, b, c, d, e, f] => Some([a * 16 + b, c * 16 + d, e * 16 + f]),
        _ => None,
    }
}

/// What is chosen, and what there is to choose.
pub(super) fn show(state: &PhotoEditState, e: &Editor) {
    if let Some((tool, _)) = TOOLS.into_iter().find(|(_, t)| *t == e.tool()) {
        state.set_tool(tool);
    }
    let Options { color, size, fill } = e.options();
    state.set_has_color(color);
    state.set_has_size(size);
    state.set_has_fill(fill);
    let [r, g, b] = e.color();
    state.set_color(self::color([r, g, b]));
    state.set_hex(format!("#{r:02X}{g:02X}{b:02X}").into());
    state.set_size(e.size());
    state.set_size_on_screen(e.size_on_screen());
    state.set_filled(e.filled());
    let ratio = RATIOS.iter().position(|&r| r == e.ratio());
    state.set_ratio(ratio.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1));
    let look = e.document().look();
    let look = [look.brightness, look.contrast, look.saturation, look.warmth];
    // The sliders hold on to their row.
    let rows = state.get_look();
    if rows.iter().ne(look.map(i32::from)) {
        for (i, v) in look.into_iter().enumerate() {
            rows.set_row_data(i, v.into());
        }
        if rows.iter().ne(look.map(i32::from)) {
            state.set_look(ModelRc::new(VecModel::from(look.map(i32::from).to_vec())));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_read_from_their_code() {
        assert_eq!(from_hex(" #E81c23 "), Some([0xe8, 0x1c, 0x23]));
        assert_eq!(from_hex("fff"), Some([255; 3]));
        assert_eq!(from_hex("#12345"), None);
        assert_eq!(from_hex("red"), None);
    }
}
