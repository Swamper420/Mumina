//! The games stay out of the main window: one Arcade button, and only in builds that have them.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mumina_desktop_ui::{AppWindow, MenuState, Store};
use slint::{ComponentHandle, PhysicalSize};

use crate::harness::{headless, tap};

#[test]
fn games_open_from_the_arcade_menu_only() {
    let window = headless();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_selected_channel(1);
    let menu_at = Rc::new(Cell::new(None));
    let at = menu_at.clone();
    store.on_open_arcade_menu(move |x, y| at.set(Some((x, y))));
    let opened = Rc::new(RefCell::new(Vec::new()));
    let log = opened.clone();
    store.on_open_arcade(move |game| log.borrow_mut().push(game));
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(760, 500));

    // The top row of the sidebar.
    let row = || {
        for x in (10u16..250).step_by(10) {
            tap(&window, x.into(), 49.);
        }
    };
    row();
    assert_eq!(menu_at.get(), None, "no Arcade without the games");
    store.set_arcade(true);
    row();
    let (x, y) = menu_at.get().expect("the Arcade button opens its menu");

    // The menu drops down from the button and lists each game once.
    let menu = ui.global::<MenuState>();
    menu.set_title("Arcade".into());
    menu.set_x(x);
    menu.set_y(y);
    for down in (2u16..110).step_by(4) {
        menu.set_kind(4);
        tap(&window, x + 40., y + f32::from(down));
    }
    opened.borrow_mut().dedup();
    assert_eq!(*opened.borrow(), [1, 2, 3]);
}
