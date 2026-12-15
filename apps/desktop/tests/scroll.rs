//! Exercise the real chat list and wheel dispatch without a display server.
use std::rc::Rc;

use mumina_desktop_ui::{
    AppWindow, ChatRow, FileRow, FileTile, FilesState, MenuState, Store, Theme,
};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Key, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, VecModel};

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
            .flat_map(|line| &line[270..460])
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
