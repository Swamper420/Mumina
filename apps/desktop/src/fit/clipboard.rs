//! Copying and pasting in text fields, with the keys and the right-click menu.
use super::*;
use slint::platform::Key;

fn press(screen: &Screen, keys: &[SharedString]) {
    for text in keys {
        let text = text.clone();
        screen.0.dispatch_event(WindowEvent::KeyPressed { text });
    }
    for text in keys.iter().rev() {
        let text = text.clone();
        screen.0.dispatch_event(WindowEvent::KeyReleased { text });
    }
    screen.settle();
}

fn click(screen: &Screen, x: f32, y: f32, button: PointerEventButton) {
    let position = LogicalPosition::new(x, y);
    for e in [
        WindowEvent::PointerMoved { position },
        WindowEvent::PointerPressed { position, button },
        WindowEvent::PointerReleased { position, button },
    ] {
        screen.0.dispatch_event(e);
    }
    screen.settle();
}

/// In the message box of a 760x500 window.
const BOX: (f32, f32) = (500., 487.);

fn message_box() -> (Screen, AppWindow) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_selected_channel(1);
    store.set_selected_channel_name("Lobby".into());
    screen.shot("edit-field", 760, 500);
    click(&screen, BOX.0, BOX.1, PointerEventButton::Left);
    (screen, ui)
}

#[test]
fn windows_shortcuts_reach_the_clipboard() {
    let (screen, ui) = message_box();
    let store = ui.global::<Store>();
    let (ctrl, shift) = (Key::Control.into(), Key::Shift.into());
    let ctrl = |key: SharedString| [SharedString::clone(&ctrl), key];
    let shift = |key: SharedString| [SharedString::clone(&shift), key];

    set_clipboard("one ");
    press(&screen, &shift(Key::Insert.into()));
    press(&screen, &ctrl("v".into()));
    assert_eq!(store.get_composer(), "one one ");

    press(&screen, &ctrl("a".into()));
    set_clipboard("");
    press(&screen, &ctrl(Key::Insert.into()));
    assert_eq!(clipboard(), "one one ");
    set_clipboard("");
    press(&screen, &shift(Key::Delete.into()));
    assert_eq!(
        (clipboard().as_str(), store.get_composer().as_str()),
        ("one one ", "")
    );

    // A picture or files are attached instead of the text that came with them.
    store.on_paste_attachment(|| true);
    press(&screen, &ctrl("v".into()));
    press(&screen, &shift(Key::Insert.into()));
    assert_eq!(store.get_composer(), "");
}

#[test]
fn the_right_click_menu_pastes() {
    let (screen, ui) = message_box();
    let store = ui.global::<Store>();
    let (asked, raise) = flag();
    store.on_paste_attachment(move || {
        raise();
        false
    });
    set_clipboard("from the menu");
    click(&screen, BOX.0, BOX.1, PointerEventButton::Right);
    screen.shot("edit-menu", 760, 500);
    // The menu has to fit above the lower edge; look for its Paste row.
    let pasted = (380..498).step_by(9).any(|y| {
        click(&screen, BOX.0, BOX.1, PointerEventButton::Right);
        click(&screen, BOX.0 + 30., y as f32, PointerEventButton::Left);
        store.get_composer() == "from the menu"
    });
    assert!(pasted && asked.get());
}
