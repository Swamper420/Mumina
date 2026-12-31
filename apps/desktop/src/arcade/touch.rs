//! All fingers on a phone. Slint follows one, so a window of the system's own over the game takes
//! the touches (`GameTouch.java`).

use std::cell::Cell;

use mumina_arcade_client::mumina_arcade::abi::PointerKind;

thread_local! {
    /// The number of the game they are for.
    static GAME: Cell<Option<u64>> = const { Cell::new(None) };
}

/// Send the fingers to a game, or to the app again.
pub(super) fn set(game: Option<u64>) {
    if GAME.replace(game).is_some() != game.is_some() {
        crate::android::catch_touches(game.is_some());
    }
}

/// A finger did something, in pixels of the main window.
pub fn on_touch(finger: i32, kind: i32, x: f32, y: f32) {
    let kind = match kind {
        0 => PointerKind::Down,
        1 => PointerKind::Up,
        2 => PointerKind::Move,
        _ => PointerKind::Gone,
    };
    let Some(game) = GAME.get().and_then(super::game::find) else {
        return;
    };
    game.touched(u32::try_from(finger).unwrap_or_default(), kind, x, y);
}
