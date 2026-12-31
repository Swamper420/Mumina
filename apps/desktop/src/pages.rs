//! Music and Files open as a page over the main window by default. Back, Esc or the mouse back
//! button leave the page, and the mouse forward button undoes that; Detach moves the view into its own window, and the dock button in that
//! window's title bar brings it back.
//!
//! Every Slint window holds its own copy of a global, so a view's Rust side talks to whichever
//! copy is on screen (`Host::state`). Moving a view copies its global across with functions that
//! `build.rs` generates from the `.slint` declarations.

use std::cell::{Cell, OnceCell};
#[cfg(not(target_os = "android"))]
use std::rc::Rc;

use slint::ComponentHandle;

use crate::AppWindow;
#[cfg(not(target_os = "android"))]
use crate::app::MainPresenter;
use crate::app::UiContext;
use crate::{ArcadeState, FilesState, MusicState, SettingsState};

include!(concat!(env!("OUT_DIR"), "/state_copy.rs"));

use crate::PageId;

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
pub fn show(app: &UiContext, page: PageId) {
    let current = app.store().get_page();
    if current != PageId::None && current != page {
        leave(app, current);
    }
    app.store().set_page(page);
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
pub fn hide(app: &UiContext, page: PageId) {
    if app.store().get_page() == page {
        app.store().set_page(PageId::None);
        app.ui.invoke_focus_composer();
    }
}

/// Leave `page` as its Back button does.
fn leave(app: &UiContext, page: PageId) {
    match page {
        PageId::Music => app.ui.global::<MusicState>().invoke_back(),
        PageId::Files => app.ui.global::<FilesState>().invoke_back(),
        PageId::Arcade => app.ui.global::<ArcadeState>().invoke_back(),
        PageId::None => {}
    }
}

/// Remember that `page` was left with Back, so that Forward opens it again.
pub fn left(app: &UiContext, page: PageId) {
    if app.store().get_page() == page {
        app.store().set_last_page(page);
    }
}

/// The two extra mouse buttons.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(target_os = "android", allow(dead_code))]
pub enum Side {
    Back,
    Forward,
}

/// Side buttons assigned to voice or being captured must not navigate.
#[cfg_attr(target_os = "android", allow(dead_code))]
pub fn is_ptt(app: &UiContext, side: Side) -> bool {
    let name = match side {
        Side::Back => "Mouse4",
        Side::Forward => "Mouse5",
    };
    app.ui.global::<SettingsState>().get_capturing_hotkey()
        || crate::window::matches_hotkey(app, name)
        || crate::window::matches_action(app, name)
}

/// The mouse back and forward buttons on the main window. Back closes the page's top-most dialog,
/// takes one step back in it, or leaves it. Forward undoes that, up to opening the page again.
#[cfg(not(target_os = "android"))]
pub fn side_button(app: &Rc<MainPresenter>, side: Side) {
    if is_ptt(app, side) {
        return;
    }
    let page = app.store().get_page();
    let music = app.ui.global::<MusicState>();
    let files = app.ui.global::<FilesState>();
    let arcade = app.ui.global::<ArcadeState>();
    match (side, page) {
        (Side::Back, PageId::Music) if music.invoke_escape() => {}
        (Side::Back, PageId::Files) if files.invoke_step_back() => {}
        (Side::Back, PageId::Arcade) if arcade.invoke_escape() => {}
        (Side::Back, PageId::None) => {}
        (Side::Back, page) => leave(app, page),
        (Side::Forward, _) if app.ui.invoke_overlay_open() => {}
        (Side::Forward, PageId::Music) => music.invoke_go_forward(),
        (Side::Forward, PageId::Files) => files.invoke_step_forward(),
        (Side::Forward, PageId::None) if app.store().get_connected() => {
            match app.store().get_last_page() {
                PageId::Music => crate::music::open(&app.model.music),
                PageId::Files => crate::files::open(&app.model.files),
                PageId::Arcade if app.store().get_arcade() => app.store().invoke_open_arcade(),
                PageId::Arcade | PageId::None => {}
            }
        }
        (Side::Forward, PageId::None | PageId::Arcade) => {}
    }
}

/// Show a view's own window and give it the focus.
pub fn focus<W: ComponentHandle>(window: &W) {
    let _ = window.show();
    crate::window::focus_native(window.window());
}
