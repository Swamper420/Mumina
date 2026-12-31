//! The games stay out of the way: one Arcade button, and only where the server has an arcade.
use std::cell::Cell;
use std::rc::Rc;

use mumina_desktop_ui::{AppWindow, GamePhase, GameState, Store, Theme};
use slint::platform::{Key, WindowEvent};
use slint::{ComponentHandle, PhysicalSize, SharedString};

use crate::harness::{headless, tap};

#[test]
fn the_arcade_has_one_button() {
    let window = headless();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_selected_channel(1);
    let opened = Rc::new(Cell::new(0));
    let count = Rc::clone(&opened);
    store.on_open_arcade(move || count.set(count.get() + 1));
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(760, 500));

    // The top row of the sidebar.
    let row = || {
        for x in (10u16..250).step_by(10) {
            tap(&window, x.into(), 49.);
        }
    };
    row();
    assert_eq!(opened.get(), 0, "no Arcade on a server without one");
    store.set_arcade(true);
    row();
    assert!(opened.get() > 0);
}

#[test]
fn a_game_on_a_phone_gets_keys_and_fingers() {
    let window = headless();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(true);
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(390, 800));
    let game = ui.global::<GameState>();
    let heard = Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = Rc::clone(&heard);
    game.on_key(move |text, down, _| log.borrow_mut().push(format!("{text} {down}")));
    let log = Rc::clone(&heard);
    game.on_pointer(move |_, kind, x, y, _| {
        if kind < 2 {
            log.borrow_mut().push(format!("{kind} at {x} {y}"));
        }
    });
    let log = Rc::clone(&heard);
    game.on_typed(move |field| log.borrow_mut().push(format!("typed {field}")));
    game.set_phase(GamePhase::Running);
    tap(&window, 100., 200.);
    let press = |text: SharedString| {
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
    };
    press("w".into());
    press(Key::Escape.into());
    assert_eq!(
        *heard.borrow(),
        [
            "0 at 100 200",
            "1 at 100 200",
            "w true",
            "w false",
            "\u{1b} true",
            "\u{1b} false"
        ]
    );
    // The keyboard on the screen types into a hidden field that always holds one dash.
    heard.borrow_mut().clear();
    game.set_typing(true);
    slint::platform::update_timers_and_animations();
    press("h".into());
    press("i".into());
    press(Key::Backspace.into());
    assert_eq!(*heard.borrow(), ["typed -h", "typed -i", "typed "]);
}
