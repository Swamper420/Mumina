//! Made-up conversations rendered with the real UI. Refresh chat and games with
//! `cargo test -p mumina-desktop --lib -- readme_pictures_desktop readme_pictures_mobile site_pictures --ignored`.
//! For Chickens use `cargo test -p mumina-games-ui site_pictures_chickens -- --ignored`.
//! Then run `cargo test -p mumina-desktop --lib sharing_picture -- --ignored` for the shared race.
use super::*;
use crate::files::testing::{Browser, library};
use crate::music::testing::Player;
use slint::{Image, Model as _, Rgba8Pixel, SharedPixelBuffer};

/// The sample sheet contains four portraits, a cabin photo and a still from the lake clip.
fn photo(x: u32, y: u32, width: u32, height: u32) -> Image {
    static SHEET: std::sync::OnceLock<image::DynamicImage> = std::sync::OnceLock::new();
    let sheet = SHEET
        .get_or_init(|| image::load_from_memory(include_bytes!("readme/weekend.jpg")).unwrap());
    let part = sheet.crop_imm(x, y, width, height).into_rgba8();
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &part, width, height,
    ))
}

fn asset(path: &str) -> Image {
    Image::load_from_path(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join(path)).unwrap()
}

fn face(name: &str) -> Image {
    let index = match name {
        "Alice" => 0,
        "Bob" => 1,
        "Maya" => 2,
        "Sam" => 3,
        _ => return asset("ui/icons/mascot.png"),
    };
    photo(index * 200 + 3, 10, 194, 194)
}

fn reactions() -> ModelRc<EmojiItem> {
    model([
        EmojiItem {
            key: "heart".into(),
            picture: asset("src/fit/readme/heart.svg"),
            count: 4,
            mine: true,
            ..Default::default()
        },
        EmojiItem {
            key: "happy_cat".into(),
            picture: face("Alice"),
            count: 2,
            ..Default::default()
        },
    ])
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
        initial: author[..1].into(),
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
            is_admin: true,
            is_superuser: true,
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
            day: "Yesterday".into(),
            ..message("Sam", "20:11", "Same cabin again next summer?")
        },
        ChatRow {
            att_kind: 1,
            att_name: "sunset.jpg".into(),
            att_size: "3.2 MiB".into(),
            att_media_id: "sunset".into(),
            thumb: photo(4, 219, 792, 320),
            thumb_state: 2,
            thumb_width: 396,
            thumb_height: 160,
            reactions: reactions(),
            ..message("Maya", "20:12", "Yes please. I miss this view already.")
        },
        ChatRow {
            own: true,
            att_kind: 2,
            att_name: "first-swim.mp4".into(),
            att_size: "18.4 MiB".into(),
            att_media_id: "clip".into(),
            thumb: photo(4, 545, 660, 252),
            thumb_state: 2,
            thumb_width: 396,
            thumb_height: 151,
            ..message(
                "Alice",
                "20:15",
                "I finally got Finn’s first jump on video!",
            )
        },
        message("Bob", "20:16", "Wait for the splash at the end."),
    ]));
    let music = ui.global::<MusicBar>();
    music.set_visible(true);
    music.set_has_art(true);
    music.set_art(photo(0, 232, 300, 300));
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
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/images")
        .join(format!("{name}.png"));
    let rgb: Vec<u8> = bytes
        .as_chunks::<4>()
        .0
        .iter()
        .flat_map(|p| [p[0], p[1], p[2]])
        .collect();
    image::save_buffer(&path, &rgb, 2 * width, 2 * height, image::ColorType::Rgb8).unwrap();
    if matches!(name, "desktop" | "mobile") {
        std::fs::copy(&path, site_asset(name)).unwrap();
    }
}

pub(super) fn site_asset(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../site/assets")
        .join(format!("{name}.png"))
}

fn picture(name: &str, touch: bool, width: u32, height: u32) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    ui.show().unwrap();
    sharpen(&screen);
    stage(&ui);
    if touch {
        ui.global::<Store>().set_mobile_pane(1);
    }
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
#[ignore = "refreshes desktop chat in docs/images and site/assets"]
fn readme_pictures_desktop() {
    picture("desktop", false, 840, 660);
}

#[test]
#[ignore = "refreshes mobile chat in docs/images and site/assets"]
fn readme_pictures_mobile() {
    picture("mobile", true, 400, 780);
}

#[test]
#[cfg(feature = "games")]
#[ignore = "refreshes screen sharing after site_pictures_race"]
fn sharing_picture() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    sharpen(&screen);
    stage(&ui);
    let s = ui.global::<Store>();
    s.set_arcade(true);
    s.set_stage_expanded(true);
    s.set_shares(model([ShareTile {
        session_id: 3,
        name: "Bob".into(),
        source: "Mumina Racing".into(),
        has_audio: true,
        audio_volume: 65,
        has_frame: true,
        frame: Image::load_from_path(&site_asset("nordschleife")).unwrap(),
        ..Default::default()
    }]));
    save_game("sharing", &screen.shot("sharing", 2120, 1160), 2120, 1160);
}

fn fill_video(ui: &AppWindow) {
    let video = ui.global::<VideoEditState>();
    video.set_name("first-swim.mp4".into());
    video.set_duration(30_000.);
    video.set_start(6_000.);
    video.set_position(15_000.);
    video.set_end(24_000.);
    video.set_time_text("0:06.0 – 0:24.0  (0:18.0 stays)".into());
    video.set_frame(photo(4, 545, 660, 252));
    video.set_has_frame(true);
    video.set_strip(model((0..12).map(|i| photo(220 - i * 18, 545, 448, 252))));
    video.set_sizes(texts(&[
        "Original (only cut)",
        "720p",
        "480p",
        "Fit under...",
    ]));
    video.set_size_notes(texts(&["~43 MiB", "~9 MiB", "~5 MiB", "you choose"]));
    video.set_start_text("from 0:06.0".into());
    video.set_end_text("to 0:24.0".into());
    video.set_length_text("0:18.0 stays".into());
    video.set_position_text("0:15.0".into());
    video.set_size_index(3);
    video.set_converts(true);
    video.set_limited(true);
    video.set_limit_mb("20".into());
    video.set_estimate("About 18.4 MiB, now 72.0 MiB  ·  1920 × 734".into());
    video.set_open(true);
}

/// A photo with a few things drawn on it, by the editor itself.
fn edit_sunset(ui: &AppWindow) {
    use mumina_photo::{Editor, Point, Tool};
    let sheet = image::load_from_memory(include_bytes!("readme/weekend.jpg")).unwrap();
    let pixels = sheet.crop_imm(4, 219, 792, 320).into_rgba8();
    let mut e = Editor::new(pixels, crate::fonts::bold_sans().to_vec());
    e.set_view(1100, 1000);
    let draw = |e: &mut Editor, tool, color, from: (f32, f32), to: (f32, f32)| {
        e.set_tool(tool);
        e.set_color(color);
        e.press(Point::new(from.0, from.1), Point::new(0.02, 0.02));
        e.drag(Point::new(to.0, to.1), false);
        e.release();
    };
    let (yellow, teal) = ([0xff, 0xd4, 0x00], [0x1f, 0xb8, 0xb0]);
    draw(&mut e, Tool::Arrow, yellow, (0.36, 0.32), (0.49, 0.62));
    draw(&mut e, Tool::Text, yellow, (0.25, 0.2), (0.25, 0.2));
    e.set_text("Look at this!");
    e.end_text();
    draw(&mut e, Tool::Ellipse, teal, (0.44, 0.66), (0.67, 0.93));
    e.set_tool(Tool::Select);
    e.press(Point::new(0.55, 0.8), Point::new(0.02, 0.02));
    e.release();

    let state = ui.global::<PhotoEditState>();
    state.set_colors(crate::photo_editor::palette());
    state.set_name("sunset.jpg".into());
    state.set_size_text("792 × 320".into());
    crate::photo_editor::present(&state, &mut e);
}

#[test]
#[ignore = "refreshes the site's photo editor, video editor and server screenshots"]
fn site_pictures_editors_and_server() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    sharpen(&screen);
    stage(&ui);
    let capture = |name| {
        let (w, h) = (1680, 1200);
        let frame = screen.shot(name, w, h);
        image::save_buffer(site_asset(name), &frame, w, h, image::ColorType::Rgba8).unwrap();
    };

    let still = ui.global::<PhotoEditState>();
    edit_sunset(&ui);
    still.set_open(true);
    capture("photo-editor");
    still.set_open(false);

    let video = ui.global::<VideoEditState>();
    fill_video(&ui);
    capture("video-editor");
    video.set_open(false);

    crate::server::sample::fill(&ui);
    ui.global::<SettingsState>().set_open(true);
    ui.global::<SettingsState>().set_tab("server".into());
    ui.global::<ServerState>().set_page(ServerPage::Statistics);
    capture("server");
}
