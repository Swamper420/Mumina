//! Keys as games know them: named like in a browser, and a letter by itself in lower case.

use mumina_arcade_client::mumina_arcade::abi::ClientEvent;
use slint::platform::Key;

const NAMED: [(Key, &str); 34] = [
    (Key::UpArrow, "ArrowUp"),
    (Key::DownArrow, "ArrowDown"),
    (Key::LeftArrow, "ArrowLeft"),
    (Key::RightArrow, "ArrowRight"),
    (Key::Return, "Enter"),
    (Key::Escape, "Escape"),
    (Key::Backspace, "Backspace"),
    (Key::Delete, "Delete"),
    (Key::Tab, "Tab"),
    (Key::Backtab, "Tab"),
    (Key::Shift, "Shift"),
    (Key::ShiftR, "Shift"),
    (Key::Control, "Control"),
    (Key::ControlR, "Control"),
    (Key::Alt, "Alt"),
    (Key::AltGr, "AltGraph"),
    (Key::Space, "Space"),
    (Key::Home, "Home"),
    (Key::End, "End"),
    (Key::PageUp, "PageUp"),
    (Key::PageDown, "PageDown"),
    (Key::Insert, "Insert"),
    (Key::F1, "F1"),
    (Key::F2, "F2"),
    (Key::F3, "F3"),
    (Key::F4, "F4"),
    (Key::F5, "F5"),
    (Key::F6, "F6"),
    (Key::F7, "F7"),
    (Key::F8, "F8"),
    (Key::F9, "F9"),
    (Key::F10, "F10"),
    (Key::F11, "F11"),
    (Key::F12, "F12"),
];

/// A key as Slint reports it, or nothing for one that games don't know.
pub(super) fn from_slint(text: &str, down: bool, repeat: bool) -> Option<ClientEvent> {
    let code = text.chars().next()?;
    let named = NAMED
        .iter()
        .find(|(key, _)| char::from(*key) == code);
    let types = !code.is_control() && !('\u{E000}'..='\u{F8FF}').contains(&code);
    let key = match named {
        Some((_, name)) => (*name).to_owned(),
        None if types => text.to_lowercase(),
        None => return None,
    };
    Some(ClientEvent::Key {
        down,
        repeat,
        key,
        text: if down && types {
            text.into()
        } else {
            String::new()
        },
    })
}

/// What was typed into the hidden field that holds one dash: a press and a release for every
/// letter, or for Backspace when the dash is gone.
pub(super) fn typed(field: &str) -> Vec<ClientEvent> {
    let keys = match field.strip_prefix('-') {
        Some(typed) => typed.to_owned(),
        None if field.is_empty() => "\u{8}".to_owned(),
        None => field.to_owned(),
    };
    let presses = keys.chars().flat_map(|key| {
        let key = key.to_string();
        [
            from_slint(&key, true, false),
            from_slint(&key, false, false),
        ]
    });
    presses.flatten().collect()
}

/// A key as the window system reports it. Slint would give another name on release when Shift
/// was let go first.
#[cfg(not(target_os = "android"))]
pub(super) fn from_winit(event: &slint::winit_030::winit::event::KeyEvent) -> Option<ClientEvent> {
    use slint::winit_030::winit::event::ElementState;
    use slint::winit_030::winit::keyboard::Key;
    use slint::winit_030::winit::platform::modifier_supplement::KeyEventExtModifierSupplement;

    let down = event.state == ElementState::Pressed;
    let key = match event.key_without_modifiers() {
        Key::Named(name) => format!("{name:?}"),
        Key::Character(letter) if letter == " " => "Space".into(),
        Key::Character(letter) => letter.to_lowercase(),
        Key::Unidentified(_) | Key::Dead(_) => return None,
    };
    let text = event.text.as_deref().filter(|_| down);
    let text = text.filter(|text| !text.chars().any(char::is_control));
    Some(ClientEvent::Key {
        down,
        repeat: event.repeat,
        key,
        text: text.unwrap_or_default().into(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(event: Option<ClientEvent>) -> (String, String) {
        match event {
            Some(ClientEvent::Key { key, text, .. }) => (key, text),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn keys_have_names_and_letters_are_small() {
        let up = slint::SharedString::from(Key::UpArrow);
        assert_eq!(
            key(from_slint(&up, true, false)),
            ("ArrowUp".into(), String::new())
        );
        assert_eq!(key(from_slint("A", true, false)), ("a".into(), "A".into()));
        assert_eq!(
            key(from_slint(" ", true, false)),
            ("Space".into(), " ".into())
        );
        assert_eq!(
            key(from_slint("A", false, false)),
            ("a".into(), String::new())
        );
        assert_eq!(from_slint("\u{F8FE}", true, false), None);
    }

    #[test]
    fn the_keyboard_on_the_screen_types_and_deletes() {
        let names = |field| {
            typed(field)
                .into_iter()
                .map(|e| key(Some(e)).0)
                .collect::<Vec<_>>()
        };
        assert_eq!(names("-hi"), ["h", "h", "i", "i"]);
        assert_eq!(names(""), ["Backspace", "Backspace"]);
        assert_eq!(names("-\n"), ["Enter", "Enter"]);
        assert!(names("-").is_empty());
    }
}
