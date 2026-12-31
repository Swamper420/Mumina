//! The Arcade page with everything on it, and what is said over a game.
use super::*;

fn stage(ui: &AppWindow) {
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_arcade(true);
    store.set_arcade_open(2);
    store.set_arcade_tip("3 games on this server".into());
    store.set_page(PageId::Arcade);
    let page = ui.global::<ArcadeState>();
    page.set_known(true);
    page.set_invite_channel("general".into());
    let game = |id: &str, name: &str, summary: &str| ArcadeGame {
        id: id.into(),
        name: name.into(),
        summary: summary.into(),
        detail: "Version 1.0.0 \u{B7} by Somebody With a Long Name \u{B7} sees who is online"
            .into(),
        ..ArcadeGame::default()
    };
    let rooms = [
        ("Friday", "Spa, 5 laps", true),
        ("The room of somebody with a long name", "", false),
    ];
    let rooms = model(rooms.map(|(title, detail, can_join)| ArcadeRoom {
        id: 1,
        title: title.into(),
        detail: detail.into(),
        players: "16/16".into(),
        can_join,
    }));
    page.set_games(model([
        ArcadeGame {
            obstacle: "This game needs a keyboard.".into(),
            ..game("chess", "Chess", "")
        },
        ArcadeGame {
            world: true,
            waiting: "Alice challenges your chicken to a battle".into(),
            ..game(
                "chickens",
                "Chickens",
                "Raise a chicken and send it into battle against those of others.",
            )
        },
        ArcadeGame {
            rooms,
            ..game("race", "Race", "Race your friends on real circuits.")
        },
    ]));
}

fn the_page_fits(touch: bool, (width, height): (u32, u32), join: (i32, i32), rows: (i32, i32)) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    ui.show().unwrap();
    stage(&ui);
    let page = ui.global::<ArcadeState>();
    let (joined, raise) = flag();
    page.on_join(move |id, _| {
        if id == "race" {
            raise();
        }
    });
    screen.shot("arcade", width, height);
    screen.scroll_down(width as f32 / 2., height as f32 / 2.);
    screen.shot("arcade-end", width, height);
    assert!(screen.reaches(&joined, join, rows), "Join at {width}");

    page.set_naming_game("Race".into());
    page.set_naming("race".into());
    page.set_room_name("Friday".into());
    screen.shot("arcade-new-room", width, height);
    page.set_naming("".into());
    page.set_games(model([]));
    page.set_manages(true);
    screen.shot("arcade-empty", width, height);
}

#[test]
fn the_arcade_fits_its_window() {
    the_page_fits(false, (760, 500), (640, 750), (340, 390));
}

#[test]
fn the_arcade_fits_a_phone() {
    the_page_fits(true, (360, 640), (280, 350), (440, 580));
}

#[test]
fn a_phone_can_always_leave_a_game() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(true);
    ui.show().unwrap();
    let game = ui.global::<GameState>();
    game.set_name("Race".into());
    for (width, height) in [(360, 640), (640, 360)] {
        let (left, raise) = flag();
        game.on_leave(raise);
        game.set_phase(GamePhase::Over);
        game.set_text("The connection to the game was lost.".into());
        screen.shot("game-over", width, height);
        assert!(screen.reaches(
            &left,
            (10, width as i32),
            (height as i32 / 2, height as i32 - 100)
        ));

        let (left, raise) = flag();
        game.on_leave(raise);
        game.set_phase(GamePhase::Running);
        ui.invoke_handle_back();
        assert!(game.get_menu_open());
        screen.shot("game-menu", width, height);
        assert!(screen.reaches(
            &left,
            (10, width as i32),
            (height as i32 / 2, height as i32 - 100)
        ));
        ui.invoke_handle_back();
        assert!(!game.get_menu_open(), "Back goes back to the game");
        game.set_wants_mic(3);
        screen.shot("game-microphone", width, height);
        game.set_wants_mic(0);
    }
    assert_eq!(
        (game.get_area_width(), game.get_area_height()),
        (640., 360.),
        "the game has the whole screen"
    );
}
