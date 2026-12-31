//! The headless window every test here draws into.
use std::rc::Rc;

use mumina_desktop_ui::ChatRow;
use slint::LogicalPosition;
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

/// The one window of a test. Create it before the component it shows. Slint keeps its platform
/// per thread and each test runs on its own, so tests can share a process.
pub fn headless() -> Rc<MinimalSoftwareWindow> {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    window
}

/// Sizes that follow from other sizes settle over two frames.
pub fn render(window: &MinimalSoftwareWindow) {
    for _ in 0..2 {
        platform::update_timers_and_animations();
        window.take_snapshot().unwrap();
    }
}

/// Render, then press and release as a finger does.
pub fn tap(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    render(window);
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    platform::update_timers_and_animations();
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    platform::update_timers_and_animations();
}

pub fn message(i: usize) -> ChatRow {
    ChatRow {
        id: i.to_string().into(),
        author: format!("Message {i}").into(),
        header: true,
        invite: "".into(),
        ..Default::default()
    }
}
