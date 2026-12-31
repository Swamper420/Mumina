//! The chat's notices: new messages while reading further up or in the pins, posts that didn't get
//! through, pictures on their way and older search hits. On the smallest window and on a phone.
use super::*;
use std::cell::RefCell;

fn row(i: usize) -> ChatRow {
    let body = format!("Message number {i}");
    ChatRow {
        id: i.to_string().into(),
        nickname: "Maximiliana Featherstonehaugh-Wo".into(),
        time: "20:11".into(),
        rich: crate::links::styled(&body),
        body: body.into(),
        header: true,
        invite: SharedString::new(),
        ..ChatRow::default()
    }
}

fn picture(i: usize, thumb_state: i32, collapsed: bool) -> ChatRow {
    ChatRow {
        att_kind: 1,
        att_name: "A long name of a picture from the weekend at the cabin.jpg".into(),
        att_size: "3.4 MiB".into(),
        att_media_id: i.to_string().into(),
        thumb: slint::Image::from_rgba8(slint::SharedPixelBuffer::new(320, 180)),
        thumb_state,
        thumb_width: 320,
        thumb_height: 180,
        collapsed,
        ..row(i)
    }
}

fn open(touch: bool) -> (Screen, AppWindow, (u32, u32)) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    let store = ui.global::<Store>();
    store.set_ready(true);
    store.set_connected(true);
    store.set_mobile_pane(1);
    store.set_selected_channel(1);
    store.set_selected_channel_name("Living room".into());
    ui.show().unwrap();
    // As in real life, the messages arrive in a window that is already there.
    let (w, h) = if touch { (390, 800) } else { (760, 500) };
    screen.0.set_size(PhysicalSize::new(w, h));
    screen.settle();
    screen.0.take_snapshot().unwrap();
    store.set_messages(model((0..40).map(row)));
    (screen, ui, (w, h))
}

fn new_messages(touch: bool) {
    let (screen, ui, (w, h)) = open(touch);
    let name = |name: &str| format!("chat-{name}{}", if touch { "-touch" } else { "" });
    let store = ui.global::<Store>();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let log = seen.clone();
    store.on_chat_at_bottom(move |id| log.borrow_mut().push(id.to_string()));
    screen.shot(&name("latest"), w, h);
    assert_eq!(seen.borrow().last().map(String::as_str), Some("39"));
    assert!(store.get_tail_visible());

    // Reading further up: nothing that arrives there has been seen.
    let position = LogicalPosition::new(w as f32 - 100., h as f32 / 2.);
    for _ in 0..8 {
        screen.0.dispatch_event(WindowEvent::PointerScrolled {
            position,
            delta_x: 0.,
            delta_y: 60.,
        });
        screen.settle();
    }
    seen.borrow_mut().clear();
    store.set_messages(model((0..42).map(|i| ChatRow {
        unread_divider: i == 40,
        ..row(i)
    })));
    store.set_new_messages(2);
    screen.shot(&name("new-messages"), w, h);
    assert!(!store.get_tail_visible());
    assert!(seen.borrow().is_empty());

    let (cleared, raise) = flag();
    store.on_clear_unread_divider(raise);
    let pill = (w as i32 / 2, w as i32 - 40);
    let area = (h as i32 / 2, h as i32 - 60);
    assert!(screen.reaches(&cleared, pill, area));
    store.set_new_messages(0);
    screen.shot(&name("jumped"), w, h);
    assert_eq!(seen.borrow().last().map(String::as_str), Some("41"));

    // The pins are not the conversation, even when their end is on screen.
    seen.borrow_mut().clear();
    store.set_showing_pins(true);
    store.set_messages(model((0..2).map(row)));
    store.set_new_messages(1);
    screen.shot(&name("pins"), w, h);
    assert!(!store.get_tail_visible());
    assert!(seen.borrow().is_empty());
    let (latest, raise) = flag();
    store.on_latest(raise);
    assert!(screen.reaches(&latest, pill, area));

    // Neither is anything behind another window.
    store.set_showing_pins(false);
    store.set_new_messages(0);
    screen.shot(&name("back"), w, h);
    assert!(store.get_tail_visible());
    store.set_focused(false);
    screen.shot(&name("unfocused"), w, h);
    assert!(!store.get_tail_visible());
}

#[test]
fn new_messages_wait_until_they_are_on_screen() {
    new_messages(false);
}

#[test]
fn new_messages_wait_until_they_are_on_screen_on_a_phone() {
    new_messages(true);
}

fn undelivered(touch: bool) {
    let (screen, ui, (w, h)) = open(touch);
    let store = ui.global::<Store>();
    store.set_delivery_failed(true);
    store.set_failed_post_label(
        "Upload stopped (1/2 files) · The server closed the connection".into(),
    );
    store.set_composer("A newer draft".into());
    let (retried, raise) = flag();
    store.on_retry_post(raise);
    let (dismissed, raise) = flag();
    store.on_discard_post(raise);
    screen.shot(
        if touch {
            "chat-undelivered-touch"
        } else {
            "chat-undelivered"
        },
        w,
        h,
    );
    let bottom = (h as i32 - 230, h as i32 - 30);
    let right = (w as i32 - 200, w as i32 - 5);
    assert!(screen.reaches(&dismissed, right, bottom));
    assert!(screen.reaches(&retried, right, bottom));
}

#[test]
fn an_undelivered_post_can_be_retried_or_dismissed() {
    undelivered(false);
}

#[test]
fn an_undelivered_post_can_be_retried_or_dismissed_on_a_phone() {
    undelivered(true);
}

fn pictures(touch: bool) {
    let (screen, ui, (w, h)) = open(touch);
    let store = ui.global::<Store>();
    let wanted = Rc::new(RefCell::new(Vec::new()));
    let log = wanted.clone();
    store.on_want_chat_thumb(move |id| log.borrow_mut().push(id.to_string()));
    let rows = [(1, false), (3, false), (2, false), (1, true)];
    let rows = rows.iter().enumerate();
    store.set_messages(model(
        rows.map(|(i, &(state, collapsed))| picture(i, state, collapsed)),
    ));
    let name = if touch {
        "chat-pictures-touch"
    } else {
        "chat-pictures"
    };
    screen.shot(name, w, h);
    // Failed, finished and collapsed ones aren't fetched.
    assert!(wanted.borrow().iter().all(|id| id == "0"), "{wanted:?}");
    assert!(!touch || !wanted.borrow().is_empty());
}

#[test]
fn only_missing_pictures_are_fetched() {
    pictures(false);
}

#[test]
fn only_missing_pictures_are_fetched_on_a_phone() {
    pictures(true);
}

fn older_hits(touch: bool) {
    let (screen, ui, (w, h)) = open(touch);
    let store = ui.global::<Store>();
    store.set_search_open(true);
    store.set_search_query("message".into());
    store.set_remote_results(true);
    store.set_has_more(true);
    let (loaded, raise) = flag();
    store.on_load_all(raise);
    screen.shot(
        if touch {
            "chat-older-hits-touch"
        } else {
            "chat-older-hits"
        },
        w,
        h,
    );
    // Only that button: "Latest" is right below it and leaves the results.
    let (x, y) = if touch {
        ((340, 385), (95, 122))
    } else {
        ((665, 730), (68, 92))
    };
    assert!(screen.reaches(&loaded, x, y));
}

#[test]
fn older_search_hits_can_be_loaded() {
    older_hits(false);
}

#[test]
fn older_search_hits_can_be_loaded_on_a_phone() {
    older_hits(true);
}

#[test]
fn a_message_can_be_copied_from_its_hover_buttons() {
    let (screen, ui, (w, h)) = open(false);
    let store = ui.global::<Store>();
    let (copied, raise) = flag();
    store.on_copy_text(move |text| {
        assert!(text.starts_with("Message number"));
        raise();
    });
    let position = LogicalPosition::new(500., 300.);
    screen
        .0
        .dispatch_event(WindowEvent::PointerMoved { position });
    screen.shot("chat-hover", w, h);
    assert!((580..750).step_by(8).any(|x| {
        let row = (280, 320);
        screen.reaches(&copied, (x, x + 1), row)
    }));
}
