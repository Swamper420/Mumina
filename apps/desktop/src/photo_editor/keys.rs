//! The photo editor's keys.

use std::rc::Rc;

use mumina_photo::Point;
use slint::platform::Key;
use slint::{ComponentHandle, ModelRc, SharedString};

use super::controls::{COLORS, pick_tool};
use super::{change, show_text, with};
use crate::app::MainPresenter;
use crate::{KeyRow, PhotoEditState, PhotoTool};

const TOOLS: [(char, PhotoTool); 13] = [
    ('v', PhotoTool::Select),
    ('c', PhotoTool::Crop),
    ('j', PhotoTool::Adjust),
    ('p', PhotoTool::Pen),
    ('h', PhotoTool::Highlighter),
    ('t', PhotoTool::Text),
    ('a', PhotoTool::Arrow),
    ('l', PhotoTool::Line),
    ('b', PhotoTool::Box),
    ('o', PhotoTool::Ellipse),
    ('u', PhotoTool::Blur),
    ('x', PhotoTool::BlackOut),
    ('e', PhotoTool::Eraser),
];
const MIDDLE: Point = Point::new(0.5, 0.5);

pub fn rows() -> ModelRc<KeyRow> {
    let rows = [
        ("Ctrl+Z", "Undo"),
        ("Ctrl+Y", "Redo (or Ctrl+Shift+Z)"),
        ("Ctrl+Enter", "Done (or Ctrl+S)"),
        ("Esc", "One step back, then leave"),
        ("V C J", "Select, crop, adjust"),
        ("P H T", "Draw, highlight, text"),
        ("A L B O", "Arrow, line, box, circle"),
        ("U X E", "Blur, black out, eraser"),
        ("1 to 9, 0", "Colours"),
        ("I", "Take a colour from the photo"),
        ("+ and −", "Thicker and thinner"),
        ("Shift", "Straight lines, squares"),
        ("Arrow keys", "Move the selected thing"),
        ("Ctrl+D", "Copy the selected thing"),
        ("Delete", "Remove the selected thing"),
        ("Double-click", "Change a selected text"),
        ("R, Shift+R", "Turn right, left"),
        ("F", "Mirror"),
        ("Ctrl + and −", "Zoom (or the wheel)"),
        ("Ctrl+0", "See all of it"),
    ];
    crate::editors::key_rows(&rows)
}

/// Whether it was a shortcut.
pub fn press(app: &Rc<MainPresenter>, text: &str, control: bool, shift: bool, alt: bool) -> bool {
    let state = app.ui.global::<PhotoEditState>();
    if state.get_keys_open() {
        if text == "?" {
            state.set_keys_open(false);
        }
        return text != SharedString::from(Key::Escape).as_str();
    }
    if state.get_loading() || state.get_saving() || !state.get_error().is_empty() {
        return false;
    }
    let mut letters = text.chars().flat_map(char::to_lowercase);
    let (Some(key), None) = (letters.next(), letters.next()) else {
        return false;
    };
    // With AltGr, `[` arrives with Control and Alt.
    if control && !alt {
        return with_control(app, &state, key, shift);
    }
    if alt && !matches!(key, '[' | ']') || crate::window::belongs_to_voice(app, text) {
        return false;
    }
    if let Some((_, tool)) = TOOLS.into_iter().find(|(k, _)| *k == key) {
        if tool != PhotoTool::Text || state.get_can_write() {
            pick_tool(app, tool);
        }
        return true;
    }
    let step = if shift { 10.0 } else { 1.0 };
    let is = |k: Key| char::from(k) == key;
    match key {
        '?' => state.set_keys_open(true),
        'i' => state.invoke_take_color(),
        'r' => state.invoke_turn(!shift),
        'f' => state.invoke_mirror(),
        '+' | ']' => resize(app, 0.05),
        '-' | '[' => resize(app, -0.05),
        '0'..='9' => {
            // In the order of the keys: 0 comes last.
            let i = (key as usize - '0' as usize + 9) % 10;
            if state.get_has_color() {
                change(app, |e| {
                    e.settle();
                    e.set_color(COLORS[i]);
                    e.settle();
                });
            }
        }
        _ if is(Key::Delete) || is(Key::Backspace) => {
            if !state.get_has_selection() {
                return false;
            }
            state.invoke_remove();
        }
        _ if is(Key::LeftArrow) => arrow(app, -step, 0.0),
        _ if is(Key::RightArrow) => arrow(app, step, 0.0),
        _ if is(Key::UpArrow) => arrow(app, 0.0, -step),
        _ if is(Key::DownArrow) => arrow(app, 0.0, step),
        _ => return false,
    }
    true
}

fn with_control(app: &Rc<MainPresenter>, state: &PhotoEditState, key: char, shift: bool) -> bool {
    match key {
        'z' if shift => state.invoke_redo(),
        'z' => state.invoke_undo(),
        'y' => state.invoke_redo(),
        'd' => state.invoke_duplicate(),
        '+' | '=' => change(app, |e| e.zoom_by(1.25, MIDDLE)),
        '-' => change(app, |e| e.zoom_by(0.8, MIDDLE)),
        '0' => state.invoke_reset_zoom(),
        's' => state.invoke_done(),
        _ if key == char::from(Key::Return) => state.invoke_done(),
        _ => return false,
    }
    show_text(app);
    true
}

/// Moves what is selected, or else the part that is seen.
fn arrow(app: &Rc<MainPresenter>, x: f32, y: f32) {
    change(app, |e| {
        if e.selected().is_some() {
            e.nudge(x, y);
        } else {
            e.pan(-x * 0.05, -y * 0.05);
        }
    });
}

fn resize(app: &Rc<MainPresenter>, by: f32) {
    if with(app, |s| s.editor.options().size) == Some(true) {
        change(app, |e| {
            let size = e.size() + by;
            e.set_size(size);
        });
    }
}
