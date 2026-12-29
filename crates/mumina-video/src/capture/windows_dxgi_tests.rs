//! The capturer against the display from `windows_dxgi_fake.rs`.

use std::sync::Arc;

use super::fake::*;
use super::*;
use crate::GpuSurface;
use crate::capture::cursor::CursorImage;

/// Colour of a frame, wherever it lies. Alpha has no meaning.
fn pixels(frame: &CapturedFrame) -> Vec<u8> {
    let mut data = frame.data.clone();
    if let Some(GpuSurface::D3d11(texture)) = &frame.surface {
        assert_eq!((texture.width, texture.height), (frame.width, frame.height));
        texture.read_bgra(&mut data).expect("readback");
    }
    assert_eq!(data.len(), (frame.width * frame.height * 4) as usize);
    opaque(data)
}

fn opaque(mut data: Vec<u8>) -> Vec<u8> {
    for px in data.chunks_mut(4) {
        px[3] = 255;
    }
    data
}

/// A picture in which no two neighbours are alike.
fn pattern(width: u32, height: u32, seed: u32) -> Vec<u8> {
    (0..width * height)
        .flat_map(|i| {
            let v = i.wrapping_mul(2_654_435_761).wrapping_add(seed * 977);
            [(v >> 8) as u8, (v >> 16) as u8, (v >> 24) as u8, 255]
        })
        .collect()
}

fn with_pointer(mut picture: Vec<u8>, image: &CursorImage, x: i32, y: i32) -> Vec<u8> {
    cursor::blend(&mut picture, W as usize * 4, W, H, x, y, image);
    opaque(picture)
}

/// 8 x 8 pixels of every kind: opaque, half clear, clear.
fn colour_shape() -> (ShapeInfo, Vec<u8>) {
    let data = (0..64u32)
        .flat_map(|i| [(i * 3) as u8, (i * 5) as u8, 200, (i * 4) as u8])
        .collect();
    let info = ShapeInfo {
        kind: 2,
        width: 8,
        height: 8,
        pitch: 32,
    };
    (info, data)
}

fn masked_shape() -> (ShapeInfo, Vec<u8>) {
    let (info, mut data) = colour_shape();
    for (i, px) in data.chunks_mut(4).enumerate() {
        px[3] = if i % 3 == 0 { 0 } else { 255 };
    }
    (ShapeInfo { kind: 4, ..info }, data)
}

fn text_beam() -> (ShapeInfo, Vec<u8>) {
    let info = ShapeInfo {
        kind: 1,
        width: 8,
        height: 16,
        pitch: 1,
    };
    let mut data = vec![0b1010_1010; 8];
    data.extend([0b1100_1100; 8]);
    (info, data)
}

#[test]
fn every_pointer_kind_looks_the_same_on_the_gpu_and_the_cpu() {
    let picture = pattern(W, H, 1);
    for (gpu, shape) in [colour_shape(), masked_shape(), text_beam()]
        .into_iter()
        .flat_map(|shape| [(true, shape.clone()), (false, shape)])
    {
        let image = decode_shape(shape.0, &shape.1).expect("shape");
        // Inside, and cut off at each corner.
        for (x, y) in [(10, 9), (-3, -5), (W as i32 - 2, H as i32 - 6), (-7, 28)] {
            let mut fixture = Fixture::new(gpu);
            fixture.push(Change {
                image: fixture.image(W, H, &picture),
                pointer: Some((true, x, y)),
                shape: Some(shape.clone()),
            });
            let frame = fixture.next(SOON).expect("frame");
            assert_eq!(frame.surface.is_some(), gpu);
            assert!(
                pixels(&frame) == with_pointer(picture.clone(), &image, x, y),
                "gpu {gpu}, kind {}, at {x},{y}",
                shape.0.kind
            );
        }
    }
}

#[test]
fn moving_the_pointer_over_a_still_desktop_leaves_no_trail() {
    for gpu in [true, false] {
        let mut fixture = Fixture::new(gpu);
        let picture = pattern(W, H, 2);
        let shape = colour_shape();
        let image = decode_shape(shape.0, &shape.1).expect("shape");
        fixture.push(Change {
            image: fixture.image(W, H, &picture),
            pointer: Some((true, 5, 5)),
            shape: Some(shape),
        });
        let mut last = fixture.next(SOON).expect("first frame").captured_at;
        for (x, y) in [(6, 5), (20, 11), (-2, 3)] {
            fixture.push(Change {
                pointer: Some((true, x, y)),
                ..Change::default()
            });
            let frame = fixture.next(SOON).expect("frame for a moved pointer");
            assert!(pixels(&frame) == with_pointer(picture.clone(), &image, x, y));
            assert!(frame.captured_at > last);
            last = frame.captured_at;
        }
        // Hidden, or drawn into the desktop by Windows: either way not by us.
        fixture.push(Change {
            pointer: Some((false, 20, 11)),
            ..Change::default()
        });
        let frame = fixture.next(SOON).expect("frame without pointer");
        assert!(pixels(&frame) == picture);
    }
}

#[test]
fn nothing_visible_changed_means_no_frame() {
    let mut fixture = Fixture::new(true);
    assert!(fixture.next(QUIET).is_none(), "no image yet");
    fixture.push(Change {
        image: fixture.image(W, H, &pattern(W, H, 3)),
        pointer: Some((true, 4, 4)),
        shape: Some(colour_shape()),
    });
    assert!(fixture.next(SOON).is_some());
    assert!(fixture.next(QUIET).is_none(), "still");
    fixture.push(Change {
        pointer: Some((true, 4, 4)),
        ..Change::default()
    });
    assert!(fixture.next(QUIET).is_none(), "reported, but did not move");
    fixture.push(Change {
        pointer: Some((false, 0, 0)),
        ..Change::default()
    });
    assert!(fixture.next(SOON).is_some(), "went to another monitor");
    for x in 0..5 {
        fixture.push(Change {
            pointer: Some((false, x, x)),
            ..Change::default()
        });
    }
    assert!(fixture.next(QUIET).is_none(), "moves on another monitor");
}

#[test]
fn rotated_displays_come_out_upright_with_the_pointer_in_place() {
    let shape = text_beam();
    let image = decode_shape(shape.0, &shape.1).expect("shape");
    for (code, rotation) in [
        (2, Rotation::Quarter),
        (3, Rotation::Half),
        (4, Rotation::ThreeQuarters),
    ] {
        for gpu in [true, false] {
            let mut fixture = Fixture::rotated(gpu, code);
            let (raw_w, raw_h) = if rotation == Rotation::Half {
                (W, H)
            } else {
                (H, W)
            };
            let raw = pattern(raw_w, raw_h, 4);
            fixture.push(Change {
                image: fixture.image(raw_w, raw_h, &raw),
                pointer: Some((true, 30, 2)),
                shape: Some(shape.clone()),
            });
            let frame = fixture.next(SOON).expect("frame");
            assert_eq!((frame.width, frame.height), (W, H));
            let mut expected = vec![0; raw.len()];
            upright(&raw, &mut expected, W, H, rotation);
            assert!(
                pixels(&frame) == with_pointer(expected, &image, 30, 2),
                "{rotation:?}, gpu {gpu}"
            );
        }
    }
}

#[test]
fn a_consumer_that_keeps_all_frames_does_not_block_capture() {
    let mut fixture = Fixture::new(true);
    let mut held = Vec::new();
    for seed in 0..POOL_SIZE as u32 {
        fixture.push(Change {
            image: fixture.image(W, H, &pattern(W, H, seed)),
            ..Change::default()
        });
        held.push(fixture.next(SOON).expect("frame"));
    }
    let newest = pattern(W, H, 99);
    fixture.push(Change {
        image: fixture.image(W, H, &newest),
        ..Change::default()
    });
    let start = Instant::now();
    assert!(fixture.next(QUIET).is_none());
    assert!(
        start.elapsed() < Duration::from_secs(1),
        "waited for a texture"
    );
    // What they hold has not been drawn over.
    for (seed, frame) in held.iter().enumerate() {
        assert!(pixels(frame) == pattern(W, H, seed as u32), "frame {seed}");
    }
    // The newest picture is not lost, although nothing changes any more.
    held.remove(2);
    let frame = fixture.next(SOON).expect("the frame that had to wait");
    assert!(pixels(&frame) == newest);
}

#[test]
fn comes_back_after_a_mode_change_in_the_new_size() {
    for gpu in [true, false] {
        let mut fixture = Fixture::new(gpu);
        fixture.push(Change {
            image: fixture.image(W, H, &pattern(W, H, 5)),
            pointer: Some((true, 4, 4)),
            shape: Some(colour_shape()),
        });
        let old = fixture.next(SOON).expect("frame");
        fixture.fail(ACCESS_LOST);
        let picture = pattern(64, 20, 6);
        fixture.push(Change {
            image: fixture.image(64, 20, &picture),
            ..Change::default()
        });
        let new = fixture.next(SOON).expect("frame after the change");
        assert_eq!((new.width, new.height), (64, 20));
        // Where the pointer is now has not been reported yet.
        assert!(pixels(&new) == picture);
        assert_eq!(fixture.capturer.source_info().width, 64);
        assert_eq!(fixture.desktop.state().started, 2);
        assert_eq!((old.width, old.height), (W, H));
        assert_eq!(pixels(&old).len(), (W * H * 4) as usize);
    }
}

#[test]
fn waits_quietly_while_the_desktop_is_locked() {
    let mut fixture = Fixture::new(true);
    fixture.push(Change {
        image: fixture.image(W, H, &pattern(W, H, 7)),
        ..Change::default()
    });
    assert!(fixture.next(SOON).is_some());
    fixture.fail(ACCESS_LOST);
    fixture
        .desktop
        .state()
        .duplicate
        .extend([ACCESS_DENIED, ACCESS_DENIED]);
    assert!(fixture.next(QUIET).is_none());
    assert_eq!(fixture.desktop.state().started, 1);
    let picture = pattern(W, H, 8);
    fixture.push(Change {
        image: fixture.image(W, H, &picture),
        ..Change::default()
    });
    let frame = fixture.next(SOON).expect("frame after unlocking");
    assert!(pixels(&frame) == picture);
}

#[test]
fn switches_to_cpu_frames_without_starting_over() {
    let mut fixture = Fixture::new(true);
    assert_eq!(fixture.capturer.max_fps(), Some(120));
    let picture = pattern(W, H, 9);
    fixture.push(Change {
        image: fixture.image(W, H, &picture),
        ..Change::default()
    });
    assert!(fixture.next(SOON).expect("frame").surface.is_some());
    fixture.capturer.set_gpu_frames(false);
    let shape = masked_shape();
    let image = decode_shape(shape.0, &shape.1).expect("shape");
    fixture.push(Change {
        pointer: Some((true, 1, 2)),
        shape: Some(shape),
        ..Change::default()
    });
    let frame = fixture.next(SOON).expect("frame");
    assert!(frame.surface.is_none());
    assert!(pixels(&frame) == with_pointer(picture, &image, 1, 2));
    assert_eq!(fixture.desktop.state().started, 1);
}

#[test]
fn closing_gives_everything_back() {
    let fixture = Fixture::new(true);
    let desktop = fixture.desktop.clone();
    drop(fixture);
    // The output and the duplication each hold a clone, so both are gone.
    assert_eq!(Arc::strong_count(&desktop.0), 1);
    assert_eq!(desktop.state().alive, 0);
}
