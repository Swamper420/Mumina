//! The track editor rendered headless (no display server): starting a circuit of each size,
//! brushes and zoom in proportion to it, and the hill tools' options.
//! `MUMINA_RACE_SHOTS=<dir>` saves the window as PNGs for a visual check, on top of the courses
//! `cost_of_a_course` left there.
use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;

use mumina_desktop_ui::{CourseTile, RaceState, RaceWindow};
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{self, Platform, PointerEventButton, WindowAdapter, WindowEvent};
use slint::{
    Color, ComponentHandle, Image, LogicalPosition, ModelRc, PhysicalSize, Rgba8Pixel,
    SharedPixelBuffer, VecModel,
};

struct Headless(Rc<MinimalSoftwareWindow>);

impl Platform for Headless {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, slint::PlatformError> {
        Ok(self.0.clone())
    }
}

fn click(window: &MinimalSoftwareWindow, x: f32, y: f32) {
    let position = LogicalPosition::new(x, y);
    let button = PointerEventButton::Left;
    window.dispatch_event(WindowEvent::PointerMoved { position });
    window.dispatch_event(WindowEvent::PointerPressed { position, button });
    window.dispatch_event(WindowEvent::PointerReleased { position, button });
    platform::update_timers_and_animations();
}

fn key(window: &MinimalSoftwareWindow, text: impl Into<slint::SharedString>) {
    let text = text.into();
    window.dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
    window.dispatch_event(WindowEvent::KeyReleased { text });
}

/// Show a saved course and save the window over it.
fn shot(window: &MinimalSoftwareWindow, s: &RaceState, layout: &str, name: &str) {
    let Some(dir) = std::env::var_os("MUMINA_RACE_SHOTS") else {
        return;
    };
    let dir = Path::new(&dir);
    if let Ok(pixels) = Image::load_from_path(&dir.join(format!("{layout}-whole.png"))) {
        s.set_course(ModelRc::new(VecModel::from(vec![CourseTile {
            x: 0.,
            y: 0.,
            w: s.get_world_w(),
            h: s.get_world_h(),
            pixels,
        }])));
    }
    platform::update_timers_and_animations();
    let frame = window.take_snapshot().unwrap();
    image::save_buffer(
        dir.join(format!("{name}.png")),
        frame.as_bytes(),
        frame.width(),
        frame.height(),
        image::ColorType::Rgba8,
    )
    .unwrap();
}

#[test]
fn circuits_of_every_size_are_started_and_shaped() {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    platform::set_platform(Box::new(Headless(window.clone()))).unwrap();
    let ui = RaceWindow::new().unwrap();
    let s = ui.global::<RaceState>();
    s.set_editing(true);
    s.set_surfaces(ModelRc::new(VecModel::from(vec![
        Color::from_rgb_u8(
            118, 165, 73
        );
        10
    ])));
    s.set_tracks(ModelRc::new(VecModel::from(vec!["Harbor Loop".into()])));
    s.set_counts("3000 × 1600 m  ·  0/48 checkpoints  ·  0 fans  ·  0/1536 objects".into());
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = asked.clone();
    s.on_clear(move |size| log.borrow_mut().push(size));
    window.set_size(PhysicalSize::new(1320, 1100));
    ui.show().unwrap();
    window.dispatch_event(WindowEvent::WindowActiveChanged(true));

    // The New button sits at the right end of its row, somewhere down the panel. Once it is
    // pressed, the three sizes take its place, 33 px apart.
    let (right, tile) = (1320. - 40., 33.);
    let mut new = 300.;
    while asked.borrow().is_empty() && new < 1000. {
        new += 8.;
        click(&window, right, new);
        click(&window, right, new);
    }
    for below in [tile, 2. * tile] {
        click(&window, right, new);
        click(&window, right, new + below);
    }
    assert_eq!(*asked.borrow(), [0, 1, 2]);
    click(&window, right, new);
    shot(&window, &s, "Huge", "editor-new");
    // Cancel, under the sizes.
    click(&window, right, new + 3. * tile);
    assert_eq!(asked.borrow().len(), 3);

    for (layout, w, h) in [
        ("Standard", 300., 160.),
        ("Grand", 1500., 808.),
        ("Huge", 3000., 1608.),
    ] {
        s.set_world_w(w);
        s.set_world_h(h);
        s.invoke_fit();
        // The board is about a thousand pixels wide. Zoomed in, a metre is never tiny.
        for _ in 0..40 {
            key(&window, "+");
        }
        assert!(s.get_zoom() * 1000. / w > 20., "{layout}: {}", s.get_zoom());
        s.invoke_fit();
        key(&window, "]");
        s.set_tool(2);
        s.set_hills(true);
        s.set_hill_size(60.);
        key(&window, "]");
        assert_eq!((s.get_hill_size(), s.invoke_radius()), (70., 70.));
        s.set_hill_size(if w > 1000. { 150. } else { 40. });
        shot(&window, &s, layout, &format!("editor-{layout}"));
        s.set_hills(false);
        assert_eq!(s.invoke_radius(), s.get_size());
    }
    for _ in 0..200 {
        key(&window, "]");
    }
    assert_eq!(s.get_size(), 120.);
    // Arrow keys look around once zoomed in.
    s.set_zoom(4.);
    key(&window, slint::platform::Key::RightArrow);
    assert!(s.get_cx() > 0.5 && s.get_cx() < 0.55);

    // Follow a car in the far corner of a huge circuit, as close as the camera goes: the board
    // is then 72 000 px wide, and the ground under the car still has to land on the window.
    let solid = |r| {
        let mut px = SharedPixelBuffer::<Rgba8Pixel>::new(4, 4);
        px.make_mut_slice().fill(Rgba8Pixel::new(r, 90, 10, 255));
        Image::from_rgba8(px)
    };
    let tile = |x, y, r| CourseTile {
        x,
        y,
        w: 128.,
        h: 128.,
        pixels: solid(r),
    };
    s.set_course(ModelRc::new(VecModel::from(vec![
        tile(0., 0., 10),
        tile(2688., 1408., 200),
        tile(2816., 1408., 250),
    ])));
    s.set_editing(false);
    s.set_lobby(false);
    s.set_racing(true);
    s.set_chase(true);
    s.set_chase_zoom(24.);
    s.set_focus_x(2816.);
    s.set_focus_y(1480.);
    s.set_gate_lines("M 2816 1470 L 2816 1476 ".into());
    platform::update_timers_and_animations();
    let frame = window.take_snapshot().unwrap();
    let at = |x: u32| frame.as_slice()[(500 * frame.width() + x) as usize].r;
    assert_eq!((at(500), at(800)), (200, 250));
    // The checkpoint line 4 to 10 m above the car lands there too, tinted over the ground.
    let up = |m: u32, x: u32| frame.as_slice()[((570 - m * 24) * frame.width() + x) as usize].b;
    let drawn = |m| (640..680).any(|x| up(m, x) > 60);
    assert!(drawn(7) && !drawn(2), "checkpoint line");
}
