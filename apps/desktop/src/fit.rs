//! Every screen has to be usable at the smallest size its window allows. Renders the windows
//! headless; `MUMINA_UI_SHOTS=<dir>` saves each screen as a PNG. The race window's screens are in
//! `racing/shots.rs`, connecting and accounts in `fit/account.rs`.
use crate::*;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, ModelRc, PhysicalSize, SharedString};
use std::cell::Cell;
use std::rc::Rc;

mod account;
mod chat;
#[cfg(feature = "games")]
mod games;
mod moderation;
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

#[test]
fn the_main_window_fits() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    store.set_arcade(true);
    store.set_arcade_challenges(2);
    store.set_arcade_games(1);
    let (menu, raise) = flag();
    store.on_open_arcade_menu(move |_, _| raise());
    screen.shot("app", 760, 500);
    assert!(screen.reaches(&menu, (5, 250), (36, 62)));

    store.set_ready(true);
    store.set_current_channel(1);
    store.set_current_channel_name("Voice 1".into());
    store.set_echo_cancellation(true);
    let (toggled, raise) = flag();
    store.on_toggle_echo_cancellation(raise);
    let (left, raise) = flag();
    store.on_leave_voice(raise);
    screen.shot("voice-buttons", 760, 500);
    // The right column, from the bottom up: Leave Voice, then Echo Cancel.
    assert!(screen.reaches(&left, (130, 250), (470, 498)));
    assert!(!toggled.get());
    assert!(screen.reaches(&toggled, (130, 250), (430, 462)));
    store.set_self_muted(true);
    store.set_self_deafened(true);
    store.set_local_sharing(true);
    screen.shot("voice-buttons-active", 760, 500);

    let share = ui.global::<ShareDialogState>();
    share.set_open(true);
    share.set_loading(false);
    share.set_audio_supported(true);
    share.set_share_audio(true);
    share.set_audio_apps(texts(&["All sound (except Mumina)", "Firefox"]));
    share.set_audio_app_index(0);
    share.set_audio_note("Your own voice is left out.".into());
    share.set_sources(model((0..8).map(|i| ShareSource {
        name: format!("Monitor {}", i + 1).into(),
        detail: "1920 x 1080".into(),
        kind: 0,
        primary: i == 0,
    })));
    share.set_source_index(0);
    share.set_source_state(ShareSourceState::Ready);
    share.set_source_text(
        "Ready: 3440 x 1440 at 144 Hz. Nothing is sent before you click Start Sharing.".into(),
    );
    share.set_test(ShareTest::Ready);
    share.set_test_text("Upload speed: 24 Mbps".into());
    share.set_test_detail("Tested 2 hours ago.".into());
    share.set_test_button("Test Again".into());
    share.set_quality_shown(true);
    share.set_resolutions(texts(&["720p", "1080p", "1440p"]));
    share.set_resolution_index(1);
    share.set_frame_rates(texts(&["15 fps", "30 fps", "60 fps"]));
    share.set_frame_rate_index(2);
    share.set_output_size("Others get a picture of 1920 x 792 pixels.".into());
    share.set_limit_text("Higher settings need a faster upload.".into());
    share.set_details("Sends 8.0 Mbps with h264_vaapi.".into());
    share.set_can_start(true);
    share.set_error("The portal closed before a screen was chosen.".into());
    let (started, raise) = flag();
    share.on_start(raise);
    screen.shot("share", 760, 500);
    assert!(screen.reaches(&started, (540, 660), (440, 488)));
    screen.shot("share", 1000, 660);

    // Also render the running-test state at the smallest desktop size.
    share.set_error(SharedString::new());
    share.set_quality_shown(false);
    share.set_can_start(false);
    share.set_test(ShareTest::Running);
    share.set_test_progress(0.55);
    share.set_test_text("Testing your connection: 14 Mbps so far".into());
    share.set_test_detail("The test takes 5 to 7 seconds and uses up to 40 MB of data.".into());
    share.set_test_button("Cancel Test".into());
    screen.shot("share-testing", 760, 500);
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
    s.set_audio_notice(
        "USB Headset, USB Audio is not available. Using the default microphone until it is.".into(),
    );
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
fn a_watch_party_fits_a_phone() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(true);
    ui.show().unwrap();
    let store = ui.global::<Store>();
    store.set_connected(true);
    let party = ui.global::<PartyState>();
    party.set_active(true);
    party.set_joined(true);
    party.set_has_video(true);
    screen.shot("phone-party", 390, 800);
}
