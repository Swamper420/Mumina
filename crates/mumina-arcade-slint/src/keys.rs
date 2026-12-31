//! Keys from the names games know to the codes Slint knows.

use slint::SharedString;
use slint::platform::Key;

pub(crate) fn to_slint(key: &str, text: &str) -> SharedString {
    if !text.is_empty() {
        return text.into();
    }
    let special = match key {
        "ArrowUp" => Key::UpArrow,
        "ArrowDown" => Key::DownArrow,
        "ArrowLeft" => Key::LeftArrow,
        "ArrowRight" => Key::RightArrow,
        "Enter" => Key::Return,
        "Escape" => Key::Escape,
        "Backspace" => Key::Backspace,
        "Delete" => Key::Delete,
        "Tab" => Key::Tab,
        "Shift" => Key::Shift,
        "Control" => Key::Control,
        "Alt" => Key::Alt,
        "AltGraph" => Key::AltGr,
        "Space" => Key::Space,
        "Home" => Key::Home,
        "End" => Key::End,
        "PageUp" => Key::PageUp,
        "PageDown" => Key::PageDown,
        "Insert" => Key::Insert,
        "F1" => Key::F1,
        "F2" => Key::F2,
        "F3" => Key::F3,
        "F4" => Key::F4,
        "F5" => Key::F5,
        "F6" => Key::F6,
        "F7" => Key::F7,
        "F8" => Key::F8,
        "F9" => Key::F9,
        "F10" => Key::F10,
        "F11" => Key::F11,
        "F12" => Key::F12,
        // A letter without text: with Control, or let go.
        other => return other.into(),
    };
    special.into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typed_text_wins_over_the_key() {
        assert_eq!(to_slint("a", "A"), "A");
        assert_eq!(to_slint("c", ""), "c");
        assert_eq!(to_slint("Enter", ""), SharedString::from(Key::Return));
    }
}
