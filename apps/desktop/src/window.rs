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
    store.on_minimize(move || minimize(&a.ui));
    let a = Rc::clone(app);
    store.on_toggle_maximize(move || {
        let next = toggle_maximize(&a.ui);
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
            WindowEvent::DroppedFile(path) => drop_files(&app, vec![path.clone()]),
            WindowEvent::Focused(focused) => {
                app.store().set_focused(*focused);
                if !focused {
                    release_ptt(&app);
                }
            }
            WindowEvent::Resized(size) => {
                app.store().set_maximized(window.is_maximized());
                #[cfg(target_os = "windows")]
                if size.width > 0 && size.height > 0 {
                    sync_fullscreen_later(&app);
                }
                let _ = size;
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

/// Files dropped on the main window: uploads on the Files page, else a chat attachment (the
/// composer stages one file at a time).
pub fn drop_files(app: &Rc<App>, paths: Vec<std::path::PathBuf>) {
    if app.store().get_page() == crate::pages::FILES {
        for path in paths {
            crate::files::drop_on_page(app, path);
        }
    } else if let Some(path) = paths.into_iter().next() {
        crate::attach::attach_path(app, path);
    }
}

/// Minimize a frameless window. Also asks winit directly: Slint only forwards a change of its
/// cached flag, which can be stale after the OS restored the window itself.
pub fn minimize<C: ComponentHandle + 'static>(ui: &C) {
    ui.window().set_minimized(true);
    ui.window().with_winit_window(|w| w.set_minimized(true));
}

/// Toggle maximize from the window's real state (not Slint's cached flag, which can be stale
/// after a minimize, so the toggle would do nothing). Returns the new state.
pub fn toggle_maximize<C: ComponentHandle + 'static>(ui: &C) -> bool {
    let w = ui.window();
    let actual = w
        .with_winit_window(|ww| ww.is_maximized())
        .unwrap_or_else(|| w.is_maximized());
    let next = !actual;
    w.set_maximized(next);
    w.with_winit_window(|ww| ww.set_maximized(next));
    next
}

/// Wire standard winit window events (focus, maximize sync on resize, optional file drop,
/// and close request) for a detached sub-window (`DrawWindow`, `FilesWindow`, `MusicWindow`).
pub fn wire_detached_window<W, FFocus, FMax, FClose, FDrop>(
    win: &W,
    mut on_focus: FFocus,
    mut on_maximize: FMax,
    mut on_close: FClose,
    mut on_drop: FDrop,
) where
    W: ComponentHandle + 'static,
    FFocus: FnMut(bool) + 'static,
    FMax: FnMut(bool) + 'static,
    FClose: FnMut() + 'static,
    FDrop: FnMut(std::path::PathBuf) + 'static,
{
    win.window().on_winit_window_event(move |window, event| {
        match event {
            WindowEvent::Focused(focused) => on_focus(*focused),
            WindowEvent::Resized(_) => on_maximize(window.is_maximized()),
            WindowEvent::DroppedFile(path) => on_drop(path.clone()),
            _ => {}
        }
        EventResult::Propagate
    });
    win.window().on_close_requested(move || {
        on_close();
        slint::CloseRequestResponse::HideWindow
    });
}

/// After a restore, make the share-fullscreen view and the real fullscreen state agree again
/// (Windows can bring a minimized window back without the state the app last set).
/// Runs on the next event-loop turn: changing fullscreen inside the resize event would resize
/// the window again while Slint is still dispatching that event.
#[cfg(target_os = "windows")]
fn sync_fullscreen_later(app: &Rc<App>) {
    let weak = Rc::downgrade(app);
    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
        let Some(app) = weak.upgrade() else {
            return;
        };
        let store = app.store();
        let window = app.ui.window();
        let Some(actual) = window.with_winit_window(|w| w.fullscreen().is_some()) else {
            return;
        };
        if store.get_share_fullscreen() && !actual {
            store.set_share_fullscreen(false);
            window.set_fullscreen(false);
        } else if !store.get_share_fullscreen() && actual {
            window.set_fullscreen(false);
            window.with_winit_window(|w| w.set_fullscreen(None));
        }
    });
}

/// Start an OS move drag of a frameless window (title bar press).
pub fn start_move<C: ComponentHandle + 'static>(ui: &C) {
    #[cfg(target_os = "windows")]
    restore_for_drag(ui);
    ui.window().with_winit_window(|w| {
        let _ = w.drag_window();
    });
    release_grab(ui);
}

/// Windows cannot drag a maximized or fullscreen frameless window, so it looked stuck: restore
/// it first and put it under the cursor (keeping the grab point's share of the width), the way
/// dragging a normal title bar does.
#[cfg(target_os = "windows")]
fn restore_for_drag<C: ComponentHandle + 'static>(ui: &C) {
    use slint::winit_030::winit::dpi::PhysicalPosition;

    #[repr(C)]
    struct Point {
        x: i32,
        y: i32,
    }
    // Justification: the cursor position is needed to place the restored window under it, and
    // winit has no global cursor query.
    #[allow(unsafe_code)]
    #[link(name = "user32")]
    unsafe extern "system" {
        fn GetCursorPos(point: *mut Point) -> i32;
    }

    let w = ui.window();
    let Some((maximized, fullscreen, before)) = w.with_winit_window(|ww| {
        (
            ww.is_maximized(),
            ww.fullscreen().is_some(),
            ww.outer_position().ok().map(|p| (p, ww.outer_size())),
        )
    }) else {
        return;
    };
    if !maximized && !fullscreen {
        return;
    }
    let mut cursor = Point { x: 0, y: 0 };
    // SAFETY: one valid `POINT` out-parameter.
    #[allow(unsafe_code)]
    let got_cursor = unsafe { GetCursorPos(&raw mut cursor) } != 0;
    if fullscreen {
        w.set_fullscreen(false);
        w.with_winit_window(|ww| ww.set_fullscreen(None));
    }
    if maximized {
        w.set_maximized(false);
        w.with_winit_window(|ww| ww.set_maximized(false));
    }
    let (Some((pos, size)), true) = (before, got_cursor) else {
        return;
    };
    w.with_winit_window(|ww| {
        let restored = ww.outer_size();
        let share = if size.width == 0 {
            0.5
        } else {
            f64::from(cursor.x - pos.x) / f64::from(size.width)
        };
        // Window sizes are far below i32::MAX.
        #[allow(clippy::cast_possible_truncation)]
        let grab_x = (share.clamp(0.0, 1.0) * f64::from(restored.width)) as i32;
        let grab_y = (cursor.y - pos.y).clamp(0, 24);
        ww.set_outer_position(PhysicalPosition::new(cursor.x - grab_x, cursor.y - grab_y));
    });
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
