//! Slint's view of the sandbox: one window, drawn without a graphics card.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use i_slint_core::InternalToken;
use i_slint_core::window::{InputMethodRequest, WindowAdapterInternal};
use mumina_arcade_sdk::client;
use slint::platform::software_renderer::{RepaintBufferType, SoftwareRenderer};
use slint::platform::{Clipboard, Platform, Renderer, WindowAdapter, WindowEvent};
use slint::{PhysicalSize, PlatformError, Window, WindowSize};

pub(crate) struct Surface {
    window: Window,
    pub(crate) renderer: SoftwareRenderer,
    pub(crate) needs_redraw: Cell<bool>,
    size: Cell<PhysicalSize>,
    /// There is a touch screen, so text fields need the keyboard on it.
    pub(crate) touch: Cell<bool>,
    /// What was just pasted, while Slint handles the key press for it.
    pub(crate) pasted: RefCell<Option<String>>,
}

impl Surface {
    pub(crate) fn new() -> Rc<Self> {
        Rc::new_cyclic(|this: &std::rc::Weak<Self>| Self {
            window: Window::new(this.clone()),
            renderer: SoftwareRenderer::new_with_repaint_buffer_type(
                RepaintBufferType::ReusedBuffer,
            ),
            needs_redraw: Cell::new(true),
            size: Cell::default(),
            touch: Cell::default(),
            pasted: RefCell::default(),
        })
    }
}

impl WindowAdapter for Surface {
    fn window(&self) -> &Window {
        &self.window
    }

    fn renderer(&self) -> &dyn Renderer {
        &self.renderer
    }

    fn size(&self) -> PhysicalSize {
        self.size.get()
    }

    fn set_size(&self, size: WindowSize) {
        let scale = self.window.scale_factor();
        self.size.set(size.to_physical(scale));
        let size = size.to_logical(scale);
        self.window.dispatch_event(WindowEvent::Resized { size });
    }

    fn request_redraw(&self) {
        self.needs_redraw.set(true);
    }

    fn internal(&self, _: InternalToken) -> Option<&dyn WindowAdapterInternal> {
        Some(self)
    }
}

impl WindowAdapterInternal for Surface {
    fn input_method_request(&self, request: InputMethodRequest) {
        if self.touch.get() {
            match request {
                InputMethodRequest::Enable(_) => client::show_keyboard(true),
                InputMethodRequest::Disable => client::show_keyboard(false),
                _ => {}
            }
        }
    }
}

pub(crate) struct Sandbox {
    surface: Rc<Surface>,
    started: Instant,
}

impl Sandbox {
    pub(crate) fn new(surface: Rc<Surface>) -> Self {
        Self {
            surface,
            started: Instant::now(),
        }
    }
}

impl Platform for Sandbox {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(Rc::clone(&self.surface) as Rc<dyn WindowAdapter>)
    }

    fn duration_since_start(&self) -> Duration {
        self.started.elapsed()
    }

    fn set_clipboard_text(&self, text: &str, clipboard: Clipboard) {
        if clipboard == Clipboard::DefaultClipboard {
            client::copy(text);
        }
    }

    /// The clipboard's text takes a moment to arrive. [`crate::Stage`] then presses Ctrl+V.
    fn clipboard_text(&self, clipboard: Clipboard) -> Option<String> {
        if clipboard != Clipboard::DefaultClipboard {
            return None;
        }
        let pasted = self.surface.pasted.borrow().clone();
        if pasted.is_none() {
            client::paste();
        }
        pasted
    }

    fn debug_log(&self, arguments: std::fmt::Arguments<'_>) {
        eprintln!("{arguments}");
    }
}
