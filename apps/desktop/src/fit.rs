//! Every screen has to be usable at the smallest size its window allows. Renders the windows
//! headless; `MUMINA_UI_SHOTS=<dir>` saves each screen as a PNG. The race window's screens are in
//! `racing/shots.rs`, connecting and accounts in `fit/account.rs`.
use crate::*;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, ModelRc, PhysicalSize, SharedString};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{Arc, Mutex};

mod account;
mod badges;
mod chat;
mod clipboard;
mod editors;
mod files;
mod full_video;
#[cfg(feature = "games")]
mod games;
mod moderation;
mod music;
mod readme;
mod server;

type Events = Arc<Mutex<Vec<Box<dyn FnOnce() + Send>>>>;

struct Headless {
    window: Rc<MinimalSoftwareWindow>,
    /// Slint takes the first proxy for the whole process, but every test has a thread and events
    /// of its own: that first one stays out.
    started: Cell<bool>,
}

struct Proxy(Events);

impl platform::EventLoopProxy for Proxy {
    fn quit_event_loop(&self) -> Result<(), slint::EventLoopError> {
        Ok(())
    }

    fn invoke_from_event_loop(
        &self,
        event: Box<dyn FnOnce() + Send>,
    ) -> Result<(), slint::EventLoopError> {
        self.0.lock().unwrap().push(event);
        Ok(())
    }
}

thread_local! {
    static EVENTS: Events = Events::default();
}

/// What background work has sent to the UI since the last time.
pub fn run_events() {
    platform::update_timers_and_animations();
    let events = EVENTS.with(|e| std::mem::take(&mut *e.lock().unwrap()));
    for event in events {
        event();
    }
}

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.window.clone())
    }

    fn new_event_loop_proxy(&self) -> Option<Box<dyn platform::EventLoopProxy>> {
        self.started
            .replace(true)
            .then(|| Box::new(Proxy(EVENTS.with(Arc::clone))) as Box<_>)
    }

    fn set_clipboard_text(&self, text: &str, kind: platform::Clipboard) {
        if kind == platform::Clipboard::DefaultClipboard {
            set_clipboard(text);
        }
    }

    fn clipboard_text(&self, kind: platform::Clipboard) -> Option<String> {
        (kind == platform::Clipboard::DefaultClipboard).then(clipboard)
    }
}

thread_local! {
    static CLIPBOARD: RefCell<String> = const { RefCell::new(String::new()) };
}

fn set_clipboard(text: &str) {
    CLIPBOARD.with_borrow_mut(|clip| text.clone_into(clip));
}

fn clipboard() -> String {
    CLIPBOARD.with_borrow(Clone::clone)
}

/// For tests of what is behind a window: nothing is drawn.
pub fn headless() {
    Screen::new();
}

/// The one window of a test. Create it before the component it shows.
struct Screen(Rc<MinimalSoftwareWindow>);

impl Screen {
    fn new() -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        platform::set_platform(Box::new(Headless {
            window: window.clone(),
            started: Cell::new(false),
        }))
        .unwrap();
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

#[test]
fn phone_share_dialog_fits() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(true);
    ui.show().unwrap();
    let share = ui.global::<ShareDialogState>();
    let (pick, raise) = flag();
    share.on_source_pressed(raise);
    let (test, raise) = flag();
    share.on_test_pressed(raise);
    let (start, raise) = flag();
    share.on_start(raise);
    let (sound, raise) = flag();
    share.on_set_sound(move |_| raise());
    share.set_sources(model(
        ["Phone Screen", "Front camera", "Back camera"]
            .into_iter()
            .enumerate()
            .map(|(i, name)| ShareSource {
                name: name.into(),
                detail: if i == 0 {
                    "Android screen picker"
                } else {
                    "Camera"
                }
                .into(),
                primary: i == 0,
                kind: if i == 0 { 1 } else { 3 },
            }),
    ));
    share.set_source_index(0);
    share.set_audio_supported(true);
    share.set_audio_note("Mumina is excluded. Some apps block sound capture.".into());
    for (w, h) in [(390, 800), (800, 390)] {
        share.set_open(true);
        share.set_can_start(false);
        share.set_quality_shown(false);
        share.set_source_state(ShareSourceState::Picking);
        share.set_source_button("Choose…".into());
        share.set_source_text(
            "Allow screen capture in Android. Nothing is sent before you tap Start Sharing.".into(),
        );
        share.set_test(ShareTest::Needed);
        share.set_test_text("Test your upload speed.".into());
        share.set_test_button("Test Connection".into());
        screen.shot("phone-share-pick", w, h);
        let right = if w == 390 { (280, 360) } else { (555, 674) };
        let body_y = if w == 390 { (360, 560) } else { (105, 310) };
        assert!(screen.reaches(&pick, right, body_y), "Choose at {w}");
        assert!(screen.reaches(&test, right, body_y), "Test at {w}");
        assert!(share.get_open(), "dialog stayed open during pick at {w}");
        share.set_source_state(ShareSourceState::Ready);
        share.set_source_text(
            "Ready: 864 x 1920 at 120 Hz. Nothing is sent before you tap Start Sharing.".into(),
        );
        share.set_source_button("Choose Again…".into());
        share.set_test(ShareTest::Ready);
        share.set_test_text("Upload speed: 24 Mbps".into());
        share.set_test_button("Test Again".into());
        share.set_quality_shown(true);
        share.set_resolutions(texts(&["720p", "1080p"]));
        share.set_resolution_index(1);
        share.set_frame_rates(texts(&["15 fps", "30 fps", "60 fps"]));
        share.set_frame_rate_index(1);
        share.set_output_size("Others get a picture of 864 x 1920 pixels.".into());
        share.set_can_start(true);
        screen.shot("phone-share", w, h);
        let start_y = if w == 390 { (700, 745) } else { (325, 372) };
        assert!(screen.reaches(&start, right, start_y), "Start at {w}");
        assert!(share.get_open(), "dialog stayed open after start at {w}");
        let left = if w == 390 { (42, 132) } else { (140, 238) };
        screen.scroll_down(left.0 as f32 + 40., if w == 390 { 510. } else { 275. });
        screen.shot("phone-share-sound", w, h);
        let sound_y = if w == 390 { (630, 690) } else { (160, 320) };
        assert!(screen.reaches(&sound, left, sound_y), "Sound at {w}");
        assert!(share.get_open(), "dialog stayed open after sound at {w}");
        share.set_open(false);
        screen.settle();
    }
}

#[cfg(feature = "games")]
pub(crate) fn save_game(name: &str, bytes: &[u8], w: u32, h: u32) {
    image::save_buffer(
        readme::site_asset(name),
        bytes,
        w,
        h,
        image::ColorType::Rgba8,
    )
    .unwrap();
}

#[test]
fn release_notes_fit_and_dismiss_on_desktop_and_phone() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let u = ui.global::<UpdateState>();
    u.set_version("10.1.1".into());
    u.set_notes("Voice shortcuts\n• Use a single key to mute your microphone and bots.\n\nUpdates\n• See release notes after installing an update.\n".repeat(6).into());
    for (width, height) in [(760, 500), (360, 580)] {
        ui.global::<Theme>().set_touch(width < 500);
        u.set_notes_open(true);
        screen.shot("whats-new", width, height);
        let x = width as f32 / 2. + if width < 500 { 110. } else { 185. };
        let y = height as f32 / 2. + if width < 500 { 148. } else { 155. };
        let position = LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            screen.0.dispatch_event(event);
        }
        screen.settle();
        assert!(
            !u.get_notes_open(),
            "Got it was unreachable at {width}x{height}"
        );
    }
}

#[test]
fn the_bot_shortcut_can_be_captured_and_cleared() {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.show().unwrap();
    let s = ui.global::<SettingsState>();
    s.set_tab("general".into());
    s.set_open(true);
    let weak = ui.as_weak();
    s.on_hotkey_captured(move |text| {
        let ui = weak.unwrap();
        let state = ui.global::<SettingsState>();
        assert_eq!(state.get_capture_action(), 3);
        let mut draft = state.get_draft();
        draft.mute_bots_hotkey = crate::settings_ui::key_name(&text).unwrap().into();
        state.set_draft(draft);
    });
    screen.shot("shortcut-start", 760, 500);
    screen.scroll_down(450., 250.);
    screen.shot("shortcuts", 760, 500);
    let click = |x| {
        let position = LogicalPosition::new(x, 320.);
        let button = PointerEventButton::Left;
        for event in [
            WindowEvent::PointerMoved { position },
            WindowEvent::PointerPressed { position, button },
            WindowEvent::PointerReleased { position, button },
        ] {
            screen.0.dispatch_event(event);
        }
        screen.settle();
    };
    click(585.);
    assert!(s.get_capturing_hotkey());
    let text: SharedString = slint::platform::Key::F9.into();
    screen
        .0
        .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    screen.0.dispatch_event(WindowEvent::KeyReleased { text });
    screen.settle();
    assert_eq!(s.get_draft().mute_bots_hotkey, "F9");
    assert!(!s.get_capturing_hotkey());
    click(681.);
    assert!(s.get_draft().mute_bots_hotkey.is_empty());
}
