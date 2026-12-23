//! Exercise the real chat list and wheel dispatch without a display server.
use std::rc::Rc;

use mumina_desktop_ui::{
    AppWindow, ChatRow, FileRow, FileTile, FilesState, MenuState, Store, Theme,
};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Key, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, Model, PhysicalSize, VecModel};

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn message(i: usize) -> ChatRow {
    ChatRow {
        id: i.to_string().into(),
        author: format!("Message {i}").into(),
        header: true,
        game_channel: -1,
        ..Default::default()
    }
}

#[test]
fn chat_scroll_and_prepend() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    let rows = Rc::new(VecModel::from((100..200).map(message).collect::<Vec<_>>()));
    store.set_connected(true);
    store.set_messages(rows.clone().into());
    store.set_has_more(true);
    let weak = ui.as_weak();
    store.on_load_older(move || weak.unwrap().global::<Store>().set_loading_history(true));
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(1000, 660));
    let scroll = |delta_y| {
        window.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(500., 300.),
            delta_x: 0.,
            delta_y,
        });
    };
    // Compare the same strip of message text across frames, excluding overlays.
    let messages = || {
        window.dispatch_event(WindowEvent::PointerExited);
        platform::update_timers_and_animations();
        window.take_snapshot().unwrap();
        platform::update_timers_and_animations();
        let pixels = window.take_snapshot().unwrap();
        pixels
            .as_slice()
            .as_chunks::<1000>()
            .0
            .iter()
            .skip(200)
            .take(180)
            // Touch chat spans the window. Desktop chat starts after the sidebar.
            .flat_map(|line| {
                let start = if ui.global::<Theme>().get_touch() {
                    12
                } else {
                    270
                };
                &line[start..start + 190]
            })
            .copied()
            .collect::<Vec<_>>()
    };
    store.set_scroll_to_row(-2);
    let latest = messages();
    scroll(60.);
    let previous = messages();
    assert!(previous != latest);
    scroll(-60.);
    assert!(
        messages() == latest,
        "wheel reversal did not return to latest"
    );
    // A wheel tick far down the virtualized list should travel the same
    // distance as an equivalent series of precise touchpad events.
    for _ in 0..12 {
        scroll(10.);
    }
    assert!(
        messages() == previous,
        "wheel speed changed with list position"
    );
    scroll(5000.);
    let oldest = messages();
    assert!(store.get_loading_history());
    ui.invoke_before_chat_prepend("0".into(), 50);
    for i in 0..50 {
        rows.insert(i, message(i));
    }
    store.set_loading_history(false);
    assert!(
        messages() == oldest,
        "history displaced the first visible message"
    );
    scroll(60.);
    assert!(messages() != oldest);

    // Floating StatsPanel (DialogFrame) must swallow wheel events instead of
    // scrolling the chat behind it.
    let before_stats = messages();
    store.set_show_telemetry(true);
    let _ = messages();
    window.dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(850., 60.),
        delta_x: 0.,
        delta_y: -120.,
    });
    store.set_show_telemetry(false);
    assert!(
        messages() == before_stats,
        "floating StatsPanel leaked wheel events to chat"
    );

    // Context menu backdrop must swallow wheel events instead of scrolling chat.
    let menu = ui.global::<MenuState>();
    menu.set_kind(2);
    menu.set_x(300.);
    menu.set_y(150.);
    let _ = messages();
    scroll(-120.);
    menu.set_kind(0);
    assert!(
        messages() == before_stats,
        "open context menu leaked wheel events to chat"
    );

    // Touchpad Ctrl+wheel on FileGrid accumulates small deltas instead of
    // jumping one full tile-size step per tiny event.
    let files = ui.global::<FilesState>();
    files.set_status(1);
    files.set_shown(1);
    files.set_tile_size(140);
    files.set_view_mode(0);
    let tiles = Rc::new(VecModel::from(vec![FileTile {
        id: "1".into(),
        name: "photo.png".into(),
        kind: 1,
        ..Default::default()
    }]));
    files.set_rows(
        Rc::new(VecModel::from(vec![FileRow {
            tiles: tiles.into(),
        }]))
        .into(),
    );
    store.set_page(2);
    let _ = messages();
    window.dispatch_event(WindowEvent::KeyPressed {
        text: Key::Control.into(),
    });
    for _ in 0..3 {
        window.dispatch_event(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(500., 300.),
            delta_x: 0.,
            delta_y: 10.,
        });
    }
    assert_eq!(
        files.get_tile_size(),
        140,
        "sub-threshold touchpad Ctrl+wheel should not step yet"
    );
    window.dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(500., 300.),
        delta_x: 0.,
        delta_y: 10.,
    });
    assert_eq!(
        files.get_tile_size(),
        156,
        "40px of accumulated touchpad Ctrl+wheel should step once"
    );
    window.dispatch_event(WindowEvent::PointerScrolled {
        position: LogicalPosition::new(500., 300.),
        delta_x: 0.,
        delta_y: -60.,
    });
    assert_eq!(
        files.get_tile_size(),
        140,
        "one discrete 60px mouse Ctrl+wheel tick should step once"
    );
    window.dispatch_event(WindowEvent::KeyReleased {
        text: Key::Control.into(),
    });

    // Touch mode: dragging down on the chat ListView scrolls toward older messages
    // (Flickable.interactive is enabled when Theme.touch is true).
    store.set_page(0);
    ui.global::<Theme>().set_touch(true);
    store.set_mobile_pane(1);
    store.set_loading_history(false);
    store.set_scroll_to_row(-2);
    let touch_latest = messages();
    window.dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(500., 220.),
        button: PointerEventButton::Left,
    });
    for step in 1u16..=10 {
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(500., 220. + f32::from(step) * 24.),
        });
        platform::update_timers_and_animations();
    }
    window.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(500., 460.),
        button: PointerEventButton::Left,
    });
    let touch_after_drag = messages();
    assert!(
        touch_after_drag != touch_latest,
        "touch drag did not scroll the chat ListView"
    );
}

#[test]
fn mobile_navigation_and_video_actions() {
    use mumina_desktop_ui::{DrawState, SettingsState};
    use std::cell::RefCell;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(true);
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_selected_channel(1);
    store.set_selected_channel_name("Friends".into());
    store.set_current_channel(1);
    store.set_current_channel_name("Friends".into());
    store.set_push_to_talk(true);
    store.set_can_watch_together(true);
    store.set_composer("Unsent draft".into());
    let row = ChatRow {
        att_kind: 2,
        att_name: "Weekend.mp4".into(),
        att_size: "3.4 MB".into(),
        thumb_state: 2,
        thumb_width: 320,
        thumb_height: 180,
        ..message(1)
    };
    store.set_messages(Rc::new(VecModel::from(vec![row, message(2)])).into());
    let events = Rc::new(RefCell::new(Vec::new()));
    let log = events.clone();
    store.on_talk(move |down| log.borrow_mut().push(if down { "talk" } else { "release" }));
    let log = events.clone();
    store.on_open_attachment(move |_| log.borrow_mut().push("play"));
    let log = events.clone();
    store.on_watch_together(move |_| log.borrow_mut().push("party"));
    let weak = ui.as_weak();
    store.on_browse_games(move || weak.unwrap().global::<Store>().set_page(3));
    let weak = ui.as_weak();
    ui.global::<DrawState>()
        .on_back(move || weak.unwrap().global::<Store>().set_page(0));
    let weak = ui.as_weak();
    store.on_open_files(move || weak.unwrap().global::<Store>().set_page(2));
    let weak = ui.as_weak();
    ui.global::<FilesState>()
        .on_back(move || weak.unwrap().global::<Store>().set_page(0));
    let weak = ui.as_weak();
    store.on_open_settings(move |_| weak.unwrap().global::<SettingsState>().set_open(true));

    ui.show().unwrap();
    window.set_size(PhysicalSize::new(390, 800));
    let render = || {
        for _ in 0..2 {
            platform::update_timers_and_animations();
            window.take_snapshot().unwrap();
        }
    };
    let tap = |x, y| {
        render();
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        platform::update_timers_and_animations();
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        platform::update_timers_and_animations();
    };
    // The desktop buttons sit inside the 320 × 180 preview too.
    store.set_mobile_pane(1);
    ui.global::<Theme>().set_touch(false);
    window.set_size(PhysicalSize::new(920, 600));
    tap(312., 245.);
    tap(402., 245.);
    assert_eq!(*events.borrow(), ["play", "party"]);
    events.borrow_mut().clear();

    ui.global::<Theme>().set_touch(true);
    window.set_size(PhysicalSize::new(390, 800));
    store.set_mobile_pane(0);
    tap(117., 772.);
    assert_eq!(store.get_mobile_pane(), 1);
    tap(60., 224.);
    tap(155., 224.);
    tap(70., 719.);
    tap(195., 772.);
    assert_eq!(store.get_page(), 3);
    ui.invoke_handle_back();
    assert_eq!(store.get_page(), 0);
    tap(273., 772.);
    assert_eq!(store.get_page(), 2);
    tap(70., 719.);
    tap(117., 772.);
    assert_eq!(store.get_page(), 0);
    assert_eq!(store.get_composer(), "Unsent draft");
    // A short screen with more destinations than fit. Swipe to reveal Settings.
    window.set_size(PhysicalSize::new(320, 568));
    render();
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerPressed {
        position: LogicalPosition::new(280., 540.),
        button,
    });
    for step in 1u16..=8 {
        window.dispatch_event(WindowEvent::PointerMoved {
            position: LogicalPosition::new(280. - f32::from(step) * 12., 540.),
        });
        platform::update_timers_and_animations();
    }
    window.dispatch_event(WindowEvent::PointerReleased {
        position: LogicalPosition::new(184., 540.),
        button,
    });
    tap(285., 540.);
    assert!(ui.global::<SettingsState>().get_open());
    tap(70., 487.);
    assert_eq!(
        *events.borrow(),
        [
            "play", "party", "talk", "release", "talk", "release", "talk", "release"
        ]
    );
}

#[test]
fn camera_and_application_sound_selection() {
    use mumina_desktop_ui::{ShareDialogState, ShareSource};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_current_channel(1);
    let dialog = ui.global::<ShareDialogState>();
    dialog.set_sources(
        Rc::new(VecModel::from(vec![
            ShareSource {
                name: "Screen or window".into(),
                kind: 1,
                ..Default::default()
            },
            ShareSource {
                name: "Front camera".into(),
                kind: 3,
                ..Default::default()
            },
        ]))
        .into(),
    );
    dialog.set_open(true);
    dialog.set_audio_supported(true);
    dialog.set_requires_app(true);
    dialog.set_audio_apps(
        Rc::new(VecModel::from(vec![
            "Choose an app…".into(),
            "Browser".into(),
        ]))
        .into(),
    );
    dialog.set_source_index(0);
    assert!(dialog.get_needs_choice());
    dialog.set_audio_app_index(1);
    assert!(!dialog.get_needs_choice());
    dialog.set_audio_app_index(0);
    dialog.set_share_audio(false);
    assert!(!dialog.get_needs_choice());
    dialog.set_share_audio(true);
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(920, 600));
    platform::update_timers_and_animations();
    window.take_snapshot().unwrap();
    dialog.set_source_index(1);
    assert!(dialog.get_camera());
    assert!(!dialog.get_needs_choice());
    ui.global::<Theme>().set_touch(true);
    dialog.set_camera_only(true);
    window.set_size(PhysicalSize::new(360, 640));
    platform::update_timers_and_animations();
    window.take_snapshot().unwrap();
    ui.invoke_handle_back();
    assert!(!dialog.get_open());
}

#[test]
fn draw_tools_stay_reachable() {
    use mumina_desktop_ui::{DrawChatRow, DrawState};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_page(3);
    let draw = ui.global::<DrawState>();
    draw.set_phase(2);
    draw.set_is_drawer(true);
    let palette: Vec<slint::Color> = (0..26u8)
        .map(|i| slint::Color::from_rgb_u8(i * 9, 255 - i * 9, 128))
        .collect();
    draw.set_palette(Rc::new(VecModel::from(palette.clone())).into());
    let chat: Vec<DrawChatRow> = (0..12)
        .map(|i| DrawChatRow {
            kind: 1,
            nickname: "Guesser".into(),
            text: format!("guess {i}").into(),
        })
        .collect();
    draw.set_chat(Rc::new(VecModel::from(chat)).into());
    ui.show().unwrap();
    let tap = |x, y| {
        for _ in 0..2 {
            platform::update_timers_and_animations();
            window.take_snapshot().unwrap();
        }
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        platform::update_timers_and_animations();
    };
    // Phone: the colours sit above the chat panel, not under it.
    ui.global::<Theme>().set_touch(true);
    window.set_size(PhysicalSize::new(390, 800));
    tap(65., 451.);
    assert_eq!(draw.get_color(), palette[0]);
    tap(65., 471.);
    assert_eq!(draw.get_color(), palette[13]);
    // Default desktop window: the shorter two-row toolbar.
    ui.global::<Theme>().set_touch(false);
    window.set_size(PhysicalSize::new(1180, 780));
    tap(258., 742.);
    assert_eq!(draw.get_color(), palette[0]);
}

#[test]
fn chat_social_actions() {
    use std::cell::Cell;
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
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
    let tap = |x, y| {
        for _ in 0..2 {
            platform::update_timers_and_animations();
            window.take_snapshot().unwrap();
        }
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        platform::update_timers_and_animations();
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        platform::update_timers_and_animations();
    };
    window.set_size(PhysicalSize::new(960, 560));
    tap(305., 97.);
    assert_eq!(action.get(), "jump");
    ui.global::<Theme>().set_touch(true);
    window.set_size(PhysicalSize::new(390, 800));
    for (x, expected) in [(33., "reply"), (90., "pin")] {
        store.set_touch_row("1".into());
        tap(x, 134.);
        assert_eq!(action.get(), expected);
    }
    store.set_touch_row("1".into());
    tap(140., 134.);
    assert_eq!(store.get_composer(), "@Nina ");
    window.dispatch_event(WindowEvent::KeyPressed { text: "x".into() });
    assert_eq!(store.get_composer(), "@Nina x");
}

#[test]
fn server_emoji_picker() {
    use mumina_desktop_ui::{EmojiItem, SettingsState};
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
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
    let action = Rc::new(std::cell::Cell::new(""));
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
    let tap = |x, y| {
        for _ in 0..2 {
            platform::update_timers_and_animations();
            window.take_snapshot().unwrap();
        }
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        window.dispatch_event(WindowEvent::PointerPressed { position, button });
        platform::update_timers_and_animations();
        window.dispatch_event(WindowEvent::PointerReleased { position, button });
        platform::update_timers_and_animations();
    };
    for (width, height, touch) in [(960, 560, false), (390, 800, true)] {
        ui.global::<Theme>().set_touch(touch);
        window.set_size(PhysicalSize::new(width, height));
        store.set_reaction_target("1".into());
        store.set_touch_row("1".into());
        let ss = ui.global::<SettingsState>();
        ss.set_open(false);
        if touch {
            tap(32., 184.);
        } else {
            tap(288., 173.);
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
