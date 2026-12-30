//! Files and images on the OS clipboard (text paste is Slint's job), and Wayland file drops.
//!
//! On Wayland the app reads them over its own connection ([`crate::clipboard_wayland`]), started
//! with the first window event; everywhere else, and as a fallback, `mumina-client-core` reads
//! them (native X11 or Win32). On Windows it also writes copied text. The same Wayland connection receives file drops, which winit
//! only delivers on X11 and Windows (as `WindowEvent::DroppedFile`).

use std::rc::Rc;

use mumina_client_core::{ClipboardAttachment, ClipboardError};
use slint::SharedString;

use crate::app::{MainPresenter, Presenter};

/// What pasting into the message box does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Paste {
    /// Look for files or a picture to attach.
    pub attach: bool,
    /// Insert the clipboard's text.
    pub text: bool,
}

/// Windows can tell at once. It has to: only one thread may have the clipboard open, so looking
/// for attachments while the text is pasted can make either of them fail.
#[cfg(target_os = "windows")]
pub fn paste_kind() -> Paste {
    let attach = mumina_client_core::clipboard_prefers_attachment();
    Paste {
        attach,
        text: !attach,
    }
}

/// Elsewhere insert the text, and look for something to attach meanwhile.
#[cfg(not(target_os = "windows"))]
pub fn paste_kind() -> Paste {
    Paste {
        attach: true,
        text: true,
    }
}

/// Put text on the clipboard. On Windows another program may be using it, so wait for that off the
/// UI thread and say so if it never lets go.
pub fn copy_text<M: 'static>(app: &Rc<Presenter<M>>, text: SharedString) {
    #[cfg(target_os = "windows")]
    app.spawn(
        async move {
            tokio::task::spawn_blocking(move || mumina_client_core::write_clipboard_text(&text))
                .await
        },
        |app, copied| {
            if let Ok(Err(e)) = copied {
                app.error(format!("Could not copy: {e}"));
            }
        },
    );
    #[cfg(not(target_os = "windows"))]
    app.ui.invoke_copy_to_clipboard(text);
}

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
) -> impl FnOnce() -> Result<Option<ClipboardAttachment>, ClipboardError> + Send + 'static {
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
            return Ok(Some(found));
        }
        mumina_client_core::read_clipboard_attachment()
    }
}

/// Stop the clipboard thread (before the window and its connection go away).
pub fn shutdown(app: &MainPresenter) {
    app.model.st.borrow_mut().clipboard = ClipboardUi::default();
}
