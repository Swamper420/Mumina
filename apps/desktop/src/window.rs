//! Frameless window chrome (drag, resize, minimize/maximize/close), file drops, and the
//! window-focus push-to-talk fallback that runs alongside the global hotkey backends.

use std::rc::Rc;

use mumina_client_core::{VoiceActivationMode, normalize_keybind};
use slint::ComponentHandle;
use slint::winit_030::winit::event::{ElementState, MouseButton, WindowEvent};
use slint::winit_030::winit::window::ResizeDirection;
use slint::winit_030::{EventResult, WinitWindowAccessor};

use crate::app::App;
use crate::{ChannelDialogState, ConnectState, SettingsState, ShareDialogState};

#[derive(Default)]
pub struct KeyState {
    ptt_down: bool,
}

pub fn install(app: &Rc<App>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_drag_window(move || start_move(&a.ui));
    let a = Rc::clone(app);
    store.on_start_resize(move |dir| start_resize(&a.ui, dir));
    let a = Rc::clone(app);
    store.on_minimize(move || a.ui.window().set_minimized(true));
    let a = Rc::clone(app);
    store.on_toggle_maximize(move || {
        let w = a.ui.window();
        let next = !w.is_maximized();
        w.set_maximized(next);
        a.store().set_maximized(next);
    });
    store.on_close_window(|| {
        let _ = slint::quit_event_loop();
    });
    app.ui.window().on_close_requested(|| {
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
    let a = Rc::clone(app);
    store.on_key_event(move |text, pressed, repeat, typing| {
        key_event(&a, &text, pressed, repeat, typing);
        // Never swallow keys: PTT keys still type into focused text fields.
        false
    });
    let a = Rc::clone(app);
    store.on_mouse_button(move |button, pressed| {
        let name = if button == 4 { "Mouse4" } else { "Mouse5" };
        let ss = a.ui.global::<SettingsState>();
        if pressed && ss.get_capturing_hotkey() {
            crate::settings_ui::set_hotkey(&a, name);
            return;
        }
        ptt(&a, name, pressed);
    });

    let weak = Rc::downgrade(app);
    app.ui.window().on_winit_window_event(move |window, event| {
        let Some(app) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        crate::clipboard::on_window_event(&app, window);
        match event {
            WindowEvent::DroppedFile(path) => {
                if app.store().get_page() == crate::pages::FILES {
                    crate::files::drop_on_page(&app, path.clone());
                } else {
                    crate::attach::attach_path(&app, path.clone());
                }
            }
            WindowEvent::Focused(focused) => {
                app.store().set_focused(*focused);
                if !focused {
                    release_ptt(&app);
                }
            }
            WindowEvent::Resized(_) => {
                app.store().set_maximized(window.is_maximized());
            }
            // Leaves a Music / Files / Draw & Guess page (wherever the pointer is: list rows
            // would swallow it as a Slint pointer event).
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Back,
                ..
            } => crate::pages::mouse_back(&app),
            _ => {}
        }
        EventResult::Propagate
    });
}

/// Start an OS move drag of a frameless window (title bar press).
pub fn start_move<C: ComponentHandle + 'static>(ui: &C) {
    ui.window().with_winit_window(|w| {
        let _ = w.drag_window();
    });
    release_grab(ui);
}

/// Start an OS resize drag of a frameless window from edge `dir` (see `ResizeEdges`).
pub fn start_resize<C: ComponentHandle + 'static>(ui: &C, dir: i32) {
    let direction = match dir {
        0 => ResizeDirection::North,
        1 => ResizeDirection::South,
        2 => ResizeDirection::West,
        3 => ResizeDirection::East,
        4 => ResizeDirection::NorthWest,
        5 => ResizeDirection::NorthEast,
        6 => ResizeDirection::SouthWest,
        _ => ResizeDirection::SouthEast,
    };
    ui.window().with_winit_window(|w| {
        let _ = w.drag_resize_window(direction);
    });
    release_grab(ui);
}

/// Once the OS owns a move/resize drag, the compositor swallows the left-button release, so
/// Slint keeps its mouse grab on the title bar / resize edge `TouchArea` and the next left press
/// anywhere starts another drag. Hand Slint the release it missed (outside the window, so no
/// `clicked` fires) on the next event-loop turn, after the press dispatch has finished.
fn release_grab<C: ComponentHandle + 'static>(ui: &C) {
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        let Some(ui) = weak.upgrade() else {
            return;
        };
        let position = slint::LogicalPosition::new(-1.0, -1.0);
        let window = ui.window();
        window.dispatch_event(slint::platform::WindowEvent::PointerReleased {
            position,
            button: slint::platform::PointerEventButton::Left,
        });
        window.dispatch_event(slint::platform::WindowEvent::PointerExited);
    });
}

/// Keys that type text in a focused field (these never trigger PTT while typing).
fn is_printable(name: &str) -> bool {
    name.starts_with("Key") || name.starts_with("Digit") || name == "Space" || name == "Backquote"
}

fn key_event(app: &Rc<App>, text: &str, pressed: bool, repeat: bool, typing: bool) {
    if repeat {
        return;
    }
    let Some(name) = crate::settings_ui::key_name(text) else {
        return;
    };
    if pressed && typing && is_printable(&name) {
        return;
    }
    ptt(app, &name, pressed);
}

fn ptt(app: &Rc<App>, name: &str, pressed: bool) {
    let down = app.st.borrow().keys.ptt_down;
    if !pressed {
        if down && matches_hotkey(app, name) {
            release_ptt(app);
        }
        return;
    }
    if down || !ptt_allowed(app) || !matches_hotkey(app, name) {
        return;
    }
    app.st.borrow_mut().keys.ptt_down = true;
    let ctrl = app.ctrl();
    app.rt.spawn(async move { ctrl.set_manual_ptt(true).await });
}

fn release_ptt(app: &Rc<App>) {
    let was = std::mem::take(&mut app.st.borrow_mut().keys.ptt_down);
    if was {
        let ctrl = app.ctrl();
        app.rt
            .spawn(async move { ctrl.set_manual_ptt(false).await });
    }
}

pub(crate) fn matches_hotkey(app: &App, name: &str) -> bool {
    let st = app.st.borrow();
    let Some(snap) = st.snap.as_ref() else {
        return false;
    };
    normalize_keybind(&snap.settings.ptt_hotkey).as_deref() == Some(name)
}

fn ptt_allowed(app: &App) -> bool {
    let connected_in_voice = {
        let st = app.st.borrow();
        st.snap.as_ref().is_some_and(|s| {
            crate::view::is_connected(s)
                && s.current_channel_id.is_some()
                && s.settings.voice_mode == VoiceActivationMode::PushToTalk
        })
    };
    connected_in_voice
        && !app.ui.global::<ConnectState>().get_open()
        && !app.ui.global::<SettingsState>().get_open()
        && !app.ui.global::<ShareDialogState>().get_open()
        && app.ui.global::<ChannelDialogState>().get_mode() == 0
}
