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
        let row = (220, 340);
        screen.reaches(&copied, (x, x + 1), row)
    }));
}

fn scroll(screen: &Screen, (w, h): (u32, u32), delta_y: f32) {
    screen.0.dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(w as f32 - 100., h as f32 / 2.),
        delta_x: 0.,
        delta_y,
    });
    screen.settle();
}

/// Two people take turns, with many short messages each: whoever wrote what is at the top edge
/// has to be next to it, however far their first message is gone.
fn sender_follows(touch: bool, width: u32) {
    let (screen, ui, (_, h)) = open(touch);
    let paint = |r, g, b| {
        let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(48, 48);
        pixels
            .make_mut_slice()
            .fill(slint::Rgba8Pixel::new(r, g, b, 255));
        slint::Image::from_rgba8(pixels)
    };
    let faces = [paint(255, 0, 0), paint(0, 255, 0)];
    let (each, count) = (9, 90);
    ui.global::<Store>().set_messages(model((0..count).map(|i| {
        ChatRow {
            author: "Maximiliana (you)".into(),
            avatar: faces[i / each % 2].clone(),
            header: i % each == 0,
            day: if i == 45 { "Yesterday" } else { "" }.into(),
            pinned: i == 36,
            reply: if i % 7 == 3 {
                "\u{21a9} Sam \u{b7} What was it?"
            } else {
                ""
            }
            .into(),
            ..row(i)
        }
    })));
    let name = format!("chat-sender-{width}{}", if touch { "-touch" } else { "" });
    screen.shot(&name, width, h);
    // The height of each face in the column of the avatars, from the top edge of the list.
    let top = if touch { 45 } else { 71 };
    let left = if touch { 16 } else { 270 };
    for step in 0..40 {
        scroll(&screen, (width, h), 33.);
        let frame = screen.shot(&format!("{name}-{step:02}"), width, h);
        let tall = |channel: usize| {
            let is_face = |y: u32| {
                (left..left + 60).any(|x| {
                    let p = &frame[((y * width + x) * 4) as usize..][..3];
                    (0..3).all(|c| if c == channel { p[c] > 200 } else { p[c] < 60 })
                })
            };
            (top..top + 130).filter(|&y| is_face(y)).count()
        };
        // Somebody is always there, at least with half a face while the next one pushes them out,
        // which may have the line of a new day above it.
        assert!(tall(0) + tall(1) > 18, "{name}: nobody at step {step}");
    }
}

#[test]
fn the_sender_follows_their_messages() {
    sender_follows(false, 760);
}

#[test]
fn the_sender_follows_their_messages_in_a_wide_window() {
    sender_follows(false, 1100);
}

#[test]
fn the_sender_follows_their_messages_on_a_phone() {
    sender_follows(true, 390);
}

#[test]
fn page_up_scrolls_the_chat_from_the_message_box() {
    let (screen, ui, (w, h)) = open(false);
    let store = ui.global::<Store>();
    screen.shot("chat-page-end", w, h);
    assert!(store.get_tail_visible());
    store.set_composer_focus(store.get_composer_focus() + 1);
    screen.settle();
    let press = |key: slint::platform::Key| {
        let text = SharedString::from(key);
        screen
            .0
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        screen.0.dispatch_event(WindowEvent::KeyReleased { text });
    };
    press(slint::platform::Key::PageUp);
    screen.shot("chat-page-up", w, h);
    assert!(!store.get_tail_visible());
    press(slint::platform::Key::PageDown);
    screen.shot("chat-page-down", w, h);
    assert!(store.get_tail_visible());
}

#[test]
fn clicking_the_sender_mentions_them() {
    let (screen, ui, (w, h)) = open(false);
    let store = ui.global::<Store>();
    let (mentioned, raise) = flag();
    store.on_tag_message(move |_| raise());
    screen.shot("chat-sender-click", w, h);
    assert!(screen.reaches(&mentioned, (290, 300), (150, 400)));
    let text = store.get_composer();
    assert!(text.contains("@Maximiliana"), "{text}");
}

/// Jumping there creates the rows anew, unlike scrolling.
#[test]
fn a_jump_leaves_no_sender_on_top_of_the_next() {
    let (screen, ui, (_, h)) = open(false);
    let red = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        &[255, 0, 0, 255].repeat(48 * 48),
        48,
        48,
    );
    let store = ui.global::<Store>();
    for (tall, w) in (0..12).flat_map(|tall| [(tall, 760), (tall, 1100)]) {
        store.set_messages(model((0..8).map(|i| ChatRow {
            avatar: slint::Image::from_rgba8(red.clone()),
            reply: if i > 7 - tall % 6 { "\u{21a9} Sam" } else { "" }.into(),
            pinned: i % 2 == 0,
            unread_divider: tall > 5 && i == 7,
            ..row(i)
        })));
        store.set_scroll_to_row(-1);
        store.set_scroll_to_row(-2);
        let frame = screen.shot(&format!("chat-jump-{tall:02}"), w, h);
        // Every face is as tall as it should be, or cut off by the top edge.
        let mut run = 0;
        let mut faces = Vec::new();
        for y in 71..h - 60 {
            let p = &frame[((y * w + 300) * 4) as usize..][..3];
            if p[0] > 200 && p[1] < 60 {
                run += 1;
            } else if run > 0 {
                faces.push(std::mem::take(&mut run));
            }
        }
        assert!(faces.len() > 2, "{tall}: {faces:?}");
        assert!(
            faces[1..].iter().all(|f| (36..=48).contains(f)) && faces[0] <= 48,
            "{tall}: {faces:?}"
        );
    }
}

/// One message at a time: a tap on it opens its buttons below, and moves nothing above them.
#[test]
fn the_buttons_of_a_message_fit_a_small_phone() {
    let (screen, ui, _) = open(true);
    let (w, h) = (360, 720);
    let store = ui.global::<Store>();
    store.set_can_watch_together(true);
    store.set_is_admin(true);
    // The rightmost button of each kind of row, wherever the font puts it.
    let list = 100..560;
    let reaches = |hit: &Cell<bool>| {
        (200..358).rev().step_by(9).any(|x| {
            list.clone().rev().step_by(15).any(|y| {
                store.set_touch_row("1".into());
                screen.settle();
                screen.0.take_snapshot().unwrap();
                screen.reaches(hit, (x, x + 1), (y, y + 1))
            })
        })
    };

    let (saved, raise) = flag();
    store.on_save_attachment(move |_| raise());
    for thumb_state in [2, 3] {
        store.set_messages(model([ChatRow {
            att_kind: 2,
            ..picture(1, thumb_state, false)
        }]));
        screen.shot(&format!("chat-small-phone-video-{thumb_state}"), w, h);
        assert!(reaches(&saved), "video {thumb_state}");
    }

    let (saved, raise) = flag();
    store.on_save_media(move |_| raise());
    store.set_messages(model([ChatRow {
        extra_attachments: model([ExtraAttachment {
            kind: 2,
            name: "Another long name of a video.mp4".into(),
            size: "3.4 MiB".into(),
            media_id: "b".into(),
            ..Default::default()
        }]),
        ..row(1)
    }]));
    screen.shot("chat-small-phone-extra", w, h);
    assert!(reaches(&saved));

    let (deleted, raise) = flag();
    store.on_ask_delete_message(move |_| raise());
    store.set_messages(model([row(1)]));
    store.set_touch_row("1".into());
    screen.shot("chat-small-phone-row", w, h);
    assert!(reaches(&deleted));
}

/// The sender above a narrow chat hides what is under it, so a jump has to end below.
fn jump_to_hits(touch: bool) {
    let (screen, ui, (w, h)) = open(touch);
    let store = ui.global::<Store>();
    for hit in [15, 32, 7, 14] {
        store.set_messages(model((0..40).map(|i| ChatRow {
            header: i % 10 == 0,
            current_hit: i == hit,
            ..row(i)
        })));
        store.set_scroll_to_row(-1);
        screen.settle();
        store.set_scroll_to_row(i32::try_from(hit).unwrap());
        screen.shot("chat-jump-hit", w, h);
        std::thread::sleep(std::time::Duration::from_millis(40));
        let name = format!("chat-jump-hit-{hit}{}", if touch { "-touch" } else { "" });
        let frame = screen.shot(&name, w, h);
        // The highlight is the only yellow there is.
        let x = w - 60;
        let tall = (0..h)
            .filter(|y| {
                let p = &frame[((y * w + x) * 4) as usize..][..3];
                p[0] > 60 && p[1] > 45 && p[2] < 40
            })
            .count();
        assert!(tall >= 25, "{name}: only {tall} px of it can be seen");
    }
}

#[test]
fn a_jump_ends_below_the_sender() {
    jump_to_hits(false);
}

#[test]
fn a_jump_ends_below_the_sender_on_a_phone() {
    jump_to_hits(true);
}
