use std::rc::Rc;
use std::sync::Arc;

use mumina_arcade_sdk::{Button, ClientEvent, ClientStart, PointerKind, Screen, Wake, client};
use slint::fontique_012::{fontique, shared_collection};
use slint::platform::software_renderer::{PhysicalRegion, PremultipliedRgbaColor};
use slint::platform::{Key, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{LogicalPosition, PhysicalSize};

use crate::keys::to_slint;
use crate::platform::{Sandbox, Surface};

/// Runs a Slint window that fills the game's part of the screen.
///
/// Make one before the first component, then hand it every event:
///
/// ```ignore
/// let stage = Stage::new(&start);
/// let window = GameWindow::new().unwrap();
/// window.global::<Theme>().set_touch(start.screen.touch);
/// window.show().unwrap();
/// // In `ClientGame::event`:
/// stage.event(&event)
/// ```
pub struct Stage {
    surface: Rc<Surface>,
    pixels: Vec<PremultipliedRgbaColor>,
    screen: Screen,
    /// The finger that Slint sees. It only knows one.
    finger: Option<u32>,
}

impl Stage {
    /// # Panics
    /// This thread already has one.
    #[must_use]
    pub fn new(start: &ClientStart) -> Self {
        // Shortcuts use Control everywhere. Slint can't tell which system it runs on here.
        i_slint_core::OPERATING_SYSTEM_OVERRIDE
            .with(|os| os.set(Some(i_slint_core::OperatingSystemType::Linux)));
        let surface = Surface::new();
        slint::platform::set_platform(Box::new(Sandbox::new(Rc::clone(&surface))))
            .expect("one stage per game");
        add_fonts();
        let mut stage = Self {
            surface,
            pixels: Vec::new(),
            screen: start.screen,
            finger: None,
        };
        stage.fit(start.screen);
        stage
    }

    /// Handle an event, and show a new picture when it is time for one. The result says when
    /// Slint wants the next frame.
    pub fn event(&mut self, event: &ClientEvent) -> Wake {
        if self.input(event) && self.draw().is_some() {
            let (width, height) = self.size();
            client::present(self.pixels(), width, height);
        }
        self.wake()
    }

    /// Handle an event without showing anything, for a game that puts the picture on top of its
    /// own. True when it is time for [`Self::draw`].
    pub fn input(&mut self, event: &ClientEvent) -> bool {
        let window = self.surface.window();
        match event {
            ClientEvent::Frame { .. } => {
                slint::platform::update_timers_and_animations();
                return true;
            }
            ClientEvent::Screen(screen) => self.fit(*screen),
            &ClientEvent::Pointer {
                id,
                kind,
                x,
                y,
                button,
            } => self.pointer(id, kind, x, y, button),
            &ClientEvent::Wheel { x, y, dx, dy } => {
                let scale = self.screen.scale;
                window.dispatch_event(WindowEvent::PointerScrolled {
                    position: self.place(x, y),
                    delta_x: dx / scale,
                    delta_y: dy / scale,
                });
            }
            ClientEvent::Key {
                down,
                repeat,
                key,
                text,
            } => {
                let text = to_slint(key, text);
                window.dispatch_event(match (down, repeat) {
                    (true, false) => WindowEvent::KeyPressed { text },
                    (true, true) => WindowEvent::KeyPressRepeated { text },
                    (false, _) => WindowEvent::KeyReleased { text },
                });
            }
            ClientEvent::Pasted(text) => {
                self.surface.pasted.replace(Some(text.clone()));
                let control = Key::Control;
                for (down, text) in [
                    (true, control.clone().into()),
                    (true, "v".into()),
                    (false, "v".into()),
                    (false, control.into()),
                ] {
                    window.dispatch_event(if down {
                        WindowEvent::KeyPressed { text }
                    } else {
                        WindowEvent::KeyReleased { text }
                    });
                }
                self.surface.pasted.take();
            }
            &ClientEvent::Focus(active) => {
                window.dispatch_event(WindowEvent::WindowActiveChanged(active));
            }
            _ => {}
        }
        false
    }

    /// Draw what changed, and say where.
    pub fn draw(&mut self) -> Option<PhysicalRegion> {
        if !self.surface.needs_redraw.replace(false) {
            return None;
        }
        let stride = self.screen.width as usize;
        Some(self.surface.renderer.render(&mut self.pixels, stride))
    }

    /// The whole picture in RGBA, with the colours multiplied by their opacity.
    #[must_use]
    pub fn pixels(&self) -> &[u8] {
        bytemuck::cast_slice(&self.pixels)
    }

    /// Width and height of the picture.
    #[must_use]
    pub fn size(&self) -> (u32, u32) {
        (self.screen.width, self.screen.height)
    }

    /// When Slint wants the next frame.
    #[must_use]
    pub fn wake(&self) -> Wake {
        if self.surface.needs_redraw.get() || self.surface.window().has_active_animations() {
            return Wake::NextFrame;
        }
        match slint::platform::duration_until_next_timer_update() {
            Some(wait) => Wake::After(u32::try_from(wait.as_millis()).unwrap_or(u32::MAX) + 1),
            None => Wake::Idle,
        }
    }

    fn fit(&mut self, screen: Screen) {
        self.screen = screen;
        self.surface.touch.set(screen.touch);
        let count = screen.width as usize * screen.height as usize;
        self.pixels.clear();
        self.pixels.resize(count, PremultipliedRgbaColor::default());
        let window = self.surface.window();
        window.dispatch_event(WindowEvent::ScaleFactorChanged {
            scale_factor: screen.scale,
        });
        self.surface
            .set_size(PhysicalSize::new(screen.width, screen.height).into());
        self.surface.renderer.set_repaint_buffer_type(
            slint::platform::software_renderer::RepaintBufferType::ReusedBuffer,
        );
        window.request_redraw();
    }

    fn place(&self, x: f32, y: f32) -> LogicalPosition {
        LogicalPosition::new(x / self.screen.scale, y / self.screen.scale)
    }

    fn pointer(&mut self, id: u32, kind: PointerKind, x: f32, y: f32, button: Button) {
        let finger = id != 0;
        if finger {
            match (self.finger, kind) {
                (None, PointerKind::Down) => self.finger = Some(id),
                (Some(first), _) if first == id => {}
                _ => return,
            }
        }
        let window = self.surface.window();
        let position = self.place(x, y);
        let button = match button {
            Button::Left => PointerEventButton::Left,
            Button::Right => PointerEventButton::Right,
            Button::Middle => PointerEventButton::Middle,
        };
        match kind {
            PointerKind::Down => {
                window.dispatch_event(WindowEvent::PointerMoved { position });
                window.dispatch_event(WindowEvent::PointerPressed { position, button });
            }
            PointerKind::Move => {
                window.dispatch_event(WindowEvent::PointerMoved { position });
            }
            PointerKind::Up => {
                window.dispatch_event(WindowEvent::PointerReleased { position, button });
            }
            PointerKind::Gone => {}
        }
        // A finger that is lifted points at nothing.
        if kind == PointerKind::Gone || (finger && kind == PointerKind::Up) {
            window.dispatch_event(WindowEvent::PointerExited);
            self.finger = None;
        }
    }
}

/// Slint brings a font for text. This is the one for digits that stand below each other, under
/// the name that Mumina's theme uses.
fn add_fonts() {
    let mut fonts = shared_collection();
    let name = fontique::FontInfoOverride {
        family_name: Some("Consolas"),
        ..Default::default()
    };
    for font in [
        &include_bytes!("../fonts/JetBrainsMono-Regular.ttf")[..],
        include_bytes!("../fonts/JetBrainsMono-Bold.ttf"),
    ] {
        fonts.register_fonts(fontique::Blob::new(Arc::new(font)), Some(name));
    }
}
