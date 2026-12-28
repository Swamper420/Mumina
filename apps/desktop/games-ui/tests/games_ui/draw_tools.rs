//! The drawing tools stay in reach in the phone and desktop layouts of the Draw & Guess window.
use mumina_games_ui::{DrawChatRow, DrawState, DrawWindow, Theme};
use slint::{Color, ComponentHandle, PhysicalSize};

use crate::harness::{click, headless, model, settle};

#[test]
fn draw_tools_stay_reachable() {
    let window = headless();
    let ui = DrawWindow::new().unwrap();
    let draw = ui.global::<DrawState>();
    draw.set_phase(2);
    draw.set_is_drawer(true);
    let palette: Vec<Color> = (0..26u8)
        .map(|i| Color::from_rgb_u8(i * 9, 255 - i * 9, 128))
        .collect();
    draw.set_palette(model(palette.clone()));
    draw.set_chat(model(
        (0..12)
            .map(|i| DrawChatRow {
                kind: 1,
                nickname: "Guesser".into(),
                text: format!("guess {i}").into(),
            })
            .collect(),
    ));
    ui.show().unwrap();
    // Phone: both rows of colours sit above the chat panel (30 % of the height), not under it.
    ui.global::<Theme>().set_touch(true);
    window.set_size(PhysicalSize::new(390, 800));
    settle(&window);
    for colour in [palette[0], palette[13]] {
        let found = (430u16..570).step_by(5).any(|y| {
            click(&window, 66., y.into());
            settle(&window);
            draw.get_color() == colour
        });
        assert!(found, "{colour:?} is out of reach");
    }
    // Default desktop window: the shorter two-row toolbar.
    ui.global::<Theme>().set_touch(false);
    window.set_size(PhysicalSize::new(1180, 780));
    settle(&window);
    click(&window, 258., 742.);
    assert_eq!(draw.get_color(), palette[0]);
}
