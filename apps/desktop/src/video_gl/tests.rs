//! Drawing with a real OpenGL ES context. Machines without EGL skip these.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

use glow::HasContext;

use super::offscreen::{Offscreen, load};
use super::*;

macro_rules! offscreen {
    () => {
        match Offscreen::new(64, 64) {
            Some(context) => context,
            None => {
                eprintln!("skipped: no EGL here");
                return;
            }
        }
    };
}

/// Colours and what a BT.709 limited-range encoder makes of them.
const COLOURS: [([u8; 3], [u8; 3]); 8] = [
    ([0, 0, 0], [16, 128, 128]),
    ([255, 255, 255], [235, 128, 128]),
    ([255, 0, 0], [63, 102, 240]),
    ([0, 255, 0], [173, 42, 26]),
    ([0, 0, 255], [32, 240, 118]),
    ([255, 255, 0], [219, 16, 138]),
    ([128, 128, 128], [126, 128, 128]),
    ([200, 100, 50], [117, 96, 174]),
];

/// Vertical bars of [`COLOURS`] as NV12.
fn bars(w: usize, h: usize) -> Vec<u8> {
    let bar = |x: usize| COLOURS[x * COLOURS.len() / w].1;
    let mut out: Vec<u8> = (0..h).flat_map(|_| (0..w).map(|x| bar(x)[0])).collect();
    out.extend((0..h / 2).flat_map(|_| (0..w / 2).flat_map(|x| [bar(2 * x)[1], bar(2 * x)[2]])));
    out
}

fn shown(counter: u64, (width, height): (u16, u16)) -> Shown {
    Shown {
        counter,
        width,
        height,
    }
}

fn video() -> VideoGl {
    let mut video = VideoGl::default();
    video.setup(&load);
    assert!(video.live.is_some());
    video
}

fn feed() -> Arc<Feed> {
    Arc::new(Feed::new(|| ()))
}

/// Put bytes from another thread while this one draws, like the real ones.
fn show_bytes(video: &mut VideoGl, feed: &Arc<Feed>, at: Shown, pixels: &[u8]) -> Vec<Drawn> {
    std::thread::scope(|s| {
        let writer = s.spawn(|| feed.put_bytes(at, pixels));
        loop {
            let done = writer.is_finished();
            let drawn = video.render();
            if !drawn.is_empty() {
                assert!(writer.join().unwrap());
                return drawn;
            }
            assert!(!done, "nothing was drawn");
        }
    })
}

/// RGBA rows, top first.
fn read(video: &VideoGl, id: u16) -> (u32, u32, Vec<u8>) {
    let output = video
        .texture(FeedKey::Share(id))
        .or_else(|| video.texture(FeedKey::Media(id.into())))
        .unwrap();
    let gl = &video.live.as_ref().unwrap().gl;
    let (w, h) = output.size();
    let mut out = vec![0; (w * h * 4) as usize];
    output.bind(gl);
    // SAFETY: `out` holds the whole target.
    unsafe {
        gl.read_pixels(
            0,
            0,
            w as i32,
            h as i32,
            glow::RGBA,
            glow::UNSIGNED_BYTE,
            glow::PixelPackData::Slice(Some(&mut out)),
        );
    }
    gl.check("reading").unwrap();
    (w, h, out)
}

fn assert_bars(video: &VideoGl, id: u16, size: (u32, u32), tolerance: u8) {
    let (w, h, pixels) = read(video, id);
    assert_eq!((w, h), size);
    for (i, (rgb, _)) in COLOURS.iter().enumerate() {
        for y in [0, h / 2, h - 1] {
            let x = (2 * i as u32 + 1) * w / (2 * COLOURS.len() as u32);
            let at = ((y * w + x) * 4) as usize;
            let got = &pixels[at..at + 4];
            assert_eq!(got[3], 255);
            for (got, want) in got.iter().zip(rgb) {
                assert!(
                    got.abs_diff(*want) <= tolerance,
                    "{rgb:?}: {got} for {want}"
                );
            }
        }
    }
}

#[test]
fn bytes_arrive_with_the_right_colours_at_the_size_of_the_tile() {
    let _context = offscreen!();
    let mut video = video();
    let feed = feed();
    video.add(FeedKey::Share(7), Arc::clone(&feed));
    let pixels = bars(640, 360);

    let drawn = show_bytes(&mut video, &feed, shown(1, (640, 360)), &pixels);
    assert_eq!(
        (drawn[0].id, drawn[0].shown.counter),
        (FeedKey::Share(7), 1)
    );
    assert_eq!(drawn[0].texture.unwrap().size(), (640, 360));
    assert_bars(&video, 7, (640, 360), 2);
    // Nothing new, nothing to do.
    assert!(video.render().is_empty());

    // The same size keeps its texture.
    let drawn = show_bytes(&mut video, &feed, shown(2, (640, 360)), &pixels);
    assert!(drawn[0].texture.is_none());

    feed.set_tile((200, 200));
    assert!(feed.take_repeat());
    let drawn = show_bytes(&mut video, &feed, shown(2, (640, 360)), &pixels);
    assert_eq!(drawn[0].texture.unwrap().size(), (200, 113));
    assert_bars(&video, 7, (200, 113), 2);

    // The stream changes its size.
    let drawn = show_bytes(&mut video, &feed, shown(3, (128, 128)), &bars(128, 128));
    assert_eq!(drawn[0].shown.width, 128);
    assert_bars(&video, 7, (128, 128), 2);
    let drawn = show_bytes(&mut video, &feed, shown(4, (1280, 720)), &bars(1280, 720));
    assert_eq!(drawn[0].shown.width, 1280);
    assert_bars(&video, 7, (200, 113), 2);
}

#[test]
fn rows_are_not_upside_down_and_small_tiles_average_all_pixels() {
    let _context = offscreen!();
    let mut video = video();
    let feed = feed();
    video.add(FeedKey::Share(1), Arc::clone(&feed));
    // White above, below one black and one white pixel in turn.
    let (w, h) = (512, 256);
    let mut pixels = vec![235; w * h / 2];
    pixels.extend(
        (0..h / 2).flat_map(|y| (0..w).map(move |x| if (x + y) % 2 == 0 { 16 } else { 235 })),
    );
    pixels.extend(std::iter::repeat_n(128, w * h / 2));
    feed.set_tile((64, 32));
    show_bytes(&mut video, &feed, shown(1, (512, 256)), &pixels);
    let (w, h, out) = read(&video, 1);
    assert_eq!((w, h), (64, 32));
    let row = |y: usize| out[y * 64 * 4..][..64 * 4].chunks(4).map(|p| p[0]);
    assert!(row(2).all(|v| v >= 254));
    assert!(
        row(29).all(|v| v.abs_diff(128) <= 2),
        "{:?}",
        row(29).collect::<Vec<_>>()
    );
}

#[test]
fn dma_bufs_look_like_bytes_and_are_given_back() {
    let context = offscreen!();
    let mut video = video();
    if video.support().best() != Route::Surface {
        eprintln!("skipped: this driver imports no DMA-BUF");
        return;
    }
    let feed = feed();
    video.add(FeedKey::Media(3), Arc::clone(&feed));
    let gl = &video.live.as_ref().unwrap().gl;
    let Some(surface) = context.dma_buf(gl, &bars(640, 360), (640, 360)) else {
        eprintln!("skipped: this driver exports no DMA-BUF");
        return;
    };
    let GpuSurface::DmaBuf(buffer) = &surface else {
        unreachable!();
    };
    let watched = Arc::downgrade(buffer);
    feed.set_tile((320, 320));
    feed.put_surface(shown(1, (640, 360)), surface);
    let drawn = video.render();
    assert_eq!(drawn[0].shown.counter, 1);
    assert_eq!(drawn[0].id, FeedKey::Media(3));
    assert_bars(&video, 3, (320, 180), 2);
    // Nobody touched the context since, and the buffer is still free again.
    let started = Instant::now();
    while watched.strong_count() > 0 {
        assert!(
            started.elapsed().as_secs() < 2,
            "the buffer is never given back"
        );
        std::thread::yield_now();
    }
    video.teardown();
}

#[test]
fn a_whole_nv12_import_converts_like_the_shader() {
    let context = offscreen!();
    let Ok(gl) = (unsafe { Gl::load(&load) }) else {
        panic!("no OpenGL ES 3");
    };
    let shaders = Draw::new(&gl).unwrap();
    let Ok(mut importer) = dmabuf::DmaBufImporter::new(&gl) else {
        eprintln!("skipped: this driver imports no DMA-BUF");
        return;
    };
    let Some(surface) = context.dma_buf(&gl, &bars(640, 360), (640, 360)) else {
        eprintln!("skipped: this driver exports no DMA-BUF");
        return;
    };
    importer.import_whole();
    let output = OutputTexture::new(&gl, (640, 360)).unwrap();
    importer.draw(&gl, &shaders, surface, &output).unwrap();
    importer.destroy(&gl);
    let mut video = VideoGl {
        live: Some(Live {
            gl,
            shaders,
            importer: None,
        }),
        ..VideoGl::default()
    };
    video.add(FeedKey::Share(1), feed());
    video.viewers.get_mut(&FeedKey::Share(1)).unwrap().output = Some(output);
    assert_bars(&video, 1, (640, 360), 3);
}

#[test]
fn unused_rows_and_columns_of_a_texture_are_not_drawn() {
    let _context = offscreen!();
    let mut video = video();
    video.add(FeedKey::Share(1), feed());
    let live = video.live.as_ref().unwrap();
    let gl = &live.gl;
    // The bars, with green padding to the right and below.
    let texels: Vec<u8> = (0..272 * 640)
        .flat_map(|i| match (i % 640, i / 640) {
            (x, y) if x < 480 && y < 270 => COLOURS[x * 8 / 480].0,
            _ => [0, 255, 0],
        })
        .collect();
    // SAFETY: valid calls, and `texels` holds the whole texture.
    let texture = unsafe {
        let texture = gl.create_texture().unwrap();
        gl.bind_texture(glow::TEXTURE_2D, Some(texture));
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 1);
        gl.tex_image_2d(
            glow::TEXTURE_2D,
            0,
            glow::RGB8 as i32,
            640,
            272,
            0,
            glow::RGB,
            glow::UNSIGNED_BYTE,
            glow::PixelUnpackData::Slice(Some(&texels)),
        );
        texture
    };
    output::smooth(gl, glow::TEXTURE_2D);
    let output = OutputTexture::new(gl, (160, 90)).unwrap();
    let sampled = Sampled::Rgb {
        texture,
        size: (480, 270),
        texture_size: (640, 272),
    };
    live.shaders.draw(gl, sampled, &output).unwrap();
    video.viewers.get_mut(&FeedKey::Share(1)).unwrap().output = Some(output);
    assert_bars(&video, 1, (160, 90), 1);
    let (w, _, pixels) = read(&video, 1);
    assert_eq!(pixels[(w as usize - 1) * 4..][..3], COLOURS[7].0);
}

#[test]
fn a_decoder_can_leave_rows_that_only_fill_up_blocks() {
    let context = offscreen!();
    let mut video = video();
    let feed = feed();
    video.add(FeedKey::Share(1), Arc::clone(&feed));
    // The bars, and 18 green rows below.
    let plain = bars(480, 270);
    let (luma, chroma) = plain.split_at(480 * 270);
    let green: Vec<u8> = [42, 26].repeat(240 * 9);
    let pixels = [luma, &[173; 480 * 18], chroma, &green].concat();
    let gl = &video.live.as_ref().unwrap().gl;
    let Some(GpuSurface::DmaBuf(whole)) = context.dma_buf(gl, &pixels, (480, 288)) else {
        eprintln!("skipped: the driver exports no DMA-BUF");
        return;
    };
    let mut cropped = Arc::try_unwrap(whole).unwrap();
    cropped.crop = Some((0, 0, 480, 270));
    let surface = GpuSurface::DmaBuf(Arc::new(cropped));
    feed.put_surface(shown(1, (480, 270)), surface);
    assert_eq!(video.render().len(), 1);
    assert_bars(&video, 1, (480, 270), 3);
    let (w, h, pixels) = read(&video, 1);
    let last_row = &pixels[(w * (h - 1) * 4) as usize..];
    assert!(last_row[..3].iter().all(|&v| v < 4), "{:?}", &last_row[..3]);
}

#[test]
fn a_wrong_picture_is_noticed() {
    let _context = offscreen!();
    let mut video = video();
    let feed = feed();
    video.add(FeedKey::Share(1), Arc::clone(&feed));
    feed.set_tile((200, 200));
    show_bytes(&mut video, &feed, shown(1, (640, 360)), &bars(640, 360));
    let output = video.viewers[&FeedKey::Share(1)].output.unwrap();
    let gl = &video.live.as_ref().unwrap().gl;
    let mut bgra: Vec<u8> = (0..640 * 360)
        .flat_map(|i| {
            let [r, g, b] = COLOURS[i % 640 * 8 / 640].0;
            [b, g, r, 0]
        })
        .collect();
    let same = |bgra: &[u8]| compare::same_picture(gl, &output, bgra, (640, 360));
    same(&bgra).unwrap();
    // Red and blue swapped, and black.
    bgra.as_chunks_mut::<4>()
        .0
        .iter_mut()
        .for_each(|p| p.swap(0, 2));
    assert!(same(&bgra).is_err());
    bgra.fill(0);
    assert!(same(&bgra).is_err());
}

#[test]
fn a_surface_that_cannot_be_drawn_switches_its_viewer_to_bytes() {
    let _context = offscreen!();
    let mut video = video();
    if video.support().best() != Route::Surface {
        return;
    }
    let (bad, good) = (feed(), feed());
    video.add(FeedKey::Share(1), Arc::clone(&bad));
    video.add(FeedKey::Share(2), Arc::clone(&good));
    let broken = GpuSurface::DmaBuf(Arc::new(mumina_video::gpu::DmaBuf {
        width: 64,
        height: 64,
        fourcc: u32::from_le_bytes(*b"P010"),
        modifier: 0,
        fds: Vec::new(),
        planes: Vec::new(),
        crop: None,
        pointer: None,
        release: None,
    }));
    bad.put_surface(shown(1, (64, 64)), broken);
    assert!(video.render().is_empty());
    assert_eq!(bad.route(&video.support()), Route::Bytes);
    assert!(bad.take_repeat());
    assert_eq!(good.route(&video.support()), Route::Surface);
    show_bytes(&mut video, &bad, shown(2, (64, 64)), &bars(64, 64));
    assert_bars(&video, 1, (64, 64), 2);
}

#[test]
fn slint_finds_its_state_as_it_left_it() {
    let context = offscreen!();
    let mut video = video();
    let feed = feed();
    video.add(FeedKey::Share(1), Arc::clone(&feed));
    let pixels = bars(64, 64);
    let surface = context.dma_buf(&video.live.as_ref().unwrap().gl, &pixels, (64, 64));
    // SAFETY: valid settings on the current context.
    let strange = unsafe {
        let gl = &video.live.as_ref().unwrap().gl;
        let texture = gl.create_texture().unwrap();
        for unit in 0..2 {
            gl.active_texture(glow::TEXTURE0 + unit);
            gl.bind_texture(glow::TEXTURE_2D, Some(texture));
            gl.bind_sampler(unit, Some(gl.create_sampler().unwrap()));
        }
        gl.active_texture(glow::TEXTURE0 + 5);
        for buffer in [glow::ARRAY_BUFFER, glow::PIXEL_UNPACK_BUFFER] {
            gl.bind_buffer(buffer, Some(gl.create_buffer().unwrap()));
        }
        gl.bind_vertex_array(Some(gl.create_vertex_array().unwrap()));
        gl.pixel_store_i32(glow::UNPACK_ROW_LENGTH, 99);
        gl.pixel_store_i32(glow::UNPACK_ALIGNMENT, 2);
        gl.viewport(1, 2, 30, 40);
        gl.enable(glow::BLEND);
        gl.enable(glow::SCISSOR_TEST);
        gl.enable(glow::STENCIL_TEST);
        gl.color_mask(true, false, true, false);
        look(gl)
    };
    show_bytes(&mut video, &feed, shown(1, (64, 64)), &pixels);
    assert_eq!(look(&video.live.as_ref().unwrap().gl), strange);
    if let Some(surface) = surface {
        feed.put_surface(shown(2, (64, 64)), surface);
        assert_eq!(video.render().len(), 1);
        assert_eq!(look(&video.live.as_ref().unwrap().gl), strange);
    }
    assert_bars(&video, 1, (64, 64), 2);
}

/// The state right now, without changing it.
fn look(gl: &Gl) -> context::SavedState {
    context::SavedState::take(gl).restored(gl)
}

#[test]
fn only_the_newest_picture_is_drawn() {
    let _context = offscreen!();
    let mut video = video();
    let feed = feed();
    video.add(FeedKey::Share(1), Arc::clone(&feed));
    let pixels = bars(64, 64);
    show_bytes(&mut video, &feed, shown(1, (64, 64)), &pixels);
    // No drawing in between, so the writer has to get by with its buffers.
    for counter in 2..50 {
        assert!(feed.put_bytes(shown(counter, (64, 64)), &pixels));
    }
    let drawn = video.render();
    assert_eq!(drawn.len(), 1);
    assert_eq!(drawn[0].shown.counter, 49);
}

#[test]
fn losing_the_context_while_pictures_arrive_starts_over() {
    let mut context = offscreen!();
    let mut video = video();
    let feed = feed();
    video.add(FeedKey::Media(1), Arc::clone(&feed));
    let pixels = bars(1920, 1080);
    let stop = AtomicBool::new(false);
    std::thread::scope(|s| {
        s.spawn(|| {
            let mut counter = 0;
            while !stop.load(Ordering::Relaxed) {
                counter += 1;
                feed.put_bytes(shown(counter, (1920, 1080)), &pixels);
            }
        });
        for _ in 0..10 {
            for _ in 0..200 {
                video.render();
            }
            video.teardown();
            assert_eq!(video.support().best(), Route::Rgba);
            assert!(video.render().is_empty());
            context.renew(64, 64);
            video.setup(&load);
            while video.render().is_empty() {
                std::thread::yield_now();
            }
            assert_bars(&video, 1, (1920, 1080), 2);
        }
        stop.store(true, Ordering::Relaxed);
        video.remove(FeedKey::Media(1));
    });
    video.render();
    assert!(video.viewers.is_empty() && video.removed.is_empty());
    // SAFETY: a query.
    let left = unsafe { video.live.as_ref().unwrap().gl.get_error() };
    assert_eq!(left, glow::NO_ERROR);
}

#[test]
fn a_hidden_window_does_not_hold_up_the_viewer_for_long() {
    let feed = feed();
    let started = Instant::now();
    assert!(!feed.put_bytes(shown(1, (64, 64)), &bars(64, 64)));
    assert!(started.elapsed().as_secs() < 5);
    feed.close();
    assert!(!feed.put_bytes(shown(2, (64, 64)), &bars(64, 64)));
    assert!(feed.take().is_none());
}

#[test]
fn pictures_shrink_to_their_tile_and_keep_their_shape() {
    use output::fit;
    assert_eq!(fit((3840, 2160), (1000, 1000)), (1000, 563));
    assert_eq!(fit((1080, 2400), (1000, 1000)), (450, 1000));
    assert_eq!(fit((640, 360), (1000, 1000)), (640, 360));
    assert_eq!(fit((640, 360), (0, 0)), (640, 360));
    assert_eq!(fit((3840, 2160), (3840, 2160)), (3840, 2160));
    assert_eq!(fit((4000, 2), (100, 100)), (100, 1));
    assert_eq!(draw::taps(3840, 3840), 1);
    assert_eq!(draw::taps(3840, 1920), 1);
    assert_eq!(draw::taps(3840, 480), 4);
}

/// `cargo test --release -- --ignored --nocapture video_gl::tests::cost`
#[test]
#[ignore = "measures"]
fn cost() {
    let context = offscreen!();
    let mut video = video();
    let name = |v: &VideoGl| unsafe {
        v.live
            .as_ref()
            .unwrap()
            .gl
            .get_parameter_string(glow::RENDERER)
    };
    println!("{}", name(&video));
    const FRAMES: u32 = 300;
    for (w, h, fps) in [(1920u16, 1080u16, 60), (2560, 1440, 120), (3840, 2160, 60)] {
        let pixels = bars(w.into(), h.into());
        for tile in [(u32::from(w), u32::from(h)), (640, 360)] {
            let feed = feed();
            video.add(FeedKey::Share(1), Arc::clone(&feed));
            feed.set_tile(tile);
            show_bytes(&mut video, &feed, shown(1, (w, h)), &pixels);
            let gl = |v: &VideoGl| unsafe { v.live.as_ref().unwrap().gl.finish() };
            let report = |kind: &str, video: &mut VideoGl, put: &mut dyn FnMut(&VideoGl, u64)| {
                gl(video);
                let (mut writer, mut ui, mut all) = (vec![], vec![], vec![]);
                for i in 0..FRAMES {
                    let t = Instant::now();
                    put(video, u64::from(i) + 2);
                    writer.push(t.elapsed());
                    let t = Instant::now();
                    assert_eq!(video.render().len(), 1);
                    ui.push(t.elapsed());
                    gl(video);
                    all.push(t.elapsed());
                }
                let ms = |mut v: Vec<std::time::Duration>| {
                    v.sort();
                    let at = |q: usize| v[v.len() * q / 100].as_secs_f64() * 1000.0;
                    format!("{:.2}/{:.2}", at(50), at(95))
                };
                println!(
                    "{w}x{h} ({:.2} ms) -> {tile:?} {kind}: p50/p95 ms: viewer thread {}, UI thread {}, until the GPU is done {}",
                    1000.0 / f64::from(fps),
                    ms(writer),
                    ms(ui),
                    ms(all),
                );
            };
            report("bytes", &mut video, &mut |_, i| {
                assert!(feed.put_bytes(shown(i, (w, h)), &pixels));
            });
            let live = &video.live.as_ref().unwrap().gl;
            let Some(surface) = context.dma_buf(live, &pixels, (w.into(), h.into())) else {
                continue;
            };
            if video.support().best() == Route::Surface {
                report("dma-buf", &mut video, &mut |_, i| {
                    feed.put_surface(shown(i, (w, h)), surface.clone());
                });
            }
        }
        // What the RGBA path costs the UI thread alone: one upload of a converted picture.
        let rgba = vec![200u8; usize::from(w) * usize::from(h) * 4];
        let gl = &video.live.as_ref().unwrap().gl;
        let t = Instant::now();
        for _ in 0..50 {
            // SAFETY: `rgba` holds the whole picture.
            unsafe {
                let texture = gl.create_texture().unwrap();
                gl.bind_texture(glow::TEXTURE_2D, Some(texture));
                gl.tex_image_2d(
                    glow::TEXTURE_2D,
                    0,
                    glow::RGBA8 as i32,
                    w.into(),
                    h.into(),
                    0,
                    glow::RGBA,
                    glow::UNSIGNED_BYTE,
                    glow::PixelUnpackData::Slice(Some(&rgba)),
                );
                gl.delete_texture(texture);
            }
        }
        println!(
            "{w}x{h} RGBA upload on the UI thread: {:.2} ms",
            t.elapsed().as_secs_f64() * 20.0
        );
    }
}
