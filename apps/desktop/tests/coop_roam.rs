//! The chickens on the sidebar ledge, rendered headless (no display server): they stand in the
//! empty space under the channel list, leave when the list needs it, and only react to clicks
//! on themselves.
//! `MUMINA_COOP_SHOTS=<dir>` saves each state as a PNG for a visual check.
use std::cell::{Cell, RefCell};
use std::rc::Rc;

use mumina_client_core::chicken::{Chicken, Look, SPRITE_SIDE, render};
use mumina_desktop_ui::{AppWindow, ChatRow, CoopState, MenuState, RoamChickenRow, Store, TreeRow};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{
    ComponentHandle, Image, LogicalPosition, ModelRc, PhysicalSize, Rgba8Pixel, SharedPixelBuffer,
    VecModel,
};

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(items)).into()
}

fn hen(session_id: i32, x: f32, color: u32, level: u8, hat: Option<u8>) -> RoamChickenRow {
    let chicken = Chicken {
        color,
        hat,
        breed: session_id as u8,
        online_secs: 3 * 3600 * u64::from(level),
        ..Chicken::default()
    };
    let side = SPRITE_SIDE as u32;
    RoamChickenRow {
        session_id,
        name: format!("Hen {session_id}").into(),
        owner: "Alice".into(),
        x,
        sprite: Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
            &render(&Look::of(&chicken)),
            side,
            side,
        )),
        ..Default::default()
    }
}

fn channel(id: i32, name: &str, joined: bool) -> TreeRow {
    TreeRow {
        channel_id: id,
        name: name.into(),
        joined,
        selected: joined,
        ..Default::default()
    }
}

fn peer(id: i32, name: &str) -> TreeRow {
    TreeRow {
        kind: 1,
        session_id: id,
        name: name.into(),
        in_voice: true,
        is_self: id == 1,
        local_volume: 100,
        ..Default::default()
    }
}

/// `channels` channels with three people each.
fn tree(channels: i32) -> ModelRc<TreeRow> {
    let mut rows = Vec::new();
    for c in 0..channels {
        rows.push(channel(c, &format!("channel-{c}"), c == 0));
        rows.extend((0..3).map(|p| peer(c * 3 + p + 1, &format!("Person {}", c * 3 + p + 1))));
    }
    model(rows)
}

fn click(window: &MinimalSoftwareWindow, x: f32, y: f32, button: PointerEventButton) {
    let position = LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    platform::update_timers_and_animations();
}

fn shot(window: &MinimalSoftwareWindow, name: &str) {
    platform::update_timers_and_animations();
    window.take_snapshot().unwrap();
    platform::update_timers_and_animations();
    let frame = window.take_snapshot().unwrap();
    if let Some(dir) = std::env::var_os("MUMINA_COOP_SHOTS") {
        let path = std::path::Path::new(&dir).join(format!("{name}.png"));
        image::save_buffer(
            path,
            frame.as_bytes(),
            frame.width(),
            frame.height(),
            image::ColorType::Rgba8,
        )
        .unwrap();
    }
}

#[test]
fn chickens_stand_out_of_the_way_in_the_sidebar() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = AppWindow::new().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_ready(true);
    store.set_status_text("home.example".into());
    store.set_voice_mode_text("VAD".into());
    store.set_current_channel(0);
    store.set_current_channel_name("channel-0".into());
    store.set_online_count(6);
    store.set_messages(model(
        (0..12)
            .map(|i| ChatRow {
                id: i.to_string().into(),
                author: format!("Person {}", i % 4 + 1).into(),
                header: true,
                game_channel: -1,
                ..Default::default()
            })
            .collect(),
    ));
    let coop = ui.global::<CoopState>();
    let room = Rc::new(Cell::new(-1.0f32));
    let r = room.clone();
    coop.on_roam_room(move |width| r.set(width));
    coop.set_roam_chickens(model(vec![
        hen(1, 6.0, 0xD23C2A, 60, Some(6)),
        RoamChickenRow {
            dozing: true,
            ..hen(2, 58.0, 0x3B6FD6, 30, None)
        },
        RoamChickenRow {
            heart: true,
            ..hen(3, 104.0, 0xF2E8D5, 12, None)
        },
        RoamChickenRow {
            eating: true,
            bob: 2.0,
            ..hen(4, 150.0, 0x5FAE5F, 90, Some(1))
        },
        hen(5, 200.0, 0xE0C068, 0, None),
    ]));
    let petted = Rc::new(RefCell::new(Vec::new()));
    let p = petted.clone();
    coop.on_roam_pet(move |id| p.borrow_mut().push(id));
    let menus = Rc::new(RefCell::new(Vec::new()));
    let m = menus.clone();
    coop.on_roam_open_menu(move |id, _, _| m.borrow_mut().push(id));
    ui.show().unwrap();

    // Plenty of room: they stand on the voice dock.
    window.set_size(PhysicalSize::new(1000, 660));
    store.set_tree(tree(2));
    shot(&window, "roam-1000");
    assert!((200.0..=256.0).contains(&room.get()), "{}", room.get());

    // Only the chickens themselves take clicks.
    let (left, bottom) = (9.0, 558.0);
    click(
        &window,
        left + 22.0,
        bottom - 14.0,
        PointerEventButton::Left,
    );
    assert_eq!(petted.take(), [1]);
    click(
        &window,
        left + 120.0,
        bottom - 14.0,
        PointerEventButton::Right,
    );
    assert_eq!(menus.take(), [3]);
    for (x, y) in [(46.0, 14.0), (22.0, 40.0)] {
        click(&window, left + x, bottom - y, PointerEventButton::Left);
        click(&window, left + x, bottom - y, PointerEventButton::Right);
    }
    assert!(petted.borrow().is_empty() && menus.borrow().is_empty());

    // The menu of a chicken that has everything.
    let menu = ui.global::<MenuState>();
    menu.set_title("Hen 3 (Alice)".into());
    menu.set_x(left + 120.0);
    menu.set_y(bottom - 14.0);
    menu.set_roam_session(3);
    menu.set_roam_can_cluck(true);
    menu.set_roam_can_challenge(true);
    menu.set_kind(4);
    shot(&window, "roam-menu");
    menu.set_kind(0);

    // Nothing to see (and nothing to animate) under a page.
    store.set_page(1);
    shot(&window, "roam-page");
    assert_eq!(room.get(), 0.0);
    store.set_page(0);
    shot(&window, "roam-back");
    assert!(room.get() > 0.0);

    // A small window: still tidy with a short list, gone once the channels need the room.
    window.set_size(PhysicalSize::new(760, 500));
    shot(&window, "roam-760");
    assert!(room.get() > 0.0);
    store.set_tree(tree(6));
    shot(&window, "roam-760-full");
    assert_eq!(room.get(), 0.0);
}
