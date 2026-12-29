//! The pictures in the README, drawn from the real UI with made-up people. Refresh them with
//! `cargo test -p mumina-desktop --lib readme_pictures -- --ignored`.
use super::*;
use crate::files::testing::{Browser, library};
use crate::music::testing::Player;
use slint::{Image, Model as _, Rgba8Pixel, SharedPixelBuffer};

/// A plain round avatar, light at the top.
fn avatar(rgb: [u8; 3]) -> Image {
    let size = 64;
    let mut px = SharedPixelBuffer::<Rgba8Pixel>::new(size, size);
    for (i, p) in px.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (
            (i as u32 % size) as f32 - 31.5,
            (i as u32 / size) as f32 - 31.5,
        );
        let tone = 1.15 - (y + 32.) / 110.;
        let alpha = (32. - x.hypot(y)).clamp(0., 1.);
        let [r, g, b] = rgb.map(|c| (f32::from(c) * tone * alpha).min(255. * alpha) as u8);
        *p = Rgba8Pixel::new(r, g, b, (alpha * 255.) as u8);
    }
    Image::from_rgba8_premultiplied(px)
}

fn face(name: &str) -> Image {
    avatar(match name {
        "Alice" => [70, 160, 110],
        "Bob" => [200, 110, 60],
        "Maya" => [150, 95, 200],
        "Sam" => [70, 130, 200],
        _ => [110, 120, 135],
    })
}

fn channel(id: i32, name: &str, count: i32) -> TreeRow {
    TreeRow {
        channel_id: id,
        name: name.into(),
        count,
        ..TreeRow::default()
    }
}

fn person(id: i32, name: &str) -> TreeRow {
    TreeRow {
        kind: 1,
        session_id: id,
        name: name.into(),
        avatar: face(name),
        in_voice: true,
        local_volume: 100,
        ..TreeRow::default()
    }
}

fn message(author: &str, time: &str, body: &str) -> ChatRow {
    ChatRow {
        id: time.into(),
        author: author.into(),
        nickname: author.into(),
        avatar: face(author),
        time: time.into(),
        body: body.into(),
        rich: crate::links::styled(body),
        header: true,
        game_channel: -1,
        ..ChatRow::default()
    }
}

fn stage(ui: &AppWindow) {
    let s = ui.global::<Store>();
    s.set_ready(true);
    s.set_connected(true);
    s.set_status_text("Home (9 ms)".into());
    s.set_window_subtitle("Home".into());
    s.set_online_count(5);
    s.set_tree(model([
        channel(1, "Lobby", 1),
        TreeRow {
            self_muted: true,
            ..person(1, "Sam")
        },
        TreeRow {
            joined: true,
            selected: true,
            ..channel(2, "Living room", 4)
        },
        TreeRow {
            is_self: true,
            speaking: true,
            ..person(2, "Alice")
        },
        TreeRow {
            sharing: true,
            ..person(3, "Bob")
        },
        person(4, "Maya"),
        TreeRow {
            is_bot: true,
            local_volume: 65,
            ..person(5, "MusicBot")
        },
        TreeRow {
            unread: 2,
            ..channel(3, "Projects", 0)
        },
    ]));
    s.set_selected_channel(2);
    s.set_selected_channel_name("Living room".into());
    s.set_selected_channel_desc("Voice and everything else".into());
    s.set_current_channel(2);
    s.set_current_channel_name("Living room".into());
    s.set_local_speaking(true);
    s.set_input_level(0.45);
    s.set_voice_mode_text("VAD".into());
    s.set_can_watch_together(true);
    s.set_messages(model([
        ChatRow {
            pinned: true,
            ..message(
                "Bob",
                "20:11",
                "Backups moved to the new disk, the old one can go.",
            )
        },
        message(
            "Maya",
            "20:12",
            "Nice. I can't hear your keyboard any more, by the way.",
        ),
        ChatRow {
            reply: "Maya: I can't hear your keyboard any more, by the way.".into(),
            ..message(
                "Bob",
                "20:13",
                "That's the noise cancellation. Same keyboard.",
            )
        },
        ChatRow {
            own: true,
            att_kind: 2,
            att_name: "cabin-weekend.mp4".into(),
            att_size: "148.2 MiB".into(),
            att_media_id: "clip".into(),
            ..message("Alice", "20:15", "Here's the video from the cabin:")
        },
        message("Maya", "20:16", "Let's watch it together when Sam is back."),
        ChatRow {
            att_kind: 4,
            att_name: "floor-plan.pdf".into(),
            att_size: "2.4 MiB".into(),
            att_media_id: "plan".into(),
            ..message(
                "Bob",
                "20:18",
                "Sharing my screen now. The plan, if you want it bigger:",
            )
        },
    ]));
    let music = ui.global::<MusicBar>();
    music.set_visible(true);
    music.set_bot_name("MusicBot".into());
    music.set_title("Evening mix".into());
    music.set_artist("Shared playlist".into());
    music.set_status(2);
    music.set_progress(0.46);
    music.set_time_text("1:52 / 4:03".into());
}

/// Twice the pixels, for sharp text.
fn sharpen(screen: &Screen) {
    screen
        .0
        .dispatch_event(WindowEvent::ScaleFactorChanged { scale_factor: 2. });
}

fn save(screen: &Screen, name: &str, width: u32, height: u32) {
    let bytes = screen.shot(name, 2 * width, 2 * height);
    let path = format!(
        "{}/../../docs/images/{name}.png",
        env!("CARGO_MANIFEST_DIR")
    );
    let rgb: Vec<u8> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    image::save_buffer(path, &rgb, 2 * width, 2 * height, image::ColorType::Rgb8).unwrap();
}

fn picture(name: &str, touch: bool, width: u32, height: u32) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    ui.show().unwrap();
    sharpen(&screen);
    stage(&ui);
    ui.global::<Store>().set_arcade(!touch);
    save(&screen, name, width, height);
}

#[test]
#[ignore = "overwrites the pictures in docs/images"]
fn readme_pictures_files() {
    let screen = Screen::new();
    let browser = Browser::new(library());
    let own = browser.window();
    own.show().unwrap();
    sharpen(&screen);
    let state = own.global::<FilesState>();
    state.invoke_go("f1".into());
    let photo = state.get_items().iter().find(|t| t.kind == 1).unwrap();
    state.invoke_choose(photo.id, false, false);
    save(&screen, "files", 1060, 660);
}

#[test]
#[ignore = "overwrites the pictures in docs/images"]
fn readme_pictures_music() {
    let screen = Screen::new();
    let mut player = Player::new(40, 6).with_lists();
    let own = player.open_window();
    own.show().unwrap();
    sharpen(&screen);
    own.global::<MusicState>().invoke_go(MusicTab::Playlists);
    // Covers are asked for once they are on screen.
    for _ in 0..3 {
        screen.shot("music", 2120, 1320);
        player.answer();
    }
    save(&screen, "music", 1060, 660);
}

#[test]
#[ignore = "overwrites the pictures in docs/images"]
fn readme_pictures_desktop() {
    picture("desktop", false, 1060, 660);
}

#[test]
#[ignore = "overwrites the pictures in docs/images"]
fn readme_pictures_mobile() {
    picture("mobile", true, 400, 780);
}
