//! Files and images on the OS clipboard (text paste is Slint's job).
//!
//! On Wayland the app reads them over its own connection ([`crate::clipboard_wayland`]), started
//! with the first window event; everywhere else, and as a fallback, `mumina-client-core` reads
//! them (native X11 or Win32).

use std::rc::Rc;

use mumina_client_core::ClipboardAttachment;

use crate::app::App;

#[derive(Default)]
pub struct ClipboardUi {
    #[cfg(target_os = "linux")]
    started: bool,
    #[cfg(target_os = "linux")]
    wayland: Option<crate::clipboard_wayland::WaylandClipboard>,
}

/// Start the Wayland clipboard reader on the first event of the main window.
#[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
pub fn on_window_event(app: &Rc<App>, window: &slint::Window) {
    #[cfg(target_os = "linux")]
    {
        use slint::winit_030::WinitWindowAccessor as _;
        if app.st.borrow().clipboard.started {
            return;
        }
        let Some(wayland) =
            window.with_winit_window(crate::clipboard_wayland::WaylandClipboard::start)
        else {
            return; // No winit window yet: try again on the next event.
        };
        if wayland.is_some() {
            tracing::debug!("reading clipboard files and images over Wayland");
        }
        let mut st = app.st.borrow_mut();
        st.clipboard.started = true;
        st.clipboard.wayland = wayland;
    }
}

/// A blocking clipboard read to run with `spawn_blocking`.
#[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
pub fn reader(app: &App) -> impl FnOnce() -> Option<ClipboardAttachment> + Send + 'static {
    #[cfg(target_os = "linux")]
    let wayland = app
        .st
        .borrow()
        .clipboard
        .wayland
        .as_ref()
        .map(crate::clipboard_wayland::WaylandClipboard::reader);
    move || {
        #[cfg(target_os = "linux")]
        if let Some(found) = wayland.and_then(|r| r.read_attachment()) {
            return Some(found);
        }
        mumina_client_core::read_clipboard_attachment()
    }
}

/// Stop the clipboard thread (before the window and its connection go away).
pub fn shutdown(app: &App) {
    app.st.borrow_mut().clipboard = ClipboardUi::default();
}
