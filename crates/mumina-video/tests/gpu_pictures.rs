//! Pictures that stay on the GPU: into the encoder, out of the decoder, and back to the CPU.
//!
//! Needs a GPU with a render node; skips without one.
#![cfg(target_os = "linux")]

use std::sync::Arc;

use mumina_video::capture::cursor::{self, CursorImage};
use mumina_video::gpu::{DmaBuf, PointerOverlay};
use mumina_video::hw::EncoderPreference;
use mumina_video::{
    CapturedFrame, DecodeTarget, DecodedPicture, DecodedPixelFormat, GpuSurface, H264Decoder,
    PixelFormat, ScreenEncoder, ScreenEncoderConfig,
};

const W: u32 = 1280;
const H: u32 = 720;

/// Coloured panels with a gradient, sharp edges between them.
fn panels(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let hue = [[220, 60, 40], [40, 200, 70], [60, 80, 230], [235, 235, 235]];
            let c: [u32; 3] = hue[((x / 160 + y / 90) % 4) as usize];
            let shade = 192 + x * 63 / w;
            out.extend(c.map(|v| (v * shade / 255) as u8));
            out.push(255);
        }
    }
    out
}

fn on_gpu(w: u32, h: u32, pixels: &[u8]) -> Option<DmaBuf> {
    match DmaBuf::from_bgra(w, h, pixels) {
        Ok(buffer) => Some(buffer),
        Err(err) => {
            eprintln!("skipping: {err}");
            None
        }
    }
}

fn arrow() -> CursorImage {
    let pixels = (0..24 * 24u32)
        .flat_map(|i| match (i % 24, i / 24) {
            (x, y) if x + y < 22 => [0, 0, 255, 255],
            (x, y) if x + y < 26 => [255, 255, 255, 128],
            _ => [0; 4],
        })
        .collect();
    CursorImage::from_straight(24, 24, (0, 0), pixels).expect("cursor")
}

/// Mean and largest difference of the colours of two pictures with four bytes per pixel.
fn difference(a: &[u8], b: &[u8]) -> (f64, u8) {
    assert_eq!(a.len(), b.len());
    let mut sum = 0u64;
    let mut worst = 0;
    for (a, b) in a.as_chunks::<4>().0.iter().zip(b.as_chunks::<4>().0) {
        for c in 0..3 {
            let d = a[c].abs_diff(b[c]);
            sum += u64::from(d);
            worst = worst.max(d);
        }
    }
    (sum as f64 / (a.len() / 4 * 3) as f64, worst)
}

#[test]
fn a_picture_survives_the_gpu_unchanged_with_the_pointer_on_top() {
    let pixels = panels(W, H);
    let Some(mut buffer) = on_gpu(W, H, &pixels) else {
        return;
    };
    eprintln!("{buffer:?}");
    let mut out = Vec::new();
    let arrow = arrow();
    // Inside, over two edges, and outside.
    for (x, y) in [
        (300, 200),
        (-9, -5),
        (W as i32 - 10, H as i32 - 10),
        (-100, 40),
    ] {
        buffer.pointer = Some(PointerOverlay {
            image: Arc::new(arrow.clone()),
            x,
            y,
        });
        let surface = GpuSurface::DmaBuf(Arc::new(buffer));
        surface.read_bgra(&mut out).expect("read back");
        let mut expected = pixels.clone();
        cursor::blend(&mut expected, W as usize * 4, W, H, x, y, &arrow);
        let (_, worst) = difference(&out, &expected);
        assert!(worst <= 1, "pointer at {x},{y}: off by {worst}");
        let GpuSurface::DmaBuf(shared) = surface else {
            unreachable!()
        };
        buffer = Arc::into_inner(shared).expect("only reference");
    }
}

#[test]
fn a_cropped_picture_shows_only_its_part() {
    let pixels = panels(W, H);
    let Some(mut buffer) = on_gpu(W, H, &pixels) else {
        return;
    };
    let (x, y, w, h) = (200, 130, 402, 250);
    buffer.crop = Some((x, y, w, h));
    let mut out = Vec::new();
    GpuSurface::DmaBuf(Arc::new(buffer))
        .read_bgra(&mut out)
        .expect("read back");
    let expected: Vec<u8> = (y..y + h)
        .flat_map(|row| {
            let start = ((row * W + x) * 4) as usize;
            pixels[start..start + w as usize * 4].iter().copied()
        })
        .collect();
    assert!(difference(&out, &expected).1 <= 1);
}

fn encoder(name: Option<&str>, w: u16, h: u16) -> Option<ScreenEncoder> {
    let cfg = ScreenEncoderConfig {
        encoder_preference: EncoderPreference::Auto,
        forced_encoder: name.map(str::to_string),
        max_width: w,
        max_height: h,
        fps: 60,
        bitrate_kbps: 20_000,
        keyframe_interval_secs: 2,
        low_latency: true,
    };
    ScreenEncoder::open(&cfg, W, H)
        .inspect_err(|err| eprintln!("skipping: {err}"))
        .ok()
}

fn decode_last(
    encoder: &mut ScreenEncoder,
    frame: &CapturedFrame,
    allow_gpu: bool,
) -> Option<DecodedPicture> {
    let mut decoder = H264Decoder::open(allow_gpu).ok()?;
    let target = DecodeTarget {
        format: DecodedPixelFormat::Rgba,
        max_width: 4096,
        max_height: 4096,
        allow_gpu,
    };
    let mut last = None;
    for t in 0..30 {
        for out in encoder.encode(frame, 1, t, false).expect("encode") {
            last = decoder.decode(&out.payload, &target).expect("decode").pop();
        }
    }
    last
}

#[test]
fn gpu_and_cpu_frames_encode_to_the_same_picture() {
    let pixels = panels(W, H);
    let Some(mut buffer) = on_gpu(W, H, &pixels) else {
        return;
    };
    let arrow = Arc::new(arrow());
    let (x, y) = (333, 222);
    buffer.pointer = Some(PointerOverlay {
        image: Arc::clone(&arrow),
        x,
        y,
    });
    let gpu = CapturedFrame::gpu(W, H, GpuSurface::DmaBuf(Arc::new(buffer)));
    let mut drawn = pixels;
    cursor::blend(&mut drawn, W as usize * 4, W, H, x, y, &arrow);
    let halved = halved(&drawn);
    let cpu = CapturedFrame::cpu(W, H, W as usize * 4, PixelFormat::Bgra, drawn);

    // The default encoder takes the picture where it is; software ones get a copy.
    for name in [None, Some("libx264"), Some("libopenh264")] {
        for (w, h) in [(1280, 720), (640, 360)] {
            let (Some(mut a), Some(mut b)) = (encoder(name, w, h), encoder(name, w, h)) else {
                continue;
            };
            let from_gpu = decode_last(&mut a, &gpu, false).expect("picture");
            assert!(a.gpu_frames_useful(), "fell back to CPU memory");
            let from_cpu = decode_last(&mut b, &cpu, false).expect("picture");
            let wanted = if w == 640 { &halved } else { &cpu.data };
            let (gpu_off, cpu_off) = (
                difference(&swapped(&from_gpu.data), wanted).0,
                difference(&swapped(&from_cpu.data), wanted).0,
            );
            // Brightness alone does not depend on where the coloured samples sit between the
            // pixels: to their left on the GPU, as H.264 has it, and in the middle in swscale.
            let gpu_luma = luma_difference(&swapped(&from_gpu.data), wanted);
            let cpu_luma = luma_difference(&swapped(&from_cpu.data), wanted);
            eprintln!(
                "{} {w}x{h}: off by {gpu_off:.2} (brightness {gpu_luma:.2}) from the GPU, \
                 {cpu_off:.2} ({cpu_luma:.2}) from the CPU",
                a.info().encoder_name
            );
            assert!(
                gpu_off < cpu_off + 0.5 && gpu_luma < cpu_luma + 0.1,
                "{name:?}"
            );
        }
    }
}

fn luma_difference(a: &[u8], b: &[u8]) -> f64 {
    let luma = |p: &[u8; 4]| {
        0.0722 * f64::from(p[0]) + 0.7152 * f64::from(p[1]) + 0.2126 * f64::from(p[2])
    };
    let (a, b) = (a.as_chunks::<4>().0, b.as_chunks::<4>().0);
    let sum: f64 = a
        .iter()
        .zip(b)
        .map(|(a, b)| (luma(a) - luma(b)).abs())
        .sum();
    sum / a.len() as f64
}

/// Half the size, every pixel the mean of four.
fn halved(pixels: &[u8]) -> Vec<u8> {
    let at = |x: u32, y: u32, c: u32| u32::from(pixels[((y * W + x) * 4 + c) as usize]);
    let mut out = Vec::new();
    for y in (0..H).step_by(2) {
        for x in (0..W).step_by(2) {
            out.extend((0..4).map(|c| {
                ((at(x, y, c) + at(x + 1, y, c) + at(x, y + 1, c) + at(x + 1, y + 1, c) + 2) / 4)
                    as u8
            }));
        }
    }
    out
}

/// RGBA to BGRA.
fn swapped(pixels: &[u8]) -> Vec<u8> {
    let (pixels, _) = pixels.as_chunks::<4>();
    pixels
        .iter()
        .flat_map(|&[r, g, b, a]| [b, g, r, a])
        .collect()
}

#[test]
fn a_decoded_picture_can_stay_on_the_gpu() {
    let pixels = panels(W, H);
    let Some(mut encoder) = encoder(None, 1280, 720) else {
        return;
    };
    let frame = CapturedFrame::cpu(W, H, W as usize * 4, PixelFormat::Bgra, pixels.clone());
    let picture = decode_last(&mut encoder, &frame, true).expect("picture");
    let Some(surface) = picture.surface else {
        eprintln!("skipping: decoder pictures can't be shared here");
        return;
    };
    eprintln!("{surface:?}");
    assert!(picture.data.is_empty());
    let mut out = Vec::new();
    // The decoder is gone by now; the picture must have kept everything it needs.
    surface.read_bgra(&mut out).expect("read back");
    let (mean, _) = difference(&out, &pixels);
    eprintln!("mean difference to the source {mean:.2}");
    assert!(mean < 3.0, "{mean}");
}
