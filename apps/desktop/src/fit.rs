//! Every screen has to be usable at the smallest size its window allows. Renders the main
//! and Draw & Guess windows headless; `MUMINA_UI_SHOTS=<dir>` saves each screen as a PNG.
use crate::*;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{Image, LogicalPosition, ModelRc, PhysicalSize, SharedString};
use std::cell::Cell;
use std::rc::Rc;

mod readme;

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

/// The one window of a test. Create it before the component it shows.
struct Screen(Rc<MinimalSoftwareWindow>);

impl Screen {
    fn new() -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
        Self(window)
    }

    fn settle(&self) {
        for _ in 0..3 {
            platform::update_timers_and_animations();
        }
    }

    fn shot(&self, name: &str, width: u32, height: u32) -> Vec<u8> {
        self.0.set_size(PhysicalSize::new(width, height));
        // Sizes that follow from other sizes settle over a few frames.
        for _ in 0..2 {
            self.settle();
            self.0.take_snapshot().unwrap();
        }
        let frame = self.0.take_snapshot().unwrap();
        if let Some(dir) = std::env::var_os("MUMINA_UI_SHOTS") {
            let path = std::path::Path::new(&dir).join(format!("{name}-{width}x{height}.png"));
            let color = image::ColorType::Rgba8;
            image::save_buffer(path, frame.as_bytes(), frame.width(), frame.height(), color)
                .unwrap();
        }
        frame.as_bytes().to_vec()
    }

    /// Click everywhere in the box, from the bottom up, until `hit` says it was reached.
    fn reaches(&self, hit: &Cell<bool>, (x0, x1): (i32, i32), (y0, y1): (i32, i32)) -> bool {
        hit.set(false);
        for y in (y0..y1).rev().step_by(10) {
            for x in (x0..x1).step_by(30) {
                let position = LogicalPosition::new(x as f32, y as f32);
                let button = PointerEventButton::Left;
                for e in [
                    WindowEvent::PointerMoved { position },
                    WindowEvent::PointerPressed { position, button },
                    WindowEvent::PointerReleased { position, button },
                ] {
                    self.0.dispatch_event(e);
                }
                self.settle();
                if hit.get() {
                    return true;
                }
            }
        }
        false
    }

    /// Far more wheel than any page needs to reach its end.
    fn scroll_down(&self, x: f32, y: f32) {
        for _ in 0..60 {
            self.0.dispatch_event(WindowEvent::PointerScrolled {
                position: LogicalPosition::new(x, y),
                delta_x: 0.,
                delta_y: -60.,
            });
            self.settle();
        }
    }
}

/// A flag, and the callback that raises it.
fn flag() -> (Rc<Cell<bool>>, impl Fn() + 'static) {
    let hit = Rc::new(Cell::new(false));
    let raise = hit.clone();
    (hit, move || raise.set(true))
}

fn model<T: Clone + 'static>(rows: impl IntoIterator<Item = T>) -> ModelRc<T> {
    ModelRc::from(rows.into_iter().collect::<Vec<_>>().as_slice())
}

fn texts(rows: &[&str]) -> ModelRc<SharedString> {
    model(rows.iter().map(|&r| SharedString::from(r)))
}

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
fn the_main_window_fits() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    draw_lobby(&ui.global::<DrawState>());
    store.set_page(3);
    for (w, h) in [(760, 500), (1000, 660), (1920, 1080)] {
        screen.shot("app-draw", w, h);
    }
    let (saved, raise) = flag();
    ui.global::<DrawState>().on_save_words_as_list(raise);
    screen.shot("app-draw", 760, 500);
    screen.scroll_down(300., 300.);
    screen.shot("app-draw-end", 760, 500);
    assert!(screen.reaches(&saved, (20, 510), (120, 495)));

    store.set_page(0);
    let share = ui.global::<ShareDialogState>();
    share.set_open(true);
    share.set_loading(false);
    share.set_requires_app(false);
    share.set_audio_supported(true);
    share.set_share_audio(true);
    share.set_audio_apps(texts(&["All sound", "Firefox"]));
    share.set_audio_note("Your own voice is left out.".into());
    share.set_codec_text("H.264 on the graphics card, about 12 Mbit/s.".into());
    share.set_sources(model((0..8).map(|_| ShareSource::default())));
    share.set_error("The portal closed before a screen was chosen.".into());
    let (started, raise) = flag();
    share.on_start(raise);
    screen.shot("share", 760, 500);
    assert!(screen.reaches(&started, (560, 650), (440, 480)));
    screen.shot("share", 1000, 660);
    share.set_open(false);

    let party = ui.global::<PartyState>();
    party.set_active(true);
    party.set_joined(true);
    party.set_has_video(true);
    party.set_large(true);
    let (skipped, raise) = flag();
    party.on_skip(raise);
    screen.shot("party", 760, 500);
    assert!(screen.reaches(&skipped, (500, 750), (400, 495)));
    party.set_active(false);

    ui.global::<ConnectState>().set_open(true);
    screen.shot("connect", 760, 500);
    ui.global::<ConnectState>().set_open(false);

    let coop = ui.global::<CoopState>();
    coop.set_ready(true);
    store.set_page(4);
    for tab in 0..3 {
        coop.set_tab(tab);
        screen.shot(&format!("coop-{tab}"), 760, 500);
        screen.scroll_down(380., 300.);
        screen.shot(&format!("coop-{tab}-end"), 760, 500);
    }
}

#[test]
fn settings_fit_the_main_window() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let s = ui.global::<SettingsState>();
    s.set_open(true);
    let mut draft = s.get_draft();
    draft.advanced_mode = true;
    s.set_draft(draft);
    for tab in [
        "general",
        "audio",
        "sounds",
        "share",
        "audio_io",
        "dpdfnet",
        "vad",
        "opus",
        "network",
        "identity",
        "diagnostics",
        "emoji",
    ] {
        s.set_tab(tab.into());
        screen.shot(&format!("settings-{tab}"), 760, 500);
        screen.scroll_down(450., 250.);
        screen.shot(&format!("settings-{tab}-end"), 760, 500);
    }
}

#[test]
fn draw_and_guess_fits_a_phone() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(true);
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_page(3);
    let d = ui.global::<DrawState>();
    draw_lobby(&d);
    for (w, h) in [(390, 800), (800, 390)] {
        d.set_phase(0);
        screen.shot("phone-lobby", w, h);
        d.set_phase(4);
        screen.shot("phone-over", w, h);
    }
    d.set_phase(-1);
    store.set_page(0);
    let party = ui.global::<PartyState>();
    party.set_active(true);
    party.set_joined(true);
    party.set_has_video(true);
    screen.shot("phone-party", 390, 800);
}
