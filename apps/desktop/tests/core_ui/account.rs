//! The Connect dialog's ways in, and the countdown of Link New Device.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mumina_desktop_ui::{AccountState, AppWindow, ConnectKind, ConnectState, SettingsState, Store};
use slint::platform::{self, Key, WindowEvent};
use slint::{ComponentHandle, PhysicalSize, SharedString};

use crate::harness::{headless, render, tap};

#[test]
fn the_connect_dialog_asks_for_what_each_link_needs() {
    let window = headless();
    let ui = AppWindow::new().unwrap();
    ui.global::<Store>().set_ready(true);
    let cs = ui.global::<ConnectState>();
    let connects = Rc::new(Cell::new(0));
    let count = connects.clone();
    cs.on_connect(move || count.set(count.get() + 1));
    let edits = Rc::new(Cell::new(0));
    let count = edits.clone();
    cs.on_address_edited(move || count.set(count.get() + 1));
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(760, 500));
    cs.set_open(true);
    render(&window);
    // The address field has the focus: Enter connects as soon as there is enough to go on.
    let enter = || {
        render(&window);
        let text: SharedString = Key::Return.into();
        window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        window.dispatch_event(WindowEvent::KeyReleased { text });
        platform::update_timers_and_animations();
        connects.replace(0)
    };

    assert_eq!(enter(), 0, "no address yet");
    window.dispatch_event(WindowEvent::KeyPressed { text: "a".into() });
    assert_eq!((cs.get_address().as_str(), edits.get()), ("a", 1));
    assert_eq!(enter(), 1, "a server that knows this device just connects");

    cs.set_kind(ConnectKind::Invite);
    cs.set_username("".into());
    assert_eq!(enter(), 0, "an invite needs a username");
    cs.set_username("nina".into());
    cs.set_display_name("Nina".into());
    assert_eq!(enter(), 1);
    // The server says the name is taken: nothing typed is lost, and another one is needed.
    cs.set_username_problem("@nina is already taken.".into());
    assert_eq!(enter(), 0);
    assert_eq!(
        (cs.get_username(), cs.get_display_name()),
        ("nina".into(), "Nina".into())
    );
    cs.set_username_problem("".into());
    assert_eq!(enter(), 1);

    cs.set_kind(ConnectKind::Pair);
    cs.set_username("".into());
    assert_eq!(enter(), 1, "a pairing link needs no names");

    cs.set_kind(ConnectKind::Server);
    cs.set_code("K7M9".into());
    cs.set_code_problem("A code has 8 letters and digits.".into());
    assert!(cs.get_can_connect(), "a hidden code field does not count");
    cs.set_show_code(true);
    assert!(!cs.get_can_connect());
    cs.set_code_problem("".into());
    assert!(cs.get_can_connect());
    cs.set_busy(true);
    assert!(!cs.get_can_connect());
}

#[test]
fn a_pairing_code_counts_down_and_can_be_renewed() {
    let window = headless();
    let ui = AppWindow::new().unwrap();
    let account = ui.global::<AccountState>();
    account.set_connected(true);
    account.set_username("nina".into());
    let log = Rc::new(RefCell::new(Vec::<String>::new()));
    let l = log.clone();
    account.on_copy(move |text| l.borrow_mut().push(text.into()));
    let l = log.clone();
    account.on_start_pairing(move || l.borrow_mut().push("new".into()));
    let l = log.clone();
    account.on_cancel_pairing(move || l.borrow_mut().push("cancel".into()));
    let settings = ui.global::<SettingsState>();
    settings.set_tab("account".into());
    settings.set_open(true);
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(760, 500));
    // Down the left edge of the buttons under the code.
    let press = || {
        for y in (230u16..440).step_by(8) {
            tap(&window, 225., y.into());
        }
        let mut pressed = log.take();
        pressed.dedup();
        pressed
    };
    assert_eq!(press(), ["new"]);

    account.set_pairing_code("K7M9-P4X2".into());
    let frame = |seconds| {
        account.set_pairing_seconds(seconds);
        render(&window);
        window.take_snapshot().unwrap().as_bytes().to_vec()
    };
    let first = frame(65);
    assert!(account.get_pairing_live());
    assert_eq!(account.get_pairing_clock(), "1:05");
    assert!(first != frame(64), "the time left is on screen");
    frame(9);
    assert_eq!(account.get_pairing_clock(), "0:09");
    assert_eq!(press(), ["K7M9-P4X2"]);

    frame(0);
    assert!(!account.get_pairing_live());
    assert_eq!(press(), ["new"], "an expired code is replaced");
}
