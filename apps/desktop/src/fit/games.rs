//! The Draw & Guess and Chickens windows.
use super::*;
use mumina_games_ui::{
    CoopState, CoopWindow, DrawChoiceRow, DrawGameRow, DrawPlayerRow, DrawScoreRow, DrawState,
    DrawWindow, DrawWordRow,
};
use slint::Image;

/// A full lobby as its host sees it, with a few words added.
fn draw_lobby(d: &DrawState) {
    d.set_phase(0);
    d.set_is_host(true);
    d.set_host_name("Joe".into());
    d.set_subtitle("Lobby in #general".into());
    d.set_rounds_options(texts(&["3"]));
    d.set_draw_time_options(texts(&["80 s"]));
    d.set_word_choices_options(texts(&["3"]));
    d.set_hints_options(texts(&["2"]));
    d.set_word_list_options(texts(&["Built-in words (English)"]));
    d.set_word_lists_ready(true);
    d.set_can_save_words(true);
    d.set_others_words(4);
    d.set_my_words(model((0..9).map(|i| DrawWordRow {
        text: format!("rubber duck {i}").into(),
        used: i == 2,
    })));
    d.set_players(model((1..=16).map(|i| DrawPlayerRow {
        session_id: i,
        nickname: format!("Player {i}").into(),
        rank: i,
        score: 1000 - 50 * i,
        host: i == 1,
        is_self: i == 1,
        ..DrawPlayerRow::default()
    })));
    d.set_canvas(Image::default());
}

#[test]
fn draw_and_guess_fits_its_window() {
    let screen = Screen::new();
    let ui = DrawWindow::new().unwrap();
    ui.show().unwrap();
    let d = ui.global::<DrawState>();
    draw_lobby(&d);
    for (w, h) in [(860, 600), (1180, 780), (1920, 1080)] {
        screen.shot("draw-lobby", w, h);
    }
    // The last button of the lobby, at the smallest size.
    let (saved, raise) = flag();
    d.on_save_words_as_list(raise);
    screen.shot("draw-lobby", 860, 600);
    screen.scroll_down(300., 400.);
    screen.shot("draw-lobby-end", 860, 600);
    assert!(screen.reaches(&saved, (20, 600), (120, 600)));
    d.set_word_lists_open(true);
    screen.shot("draw-word-lists", 860, 600);
    d.set_word_list_editor(true);
    screen.shot("draw-word-list-editor", 860, 600);
    d.set_word_lists_open(false);
    d.set_phase(4);
    d.set_reveal_word("duck".into());
    let (back, raise) = flag();
    d.on_return_lobby(raise);
    screen.shot("draw-over", 860, 600);
    screen.scroll_down(300., 400.);
    screen.shot("draw-over-end", 860, 600);
    assert!(screen.reaches(&back, (120, 500), (120, 600)));
    d.set_phase(3);
    d.set_reveal_scores(model((1..=16).map(|i| DrawScoreRow {
        name: format!("Player {i}").into(),
        points: 10 * i,
        drew: i == 1,
    })));
    screen.shot("draw-reveal", 860, 600);
    d.set_phase(1);
    d.set_is_drawer(true);
    d.set_choices(model((0..5).map(|_| DrawChoiceRow {
        word: "duck".into(),
        count: "4".into(),
    })));
    screen.shot("draw-choose", 860, 600);
    d.set_phase(2);
    d.set_can_clear(true);
    d.set_palette(model(
        (0..24).map(|i| slint::Color::from_rgb_u8(10 * i, 90, 200)),
    ));
    for (w, h) in [(860, 600), (1000, 660), (1180, 780)] {
        screen.shot("draw-drawing", w, h);
    }
}

#[test]
fn starting_a_drawing_game_fits_its_window() {
    let screen = Screen::new();
    let ui = DrawWindow::new().unwrap();
    ui.show().unwrap();
    let d = ui.global::<DrawState>();
    d.set_error("The server is full.".into());
    d.set_games(model((0..6).map(|i| DrawGameRow {
        room_id: i,
        name: format!("Room {i}").into(),
        detail: "hosted by Joe · 3 players · in the lobby".into(),
        full: i == 5,
    })));
    let (created, raise) = flag();
    d.on_create(raise);
    let (closed, raise) = flag();
    d.on_close_window(raise);
    screen.shot("draw-start", 860, 600);
    // Next to the room name, above the list.
    assert!(screen.reaches(&created, (500, 610), (170, 200)));
    // Not the title bar's close button.
    assert!(screen.reaches(&closed, (250, 610), (200, 580)));
}

#[test]
fn chickens_fit_their_window() {
    let screen = Screen::new();
    let ui = CoopWindow::new().unwrap();
    ui.show().unwrap();
    let coop = ui.global::<CoopState>();
    screen.shot("coop-connecting", 760, 500);
    coop.set_ready(true);
    for tab in 0..3 {
        coop.set_tab(tab);
        screen.shot(&format!("coop-{tab}"), 760, 500);
        screen.scroll_down(380., 300.);
        screen.shot(&format!("coop-{tab}-end"), 760, 500);
    }
}

#[test]
#[ignore = "refreshes the site's Draw & Guess screenshot"]
fn site_pictures_draw() {
    use mumina_games_ui::DrawChatRow;
    let screen = Screen::new();
    let ui = DrawWindow::new().unwrap();
    ui.show().unwrap();
    let d = ui.global::<DrawState>();
    d.set_phase(2);
    d.set_round_text("Round 2/3".into());
    d.set_timer("0:38".into());
    d.set_timer_fraction(0.475);
    d.set_is_drawer(true);
    d.set_drawer_name("Alice".into());
    d.set_word_label("Draw this:".into());
    d.set_shaped_word("rubber duck".into());
    d.set_hint_len("6 4".into());
    d.set_can_undo(true);
    d.set_can_clear(true);
    d.set_palette(model(crate::draw::PALETTE.map(|c| {
        slint::Color::from_rgb_u8((c >> 16) as u8, (c >> 8) as u8, c as u8)
    })));
    d.set_players(model(
        ["Maya", "Bob", "Alice", "Sam"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| DrawPlayerRow {
                session_id: i as i32 + 1,
                nickname: name.into(),
                score: [740, 685, 610, 580][i],
                rank: i as i32 + 1,
                drawing: i == 2,
                is_self: i == 2,
                host: i == 0,
                ..Default::default()
            }),
    ));
    d.set_chat(model(
        [
            ("Sam", "lemon"),
            ("Bob", "chicken"),
            ("Maya", "duck"),
            ("Sam", "bath toy"),
        ]
        .map(|(name, guess)| DrawChatRow {
            kind: 1,
            nickname: name.into(),
            text: guess.into(),
        }),
    ));
    d.set_canvas(duck());
    save_game("draw", &screen.shot("draw", 1024, 640), 1024, 640);
}

/// Replay the sketch through the game's brush and bucket.
fn duck() -> Image {
    use mumina_draw::surface::{DrawingSurface, H, W, q};
    use mumina_draw::wire::DrawOp;
    let mut board = DrawingSurface::new();
    let stroke = |color, width: u16, path: &[(u16, u16)]| DrawOp::Stroke {
        color,
        points: path
            .iter()
            .flat_map(|&(x, y)| [x, y, width].map(|v| q(f64::from(v))))
            .collect(),
    };
    let ink = 0x312331;
    let blue = 0x00b2ff;
    board.load(&[
        stroke(
            ink,
            18,
            &[
                (215, 390),
                (270, 460),
                (385, 458),
                (506, 405),
                (598, 410),
                (540, 330),
                (562, 182),
                (704, 110),
                (851, 147),
                (914, 288),
                (842, 435),
                (949, 550),
                (891, 678),
                (692, 716),
                (403, 691),
                (260, 599),
                (215, 390),
                (215, 390),
            ],
        ),
        DrawOp::Fill {
            x: 700,
            y: 300,
            color: 0xffe400,
        },
        stroke(
            ink,
            15,
            &[
                (859, 304),
                (938, 323),
                (1040, 282),
                (1017, 366),
                (908, 403),
                (860, 372),
                (859, 304),
                (859, 304),
            ],
        ),
        DrawOp::Fill {
            x: 923,
            y: 350,
            color: 0xff7100,
        },
        stroke(ink, 57, &[(768, 257)]),
        stroke(0xffffff, 16, &[(778, 245)]),
        stroke(0xffac8e, 34, &[(713, 326), (752, 325)]),
        stroke(
            0xe8a200,
            17,
            &[(375, 508), (479, 591), (637, 548), (673, 457)],
        ),
        stroke(0xffffff, 19, &[(608, 241), (627, 198), (682, 178)]),
        stroke(
            blue,
            14,
            &[(0, 620), (120, 570), (226, 665), (304, 626), (304, 626)],
        ),
        stroke(
            blue,
            14,
            &[
                (917, 613),
                (964, 660),
                (1070, 560),
                (1200, 625),
                (1200, 625),
            ],
        ),
        DrawOp::Fill {
            x: 50,
            y: 800,
            color: 0x89e2ff,
        },
        stroke(blue, 13, &[(132, 725), (230, 709), (354, 749)]),
        stroke(blue, 14, &[(819, 754), (945, 701), (1083, 716)]),
        stroke(0xffffff, 15, &[(435, 795), (563, 764), (710, 790)]),
    ]);
    Image::from_rgba8(crate::pixels::rgba_from_bytes(board.pixels(), W as u32, H as u32).unwrap())
}
