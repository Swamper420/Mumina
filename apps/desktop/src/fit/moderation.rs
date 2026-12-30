//! What admins do from the member tree and the chat, on the smallest desktop window, on a phone,
//! and on a phone lying on its side.
use super::*;

const NAME: &str = "Maximiliana Featherstonehaugh-Wo";

fn peer_menu(ui: &AppWindow, y: f32) {
    let menu = ui.global::<MenuState>();
    menu.set_kind(0);
    menu.set_title(NAME.into());
    menu.set_username("maximiliana.featherstonehaugh-wo".into());
    menu.set_session_id(7);
    menu.set_channel_id(2);
    menu.set_volume(100.);
    menu.set_sharing(true);
    menu.set_role_badges(model([BadgeKind::Superuser, BadgeKind::Silenced]));
    menu.set_state_badges(model([
        BadgeKind::Muted,
        BadgeKind::MicOff,
        BadgeKind::Deafened,
    ]));
    menu.set_move_targets(model((1..30).map(|i| MoveTarget {
        channel_id: i,
        name: format!("#a-channel-with-a-rather-long-name-{i}").into(),
    })));
    menu.set_x(20.);
    menu.set_y(y);
    menu.set_kind(1);
}

fn admins_reach_everything(touch: bool, name: &str, (width, height): (u32, u32)) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_current_channel(1);
    let box_x = (30, 260);

    // A member sees nothing of it.
    peer_menu(&ui, 200.);
    let plain = screen.shot(&format!("{name}-peer-menu-member"), width, height);
    let (banned, raise) = flag();
    store.on_ask_ban(move |sid| {
        assert_eq!(sid, 7);
        raise();
    });
    store.set_is_admin(true);
    peer_menu(&ui, 200.);
    let menu = screen.shot(&format!("{name}-peer-menu"), width, height);
    assert!(plain != menu);
    let to_the_end = || {
        peer_menu(&ui, 200.);
        screen.settle();
        screen.scroll_down(120., height as f32 / 2.);
    };
    to_the_end();
    screen.shot(&format!("{name}-peer-menu-end"), width, height);
    // Each click may hit another item and close the menu: open it again for every row.
    let reached = (0..height as i32 / 10).any(|row| {
        to_the_end();
        screen.reaches(&banned, box_x, (row * 10, row * 10 + 10))
    });
    assert!(reached, "ban from the menu");

    // The long list of channels ends in the last one.
    let last = Rc::new(Cell::new(0));
    let moved = last.clone();
    store.on_move_peer(move |_, channel| moved.set(moved.get().max(channel)));
    for row in (0..height as i32 / 10).rev() {
        peer_menu(&ui, 0.);
        ui.global::<MenuState>().set_kind(5);
        screen.settle();
        screen.scroll_down(120., height as f32 / 2.);
        let (never, _raise) = flag();
        screen.reaches(&never, (60, 90), (row * 10, row * 10 + 10));
        if last.get() == 29 {
            break;
        }
    }
    peer_menu(&ui, 0.);
    ui.global::<MenuState>().set_kind(5);
    screen.shot(&format!("{name}-move-menu"), width, height);
    assert_eq!(last.get(), 29, "the last channel");
    ui.global::<MenuState>().set_kind(0);

    let dialog = ui.global::<ModerationState>();
    let (confirmed, raise) = flag();
    dialog.on_confirm(raise);
    dialog.set_title("Kick Member".into());
    dialog.set_body(
        format!("{NAME} is disconnected, but can come back. Ban them to keep them out.").into(),
    );
    dialog.set_confirm_text("Kick".into());
    dialog.set_ask_reason(true);
    dialog.set_reason("Too loud".into());
    dialog.set_open(true);
    screen.shot(&format!("{name}-kick"), width, height);
    // Right of "Cancel", which would close it.
    let right = (width as i32 + (width as i32 - 24).min(400)) / 2;
    assert!(
        (0..height as i32 / 10).rev().any(|row| {
            dialog.set_open(true);
            screen.settle();
            screen.reaches(
                &confirmed,
                (right - 30, right - 15),
                (row * 10, row * 10 + 10),
            )
        }),
        "confirm the kick"
    );
}

#[test]
fn admin_menus_fit_the_main_window() {
    admins_reach_everything(false, "moderation", (760, 500));
}

#[test]
fn admin_menus_fit_a_phone() {
    admins_reach_everything(true, "moderation-phone", (390, 800));
}

#[test]
fn admin_menus_fit_a_phone_on_its_side() {
    admins_reach_everything(true, "moderation-side", (800, 340));
}

#[test]
fn only_those_who_may_get_channel_and_delete_buttons() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    let (created, raise) = flag();
    store.on_open_channel_dialog(move |_, _| raise());
    store.on_open_connect(|| {});
    screen.shot("channels-member", 760, 500);
    let header = ((240, 250), (90, 130));
    assert!(!screen.reaches(&created, header.0, header.1));
    store.set_can_manage_channels(true);
    store.set_server_muted(true);
    screen.shot("channels-admin", 760, 500);
    assert!(screen.reaches(&created, header.0, header.1));

    store.set_messages(model([ChatRow {
        id: "1".into(),
        author: "Bo".into(),
        nickname: "Bo".into(),
        body: "Something rude".into(),
        header: true,
        game_channel: -1,
        ..ChatRow::default()
    }]));
    store.set_selected_channel(1);
    let (deleted, raise) = flag();
    store.on_ask_delete_message(move |_| raise());
    screen.shot("chat-member", 760, 500);
    let chat = ((260, 750), (30, 400));
    assert!(!screen.reaches(&deleted, chat.0, chat.1));
    store.set_is_admin(true);
    screen.shot("chat-admin", 760, 500);
    assert!(screen.reaches(&deleted, chat.0, chat.1));
}

#[test]
fn the_other_menus_end_in_their_last_item() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let store = ui.global::<Store>();
    let menu = ui.global::<MenuState>();
    store.set_connected(true);
    store.set_current_channel(1);
    store.set_can_manage_channels(true);
    store.set_arcade_racing(true);
    store.set_arcade_draw(true);
    store.set_arcade_chickens(true);
    menu.set_title(NAME.into());
    menu.set_username("maximiliana.featherstonehaugh-wo".into());
    menu.set_is_self(true);
    menu.set_can_move_up(true);
    menu.set_x(20.);
    menu.set_y(150.);

    let (done, raise) = flag();
    let raise = Rc::new(raise);
    let r = raise.clone();
    store.on_copy_text(move |_| r());
    let r = raise.clone();
    store.on_open_channel_dialog(move |mode, _| {
        if mode == 1 {
            r();
        }
    });
    store.on_open_arcade(move |game| {
        if game == 3 {
            raise();
        }
    });
    for (kind, name) in [(1, "menu-self"), (2, "menu-channel"), (4, "menu-arcade")] {
        menu.set_kind(kind);
        screen.shot(name, 760, 500);
        let reached = (15..50).any(|row| {
            menu.set_kind(kind);
            screen.settle();
            screen.reaches(&done, (60, 90), (row * 10, row * 10 + 10))
        });
        assert!(reached, "{name}");
    }
}
