//! Music, Files, Draw & Guess and Chickens open as a page over the main window by default.
//! Back, Esc or the mouse back button leave the page; Detach moves the view (all but Chickens)
//! into its own window, and the dock button in that window's title bar brings it back.
//!
//! Every Slint window holds its own copy of a global, so a view's Rust side talks to whichever
//! copy is on screen (`Host::state`). Moving a view copies its global across with functions that
//! `build.rs` generates from the `.slint` declarations.

use std::cell::{Cell, OnceCell};
use std::rc::Rc;

use slint::ComponentHandle;

use crate::AppWindow;
use crate::app::App;
#[cfg(not(target_os = "android"))]
use crate::{DrawState, FilesState, MusicState, SettingsState};

include!(concat!(env!("OUT_DIR"), "/state_copy.rs"));

/// `Store.page` values.
pub const NONE: i32 = 0;
pub const MUSIC: i32 = 1;
pub const FILES: i32 = 2;
pub const DRAW: i32 = 3;
pub const COOP: i32 = 4;

/// Where a view is shown: a page of the main window, or its own window `W` once detached.
pub struct Host<W> {
    main: AppWindow,
    own: OnceCell<W>,
    detached: Cell<bool>,
}

impl<W: ComponentHandle + 'static> Host<W> {
    pub fn new(main: &AppWindow) -> Self {
        Self {
            main: main.clone_strong(),
            own: OnceCell::new(),
            detached: Cell::new(false),
        }
    }

    /// The view's global in the window that shows it.
    pub fn state<'a, G>(&'a self) -> G
    where
        G: slint::Global<'a, AppWindow> + slint::Global<'a, W>,
    {
        match self.window() {
            Some(own) => own.global::<G>(),
            None => self.main.global::<G>(),
        }
    }

    /// The view's global in the main window (whether or not it is shown there).
    pub fn main_state<'a, G: slint::Global<'a, AppWindow>>(&'a self) -> G {
        self.main.global::<G>()
    }

    pub fn main_weak(&self) -> slint::Weak<AppWindow> {
        self.main.as_weak()
    }

    /// The view's own window while it is detached.
    pub fn window(&self) -> Option<&W> {
        if self.detached.get() {
            self.own.get()
        } else {
            None
        }
    }

    /// The view's own window, created on first use (`true` when it was just created).
    pub fn own_or_create(
        &self,
        make: impl FnOnce() -> Result<W, slint::PlatformError>,
    ) -> Result<(&W, bool), String> {
        if let Some(own) = self.own.get() {
            return Ok((own, false));
        }
        let own = make().map_err(|e| e.to_string())?;
        let _ = self.own.set(own);
        Ok((self.own.get().expect("just set"), true))
    }

    /// The own window, if it was ever made.
    pub fn own(&self) -> Option<&W> {
        self.own.get()
    }

    pub fn set_detached(&self, detached: bool) {
        self.detached.set(detached);
    }
}

/// Show `page` over the main window (the page shown before is left).
pub fn show(app: &Rc<App>, page: i32) {
    let current = app.store().get_page();
    if current != NONE && current != page {
        leave(app, current);
    }
    app.store().set_page(page);
    app.ctrl.set_coop_page_open(page == COOP);
    if !app.store().get_focused() {
        let _ = app.ui.show();
        // Defer Win32 focus so `WM_ACTIVATE`/`WM_SETFOCUS` does not re-enter inside a click.
        let weak = app.ui.as_weak();
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            if let Some(ui) = weak.upgrade() {
                crate::window::focus_native(ui.window());
            }
        });
    }
}

/// Take `page` off the main window if it is shown, and give the chat its keyboard focus back.
pub fn hide(app: &App, page: i32) {
    if app.store().get_page() == page {
        app.store().set_page(NONE);
        app.ctrl.set_coop_page_open(false);
        app.ui.invoke_focus_composer();
    }
}

/// Leave `page` as its Back button does.
fn leave(app: &Rc<App>, page: i32) {
    match page {
        MUSIC => crate::music::back(app),
        FILES => crate::files::back(app),
        DRAW => crate::draw::back(app),
        COOP => crate::coop::back(app),
        _ => {}
    }
}

/// The mouse back button on the main window: close the page's top-most dialog, else leave it.
/// Ignored while it is the push-to-talk button or a hotkey is being recorded.
#[cfg(not(target_os = "android"))]
pub fn mouse_back(app: &Rc<App>) {
    let page = app.store().get_page();
    if page == NONE
        || app.ui.global::<SettingsState>().get_capturing_hotkey()
        || crate::window::matches_hotkey(app, "Mouse4")
    {
        return;
    }
    let closed_something = match page {
        MUSIC => app.ui.global::<MusicState>().invoke_escape(),
        FILES => app.ui.global::<FilesState>().invoke_escape(),
        DRAW => app.ui.global::<DrawState>().invoke_escape(),
        COOP => app.ui.global::<crate::CoopState>().invoke_escape(),
        _ => false,
    };
    if !closed_something {
        leave(app, page);
    }
}

/// Focus a detached view's window.
pub fn focus<W: ComponentHandle>(window: &W) {
    let _ = window.show();
    crate::window::focus_native(window.window());
}
