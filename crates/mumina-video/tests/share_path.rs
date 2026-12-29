//! The whole way of a share on this computer: capture, encode, decode. For a person at the machine,
//! because it records the main display for a few seconds (Windows) and needs a graphics card:
//!
//! ```text
//! cargo test -p mumina-video --test share_path -- --ignored --nocapture
//! ```
//!
//! Move the mouse and a window meanwhile. `MUMINA_TEST_ENCODER` picks an encoder (`h264_nvenc`,
//! `h264_amf`, `h264_qsv`, `h264_mf:hw`). On other systems the source is a moving test picture.

use std::time::{Duration, Instant};

use mumina_video::hw::EncoderPreference;
use mumina_video::{
    CaptureConfig, CapturedFrame, DecodeTarget, DecodedPicture, DecodedPixelFormat, H264Decoder,
    ScreenEncoder, ScreenEncoderConfig, list_screen_sources, open_screen_capturer,
};

const FPS: u8 = 60;
const TIME: Duration = Duration::from_secs(5);

fn source() -> Option<String> {
    if cfg!(target_os = "windows") {
        for source in list_screen_sources() {
            println!("source: {source:?}");
        }
        None // the main display
    } else {
        Some("synthetic:test".into())
    }
}

fn captured_bgr(frame: &CapturedFrame) -> Vec<u8> {
    let mut pixels = Vec::new();
    if let Some(surface) = &frame.surface {
        surface.read_bgra(&mut pixels).expect("readback");
    } else {
        let bpp = frame.format.bytes_per_pixel();
        let rgb = frame.format != mumina_video::PixelFormat::Bgra;
        let row_bytes = frame.width as usize * bpp;
        for row in frame
            .data
            .chunks_exact(frame.stride)
            .take(frame.height as usize)
        {
            for px in row[..row_bytes].chunks_exact(bpp) {
                pixels.extend(if rgb {
                    [px[2], px[1], px[0], 255]
                } else {
                    [px[0], px[1], px[2], 255]
                });
            }
        }
    }
    pixels
}

fn decoded_bgr(picture: &DecodedPicture) -> Vec<u8> {
    let mut pixels = Vec::new();
    if let Some(surface) = &picture.surface {
        surface.read_bgra(&mut pixels).expect("readback");
    } else {
        for px in picture.data.chunks(4) {
            pixels.extend([px[2], px[1], px[0], 255]);
        }
    }
    pixels
}

/// Largest difference between the average colours of the same 16 x 16 block of two pictures.
/// Compression hardly changes those, but anything in the wrong place or colour does.
fn difference(a: &[u8], b: &[u8], width: usize) -> f64 {
    const BLOCK: usize = 16;
    assert_eq!(a.len(), b.len());
    let height = a.len() / 4 / width;
    let mut worst = 0;
    for top in (0..=height - BLOCK).step_by(BLOCK) {
        for left in (0..=width - BLOCK).step_by(BLOCK) {
            let mut sum = [0i32; 3];
            for at in (top..top + BLOCK).flat_map(|y| (left..left + BLOCK).map(move |x| (y, x))) {
                let at = (at.0 * width + at.1) * 4;
                for (i, sum) in sum.iter_mut().enumerate() {
                    *sum += i32::from(a[at + i]) - i32::from(b[at + i]);
                }
            }
            worst = sum.iter().fold(worst, |worst, s| worst.max(s.abs()));
        }
    }
    f64::from(worst) / (BLOCK * BLOCK) as f64
}

fn middle(times: &mut [f32]) -> f32 {
    times.sort_by(f32::total_cmp);
    times.get(times.len() / 2).copied().unwrap_or_default()
}

#[test]
#[ignore = "records the main display and needs a graphics card"]
fn screen_to_picture() {
    let config = CaptureConfig {
        fps: FPS,
        allow_gpu: true,
        ..CaptureConfig::default()
    };
    let mut capturer = open_screen_capturer(source().as_deref(), &config).expect("capturer");
    println!(
        "capturing {:?}, at most {:?} fps",
        capturer.source_info(),
        capturer.max_fps()
    );
    let info = capturer.source_info();
    let config = ScreenEncoderConfig {
        forced_encoder: std::env::var("MUMINA_TEST_ENCODER").ok(),
        // Its own size, so that pictures can be compared.
        max_width: u16::try_from(info.width).unwrap_or(u16::MAX),
        max_height: u16::try_from(info.height).unwrap_or(u16::MAX),
        fps: FPS,
        bitrate_kbps: 30_000,
        encoder_preference: EncoderPreference::Auto,
        keyframe_interval_secs: 10,
        low_latency: true,
    };
    let mut encoder = ScreenEncoder::open(&config, info.width, info.height).expect("encoder");
    let mut decoder = H264Decoder::open(true).expect("decoder");
    let target = DecodeTarget {
        format: DecodedPixelFormat::Rgba,
        max_width: u16::MAX,
        max_height: u16::MAX,
        allow_gpu: true,
    };

    let (mut captured, mut captured_on_gpu) = (0, 0);
    let (mut decoded, mut decoded_on_gpu) = (0, 0);
    let (mut ages, mut encode, mut decode) = (Vec::new(), Vec::new(), Vec::new());
    let (mut worst, mut compared) = (0.0f64, 0);
    let mut storage = Vec::new();
    let mut on_gpu = true;
    let start = Instant::now();
    while start.elapsed() < TIME {
        if on_gpu && !encoder.gpu_frames_useful() {
            println!("the encoder wants frames in CPU memory");
            capturer.set_gpu_frames(false);
            on_gpu = false;
        }
        let Some(frame) = capturer
            .next_frame_reusing(Duration::from_millis(250), &mut storage)
            .expect("capture")
        else {
            continue;
        };
        ages.push(frame.captured_at.elapsed().as_secs_f32() * 1000.0);
        captured += 1;
        captured_on_gpu += u32::from(frame.surface.is_some());
        let units = encoder.encode(&frame, 1, 0, false).expect("encode");
        encode.push(encoder.last_encode_ms());
        for unit in units {
            let begin = Instant::now();
            let pictures = decoder.decode(&unit.payload, &target).expect("decode");
            decode.push(begin.elapsed().as_secs_f32() * 1000.0);
            for picture in pictures {
                decoded += 1;
                decoded_on_gpu += u32::from(picture.surface.is_some());
                let same_size = (u32::from(picture.width), u32::from(picture.height))
                    == (frame.width, frame.height);
                // Reading back is slow, so only now and then.
                if decoded % 20 == 1 && same_size {
                    let off = difference(
                        &captured_bgr(&frame),
                        &decoded_bgr(&picture),
                        frame.width as usize,
                    );
                    worst = worst.max(off);
                    compared += 1;
                }
            }
        }
    }
    let secs = start.elapsed().as_secs_f32();
    println!(
        "encoder {:?}, decoder {:?}",
        encoder.info(),
        decoder.hardware_name()
    );
    println!(
        "{captured} frames ({:.1} fps), {captured_on_gpu} on the GPU, {:.1} ms old",
        captured as f32 / secs,
        middle(&mut ages)
    );
    println!(
        "{decoded} decoded, {decoded_on_gpu} on the GPU; encode {:.1} ms, decode {:.1} ms (median)",
        middle(&mut encode),
        middle(&mut decode)
    );
    println!("worst block is {worst:.1} of 255 off");
    assert!(
        compared > 0,
        "no picture came through in the size of the screen"
    );
    assert!(worst < 12.0, "the picture does not look like the screen");
}
