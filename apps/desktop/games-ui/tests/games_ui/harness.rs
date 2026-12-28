//! The headless window every test here draws into.
use std::path::Path;
use std::rc::Rc;

use mumina_chicken::{Look, SPRITE_SIDE, render};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{
    Color, Image, LogicalPosition, ModelRc, Rgba8Pixel, SharedPixelBuffer, SharedString, VecModel,
};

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

pub fn click(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    let button = PointerEventButton::Left;
    let position = LogicalPosition::new(x, y);
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    platform::update_timers_and_animations();
}

pub fn key(window: &MinimalSoftwareWindow, text: impl Into<SharedString>) {
    let text = text.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Sizes that follow from other sizes settle over two frames.
pub fn settle(window: &MinimalSoftwareWindow) {
    for _ in 0..2 {
        platform::update_timers_and_animations();
        window.take_snapshot().unwrap();
    }
}

/// Render a frame and save it if `MUMINA_COOP_SHOTS` says where.
pub fn coop_shot(window: &MinimalSoftwareWindow, name: &str) {
    platform::update_timers_and_animations();
    let frame = window.take_snapshot().unwrap();
    if let Some(dir) = std::env::var_os("MUMINA_COOP_SHOTS") {
        save(Path::new(&dir), name, &frame);
    }
}

pub fn save(dir: &Path, name: &str, frame: &SharedPixelBuffer<Rgba8Pixel>) {
    image::save_buffer(
        dir.join(format!("{name}.png")),
        frame.as_bytes(),
        frame.width(),
        frame.height(),
        image::ColorType::Rgba8,
    )
    .unwrap();
}

pub fn model<T: Clone + 'static>(items: Vec<T>) -> ModelRc<T> {
    Rc::new(VecModel::from(items)).into()
}

pub fn rgb(v: u32) -> Color {
    Color::from_rgb_u8((v >> 16) as u8, (v >> 8) as u8, v as u8)
}

/// The sprite of a chicken or egg.
pub fn picture(look: &Look) -> Image {
    let side = SPRITE_SIDE as u32;
    Image::from_rgba8(SharedPixelBuffer::<Rgba8Pixel>::clone_from_slice(
        &render(look),
        side,
        side,
    ))
}
