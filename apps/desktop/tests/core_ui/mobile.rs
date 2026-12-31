//! The phone layout's navigation and the camera and sound choices of the share dialog.
use std::cell::RefCell;
use std::rc::Rc;

use mumina_desktop_ui::{
    AppWindow, ChatRow, FilesState, MusicBar, MusicState, PageId, SettingsState, ShareDialogState,
    ShareSource, Store, Theme,
};
use slint::platform::{self, PointerEventButton, WindowEvent};
use slint::{ComponentHandle, LogicalPosition, PhysicalSize, VecModel};

use crate::harness::{headless, message, render, tap};

#[test]
fn mobile_navigation_and_video_actions() {
    let window = headless();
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
    store.on_open_files(move || weak.unwrap().global::<Store>().set_page(PageId::Files));
    let weak = ui.as_weak();
    ui.global::<FilesState>()
        .on_back(move || weak.unwrap().global::<Store>().set_page(PageId::None));
    let weak = ui.as_weak();
    store.on_open_settings(move |_| weak.unwrap().global::<SettingsState>().set_open(true));

    ui.show().unwrap();
    window.set_size(PhysicalSize::new(390, 800));
    let tap = |x, y| tap(&window, x, y);
    // The desktop buttons sit inside the 320 × 180 preview too.
    store.set_mobile_pane(1);
    ui.global::<Theme>().set_touch(false);
    window.set_size(PhysicalSize::new(920, 600));
    tap(490., 238.);
    tap(597., 238.);
    assert_eq!(*events.borrow(), ["play", "party"]);
    events.borrow_mut().clear();

    ui.global::<Theme>().set_touch(true);
    window.set_size(PhysicalSize::new(390, 800));
    store.set_mobile_pane(0);
    // Channels, Chat, Files and Settings share the dock: no games on phones.
    let dock = |slot: f32| tap(97.5 * slot + 48., 772.);
    dock(1.);
    assert_eq!(store.get_mobile_pane(), 1);
    tap(60., 255.);
    tap(175., 255.);
    tap(70., 719.);
    dock(2.);
    assert_eq!(store.get_page(), PageId::Files);
    ui.invoke_handle_back();
    assert_eq!(store.get_page(), PageId::None);
    dock(3.);
    assert!(ui.global::<SettingsState>().get_open());
    ui.global::<SettingsState>().set_open(false);
    dock(2.);
    assert_eq!(store.get_page(), PageId::Files);
    tap(70., 719.);
    dock(1.);
    assert_eq!(store.get_page(), PageId::None);
    assert_eq!(store.get_composer(), "Unsent draft");
    // Adding the optional destination must keep both Music and Chat reachable.
    let weak = ui.as_weak();
    ui.global::<MusicBar>()
        .on_open(move || weak.unwrap().global::<Store>().set_page(PageId::Music));
    let weak = ui.as_weak();
    ui.global::<MusicState>()
        .on_back(move || weak.unwrap().global::<Store>().set_page(PageId::None));
    ui.global::<MusicBar>().set_visible(true);
    render(&window);
    tap(273., 772.);
    assert_eq!(store.get_page(), PageId::Music);
    tap(117., 772.);
    assert_eq!(store.get_page(), PageId::None);
    assert_eq!(store.get_mobile_pane(), 1);
    // On a narrow screen, swipe to reveal Settings.
    window.set_size(PhysicalSize::new(320, 568));
    render(&window);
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
    let window = headless();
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
    dialog.set_can_start(true);
    dialog.set_audio_apps(
        Rc::new(VecModel::from(vec![
            "All sound (except Mumina)".into(),
            "Browser".into(),
        ]))
        .into(),
    );
    dialog.set_source_index(0);
    assert!(dialog.get_start_enabled());
    dialog.set_audio_app_index(1);
    assert!(dialog.get_start_enabled());
    dialog.set_audio_app_index(0);
    dialog.set_share_audio(false);
    assert!(dialog.get_start_enabled());
    dialog.set_share_audio(true);
    ui.show().unwrap();
    window.set_size(PhysicalSize::new(920, 600));
    platform::update_timers_and_animations();
    window.take_snapshot().unwrap();
    dialog.set_source_index(1);
    assert!(dialog.get_camera());
    assert!(dialog.get_start_enabled());
    ui.global::<Theme>().set_touch(true);
    window.set_size(PhysicalSize::new(360, 640));
    platform::update_timers_and_animations();
    window.take_snapshot().unwrap();
    dialog.set_source_index(0);
    assert!(!dialog.get_camera());
    assert!(dialog.get_start_enabled());
    platform::update_timers_and_animations();
    window.take_snapshot().unwrap();
    ui.invoke_handle_back();
    assert!(!dialog.get_open());
}
