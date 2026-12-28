//! Files and images on the OS clipboard (text paste is Slint's job), and Wayland file drops.
//!
//! On Wayland the app reads them over its own connection ([`crate::clipboard_wayland`]), started
//! with the first window event; everywhere else, and as a fallback, `mumina-client-core` reads
//! them (native X11 or Win32). The same Wayland connection receives file drops, which winit
//! only delivers on X11 and Windows (as `WindowEvent::DroppedFile`).

#[cfg(not(target_os = "android"))]
use std::rc::Rc;

use mumina_client_core::ClipboardAttachment;

use crate::app::MainPresenter;

#[derive(Default)]
pub struct ClipboardUi {
    #[cfg(target_os = "linux")]
    started: bool,
    #[cfg(target_os = "linux")]
    wayland: Option<crate::clipboard_wayland::WaylandClipboard>,
}

/// Start the Wayland clipboard reader on the first event of the main window.
#[cfg(not(target_os = "android"))]
#[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
pub fn on_window_event(app: &Rc<MainPresenter>, window: &slint::Window) {
    #[cfg(target_os = "linux")]
    {
        use slint::winit_030::WinitWindowAccessor as _;
        if app.model.st.borrow().clipboard.started {
            return;
        }
        let (drops_tx, drops_rx) = tokio::sync::mpsc::unbounded_channel();
        let Some(wayland) = window
            .with_winit_window(|w| crate::clipboard_wayland::WaylandClipboard::start(w, drops_tx))
        else {
            return; // No winit window yet: try again on the next event.
        };
        if wayland.is_some() {
            tracing::debug!("reading clipboard files, images and drops over Wayland");
            receive_drops(app, drops_rx);
        }
        let mut st = app.model.st.borrow_mut();
        st.clipboard.started = true;
        st.clipboard.wayland = wayland;
    }
}

/// Deliver Wayland drops on the UI thread until the clipboard thread stops.
#[cfg(target_os = "linux")]
fn receive_drops(
    app: &Rc<MainPresenter>,
    mut rx: tokio::sync::mpsc::UnboundedReceiver<crate::clipboard_wayland::Dropped>,
) {
    let weak = Rc::downgrade(app);
    let spawned = slint::spawn_local(async move {
        while let Some(dropped) = rx.recv().await {
            let Some(app) = weak.upgrade() else {
                return;
            };
            if !crate::files::drop_on_surface(&app.model.files, dropped.surface, &dropped.paths) {
                crate::window::drop_files(&app, dropped.paths);
            }
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("cannot receive Wayland file drops: {e}");
    }
}

/// A blocking clipboard read to run with `spawn_blocking`.
#[cfg_attr(not(target_os = "linux"), allow(unused_variables))]
pub fn reader(
    app: &MainPresenter,
) -> impl FnOnce() -> Option<ClipboardAttachment> + Send + 'static {
    #[cfg(target_os = "linux")]
    let wayland = app
        .model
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
pub fn shutdown(app: &MainPresenter) {
    app.model.st.borrow_mut().clipboard = ClipboardUi::default();
}
