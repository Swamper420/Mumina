//! Choosing what stays of a video: undo, the picture on screen, and the keys.

use std::rc::Rc;

use slint::platform::Key;
use slint::{ComponentHandle, ModelRc, SharedString};

use super::show;
use crate::app::MainPresenter;
use crate::{KeyRow, VideoEditState};

/// Everything that can be chosen, as it is on screen.
#[derive(Clone, PartialEq)]
pub struct Choice {
    start: f32,
    end: f32,
    size: i32,
    limit: SharedString,
    quality: i32,
    sound: bool,
    compatible: bool,
}

impl Choice {
    pub fn read(state: &VideoEditState) -> Self {
        Self {
            start: state.get_start(),
            end: state.get_end(),
            size: state.get_size_index(),
            limit: state.get_limit_mb(),
            quality: state.get_quality(),
            sound: state.get_sound(),
            compatible: state.get_compatible(),
        }
    }

    fn write(self, state: &VideoEditState) {
        state.set_start(self.start);
        state.set_end(self.end);
        state.set_size_index(self.size);
        state.set_limit_mb(self.limit);
        state.set_quality(self.quality);
        state.set_sound(self.sound);
        state.set_compatible(self.compatible);
    }
}

pub fn install(app: &Rc<MainPresenter>) {
    let state = app.ui.global::<VideoEditState>();
    state.set_keys(rows());
    let act = |act: fn(&MainPresenter)| {
        let a = Rc::clone(app);
        move || act(&a)
    };
    state.on_settle(act(settle));
    state.on_undo(act(|app| step(app, false)));
    state.on_redo(act(|app| step(app, true)));
    state.on_start_here(act(|app| cut_here(app, true)));
    state.on_end_here(act(|app| cut_here(app, false)));
    let a = Rc::clone(app);
    state.on_step(move |pictures| {
        let ms = {
            let st = a.model.st.borrow();
            let s = st.media.video_editor.as_ref();
            s.map_or(40.0, |s| picture_ms(s.video.source.fps_milli))
        };
        #[allow(clippy::cast_precision_loss)] // A handful of pictures.
        look(&a, pictures as f32 * ms);
    });
    let a = Rc::clone(app);
    state.on_key(move |text, control, shift, alt| press(&a, &text, control, shift, alt));
}

fn rows() -> ModelRc<KeyRow> {
    crate::editors::key_rows(&[
        ("Space or K", "Play and pause"),
        ("I", "Start at this picture"),
        ("O", "End at this picture"),
        (", and .", "One picture back, on"),
        ("Left, Right", "One second back, on"),
        ("Shift+arrow", "Five seconds back, on"),
        ("Home, End", "Go to the start, the end"),
        ("M", "Remove or keep the sound"),
        ("Ctrl+Z", "Undo"),
        ("Ctrl+Y", "Redo (or Ctrl+Shift+Z)"),
        ("Ctrl+Enter", "Done (or Ctrl+S)"),
        ("Esc", "Leave"),
    ])
}

/// How long one picture is shown.
fn picture_ms(fps_milli: u32) -> f32 {
    1_000_000.0 / fps_milli.clamp(1_000, 240_000) as f32
}

/// What was chosen is a step for undo.
fn settle(app: &MainPresenter) {
    let state = app.ui.global::<VideoEditState>();
    if let Some(s) = &mut app.model.st.borrow_mut().media.video_editor {
        s.history.record(Choice::read(&state));
        state.set_can_undo(s.history.can_undo());
        state.set_can_redo(s.history.can_redo());
    }
}

fn step(app: &MainPresenter, forward: bool) {
    // Something may still be held or typed.
    settle(app);
    let state = app.ui.global::<VideoEditState>();
    {
        let mut st = app.model.st.borrow_mut();
        let Some(s) = &mut st.media.video_editor else {
            return;
        };
        let choice = if forward {
            s.history.redo()
        } else {
            s.history.undo()
        };
        let Some(choice) = choice else { return };
        choice.write(&state);
        state.set_can_undo(s.history.can_undo());
        state.set_can_redo(s.history.can_redo());
    }
    show(app);
}

/// What stays starts, or ends, at the picture on screen. If that is past the other end, the
/// other end gives way.
fn cut_here(app: &MainPresenter, start: bool) {
    let state = app.ui.global::<VideoEditState>();
    let (whole, least) = (state.get_duration(), state.get_least());
    let at = state.get_position();
    let (start, end) = if start {
        let end = state.get_end();
        let at = at.min(whole - least).max(0.0);
        (at, if at + least > end { whole } else { end })
    } else {
        let start = state.get_start();
        let at = at.max(least).min(whole);
        (if at - least < start { 0.0 } else { start }, at)
    };
    state.set_start(start);
    state.set_end(end);
    show(app);
    settle(app);
}

/// Look at another place, this far away.
fn look(app: &MainPresenter, by: f32) {
    let state = app.ui.global::<VideoEditState>();
    go(app, state.get_position() + by);
}

fn go(app: &MainPresenter, to: f32) {
    let state = app.ui.global::<VideoEditState>();
    state.invoke_seek(to.clamp(0.0, state.get_duration()));
}

fn press(app: &Rc<MainPresenter>, text: &str, control: bool, shift: bool, alt: bool) -> bool {
    let state = app.ui.global::<VideoEditState>();
    if state.get_keys_open() {
        if text == "?" {
            state.set_keys_open(false);
        }
        return text != SharedString::from(Key::Escape).as_str();
    }
    let mut letters = text.chars().flat_map(char::to_lowercase);
    let (Some(key), None) = (letters.next(), letters.next()) else {
        return false;
    };
    let is = |k: Key| char::from(k) == key;
    if alt {
        return false;
    }
    if control {
        match key {
            'z' if shift => step(app, true),
            'z' => step(app, false),
            'y' => step(app, true),
            _ if key == 's' || is(Key::Return) => {
                if !state.get_loading() && state.get_problem().is_empty() {
                    state.invoke_done();
                }
            }
            _ => return false,
        }
        return true;
    }
    if key == '?' {
        state.set_keys_open(true);
        return true;
    }
    if state.get_loading() || (key != ' ' && crate::window::belongs_to_voice(app, text)) {
        return false;
    }
    let second = if shift { 5_000.0 } else { 1_000.0 };
    match key {
        ' ' | 'k' => state.invoke_play_pause(),
        'i' => cut_here(app, true),
        'o' => cut_here(app, false),
        ',' => state.invoke_step(-1),
        '.' => state.invoke_step(1),
        'm' if state.get_has_sound() => {
            state.set_sound(!state.get_sound());
            show(app);
            settle(app);
        }
        _ if is(Key::LeftArrow) => look(app, -second),
        _ if is(Key::RightArrow) => look(app, second),
        _ if is(Key::Home) => go(app, state.get_start()),
        _ if is(Key::End) => go(app, state.get_end()),
        _ => return false,
    }
    true
}
