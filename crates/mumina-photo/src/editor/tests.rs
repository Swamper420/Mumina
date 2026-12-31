use super::*;
use image::Rgba;

const SLACK: Point = Point::new(0.02, 0.02);

fn p(x: f32, y: f32) -> Point {
    Point::new(x, y)
}

fn editor(w: u32, h: u32) -> Editor {
    let img = RgbaImage::from_fn(w, h, |x, y| {
        Rgba([(x * 255 / w) as u8, (y * 255 / h) as u8, 60, 255])
    });
    let mut e = Editor::new(img, Vec::new());
    e.set_view(400, 400);
    e
}

fn stroke(e: &mut Editor, from: Point, to: Point) {
    e.press(from, SLACK);
    e.drag(to, false);
    e.release();
}

#[test]
fn the_result_has_the_crop_the_preview_showed() {
    let mut e = editor(800, 400);
    e.set_tool(Tool::Crop);
    assert_eq!(e.canvas().dimensions(), (400, 200));
    // Pull the top-left corner to the middle.
    stroke(&mut e, p(0.0, 0.0), p(0.5, 0.5));
    let frame = e.crop_frame().unwrap();
    assert_eq!((frame.x, frame.y, frame.w, frame.h), (0.5, 0.5, 0.5, 0.5));
    // All of it can be moved, but not out of the picture.
    stroke(&mut e, p(0.75, 0.75), p(0.65, 0.95));
    let frame = e.crop_frame().unwrap();
    assert!((frame.x - 0.4).abs() < 0.01 && (frame.y - 0.5).abs() < 0.01);
    assert_eq!(e.result_size(), (400, 200));
    // Pressing outside does nothing.
    stroke(&mut e, p(0.1, 0.1), p(0.9, 0.9));
    assert_eq!(e.crop_frame().unwrap(), frame);

    e.set_tool(Tool::Pen);
    assert!(e.crop_frame().is_none());
    e.turn(true);
    assert_eq!(e.result_size(), (200, 400));
    let picture = Picture::from_pixels(editor(800, 400).picture);
    let file = finish(e.document(), &[], picture).unwrap();
    assert_eq!((file.mime, file.extension), ("image/jpeg", "jpg"));
    let back = crate::open(&file.bytes, image::Limits::default()).unwrap();
    assert_eq!(back.pixels.dimensions(), (200, 400));
    // Both show the same thing.
    let preview = e.canvas();
    for (x, y) in [(10, 10), (150, 300)] {
        let (a, b) = (preview.get_pixel(x, y), back.pixels.get_pixel(x, y));
        assert!((0..3).all(|i| a[i].abs_diff(b[i]) < 12), "{a:?} {b:?}");
    }
}

#[test]
fn a_crop_cannot_vanish_and_undo_brings_it_back() {
    let mut e = editor(400, 400);
    e.set_tool(Tool::Crop);
    stroke(&mut e, p(1.0, 1.0), p(-3.0, -3.0));
    let small = e.crop_frame().unwrap();
    assert!(small.w >= MIN_CROP * 0.9 && small.h >= MIN_CROP * 0.9);
    e.undo();
    assert_eq!(e.crop_frame().unwrap().w, 1.0);
    assert!(!e.document().can_undo());
}

#[test]
fn drawing_shows_at_once_and_is_one_step() {
    let mut e = editor(400, 400);
    let before = e.canvas();
    e.press(p(0.2, 0.2), SLACK);
    for i in 2..10 {
        e.drag(p(i as f32 / 10.0, 0.2), false);
    }
    let during = e.canvas();
    assert_ne!(before.as_raw(), during.as_raw());
    e.release();
    assert_eq!(during.as_raw(), e.canvas().as_raw());
    e.undo();
    assert_eq!(before.as_raw(), e.canvas().as_raw());
    e.redo();
    assert_eq!(during.as_raw(), e.canvas().as_raw());

    // A tap with the arrow or a hiding tool leaves nothing behind.
    for tool in [Tool::Arrow, Tool::Blur, Tool::BlackOut] {
        e.set_tool(tool);
        stroke(&mut e, p(0.5, 0.5), p(0.5, 0.5));
        assert_eq!(e.document().mark_count(), 1);
        stroke(&mut e, p(0.5, 0.5), p(0.7, 0.8));
        assert_eq!(e.document().mark_count(), 2);
        e.undo();
    }
}

#[test]
fn text_is_typed_moved_and_removed() {
    let mut e = editor(400, 400);
    e.set_tool(Tool::Text);
    e.press(p(0.5, 0.5), SLACK);
    e.release();
    assert_eq!(e.selected_text(), Some(""));
    assert!(e.text_frame().is_some());
    e.set_text("H");
    e.set_text("Hi\n!");
    assert_eq!(e.selected_text(), Some("Hi!"));
    stroke(&mut e, p(0.5, 0.5), p(0.3, 0.6));
    let frame = e.text_frame().unwrap();
    assert!((frame.center().x - 0.3).abs() < 0.02 && (frame.center().y - 0.6).abs() < 0.02);
    e.undo(); // the move
    assert_eq!(e.selected_text(), None);
    e.undo(); // the typing
    assert_eq!(e.document().mark_count(), 0);

    // Clearing the field and going on removes it.
    e.press(p(0.5, 0.5), SLACK);
    e.set_text("x");
    e.set_text("");
    e.set_tool(Tool::Pen);
    assert_eq!(e.document().mark_count(), 0);
}

#[test]
fn large_pictures_are_previewed_from_a_smaller_copy() {
    let mut e = editor(5000, 100);
    assert_eq!(e.picture.width(), PROXY_SIDE);
    assert_eq!(e.canvas().dimensions(), (400, 8));
    assert_eq!(e.result_size(), (5000, 100));
    let wrong = Picture::from_pixels(RgbaImage::new(10, 10));
    assert!(finish(e.document(), &[], wrong).is_err());
}

#[test]
fn marks_are_selected_moved_resized_and_restyled() {
    let mut e = editor(400, 400);
    e.set_tool(Tool::Box);
    stroke(&mut e, p(0.2, 0.2), p(0.4, 0.5));
    e.set_tool(Tool::Arrow);
    stroke(&mut e, p(0.6, 0.8), p(0.9, 0.8));
    e.set_tool(Tool::Select);
    assert!(e.selection().is_none() && !e.options().color);

    // Anywhere inside a hollow box takes it, and its corners pull at it.
    stroke(&mut e, p(0.3, 0.35), p(0.4, 0.45));
    let (frame, handles) = e.selection().unwrap();
    assert!((frame.x - 0.3).abs() < 0.01 && (frame.y - 0.3).abs() < 0.01);
    assert_eq!(handles.len(), 4);
    assert!(e.options().fill);
    stroke(&mut e, handles[3], p(0.9, 0.7));
    let (frame, _) = e.selection().unwrap();
    assert!((frame.x - 0.3).abs() < 0.01 && (frame.w - 0.6).abs() < 0.01);

    // Sliding through colours and sizes is one step each time it is let go.
    for i in 0..20 {
        e.set_color([i, 200, 10]);
    }
    e.settle();
    for i in 0..10 {
        e.set_size(f32::from(i as u8) / 10.0);
    }
    e.settle();
    assert_eq!(e.color(), [19, 200, 10]);
    e.undo();
    e.undo();
    let Some(Mark::Shape { color, .. }) = e.document().mark(0) else {
        panic!()
    };
    assert_eq!(*color, [0xe8, 0x1c, 0x23]);

    // An arrow is pulled at its ends. Shift keeps it level.
    e.press(p(0.7, 0.8), SLACK);
    e.release();
    let (_, handles) = e.selection().unwrap();
    assert_eq!(handles.len(), 2);
    e.press(handles[1], SLACK);
    e.drag(p(0.95, 0.83), true);
    e.release();
    let Some(Mark::Arrow { from, to, .. }) = e.document().mark(1) else {
        panic!()
    };
    assert!((from.y - to.y).abs() < 0.01 && to.x > 375.0);

    e.duplicate();
    assert_eq!(e.document().mark_count(), 3);
    let before = e.selection().unwrap().0;
    e.nudge(-1.0, 0.0);
    e.nudge(-1.0, 0.0);
    assert!(e.selection().unwrap().0.x < before.x);
    e.undo();
    e.redo();
    e.undo();
    e.undo();
    assert_eq!(e.document().mark_count(), 2);
}

#[test]
fn the_eraser_takes_what_it_touches_in_one_step() {
    let mut e = editor(400, 400);
    for y in [0.2, 0.4, 0.8] {
        e.set_tool(Tool::Line);
        stroke(&mut e, p(0.2, y), p(0.8, y));
    }
    e.set_tool(Tool::Eraser);
    e.press(p(0.5, 0.1), SLACK);
    for y in 1..=6 {
        e.drag(p(0.5, y as f32 / 10.0), false);
    }
    e.release();
    assert_eq!(e.document().mark_count(), 1);
    e.undo();
    assert_eq!(e.document().mark_count(), 3);
}

#[test]
fn up_close_marks_land_where_the_pointer_is() {
    let mut e = editor(800, 400);
    let spot = p(0.75, 0.25);
    let still = e.at(spot);
    e.zoom_by(4.0, spot);
    assert_eq!(e.zoom(), 4.0);
    // On screen it is still where it was: the view is higher than the picture was.
    let there = e.at(p(0.75, (100.0 + 0.25 * 200.0) / 400.0));
    assert!(there.distance(still) < 1.0, "{there:?}");
    // The whole view is used now.
    assert_eq!(e.canvas().dimensions(), (400, 400));
    e.pan(0.1, 0.0);
    assert!(e.at(spot).x < still.x);
    e.pan(50.0, 50.0);
    assert!(e.at(p(0.0, 0.0)).distance(Point::default()) < 1.0);
    e.set_tool(Tool::Box);
    stroke(&mut e, p(0.5, 0.5), p(0.75, 0.75));
    let Some(Mark::Shape { from, to, .. }) = e.document().mark(0) else {
        panic!()
    };
    assert!(from.distance(p(100.0, 100.0)) < 2.0 && to.distance(p(150.0, 150.0)) < 2.0);
    // The crop frame needs all of it.
    e.set_tool(Tool::Crop);
    assert_eq!(e.zoom(), 1.0);
    assert_eq!(e.canvas().dimensions(), (400, 200));
    e.set_tool(Tool::Pen);
    e.zoom_by(0.01, p(0.5, 0.5));
    assert_eq!(e.zoom(), 1.0);
}

#[test]
fn a_crop_keeps_the_shape_it_is_locked_to() {
    let mut e = editor(800, 400);
    e.set_tool(Tool::Crop);
    e.set_ratio(Ratio::Of(1, 1));
    assert_eq!(e.result_size(), (400, 400));
    stroke(&mut e, p(0.25, 0.0), p(0.35, 0.05));
    let (w, h) = e.result_size();
    assert!(w.abs_diff(h) <= 1 && w < 400, "{w} x {h}");
    // A side pulls the others along, and nothing leaves the picture.
    let frame = e.crop_frame().unwrap();
    stroke(&mut e, p(frame.x + frame.w, frame.center().y), p(2.0, 0.5));
    let (w, h) = e.result_size();
    assert!(w.abs_diff(h) <= 1, "{w} x {h}");
    let frame = e.crop_frame().unwrap();
    assert!(frame.x >= 0.0 && frame.x + frame.w <= 1.001 && frame.y + frame.h <= 1.001);

    e.set_ratio(Ratio::Of(4, 1));
    assert_eq!(e.result_size(), (800, 200));
    e.turn(false);
    assert_eq!((e.ratio(), e.result_size()), (Ratio::Of(1, 4), (200, 800)));
    e.set_ratio(Ratio::Original);
    assert_eq!(e.result_size(), (400, 800));
    e.undo();
    assert_eq!(e.ratio(), Ratio::Free);
    e.reset_crop();
    assert_eq!(e.result_size(), (400, 800));
}

#[test]
fn light_and_mirror_reach_the_result() {
    let mut e = editor(200, 100);
    let look = Look {
        saturation: -100,
        ..Look::default()
    };
    e.set_look(Look {
        saturation: -40,
        ..look
    });
    e.set_look(look);
    e.mirror();
    let preview = e.canvas();
    let picture = Picture::from_pixels(editor(200, 100).picture);
    let file = finish(e.document(), &[], picture).unwrap();
    let back = crate::open(&file.bytes, image::Limits::default()).unwrap();
    for (x, y) in [(5, 50), (190, 20)] {
        let (a, b) = (preview.get_pixel(x, y), back.pixels.get_pixel(x, y));
        assert!((0..3).all(|i| a[i].abs_diff(b[i]) < 6), "{a:?} {b:?}");
        assert!(a[0].abs_diff(a[1]) < 2);
    }
    // Red grows to the right, so mirrored it is brighter on the left.
    assert!(preview.get_pixel(5, 50)[0] > preview.get_pixel(190, 50)[0]);
    assert_eq!(e.color_at(p(0.0, 0.5)), preview.get_pixel(0, 50).0[..3]);
    e.undo();
    e.undo();
    assert!(!e.document().can_undo(), "the slider was one step");
}

#[test]
fn two_fingers_leave_no_dot_behind() {
    let mut e = editor(400, 400);
    e.press(p(0.5, 0.5), SLACK);
    e.drag(p(0.6, 0.5), false);
    e.cancel_gesture();
    assert_eq!(e.document().mark_count(), 0);
}
