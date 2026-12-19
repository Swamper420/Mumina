//! Frameless window chrome (drag, resize, minimize/maximize/close), file drops, and the
//! window-focus push-to-talk fallback that runs alongside the global hotkey backends.
//!
//! On Android there is one full-screen activity window and no winit: move/resize/maximize are
//! no-ops, minimize sends the task to the background, and focus follows the activity lifecycle
//! (`crate::android`).

use std::rc::Rc;

use mumina_client_core::{VoiceActivationMode, normalize_keybind};
use slint::ComponentHandle;
#[cfg(not(target_os = "android"))]
use slint::winit_030::winit::event::{ElementState, MouseButton, WindowEvent};
#[cfg(not(target_os = "android"))]
use slint::winit_030::winit::window::{Fullscreen, ResizeDirection};
#[cfg(not(target_os = "android"))]
use slint::winit_030::{EventResult, WinitWindowAccessor};

use crate::app::App;
use crate::{
    ChannelDialogState, ConnectState, EditHistoryState, MediaState, MenuState, SettingsState,
    ShareDialogState,
};

#[derive(Default)]
pub struct KeyState {
    ptt_down: bool,
}

pub fn install(app: &Rc<App>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_drag_window(move || {
        if a.store().get_share_fullscreen() {
            a.store().set_share_fullscreen(false);
        }
        start_move(&a.ui);
    });
    let a = Rc::clone(app);
    store.on_start_resize(move |dir| start_resize(&a.ui, dir));
    let a = Rc::clone(app);
    store.on_minimize(move || minimize(&a.ui));
    let a = Rc::clone(app);
    store.on_toggle_maximize(move || {
        if a.store().get_share_fullscreen() {
            a.store().set_share_fullscreen(false);
        }
        let next = toggle_maximize(&a.ui);
        a.store().set_maximized(next);
    });
    let a = Rc::clone(app);
    store.on_close_window(move || crate::settings_ui::quit(&a));
    let a = Rc::clone(app);
    app.ui.window().on_close_requested(move || {
        crate::settings_ui::quit(&a);
        slint::CloseRequestResponse::KeepWindowShown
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
    let a = Rc::clone(app);
    store.on_talk(move |pressed| {
        if pressed {
            if in_ptt_channel(&a) && !a.st.borrow().keys.ptt_down {
                a.st.borrow_mut().keys.ptt_down = true;
                a.ctrl.set_manual_ptt_now(true);
            }
        } else {
            release_ptt(&a);
        }
    });
    install_native_events(app);
}

#[cfg(target_os = "android")]
fn install_native_events(_app: &Rc<App>) {}

#[cfg(not(target_os = "android"))]
fn install_native_events(app: &Rc<App>) {
    let weak = Rc::downgrade(app);
    let last_cursor = std::cell::Cell::new(None::<(f32, f32)>);
    let right_down_clean = std::cell::Cell::new(false);
    app.ui.window().on_winit_window_event(move |window, event| {
        let Some(app) = weak.upgrade() else {
            return EventResult::Propagate;
        };
        crate::clipboard::on_window_event(&app, window);
        match event {
            WindowEvent::DroppedFile(path) => drop_files(&app, vec![path.clone()]),
            WindowEvent::Focused(focused) => {
                app.store().set_focused(*focused);
                app.ctrl.set_window_focused(*focused);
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
            WindowEvent::CursorMoved { position, .. } => {
                let sf = window.scale_factor().max(0.01);
                let pos = (position.x as f32 / sf, position.y as f32 / sf);
                last_cursor.set(Some(pos));
                crate::coop::roam::on_cursor(&app, Some(pos));
            }
            WindowEvent::CursorLeft { .. } => {
                last_cursor.set(None);
                crate::coop::roam::on_cursor(&app, None);
            }
            WindowEvent::MouseInput {
                state: ElementState::Pressed,
                button: MouseButton::Right,
                ..
            } => {
                right_down_clean.set(app.ui.global::<MenuState>().get_kind() == 0);
            }
            WindowEvent::MouseInput {
                state: ElementState::Released,
                button: MouseButton::Right,
                ..
            } => {
                if right_down_clean.replace(false)
                    && let Some((lx, ly)) = last_cursor.get()
                {
                    let weak_app = Rc::downgrade(&app);
                    slint::Timer::single_shot(std::time::Duration::ZERO, move || {
                        let Some(app) = weak_app.upgrade() else {
                            return;
                        };
                        let store = app.store();
                        let menu_open = app.ui.global::<MenuState>().get_kind() != 0;
                        let media = app.ui.global::<MediaState>();
                        let dialog_open = app.ui.global::<SettingsState>().get_open()
                            || app.ui.global::<ConnectState>().get_open()
                            || media.get_lightbox_open()
                            || media.get_player_open()
                            || app.ui.global::<ShareDialogState>().get_open()
                            || app.ui.global::<EditHistoryState>().get_open()
                            || app.ui.global::<ChannelDialogState>().get_mode() != 0;
                        if !menu_open
                            && !dialog_open
                            && store.get_connected()
                            && store.get_page() == 0
                            && !store.get_share_fullscreen()
                            && ly > 30.0
                        {
                            crate::coop::roam::open_context_menu(&app, -1, lx, ly);
                        }
                    });
                }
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

/// Set native fullscreen directly on both Slint and winit (Slint's cached flag can drift on
/// Windows after minimize/restore, causing `set_fullscreen(false)` to be skipped).
pub fn set_fullscreen<C: ComponentHandle + 'static>(ui: &C, on: bool) {
    let w = ui.window();
    w.set_fullscreen(on);
    #[cfg(target_os = "android")]
    crate::android::set_immersive(on);
    #[cfg(not(target_os = "android"))]
    w.with_winit_window(|ww| {
        let target = if on {
            Some(Fullscreen::Borderless(None))
        } else {
            None
        };
        ww.set_fullscreen(target);
    });
}

/// Minimize a frameless window. Also asks winit directly: Slint only forwards a change of its
/// cached flag, which can be stale after the OS restored the window itself.
pub fn minimize<C: ComponentHandle + 'static>(ui: &C) {
    #[cfg(target_os = "android")]
    {
        let _ = ui;
        crate::android::move_to_background();
    }
    #[cfg(not(target_os = "android"))]
    {
        ui.window().set_minimized(true);
        ui.window().with_winit_window(|w| w.set_minimized(true));
    }
}

/// Raise and focus a window (Android: the activity window is the only one, always in front).
pub fn focus_native(window: &slint::Window) {
    #[cfg(not(target_os = "android"))]
    window.with_winit_window(|w| w.focus_window());
    #[cfg(target_os = "android")]
    let _ = window;
}

/// Toggle maximize from the window's real state (not Slint's cached flag, which can be stale
/// after a minimize, so the toggle would do nothing). Exits fullscreen first if active.
/// Returns the new maximized state.
#[cfg(target_os = "android")]
pub fn toggle_maximize<C: ComponentHandle + 'static>(_ui: &C) -> bool {
    false
}

#[cfg(not(target_os = "android"))]
pub fn toggle_maximize<C: ComponentHandle + 'static>(ui: &C) -> bool {
    let w = ui.window();
    let (actual_max, actual_fs) = w
        .with_winit_window(|ww| (ww.is_maximized(), ww.fullscreen().is_some()))
        .unwrap_or_else(|| (w.is_maximized(), w.is_fullscreen()));
    if actual_fs {
        w.set_fullscreen(false);
        w.set_maximized(false);
        w.with_winit_window(|ww| {
            ww.set_fullscreen(None);
            ww.set_maximized(false);
            #[cfg(target_os = "windows")]
            win32::ensure_unzoomed(ww);
        });
        return false;
    }
    let next = !actual_max;
    w.set_maximized(next);
    w.with_winit_window(|ww| {
        ww.set_maximized(next);
        #[cfg(target_os = "windows")]
        if !next {
            win32::ensure_unzoomed(ww);
        }
    });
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
    #[cfg(target_os = "android")]
    let _ = (&mut on_focus, &mut on_maximize, &mut on_drop);
    #[cfg(not(target_os = "android"))]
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
        let Some((actual_fs, actual_max)) =
            window.with_winit_window(|w| (w.fullscreen().is_some(), w.is_maximized()))
        else {
            return;
        };
        store.set_maximized(actual_max);
        if store.get_share_fullscreen() && !actual_fs {
            store.set_share_fullscreen(false);
            window.set_fullscreen(false);
        } else if !store.get_share_fullscreen() && actual_fs {
            window.set_fullscreen(false);
            window.with_winit_window(|w| w.set_fullscreen(None));
        }
    });
}

/// Start an OS move drag of a frameless window (title bar press).
#[cfg(target_os = "android")]
pub fn start_move<C: ComponentHandle + 'static>(_ui: &C) {}

/// Start an OS move drag of a frameless window (title bar press).
#[cfg(not(target_os = "android"))]
pub fn start_move<C: ComponentHandle + 'static>(ui: &C) {
    #[cfg(target_os = "windows")]
    restore_for_drag(ui);
    ui.window().with_winit_window(|w| {
        #[cfg(target_os = "windows")]
        if win32::start_move(w) {
            return;
        }
        if let Err(err) = w.drag_window() {
            tracing::warn!(
                error = %err,
                maximized = w.is_maximized(),
                fullscreen = w.fullscreen().is_some(),
                "winit drag_window failed"
            );
        }
    });
    release_grab(ui);
}

#[cfg(target_os = "windows")]
mod win32 {
    use core::ffi::c_void;

    use slint::winit_030::winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use slint::winit_030::winit::window::Window;

    #[repr(C)]
    pub struct Point {
        pub x: i32,
        pub y: i32,
    }

    const SW_RESTORE: i32 = 9;
    const WM_SYSCOMMAND: u32 = 0x0112;
    /// `SC_MOVE` (`0xF010`) | `HTCAPTION` (`0x0002`): mouse-initiated native window move.
    const SC_MOVE_CAPTION: usize = 0xF012;

    // Justification: Win32 cursor query, zoomed-state restore, and `WM_SYSCOMMAND` move have no
    // cross-platform winit equivalents (`winit`'s `drag_window` uses `WM_NCLBUTTONDOWN`, which
    // Windows can ignore on frameless windows after fullscreen/maximize transitions).
    #[allow(unsafe_code)]
    #[link(name = "user32")]
    unsafe extern "system" {
        pub fn GetCursorPos(point: *mut Point) -> i32;
        fn IsZoomed(hwnd: *mut c_void) -> i32;
        fn ShowWindow(hwnd: *mut c_void, cmd_show: i32) -> i32;
        fn ReleaseCapture() -> i32;
        fn PostMessageW(hwnd: *mut c_void, msg: u32, wparam: usize, lparam: isize) -> i32;
    }

    pub fn hwnd(w: &Window) -> Option<*mut c_void> {
        match w.window_handle().ok()?.as_raw() {
            RawWindowHandle::Win32(h) => Some(h.hwnd.get() as *mut c_void),
            _ => None,
        }
    }

    pub fn is_zoomed(w: &Window) -> bool {
        // SAFETY: `hwnd` comes from the live winit window on the UI thread.
        #[allow(unsafe_code)]
        hwnd(w).is_some_and(|h| unsafe { IsZoomed(h) } != 0)
    }

    pub fn ensure_unzoomed(w: &Window) {
        // SAFETY: `hwnd` comes from the live winit window on the UI thread; `SW_RESTORE`
        // guarantees Win32 clears `WS_MAXIMIZE` even if winit's cached state drifted.
        #[allow(unsafe_code)]
        if let Some(h) = hwnd(w)
            && unsafe { IsZoomed(h) } != 0
        {
            unsafe { ShowWindow(h, SW_RESTORE) };
        }
    }

    /// Initiate a native Win32 move via `WM_SYSCOMMAND` (`SC_MOVE | HTCAPTION`). Unlike
    /// `WM_NCLBUTTONDOWN(HTCAPTION)`, this keeps working on frameless (`no-frame`) windows even
    /// after fullscreen or maximize transitions alter Win32 frame styles.
    pub fn start_move(w: &Window) -> bool {
        let Some(h) = hwnd(w) else {
            return false;
        };
        // SAFETY: `h` is the live window handle on the UI thread; releasing mouse capture and
        // posting `WM_SYSCOMMAND(SC_MOVE | HTCAPTION)` is a standard Win32 drag trigger.
        #[allow(unsafe_code)]
        let ok = unsafe {
            ReleaseCapture();
            PostMessageW(h, WM_SYSCOMMAND, SC_MOVE_CAPTION, 0) != 0
        };
        if !ok {
            tracing::warn!(
                maximized = w.is_maximized(),
                fullscreen = w.fullscreen().is_some(),
                "Win32 PostMessageW(WM_SYSCOMMAND, SC_MOVE) failed; falling back to winit drag_window"
            );
        }
        ok
    }
}

/// Windows cannot drag a maximized or fullscreen frameless window, so it looked stuck: restore
/// it first and put it under the cursor (keeping the grab point's share of the width), the way
/// dragging a normal title bar does.
#[cfg(target_os = "windows")]
fn restore_for_drag<C: ComponentHandle + 'static>(ui: &C) {
    use slint::winit_030::winit::dpi::PhysicalPosition;

    let w = ui.window();
    let Some((maximized, fullscreen, zoomed, before)) = w.with_winit_window(|ww| {
        (
            ww.is_maximized(),
            ww.fullscreen().is_some(),
            win32::is_zoomed(ww),
            ww.outer_position().ok().map(|p| (p, ww.outer_size())),
        )
    }) else {
        return;
    };
    if !maximized && !fullscreen && !zoomed {
        return;
    }
    let mut cursor = win32::Point { x: 0, y: 0 };
    // SAFETY: one valid `POINT` out-parameter.
    #[allow(unsafe_code)]
    let got_cursor = unsafe { win32::GetCursorPos(&raw mut cursor) } != 0;
    if fullscreen {
        w.set_fullscreen(false);
        w.with_winit_window(|ww| ww.set_fullscreen(None));
    }
    if maximized || zoomed {
        w.set_maximized(false);
        w.with_winit_window(|ww| {
            ww.set_maximized(false);
            win32::ensure_unzoomed(ww);
        });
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
#[cfg(target_os = "android")]
pub fn start_resize<C: ComponentHandle + 'static>(_ui: &C, _dir: i32) {}

/// Start an OS resize drag of a frameless window from edge `dir` (see `ResizeEdges`).
#[cfg(not(target_os = "android"))]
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
#[cfg(not(target_os = "android"))]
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
    app.ctrl.set_manual_ptt_now(true);
}

pub(crate) fn release_ptt(app: &Rc<App>) {
    let was = std::mem::take(&mut app.st.borrow_mut().keys.ptt_down);
    if was {
        app.ctrl.set_manual_ptt_now(false);
    }
}

pub(crate) fn matches_hotkey(app: &App, name: &str) -> bool {
    let st = app.st.borrow();
    let Some(snap) = st.snap.as_ref() else {
        return false;
    };
    normalize_keybind(&snap.settings.ptt_hotkey).as_deref() == Some(name)
}

// An explicit press on the touch dock also works while a dialog is open.
fn in_ptt_channel(app: &App) -> bool {
    app.st.borrow().snap.as_ref().is_some_and(|s| {
        crate::view::is_connected(s)
            && s.current_channel_id.is_some()
            && s.settings.voice_mode == VoiceActivationMode::PushToTalk
    })
}

fn ptt_allowed(app: &App) -> bool {
    in_ptt_channel(app)
        && !app.ui.global::<ConnectState>().get_open()
        && !app.ui.global::<SettingsState>().get_open()
        && !app.ui.global::<ShareDialogState>().get_open()
        && !app.ui.global::<EditHistoryState>().get_open()
        && app.ui.global::<ChannelDialogState>().get_mode() == 0
}
