//! The phone's real codecs, encoder to decoder. Runs on a device or emulator:
//! `cargo test -p mumina-video --test android_codecs --target aarch64-linux-android --no-run`,
//! then `adb push` the binary to `/data/local/tmp` and start it there.
//!
//! Without the Activity nobody lists the codecs, so the system picks them, unless
//! `MUMINA_ENCODERS` or `MUMINA_DECODERS` hold lines as described at `mediacodec::catalog::parse`.
#![cfg(target_os = "android")]
#![allow(unsafe_code)] // Starts the binder threads, see `start_binder`.

use std::time::{Duration, Instant};

use mumina_video::hw::encoder_candidates;
use mumina_video::hw::mediacodec::{self, CodecBridge};
use mumina_video::sps::SpsInfo;
use mumina_video::{
    CapturedFrame, DecodeTarget, DecodedPicture, DecodedPixelFormat, EncoderPreference, GpuSurface,
    H264Decoder, H264Encoder, H264EncoderConfig, PixelFormat,
};

struct Listed;

impl CodecBridge for Listed {
    fn codecs(&self, encoders: bool, _: u32, _: u32) -> Option<String> {
        std::env::var(if encoders {
            "MUMINA_ENCODERS"
        } else {
            "MUMINA_DECODERS"
        })
        .ok()
    }
}

const RED: [u8; 3] = [200, 40, 40];
const GREEN: [u8; 3] = [40, 180, 60];
const BLUE: [u8; 3] = [50, 60, 210];
const GREY: [u8; 3] = [128, 128, 128];

fn config(width: u16, height: u16, kbps: u32) -> H264EncoderConfig {
    H264EncoderConfig {
        width,
        height,
        fps: 30,
        bitrate_kbps: kbps,
        max_bitrate_kbps: kbps,
        keyframe_interval: 300,
        low_latency: true,
    }
}

/// Red, green, blue and grey quarters, so swapped planes, a wrong stride and a turned or mirrored
/// picture all show. A white bar moves along the middle row.
fn quarters(width: u16, height: u16, step: usize) -> CapturedFrame {
    let (w, h) = (usize::from(width), usize::from(height));
    let mut data = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let bar = y.abs_diff(h / 2) < 8 && x.abs_diff(step * 8 % w) < 16;
            data.extend(match (bar, x < w / 2, y < h / 2) {
                (true, ..) => [255; 3],
                (_, true, true) => RED,
                (_, false, true) => GREEN,
                (_, true, false) => BLUE,
                (_, false, false) => GREY,
            });
        }
    }
    CapturedFrame::cpu(w as u32, h as u32, w * 3, PixelFormat::Rgb24, data)
}

/// A new soft texture in every frame: enough detail to use up any rate, and smooth enough that
/// quantisation can shrink it. (Encoders can't get pure noise below several Mbit/s.)
fn texture(width: u16, height: u16, seed: u64) -> CapturedFrame {
    let (w, h) = (usize::from(width), usize::from(height));
    let value = |x: usize, y: usize| {
        let mut n = (x as u64) << 32 ^ (y as u64) << 16 ^ seed;
        n = (n ^ n >> 31).wrapping_mul(0x9E37_79B9_7F4A_7C15);
        ((n ^ n >> 29).wrapping_mul(0xBF58_476D_1CE4_E5B9) >> 56) as usize
    };
    const CELL: usize = 8;
    let mut data = Vec::with_capacity(w * h * 3);
    for y in 0..h {
        for x in 0..w {
            let (cx, cy, fx, fy) = (x / CELL, y / CELL, x % CELL, y % CELL);
            let row = |cy| value(cx, cy) * (CELL - fx) + value(cx + 1, cy) * fx;
            let mixed = (row(cy) * (CELL - fy) + row(cy + 1) * fy) / (CELL * CELL);
            data.extend([(64 + mixed / 2) as u8; 3]);
        }
    }
    CapturedFrame::cpu(w as u32, h as u32, w * 3, PixelFormat::Rgb24, data)
}

fn target(width: u16, height: u16, allow_gpu: bool) -> DecodeTarget {
    DecodeTarget {
        max_width: width,
        max_height: height,
        format: DecodedPixelFormat::Rgba,
        allow_gpu,
    }
}

fn check_quarters(picture: &DecodedPicture) {
    let (w, h) = (usize::from(picture.width), usize::from(picture.height));
    assert_eq!(picture.data.len(), w * h * 4);
    let at = |x: usize, y: usize| &picture.data[(y * w + x) * 4..][..3];
    // The middle of each quarter, and close to the corners where padding would show.
    for (x, y, want) in [
        (w / 4, h / 4, RED),
        (w * 3 / 4, h / 4, GREEN),
        (w / 4, h * 3 / 4, BLUE),
        (w * 3 / 4, h * 3 / 4, GREY),
        (3, 3, RED),
        (w - 4, 3, GREEN),
        (3, h - 4, BLUE),
        (w - 4, h - 4, GREY),
    ] {
        let got = at(x, y);
        assert!(
            got.iter().zip(want).all(|(a, b)| a.abs_diff(b) <= 12),
            "{got:?} instead of {want:?} at {x},{y} of {w} × {h}"
        );
    }
}

/// Codecs answer through binder threads. Every app has them, a plain executable doesn't.
fn start_binder() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // SAFETY: both functions are part of libbinder_ndk with these signatures.
        unsafe {
            let library = libc::dlopen(c"libbinder_ndk.so".as_ptr(), libc::RTLD_NOW);
            assert!(!library.is_null(), "no libbinder_ndk");
            let find = |name: &std::ffi::CStr| {
                let found = libc::dlsym(library, name.as_ptr());
                assert!(!found.is_null(), "no {name:?}");
                found
            };
            let limit: extern "C" fn(u32) -> bool =
                std::mem::transmute(find(c"ABinderProcess_setThreadPoolMaxThreadCount"));
            let start: extern "C" fn() =
                std::mem::transmute(find(c"ABinderProcess_startThreadPool"));
            limit(4);
            start();
        }
    });
}

fn encoders() -> Vec<String> {
    start_binder();
    mediacodec::install(&Listed);
    encoder_candidates(EncoderPreference::Auto, None)
}

/// Encode and decode `frames`, returning the pictures and how long each took to come out.
fn round_trip(
    encoder: &mut H264Encoder,
    decoder: &mut H264Decoder,
    want: &DecodeTarget,
    frames: usize,
) -> Vec<DecodedPicture> {
    let (w, h) = (encoder.config().width, encoder.config().height);
    let (mut pictures, mut encode_ms, mut decode_ms) = (Vec::new(), 0.0, 0.0);
    let mut sent = 0u64;
    for step in 0..frames {
        let frame = quarters(w, h, step);
        let started = Instant::now();
        let packets = encoder.encode(&frame, step == 0).unwrap();
        encode_ms += started.elapsed().as_secs_f64() * 1e3;
        for packet in packets {
            let started = Instant::now();
            pictures.extend(
                decoder
                    .decode_at(&packet.data, sent * 33_333, want)
                    .unwrap(),
            );
            decode_ms += started.elapsed().as_secs_f64() * 1e3;
            sent += 1;
        }
        std::thread::sleep(Duration::from_millis(5));
        pictures.extend(decoder.poll(want).unwrap());
    }
    let deadline = Instant::now() + Duration::from_secs(1);
    while decoder.has_pending() && Instant::now() < deadline {
        std::thread::sleep(Duration::from_millis(4));
        pictures.extend(decoder.poll(want).unwrap());
    }
    println!(
        "{w}x{h}: {} -> {:?}, {frames} in, {sent} encoded, {} shown, {:.1} ms encode, {:.1} ms decode",
        encoder.name(),
        decoder.hardware_name(),
        pictures.len(),
        encode_ms / frames as f64,
        decode_ms / frames as f64
    );
    pictures
}

/// Portrait and landscape cameras, and a size that needs cropping.
#[test]
fn colours_and_orientation_survive() {
    for name in encoders() {
        for (w, h) in [(480, 640), (640, 480), (1080, 720), (642, 362), (284, 638)] {
            let mut encoder =
                H264Encoder::open_verified(&name, &config(w, h, 2_000), None).unwrap();
            let mut decoder = H264Decoder::open(true).unwrap();
            let pictures = round_trip(&mut encoder, &mut decoder, &target(w, h, false), 30);
            assert!(pictures.len() >= 15, "only {} pictures", pictures.len());
            let last = pictures.last().unwrap();
            assert_eq!((last.width, last.height), (w, h));
            check_quarters(last);
            // In the order they went in.
            let times: Vec<_> = pictures.iter().map(|p| p.timestamp_us.unwrap()).collect();
            assert!(times.is_sorted_by(|a, b| a < b), "{times:?}");
        }
    }
}

/// A tile smaller than the stream gets a picture of its own size.
#[test]
fn pictures_are_scaled_to_the_viewport() {
    let mut encoder =
        H264Encoder::open_verified(&encoders()[0], &config(1280, 720, 3_000), None).unwrap();
    let mut decoder = H264Decoder::open(true).unwrap();
    let pictures = round_trip(&mut encoder, &mut decoder, &target(320, 320, false), 20);
    let last = pictures.last().unwrap();
    assert_eq!((last.width, last.height), (320, 180));
    check_quarters(last);
}

/// Switching between GPU buffers and CPU pictures needs no keyframe, and buffers that are still
/// held don't stop the decoder.
#[test]
fn gpu_buffers_and_back() {
    let mut encoder =
        H264Encoder::open_verified(&encoders()[0], &config(642, 362, 2_000), None).unwrap();
    let mut decoder = H264Decoder::open(true).unwrap();
    let mut held = round_trip(&mut encoder, &mut decoder, &target(642, 362, true), 40);
    assert!(!held.is_empty());
    for picture in &held {
        let Some(GpuSurface::HardwareBuffer(frame)) = &picture.surface else {
            panic!("no GPU buffer: {:?}", picture.surface);
        };
        assert!(frame.buffer().is_some());
        assert_eq!((frame.width, frame.height), (642, 362));
        assert!(frame.buffer_size.0 >= 642 && frame.buffer_size.1 >= 362);
    }
    println!("{:?}", held[0].surface);
    held.truncate(1);
    // Without a keyframe at the switch.
    let mut last = None;
    let mut packets = Vec::new();
    for step in 0..20 {
        packets.extend(encoder.encode(&quarters(642, 362, step), false).unwrap());
    }
    assert!(packets.iter().all(|p| !p.keyframe));
    for (i, packet) in packets.iter().enumerate() {
        let time = 2_000_000 + i as u64 * 33_333;
        let got = decoder.decode_at(&packet.data, time, &target(642, 362, false));
        last = got.unwrap().pop().or(last);
        std::thread::sleep(Duration::from_millis(10));
        last = decoder
            .poll(&target(642, 362, false))
            .unwrap()
            .pop()
            .or(last);
    }
    check_quarters(&last.expect("no picture after the switch"));
}

/// Keyframes on request with SPS and PPS in the same access unit, and a stream that tells
/// decoders its colours and that nothing is reordered.
#[test]
fn keyframes_are_complete() {
    for name in encoders() {
        let mut encoder = H264Encoder::open(&name, &config(480, 640, 1_500)).unwrap();
        let (mut keys, mut asked) = (Vec::new(), Vec::new());
        for step in 0..60 {
            let ask = step == 0 || step == 30;
            if ask {
                asked.push(step);
            }
            for packet in encoder.encode(&quarters(480, 640, step), ask).unwrap() {
                if packet.keyframe {
                    keys.push(step);
                    let units = mumina_video::h264::split_nal_units(&packet.data);
                    let sps = units.iter().find(|u| u[0] & 0x1F == 7).expect("no SPS");
                    assert!(units.iter().any(|u| u[0] & 0x1F == 8), "no PPS");
                    let info = SpsInfo::parse(sps).unwrap();
                    assert_eq!((info.width, info.height), (480, 640));
                    assert!(info.bt709_limited && info.no_reordering, "{info:?}");
                    println!("{name}: {info:?}, {} bytes", packet.data.len());
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        println!("{name}: asked at {asked:?}, keyframes at {keys:?}");
        assert_eq!(keys.len(), 2, "{keys:?}");
        assert!((30..36).contains(&keys[1]), "{keys:?}");
    }
}

/// The bitrate follows without a new encoder and without a keyframe.
#[test]
fn bitrate_changes_live() {
    for name in encoders() {
        let mut encoder = H264Encoder::open(&name, &config(640, 480, 4_000)).unwrap();
        let second = |encoder: &mut H264Encoder, from: u64| {
            let (mut bytes, mut keys) = (0, 0);
            for i in 0..30 {
                let started = Instant::now();
                let frame = texture(640, 480, from + i);
                for packet in encoder.encode(&frame, from + i == 0).unwrap() {
                    bytes += packet.data.len();
                    keys += u32::from(packet.keyframe);
                }
                std::thread::sleep(Duration::from_millis(33).saturating_sub(started.elapsed()));
            }
            (bytes * 8 / 1_000, keys)
        };
        second(&mut encoder, 0);
        let (before, _) = second(&mut encoder, 30);
        assert!(encoder.set_bitrate_kbps(600).unwrap());
        second(&mut encoder, 60);
        let (after, keys) = second(&mut encoder, 90);
        println!("{name}: {before} kbit in 30 frames, then {after}");
        assert_eq!(keys, 0);
        assert!(after * 2 < before, "{before} then {after}");
    }
}

/// In the background no decoder stays open. Afterwards it needs a keyframe to go on.
#[test]
fn suspension_releases_the_decoder() {
    // Runs in the same process as the others, so it works on its own copy of the state.
    if std::env::var_os("MUMINA_SUSPEND").is_none() {
        println!("skipped: set MUMINA_SUSPEND=1 and run only this test");
        return;
    }
    let mut encoder = H264Encoder::open(&encoders()[0], &config(480, 640, 1_500)).unwrap();
    let mut decoder = H264Decoder::open(true).unwrap();
    let want = target(480, 640, true);
    let held = round_trip(&mut encoder, &mut decoder, &want, 10);
    assert!(decoder.hardware_name().is_some());
    mediacodec::set_suspended(true);
    assert!(decoder.poll(&want).unwrap().is_empty());
    assert!(decoder.hardware_name().is_none(), "still open");
    // Shown pictures outlive the decoder.
    let Some(GpuSurface::HardwareBuffer(frame)) = &held.last().unwrap().surface else {
        panic!("no GPU buffer");
    };
    assert!(frame.buffer().is_some());
    mediacodec::set_suspended(false);
    let step = encoder.encode(&quarters(480, 640, 11), false).unwrap();
    for packet in &step {
        assert!(decoder.decode_at(&packet.data, 0, &want).is_err());
    }
    assert!(!round_trip(&mut encoder, &mut decoder, &want, 10).is_empty());
}
