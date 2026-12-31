//! The photo and the video editor, and the attachments they are opened from: on the smallest
//! window, on a phone and on a phone lying down.
use super::*;

const SIZES: [(&str, bool, u32, u32); 3] = [
    ("", false, 760, 500),
    ("-touch", true, 390, 800),
    ("-lying", true, 780, 340),
];

/// A photo with something to tell its corners apart.
fn photo(w: u32, h: u32) -> slint::Image {
    let mut pixels = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(w, h);
    for (i, p) in pixels.make_mut_slice().iter_mut().enumerate() {
        let (x, y) = (i as u32 % w, i as u32 / w);
        *p = slint::Rgba8Pixel::new((x * 255 / w) as u8, (y * 255 / h) as u8, 120, 255);
    }
    slint::Image::from_rgba8(pixels)
}

fn open(touch: bool, (w, h): (u32, u32)) -> (Screen, AppWindow) {
    let screen = Screen::new();
    let ui = AppWindow::new().unwrap();
    ui.global::<Theme>().set_touch(touch);
    let store = ui.global::<Store>();
    store.set_ready(true);
    store.set_connected(true);
    store.set_mobile_pane(1);
    store.set_selected_channel(1);
    store.set_selected_channel_name("Living room".into());
    ui.show().unwrap();
    screen.0.set_size(PhysicalSize::new(w, h));
    screen.settle();
    (screen, ui)
}

impl Screen {
    fn point(&self, at: (f32, f32), to: (f32, f32)) {
        let position = |(x, y)| LogicalPosition::new(x, y);
        let button = PointerEventButton::Left;
        for e in [
            WindowEvent::PointerMoved {
                position: position(at),
            },
            WindowEvent::PointerPressed {
                position: position(at),
                button,
            },
            WindowEvent::PointerMoved {
                position: position(to),
            },
            WindowEvent::PointerReleased {
                position: position(to),
                button,
            },
        ] {
            self.0.dispatch_event(e);
            self.settle();
        }
    }
}

fn photo_editor(name: &str, touch: bool, w: u32, h: u32) {
    let (screen, ui) = open(touch, (w, h));
    let state = ui.global::<PhotoEditState>();
    state.set_name("A long name of a picture from the weekend at the cabin.jpg".into());
    state.set_size_text("4032 × 3024".into());
    state.set_picture(photo(800, 600));
    state.set_colors(model([
        slint::Color::from_rgb_u8(232, 28, 35),
        slint::Color::from_rgb_u8(255, 212, 0),
        slint::Color::from_rgb_u8(47, 179, 68),
        slint::Color::from_rgb_u8(43, 140, 240),
        slint::Color::from_rgb_u8(208, 60, 200),
        slint::Color::from_rgb_u8(255, 255, 255),
        slint::Color::from_rgb_u8(16, 16, 16),
    ]));
    state.set_used_colors(model([slint::Color::from_rgb_u8(140, 90, 40)]));
    state.set_has_color(true);
    state.set_has_size(true);
    let room = Rc::new(Cell::new((0, 0)));
    let told = room.clone();
    state.on_view_sized(move |w, h| told.set((w, h)));
    let presses = Rc::new(RefCell::new(Vec::new()));
    let log = presses.clone();
    state.on_press(move |x, y, _, _| log.borrow_mut().push((x, y)));
    let log = presses.clone();
    state.on_drag(move |x, y, _| log.borrow_mut().push((x, y)));
    state.set_open(true);
    screen.shot(&format!("photo-pen{name}"), w, h);
    let (rw, rh) = room.get();
    assert!(
        rw > w as i32 / 2 && rh > h as i32 / 3,
        "too little room for the photo: {rw}x{rh}"
    );

    // From the middle of the picture to its corner, in fractions of it.
    let fit = (rw as f32 / 800.0).min(rh as f32 / 600.0);
    let margin = if touch { 14.0 } else { 12.0 };
    let bar = if touch { 52.0 } else { 42.0 };
    // On a desktop the tools are on the left of it.
    let left = if touch { 0.0 } else { 124.0 };
    let middle = (
        left + margin + rw as f32 / 2.0,
        bar + margin + rh as f32 / 2.0,
    );
    let quarter = (middle.0 + 200.0 * fit, middle.1 + 150.0 * fit);
    screen.point(middle, quarter);
    let seen = presses.borrow().clone();
    let near = |(x, y): (f32, f32), to: f32| (x - to).abs() < 0.02 && (y - to).abs() < 0.02;
    assert!(
        near(seen[0], 0.5) && near(*seen.last().unwrap(), 0.75),
        "{seen:?}"
    );

    for (tool, shot) in [
        (PhotoTool::Crop, "crop"),
        (PhotoTool::Adjust, "adjust"),
        (PhotoTool::Text, "text"),
        (PhotoTool::Select, "select"),
        (PhotoTool::Blur, "blur"),
    ] {
        state.set_tool(tool);
        let drawn = matches!(tool, PhotoTool::Text | PhotoTool::Select);
        state.set_has_color(drawn);
        state.set_has_size(drawn);
        state.set_has_fill(tool == PhotoTool::Select);
        state.set_has_selection(tool == PhotoTool::Select);
        state.set_handles(model(
            [(0.2, 0.25), (0.7, 0.25), (0.2, 0.65), (0.7, 0.65)].map(|(x, y)| PhotoPoint { x, y }),
        ));
        state.set_frame_x(0.2);
        state.set_frame_y(0.25);
        state.set_frame_w(0.5);
        state.set_frame_h(0.4);
        state.set_typing(tool == PhotoTool::Text);
        screen.shot(&format!("photo-{shot}{name}"), w, h);
    }
    state.set_has_selection(false);
    // Every tool can be reached, up to the last one.
    let (last, raise) = flag();
    state.on_pick_tool(move |tool| {
        if tool == PhotoTool::Eraser {
            raise();
        }
    });
    let (w, h) = (w as i32, h as i32);
    if touch {
        // A finger moves the row of tools to its end.
        for _ in 0..4 {
            let y = h as f32 - 30.0;
            screen.point((w as f32 - 20.0, y), (20.0, y));
        }
        assert!(screen.reaches(&last, (w / 2, w - 4), (h - 50, h - 4)));

        state.set_tool(PhotoTool::Pen);
        state.set_has_color(true);
        state.set_field_open(true);
        screen.shot(&format!("photo-colour{name}"), w as u32, h as u32);
        let mixed = Rc::new(RefCell::new(Vec::new()));
        let log = mixed.clone();
        state.on_pick_color(move |c| log.borrow_mut().push(c));
        let (kept, raise) = flag();
        state.on_keep_color(raise);
        assert!(screen.reaches(&kept, (30, 300), (h / 3, h - 170)));
        assert!(!mixed.borrow().is_empty());
        state.set_field_open(false);
    } else {
        assert!(screen.reaches(&last, (4, 120), (h / 2, h - 4)));
        state.set_keys(crate::photo_editor::rows());
        state.set_keys_open(true);
        screen.shot("photo-keys", w as u32, h as u32);
        state.invoke_step_out();
        assert!(!state.get_keys_open());
    }
    let (done, raise) = flag();
    state.on_done(raise);
    assert!(screen.reaches(&done, (w - 70, w - 4), (4, 44)));

    let (discarded, raise) = flag();
    state.on_discard(raise);
    state.set_confirm_open(true);
    screen.shot(&format!("photo-discard{name}"), w as u32, h as u32);
    // Left of it is Cancel, around both the way back.
    let right = (w / 2 + 200).min(w - 12);
    assert!(screen.reaches(&discarded, (right - 60, right - 10), (h / 2, h / 2 + 40)));
}

#[test]
fn the_photo_editor_fits() {
    let (name, touch, w, h) = SIZES[0];
    photo_editor(name, touch, w, h);
}

#[test]
fn the_photo_editor_fits_a_phone() {
    let (name, touch, w, h) = SIZES[1];
    photo_editor(name, touch, w, h);
}

#[test]
fn the_photo_editor_fits_a_phone_lying_down() {
    let (name, touch, w, h) = SIZES[2];
    photo_editor(name, touch, w, h);
}

fn video_editor(name: &str, touch: bool, w: u32, h: u32) {
    let (screen, ui) = open(touch, (w, h));
    let state = ui.global::<VideoEditState>();
    state.set_name("A long name of a video from the weekend at the cabin.mp4".into());
    state.set_duration(60_000.0);
    state.set_start(6_000.0);
    state.set_end(42_000.0);
    state.set_position(20_000.0);
    state.set_has_frame(true);
    state.set_frame(photo(1280, 720));
    state.set_strip(model((0..12).map(|_| photo(120, 68))));
    state.set_time_text("0:06.0 – 0:42.0  (0:36.0 stays)".into());
    state.set_sizes(texts(&[
        "Original (only cut)",
        "4K",
        "1080p",
        "720p",
        "Fit under...",
    ]));
    state.set_size_notes(texts(&[
        "~110 MiB",
        "~96 MiB",
        "~24 MiB",
        "~11 MiB",
        "you choose",
    ]));
    state.set_start_text("from 0:06.0".into());
    state.set_end_text("to 0:42.0".into());
    state.set_length_text("0:36.0 stays".into());
    state.set_position_text("0:20.0".into());
    state.set_size_index(4);
    state.set_converts(true);
    state.set_limited(true);
    state.set_limit_mb("50".into());
    state.set_estimate("About 24.1 MiB, now 184.0 MiB  ·  1920 × 1080".into());
    state.set_note(
        "HDR colours become normal ones. It would not get smaller like this, and this is a long note."
            .into(),
    );
    state.set_open(true);
    screen.shot(&format!("video-limited{name}"), w, h);
    state.set_limited(false);
    state.set_size_index(2);
    screen.shot(&format!("video{name}"), w, h);
    assert!(
        state.get_view_height() >= 100,
        "{}",
        state.get_view_height()
    );

    if h > 480 {
        // The hint comes and goes while a handle is dragged. Nothing may move because of it.
        let tall = state.get_view_height();
        let note = state.get_note();
        state.set_note("".into());
        screen.settle();
        assert_eq!(state.get_view_height(), tall);
        state.set_note(note);
        screen.settle();
    }
    if h > 400 {
        // The handle at the start follows the pointer, and stops before the other one.
        let y = {
            if touch {
                // Below the player, whose height is known, comes the timeline.
                52.0 + state.get_view_height() as f32 + 6.0 + 30.0
            } else {
                // Its times are below it.
                h as f32 - 10.0 - 16.0 - 4.0 - 26.0
            }
        };
        let left = if touch { 28.0 } else { 10.0 };
        let grip = if touch { 18.0 } else { 12.0 };
        let wide = if touch { w as f32 } else { w as f32 - 244.0 };
        let track = wide - 2.0 * (left + grip);
        let at = |ms: f32| left + grip + ms / 60_000.0 * track;
        let sought = Rc::new(Cell::new(0.0));
        let to = sought.clone();
        state.on_seek(move |ms| to.set(ms));
        screen.point(
            (at(6_000.0) - grip / 2.0, y),
            (at(12_000.0) - grip / 2.0, y),
        );
        assert!(
            (state.get_start() - 12_000.0).abs() < 400.0,
            "{}",
            state.get_start()
        );
        assert_eq!(sought.get(), state.get_start());
        screen.point((at(12_000.0) - grip / 2.0, y), (at(59_000.0), y));
        assert_eq!(state.get_start(), state.get_end() - state.get_least());
        state.set_start(0.0);
        screen.settle();
        // Between the handles, a click only looks.
        screen.point((at(30_000.0), y), (at(30_000.0), y));
        assert!((sought.get() - 30_000.0).abs() < 700.0, "{}", sought.get());
        assert_eq!((state.get_start(), state.get_end()), (0.0, 42_000.0));
    }
    let (w, h) = (w as i32, h as i32);
    let (done, raise) = flag();
    state.on_done(raise);
    assert!(screen.reaches(&done, (w - 70, w - 4), (4, 44)));
    if !touch {
        state.set_keys_open(true);
        state.set_keys(crate::photo_editor::rows());
        screen.shot("video-keys", w as u32, h as u32);
    }
}

#[test]
fn the_video_editor_fits() {
    let (name, touch, w, h) = SIZES[0];
    video_editor(name, touch, w, h);
}

#[test]
fn the_video_editor_fits_a_phone() {
    let (name, touch, w, h) = SIZES[1];
    video_editor(name, touch, w, h);
}

#[test]
fn the_video_editor_fits_a_phone_lying_down() {
    let (name, touch, w, h) = SIZES[2];
    video_editor(name, touch, w, h);
}

fn tiles(name: &str, touch: bool, w: u32, h: u32) {
    let (screen, ui) = open(touch, (w, h));
    let store = ui.global::<Store>();
    let tile = |name: &str, kind| PendingAttachment {
        name: name.into(),
        size: "184 MiB".into(),
        kind,
        preview: photo(160, 90),
        has_preview: true,
        can_edit: true,
        ..PendingAttachment::default()
    };
    store.set_pending_attachments(model([
        PendingAttachment {
            edited: true,
            ..tile("cabin.jpg", 1)
        },
        tile("lake.mp4", 2),
        PendingAttachment {
            can_edit: false,
            busy: true,
            progress: 0.42,
            ..tile("boat.mp4", 2)
        },
    ]));
    store.set_attachment_name("3 files (220 MiB)".into());
    store.set_attachment_warning("lake.mp4 is large (184 MiB).".into());
    store.set_attachment_offer(1);
    screen.shot(&format!("attachments-offer{name}"), w, h);
    let asked = Rc::new(Cell::new(None));
    let log = asked.clone();
    store.on_edit_attachment(move |i, smaller| log.set(Some((i, smaller))));
    let looked = Rc::new(Cell::new(None));
    let log = looked.clone();
    store.on_preview_attachment(move |i| log.set(Some(i)));
    let (stopped, raise) = flag();
    store.on_stop_attachment_edit(move |i| {
        assert_eq!(i, 2);
        raise();
    });
    let (iw, ih) = (w as i32, h as i32);
    let (left, bottom) = if touch {
        (0, ih - 250)
    } else {
        (260, ih - 170)
    };
    assert!(screen.reaches(&stopped, (left, iw), (bottom, ih - 60)));
    assert!(matches!(asked.get(), Some((0..=1, _))));
    assert!(looked.get().is_some());

    store.set_attachment_offer(-1);
    store.set_attachment_warning("".into());
    store.set_attachment_status(
        "Converting boat.mp4 (42%). Your message is sent when it is done.".into(),
    );
    screen.shot(&format!("attachments-converting{name}"), w, h);
}

#[test]
fn attachments_offer_editing() {
    let (name, touch, w, h) = SIZES[0];
    tiles(name, touch, w, h);
}

#[test]
fn attachments_offer_editing_on_a_phone() {
    let (name, touch, w, h) = SIZES[1];
    tiles(name, touch, w, h);
}

/// On a phone with a camera the attach button asks; everywhere else it opens the picker.
#[test]
fn the_camera_is_behind_the_attach_button() {
    let (w, h) = (360, 760);
    let (screen, ui) = open(true, (w, h));
    let store = ui.global::<Store>();
    let menu = ui.global::<MenuState>();
    let (picked, raise) = flag();
    store.on_attach_file(raise);
    let (opened, raise) = flag();
    store.on_take_picture(raise);
    let button = (24.0, h as f32 - 78.0);
    screen.point(button, button);
    assert!(picked.take() && menu.get_kind() == 0);

    store.set_has_camera(true);
    screen.point(button, button);
    assert!(!picked.get() && menu.get_kind() == 6);
    screen.shot("attach-menu", w, h);
    // Above the button, the camera first.
    let near = |up: f32| (100.0, h as f32 - 98.0 - up);
    screen.point(near(62.0), near(62.0));
    assert!(opened.get() && !picked.get() && menu.get_kind() == 0);
    screen.point(button, button);
    screen.point(near(24.0), near(24.0));
    assert!(picked.get() && menu.get_kind() == 0);
    // Back closes the menu and nothing else.
    screen.point(button, button);
    ui.invoke_handle_back();
    assert!(menu.get_kind() == 0 && store.get_mobile_pane() == 1);
}

/// Letters are shortcuts in an editor. None may land in the message box behind it.
#[test]
fn keys_reach_the_editors_and_not_the_message() {
    let (screen, ui) = open(false, (1000, 660));
    ui.invoke_focus_composer();
    let press = |text: SharedString| {
        for e in [
            WindowEvent::KeyPressed { text: text.clone() },
            WindowEvent::KeyReleased { text },
        ] {
            screen.0.dispatch_event(e);
        }
        screen.settle();
    };
    let seen = Rc::new(RefCell::new(String::new()));
    let photo = ui.global::<PhotoEditState>();
    let log = seen.clone();
    photo.on_key(move |text, _, _, _| {
        log.borrow_mut().push_str(&text);
        true
    });
    photo.set_open(true);
    screen.shot("keys", 1000, 660);
    press("b".into());
    assert_eq!(seen.take(), "b");
    // While a text is written, they are letters. Afterwards they work again.
    photo.set_tool(PhotoTool::Text);
    photo.set_typing(true);
    screen.shot("keys", 1000, 660);
    press("b".into());
    assert_eq!((seen.take().as_str(), photo.get_text().as_str()), ("", "b"));
    photo.set_typing(false);
    screen.shot("keys", 1000, 660);
    press("e".into());
    assert_eq!(seen.take(), "e");
    photo.set_open(false);
    screen.shot("keys", 1000, 660);

    let video = ui.global::<VideoEditState>();
    let log = seen.clone();
    video.on_key(move |text, _, _, _| {
        log.borrow_mut().push_str(&text);
        true
    });
    video.set_open(true);
    screen.shot("keys", 1000, 660);
    press("i".into());
    assert_eq!(seen.take(), "i");
    video.set_open(false);
    screen.shot("keys", 1000, 660);
    let written = Rc::new(RefCell::new(SharedString::new()));
    let log = written.clone();
    ui.global::<Store>()
        .on_composer_edited(move |t| *log.borrow_mut() = t);
    press("x".into());
    assert_eq!(seen.take(), "");
    assert_eq!(*written.borrow(), "x", "nothing else was typed there");
}
