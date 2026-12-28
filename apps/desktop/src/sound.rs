//! Thin Slint-to-core bridge for UI button and control sound effects.
//!
//! Each Slint window owns its own instance of the `UiSound` global; `wire` connects it to the
//! controller's lock-free `play_cue_now` so presses sound immediately without blocking the UI.
//! The game windows have a `UiSound` type of their own (`arcade::dress`).

use std::rc::Rc;

use mumina_client_core::{ClientController, SoundCue};

use crate::UiSound;
use crate::app::App;

/// Map a Slint `UiSound.play(id)` code to a typed `SoundCue`.
const fn cue_for_id(id: i32) -> Option<SoundCue> {
    match id {
        1 => Some(SoundCue::UiClick),
        2 => Some(SoundCue::UiPrimary),
        3 => Some(SoundCue::UiDanger),
        4 => Some(SoundCue::UiToggleOn),
        5 => Some(SoundCue::UiToggleOff),
        6 => Some(SoundCue::UiSelect),
        7 => Some(SoundCue::UiBack),
        _ => None,
    }
}

/// Play the sound of a control press.
pub fn play(ctrl: &ClientController, id: i32) {
    if let Some(cue) = cue_for_id(id) {
        ctrl.play_cue_now(cue);
    }
}

/// Wire one window's `UiSound` global to `app.ctrl.play_cue_now`.
pub fn wire(app: &Rc<App>, sound: &UiSound<'_>) {
    let ctrl = app.ctrl();
    sound.on_play(move |id| play(&ctrl, id));
}
