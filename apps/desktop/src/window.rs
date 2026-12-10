//! Frameless window chrome (drag, resize, minimize/maximize/close), file drops, and the
//! window-focus push-to-talk fallback that runs alongside the global hotkey backends.

use std::rc::Rc;

use mumina_client_core::{VoiceActivationMode, normalize_keybind};
use slint::ComponentHandle;
use slint::winit_030::winit::event::WindowEvent;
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
    store.on_drag_window(move || {
        a.ui.window().with_winit_window(|w| {
            let _ = w.drag_window();
        });
    });
    let a = Rc::clone(app);
    store.on_start_resize(move |dir| start_resize(a.ui.window(), dir));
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
        match event {
            WindowEvent::DroppedFile(path) => {
                crate::attach::attach_path(&app, path.clone());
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
            _ => {}
        }
        EventResult::Propagate
    });
}

/// Start an OS resize drag of a frameless window from edge `dir` (see `ResizeEdges`).
pub fn start_resize(window: &slint::Window, dir: i32) {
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
    window.with_winit_window(|w| {
        let _ = w.drag_resize_window(direction);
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

fn matches_hotkey(app: &App, name: &str) -> bool {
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
