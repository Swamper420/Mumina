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
    e.drag(to);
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
    e.turn();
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
        e.drag(p(i as f32 / 10.0, 0.2));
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
