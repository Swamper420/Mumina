//! One running game on the screen: its window, or the main window on phones.

use std::cell::{Cell, RefCell};
use std::rc::{Rc, Weak};
use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_arcade_client::mumina_arcade::Manifest;
use mumina_arcade_client::mumina_arcade::abi::{Button, ClientEvent, PointerKind, Screen};
use mumina_arcade_client::{Choice, Picture, Play, Request, Status};
use slint::{ComponentHandle, Image, Rgba8Pixel, SharedPixelBuffer, Timer};

use super::keys;
use super::shell::AppShell;
use crate::app::ArcadePresenter;
use crate::{AppWindow, GamePhase, GameState, GameWindow};

thread_local! {
    static GAMES: RefCell<Vec<Weak<GameUi>>> = const { RefCell::new(Vec::new()) };
}

pub(super) fn find(number: u64) -> Option<Rc<GameUi>> {
    GAMES.with_borrow_mut(|games| {
        games.retain(|game| game.strong_count() > 0);
        let mut games = games.iter().filter_map(Weak::upgrade);
        games.find(|game| game.number == number)
    })
}

/// The game of this number has a new picture or status.
pub(super) fn changed(number: u64) {
    if let Some(game) = find(number) {
        game.refresh();
    }
}

pub(super) fn request(number: u64, request: Request) {
    if let Some(game) = find(number) {
        game.answer(request);
    }
}

enum Surface {
    Own(GameWindow),
    Main(AppWindow),
}

const PASTE_GESTURE_TTL: Duration = Duration::from_secs(2);
const COPY_MIN_INTERVAL: Duration = Duration::from_millis(250);

pub(super) struct GameUi {
    pub(super) id: String,
    pub(super) number: u64,
    #[cfg_attr(not(target_os = "android"), allow(dead_code))]
    landscape: bool,
    app: Weak<ArcadePresenter>,
    surface: Surface,
    shell: Arc<AppShell>,
    play: RefCell<Option<Play>>,
    choice: RefCell<Choice>,
    screen: Cell<Option<Screen>>,
    /// How long the game wants to record.
    record_ms: Cell<u32>,
    /// Short-lived gesture token set on Ctrl/Cmd+V while focused; consumed on `Request::Paste`.
    paste_gesture: Cell<Option<Instant>>,
    /// Rate-limit timestamp for `Request::Copy`.
    last_copy: Cell<Option<Instant>>,
}

impl GameUi {
    /// Show a window for a game. It starts once the window has a size.
    pub(super) fn open(
        app: &Rc<ArcadePresenter>,
        manifest: &Manifest,
        icon: Option<Image>,
        touch: bool,
        choice: Choice,
    ) -> Result<Rc<Self>, slint::PlatformError> {
        thread_local!(static LAST: Cell<u64> = const { Cell::new(0) });
        let number = LAST.get() + 1;
        LAST.set(number);
        let surface = if touch {
            Surface::Main(app.ui.clone_strong())
        } else {
            Surface::Own(GameWindow::new()?)
        };
        let game = Rc::new(Self {
            id: manifest.id.clone(),
            number,
            landscape: manifest.landscape,
            app: Rc::downgrade(app),
            surface,
            shell: Arc::new(AppShell::new(number)),
            play: RefCell::default(),
            choice: RefCell::new(choice),
            screen: Cell::default(),
            record_ms: Cell::default(),
            paste_gesture: Cell::default(),
            last_copy: Cell::default(),
        });
        GAMES.with_borrow_mut(|games| games.push(Rc::downgrade(&game)));
        game.wire(app);
        let state = game.state();
        state.set_name(manifest.name.as_str().into());
        state.set_icon(icon.unwrap_or_else(|| app.ui.get_mumina_icon()));
        game.reset();
        game.present();
        // The window may have its size already.
        let weak = Rc::downgrade(&game);
        Timer::single_shot(Duration::ZERO, move || {
            if let Some(game) = weak.upgrade() {
                game.measured();
            }
        });
        Ok(game)
    }

    fn state(&self) -> GameState<'_> {
        match &self.surface {
            Surface::Own(window) => window.global::<GameState>(),
            Surface::Main(window) => window.global::<GameState>(),
        }
    }

    fn window(&self) -> &slint::Window {
        match &self.surface {
            Surface::Own(window) => window.window(),
            Surface::Main(window) => window.window(),
        }
    }

    /// Back to how a game begins.
    fn reset(&self) {
        let state = self.state();
        state.set_phase(GamePhase::Loading);
        state.set_text("Starting…".into());
        state.set_progress(-1.);
        state.set_picture(Image::default());
        state.set_room("".into());
        state.set_typing(false);
        state.set_menu_open(false);
        state.set_wants_mic(0);
        state.set_recording(false);
    }

    /// Bring the game to the front.
    pub(super) fn present(&self) {
        match &self.surface {
            Surface::Own(window) => {
                window.window().set_minimized(false);
                crate::pages::focus(window);
            }
            Surface::Main(_) => {
                #[cfg(target_os = "android")]
                crate::android::set_full_view(true, self.landscape);
            }
        }
    }

    /// Take it off the screen.
    pub(super) fn hide(&self) {
        self.play.borrow_mut().take();
        let state = self.state();
        state.set_picture(Image::default());
        match &self.surface {
            Surface::Own(window) => {
                let _ = window.hide();
            }
            Surface::Main(window) => {
                state.set_phase(GamePhase::None);
                state.set_icon(Image::default());
                #[cfg(target_os = "android")]
                {
                    super::touch::set(None);
                    crate::android::set_full_view(false, false);
                }
                window.invoke_take_keys();
            }
        }
    }

    pub(super) fn set_volume(&self, volume: f32) {
        if let Some(play) = &*self.play.borrow() {
            play.set_volume(volume);
        }
    }

    pub(super) fn focus(&self, focused: bool) {
        if !focused {
            self.paste_gesture.set(None);
        }
        self.state().set_focused(focused);
        self.event(ClientEvent::Focus(focused));
    }

    fn event(&self, event: ClientEvent) {
        if let Some(play) = &*self.play.borrow() {
            play.event(event);
        }
    }

    /// Play something else in this window, or the same again.
    pub(super) fn play(&self, app: &Rc<ArcadePresenter>, choice: Choice) {
        self.play.borrow_mut().take();
        self.choice.replace(choice);
        self.reset();
        self.start(app);
    }

    fn start(&self, app: &Rc<ArcadePresenter>) {
        let Some(screen) = self.screen.get() else {
            return;
        };
        let shell = Arc::clone(&self.shell);
        let choice = self.choice.borrow().clone();
        let play = app.model.client.play(choice, screen, shell);
        play.set_volume(app.model.volume.get());
        self.play.replace(Some(play));
        self.refresh();
    }

    /// The picture's place in the window has changed, or its size.
    fn measured(&self) {
        let state = self.state();
        let scale = self.window().scale_factor();
        let pixels = |length: f32| (length * scale).round().max(0.) as u32;
        let screen = Screen {
            width: pixels(state.get_area_width()),
            height: pixels(state.get_area_height()),
            scale,
            touch: matches!(self.surface, Surface::Main(_)),
        };
        if screen.width == 0 || screen.height == 0 || self.screen.get() == Some(screen) {
            return;
        }
        let first = self.screen.replace(Some(screen)).is_none();
        if !first {
            self.event(ClientEvent::Screen(screen));
        } else if let Some(app) = self.app.upgrade() {
            self.start(&app);
        }
    }

    fn refresh(&self) {
        self.shell.look();
        let (status, picture) = {
            let play = self.play.borrow();
            let Some(play) = &*play else { return };
            (play.status(), play.take_picture())
        };
        let state = self.state();
        if let Some(picture) = picture {
            state.set_picture(to_image(&picture));
        }
        let (phase, text, progress) = match status {
            Status::Downloading(part) => (GamePhase::Loading, "Downloading…".into(), part),
            Status::Starting => (GamePhase::Loading, "Starting…".into(), -1.),
            // The first picture ends the wait.
            Status::Running if state.get_picture().size().width == 0 => {
                (GamePhase::Loading, "Starting…".into(), -1.)
            }
            Status::Running => (GamePhase::Running, String::new(), -1.),
            Status::Over(Some(reason)) => (GamePhase::Over, reason, -1.),
            Status::Over(None) => return self.leave(),
        };
        if state.get_phase() != phase {
            state.set_phase(phase);
        }
        state.set_text(text.into());
        state.set_progress(progress);
    }

    fn leave(&self) {
        if let Some(app) = self.app.upgrade() {
            super::close(&app, self.number);
        }
    }

    fn answer(&self, request: Request) {
        let Some(app) = self.app.upgrade() else {
            return;
        };
        match request {
            Request::Keyboard(on) => {
                let touch = matches!(self.surface, Surface::Main(_));
                self.state().set_typing(on && touch);
            }
            Request::Copy(text) => {
                let allowed = self.state().get_focused()
                    && self
                        .last_copy
                        .get()
                        .is_none_or(|last| last.elapsed() >= COPY_MIN_INTERVAL);
                if allowed {
                    self.last_copy.set(Some(Instant::now()));
                    crate::clipboard::copy_text(&app, text.into());
                }
            }
            Request::Paste => {
                let recent = self
                    .paste_gesture
                    .take()
                    .is_some_and(|at| at.elapsed() <= PASTE_GESTURE_TTL);
                let text = if self.state().get_focused() && recent {
                    app.ui.invoke_paste_from_clipboard()
                } else {
                    slint::SharedString::new()
                };
                self.event(ClientEvent::Pasted(text.into()));
            }
            Request::Record { ms } => {
                self.record_ms.set(ms);
                let seconds = i32::try_from(ms.div_ceil(1000)).unwrap_or(1);
                self.state().set_wants_mic(seconds.max(1));
            }
        }
    }

    /// The player said whether the game may record.
    fn answer_mic(&self, yes: bool) {
        let state = self.state();
        if state.get_recording() {
            return;
        }
        if !yes {
            state.set_wants_mic(0);
            self.event(ClientEvent::Recorded(None));
            return;
        }
        let Some(app) = self.app.upgrade() else {
            return;
        };
        state.set_recording(true);
        let (ctrl, number) = (app.ctrl(), self.number);
        let length = Duration::from_millis(self.record_ms.get().into());
        let take = async move {
            let take = ctrl.record_mic(length).map_err(|e| e.to_string())?;
            // The device takes a moment to open. It stops by itself at the full length.
            let patience = tokio::time::Instant::now() + length + Duration::from_secs(3);
            while take.error().is_none()
                && take.elapsed() < length
                && tokio::time::Instant::now() < patience
            {
                tokio::time::sleep(Duration::from_millis(30)).await;
            }
            let done = tokio::task::spawn_blocking(move || take.finish()).await;
            done.map_err(|e| e.to_string())?
        };
        app.spawn(take, move |app, sound| {
            let Some(game) = find(number) else { return };
            game.state().set_wants_mic(0);
            game.state().set_recording(false);
            let sound = sound.map_err(|e| app.error(e)).ok();
            let sound = sound.map(|sound| to_pcm(&sound).into());
            game.event(ClientEvent::Recorded(sound));
        });
    }

    /// A finger or the mouse, in the picture's own pixels.
    fn pointer(&self, id: u32, kind: PointerKind, (x, y): (f32, f32), button: Button) {
        self.event(ClientEvent::Pointer {
            id,
            kind,
            x,
            y,
            button,
        });
    }

    /// A finger at a place in the window, in its pixels. Returns whether the game takes it.
    pub(super) fn touched(&self, finger: u32, kind: PointerKind, x: f32, y: f32) -> bool {
        let state = self.state();
        let blocked = state.get_menu_open() || state.get_wants_mic() > 0;
        if state.get_phase() != GamePhase::Running || blocked {
            return false;
        }
        let scale = self.window().scale_factor();
        let at = (
            x - state.get_area_x() * scale,
            y - state.get_area_y() * scale,
        );
        let inside = (0. ..state.get_area_width() * scale).contains(&at.0)
            && (0. ..state.get_area_height() * scale).contains(&at.1);
        if kind == PointerKind::Down && !inside {
            return false;
        }
        self.pointer(finger + 1, kind, at, Button::Left);
        true
    }

    fn wire(self: &Rc<Self>, app: &Rc<ArcadePresenter>) {
        macro_rules! on {
            ($setter:ident, |$game:ident $(, $arg:ident)*| $body:expr) => {{
                let weak = Rc::downgrade(self);
                self.state().$setter(move |$($arg),*| {
                    if let Some($game) = weak.upgrade() {
                        $body;
                    }
                });
            }};
        }
        on!(on_resized, |game| game.measured());
        on!(on_pointer, |game, id, kind, x, y, button| {
            let kind = match kind {
                0 => PointerKind::Down,
                1 => PointerKind::Up,
                2 => PointerKind::Move,
                _ => PointerKind::Gone,
            };
            let button = match button {
                1 => Button::Right,
                2 => Button::Middle,
                _ => Button::Left,
            };
            let scale = game.window().scale_factor();
            let id = u32::try_from(id).unwrap_or_default();
            game.pointer(id, kind, (x * scale, y * scale), button);
        });
        on!(on_wheel, |game, x, y, dx, dy| {
            let scale = game.window().scale_factor();
            let [x, y, dx, dy] = [x, y, dx, dy].map(|length| length * scale);
            game.event(ClientEvent::Wheel { x, y, dx, dy });
        });
        on!(on_key, |game, text, down, repeat| {
            if let Some(key) = keys::from_slint(&text, down, repeat) {
                game.event(key);
            }
        });
        on!(on_typed, |game, field| for key in keys::typed(&field) {
            game.event(key);
        });
        #[cfg(target_os = "android")]
        on!(on_catch_touches, |game, on| super::touch::set(
            on.then_some(game.number)
        ));
        on!(on_answer_mic, |game, yes| game.answer_mic(yes));
        on!(on_leave, |game| game.leave());
        on!(on_again, |game| if let Some(app) = game.app.upgrade() {
            // The room of last time may be gone: with only its number there is no way back.
            let choice = game.choice.borrow().clone();
            game.play(&app, choice);
        });
        if let Surface::Own(window) = &self.surface {
            self.wire_window(app, window);
        }
    }

    fn wire_window(self: &Rc<Self>, app: &Rc<ArcadePresenter>, window: &GameWindow) {
        crate::sound::wire(app, &window.global::<crate::UiSound>());
        macro_rules! on {
            ($setter:ident, |$window:ident $(, $arg:ident)*| $body:expr) => {{
                let weak = window.as_weak();
                self.state().$setter(move |$($arg),*| {
                    if let Some($window) = weak.upgrade() {
                        $body;
                    }
                });
            }};
        }
        on!(on_drag_window, |w| crate::window::start_move(&w));
        on!(on_minimize, |w| crate::window::minimize(&w));
        on!(on_start_resize, |w, dir| crate::window::start_resize(
            &w, dir
        ));
        on!(on_toggle_maximize, |w| {
            let on = crate::window::toggle_maximize(&w);
            w.global::<GameState>().set_maximized(on);
        });
        on!(on_toggle_fullscreen, |w| {
            let state = w.global::<GameState>();
            let on = !state.get_fullscreen();
            state.set_fullscreen(on);
            crate::window::set_fullscreen(&w, on);
        });
        let weak = Rc::downgrade(self);
        window.window().on_close_requested(move || {
            if let Some(game) = weak.upgrade() {
                game.leave();
            }
            slint::CloseRequestResponse::KeepWindowShown
        });
        #[cfg(not(target_os = "android"))]
        self.hear_window(window);
    }

    #[cfg(not(target_os = "android"))]
    fn hear_window(self: &Rc<Self>, window: &GameWindow) {
        use slint::winit_030::winit::event::{ElementState, TouchPhase, WindowEvent};
        use slint::winit_030::winit::keyboard::ModifiersState;
        use slint::winit_030::{EventResult, WinitWindowAccessor as _};
        let weak = Rc::downgrade(self);
        let modifiers = Cell::new(ModifiersState::empty());
        window.window().on_winit_window_event(move |window, event| {
            let Some(game) = weak.upgrade() else {
                return EventResult::Propagate;
            };
            match event {
                WindowEvent::Focused(focused) => game.focus(*focused),
                WindowEvent::ModifiersChanged(new_mods) => modifiers.set(new_mods.state()),
                WindowEvent::Resized(_) => {
                    game.state().set_maximized(window.is_maximized());
                }
                WindowEvent::ScaleFactorChanged { .. } => {
                    let weak = Rc::downgrade(&game);
                    Timer::single_shot(Duration::ZERO, move || {
                        if let Some(game) = weak.upgrade() {
                            game.measured();
                        }
                    });
                }
                // Slint reports one finger only.
                WindowEvent::Touch(touch) => {
                    let kind = match touch.phase {
                        TouchPhase::Started => PointerKind::Down,
                        TouchPhase::Moved => PointerKind::Move,
                        TouchPhase::Ended => PointerKind::Up,
                        TouchPhase::Cancelled => PointerKind::Gone,
                    };
                    let (x, y) = (touch.location.x as f32, touch.location.y as f32);
                    let finger = (touch.id % 0xFFFF) as u32;
                    if game.touched(finger, kind, x, y) {
                        return EventResult::PreventDefault;
                    }
                }
                WindowEvent::KeyboardInput {
                    event,
                    is_synthetic: false,
                    ..
                } => {
                    let running = game.state().get_phase() == GamePhase::Running
                        && game.state().get_wants_mic() == 0;
                    let Some(key) = keys::from_winit(event).filter(|_| running) else {
                        return EventResult::Propagate;
                    };
                    if event.state == ElementState::Pressed
                        && !event.repeat
                        && game.state().get_focused()
                        && (modifiers.get().control_key() || modifiers.get().super_key())
                        && matches!(&key, ClientEvent::Key { key, .. } if key == "v")
                    {
                        game.paste_gesture.set(Some(Instant::now()));
                    }
                    // F11 is the window's.
                    if !matches!(&key, ClientEvent::Key { key, .. } if key == "F11") {
                        game.event(key);
                        return EventResult::PreventDefault;
                    }
                }
                _ => {}
            }
            EventResult::Propagate
        });
    }
}

impl Drop for GameUi {
    fn drop(&mut self) {
        GAMES.with_borrow_mut(|games| games.retain(|game| game.strong_count() > 0));
    }
}

fn to_image(picture: &Picture) -> Image {
    let pixels = SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &picture.rgba,
        picture.width,
        picture.height,
    );
    Image::from_rgba8_premultiplied(pixels)
}

fn to_pcm(sound: &[f32]) -> Vec<u8> {
    let samples = sound
        .iter()
        .map(|s| (s.clamp(-1., 1.) * f32::from(i16::MAX)) as i16);
    samples.flat_map(i16::to_le_bytes).collect()
}
