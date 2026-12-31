//! Replies, pins, mentions, reactions and server emoji in the chat.
use std::cell::Cell;
use std::rc::Rc;

use mumina_desktop_ui::{AppWindow, ChatRow, EmojiItem, SettingsState, Store, Theme};
use slint::platform::{self, WindowEvent};
use slint::{ComponentHandle, Model, PhysicalSize, VecModel};

use crate::harness::{headless, message, tap};

#[test]
fn chat_social_actions() {
    let window = headless();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_selected_channel(1);
    store.set_selected_channel_name("Friends".into());
    store.set_mobile_pane(1);
    store.set_reply_label("↩ Nina · Shall we meet at six?".into());
    let body = "@Alex how about the usual place?";
    let row = ChatRow {
        nickname: "Nina".into(),
        username: "nina.k".into(),
        author: "Nina".into(),
        time: "18:05".into(),
        pinned: true,
        mentioned: true,
        reply: "↩ Alex · Shall we meet at six?".into(),
        avatar: slint::Image::from_rgb8(slint::SharedPixelBuffer::clone_from_slice(
            &[50u8, 142, 201],
            1,
            1,
        )),
        rich: slint::StyledText::from_plain_text(body),
        body: body.into(),
        ..message(1)
    };
    store.set_messages(Rc::new(VecModel::from(vec![row])).into());
    let action = Rc::new(Cell::new(""));
    let a = action.clone();
    store.on_reply(move |_| a.set("reply"));
    let a = action.clone();
    store.on_toggle_pin(move |_| a.set("pin"));
    let a = action.clone();
    store.on_jump_message(move |_, original| {
        if original {
            a.set("jump")
        }
    });
    ui.show().unwrap();
    let tap = |x, y| tap(&window, x, y);
    window.set_size(PhysicalSize::new(960, 560));
    tap(330., 124.);
    assert_eq!(action.get(), "jump");
    ui.global::<Theme>().set_touch(true);
    window.set_size(PhysicalSize::new(390, 800));
    for (x, expected) in [(46., "reply"), (114., "pin")] {
        store.set_touch_row("1".into());
        tap(x, 165.);
        assert_eq!(action.get(), expected);
    }
    store.set_touch_row("1".into());
    tap(171., 165.);
    assert_eq!(store.get_composer(), "@nina.k ");
    window.dispatch_event(WindowEvent::KeyPressed { text: "x".into() });
    assert_eq!(store.get_composer(), "@nina.k x");
}

#[test]
fn server_emoji_picker() {
    let window = headless();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_selected_channel(1);
    store.set_mobile_pane(1);
    store.set_selected_channel_name("Friends".into());
    let icon = EmojiItem {
        key: ":party_cat:".into(),
        mine: true,
        picture: slint::Image::from_rgb8(slint::SharedPixelBuffer::clone_from_slice(
            &[50u8, 142, 201],
            1,
            1,
        )),
        ..Default::default()
    };
    store.set_custom_emoji(Rc::new(VecModel::from(vec![icon.clone()])).into());
    store.set_emoji_choices(Rc::new(VecModel::from(vec![icon.clone()])).into());
    let mut row = message(1);
    row.author = "Nina".into();
    row.body = "Shall we meet at six?".into();
    row.rich = slint::StyledText::from_plain_text(&row.body);
    row.reactions = Rc::new(VecModel::from(vec![EmojiItem { count: 2, ..icon }])).into();
    store.set_messages(Rc::new(VecModel::from(vec![row])).into());
    let action = Rc::new(Cell::new(""));
    let a = action.clone();
    store.on_react(move |id, key| {
        assert_eq!(id, "1");
        assert_eq!(key, ":party_cat:");
        a.set("react");
    });
    let a = action.clone();
    store.on_remove_emoji(move |key| {
        assert_eq!(key, ":party_cat:");
        a.set("remove");
    });
    ui.show().unwrap();
    let tap = |x, y| tap(&window, x, y);
    for (width, height, touch) in [(960, 560, false), (390, 800, true)] {
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
        store.set_reaction_target("1".into());
        store.set_touch_row("1".into());
        let ss = ui.global::<SettingsState>();
        ss.set_open(false);
        if touch {
            tap(40., 222.);
        } else {
            tap(298., 225.);
        }
        assert_eq!(action.replace(""), "react");
        // Touch has no tooltips, so a tapped message spells out who reacted.
        let label = |who: &str| {
            let row = store.get_messages().row_data(0).unwrap();
            let mut item = row.reactions.row_data(0).unwrap();
            item.who = who.into();
            row.reactions.set_row_data(0, item);
            store.set_reaction_target("".into());
            store.set_touch_row("1".into());
            platform::update_timers_and_animations();
            window.take_snapshot().unwrap()
        };
        let (short, long) = (label("You"), label("Kalle, Tappi and you reacted"));
        let changed = short.as_bytes() != long.as_bytes();
        assert_eq!(changed, touch);
        ss.set_tab("emoji".into());
        ss.set_open(true);
        if touch {
            tap(361., 358.);
        } else {
            tap(855., 199.);
        }
        assert_eq!(action.replace(""), "remove");
    }
}
