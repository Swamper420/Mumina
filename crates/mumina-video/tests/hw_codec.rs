//! Real FFmpeg H.264 encode -> decode round trips (hardware when present, software otherwise).
//!
//! Skips (with a note) when FFmpeg is unavailable, unless `MUMINA_REQUIRE_FFMPEG=1` is set (CI).

use std::time::Instant;

use mumina_protocol::{VideoCodec, VideoFlags};
use mumina_video::h264::{avc_codec_string, split_nal_units};
use mumina_video::hw::{EncoderPreference, encoder_candidates, open_best_encoder};
use mumina_video::{
    CapturedFrame, DecodeTarget, DecodedPixelFormat, H264Decoder, H264EncoderConfig, PixelFormat,
    ScreenEncoder, ScreenEncoderConfig, codec_runtime_status,
};

fn ffmpeg_available() -> bool {
    let status = codec_runtime_status();
    if status.loaded {
        eprintln!("FFmpeg runtime: {:?}", status.ffmpeg_version);
        return true;
    }
    assert!(
        std::env::var("MUMINA_REQUIRE_FFMPEG").as_deref() != Ok("1"),
        "MUMINA_REQUIRE_FFMPEG=1 but FFmpeg failed to load: {:?}",
        status.error
    );
    eprintln!("skipping: FFmpeg unavailable ({:?})", status.error);
    false
}

/// Moving colour bars over a mid-grey background (BGRA), like fast-moving gameplay.
fn pattern(w: u32, h: u32, t: u32) -> CapturedFrame {
    let mut data = vec![0u8; (w * h * 4) as usize];
    for y in 0..h {
        for x in 0..w {
            let i = ((y * w + x) * 4) as usize;
            let band = ((x + t * 13) / 64) % 4;
            let (r, g, b) = match band {
                0 => (200, 40, 40),
                1 => (40, 200, 40),
                2 => (40, 40, 200),
                _ => (128, 128, 128),
            };
            data[i] = b;
            data[i + 1] = g;
            data[i + 2] = r;
            data[i + 3] = 255;
        }
    }
    CapturedFrame::cpu(w, h, (w * 4) as usize, PixelFormat::Bgra, data)
}

fn cfg(pref: EncoderPreference) -> ScreenEncoderConfig {
    ScreenEncoderConfig {
        encoder_preference: pref,
        forced_encoder: None,
        max_width: 1280,
        max_height: 720,
        fps: 60,
        bitrate_kbps: 6000,
        keyframe_interval_secs: 4,
        low_latency: true,
    }
}

fn target(format: DecodedPixelFormat, max_width: u16, max_height: u16) -> DecodeTarget {
    DecodeTarget {
        format,
        max_width,
        max_height,
        allow_gpu: false,
    }
}

fn round_trip(pref: EncoderPreference, prefer_hw_decode: bool) -> Option<String> {
    let mut enc = match ScreenEncoder::open(&cfg(pref), 1920, 1080) {
        Ok(enc) => enc,
        Err(err) => {
            eprintln!("no H.264 encoder for {pref:?}: {err}");
            return None;
        }
    };
    let info = enc.info();
    eprintln!(
        "encoder {} (hardware={}) for {pref:?}",
        info.encoder_name, info.hardware
    );

    let mut dec = H264Decoder::open(prefer_hw_decode).expect("open decoder");
    let mut frames_out = 0usize;
    let mut decoded = 0usize;
    let mut total_bytes = 0usize;
    let started = Instant::now();
    for t in 0..90u32 {
        let src = pattern(1920, 1080, t);
        let force = t == 45;
        for frame in enc
            .encode(&src, 1, u64::from(t) * 16_667, force)
            .expect("encode")
        {
            assert_eq!(frame.codec, VideoCodec::H264);
            assert_eq!((frame.width, frame.height), (1280, 720));
            if frames_out == 0 {
                assert!(
                    frame.flags.contains(VideoFlags::KEYFRAME),
                    "first frame must be a keyframe"
                );
                let units = split_nal_units(&frame.payload);
                let types: Vec<u8> = units.iter().map(|u| u[0] & 0x1F).collect();
                assert!(types.contains(&7) && types.contains(&8) && types.contains(&5));
                assert!(avc_codec_string(&frame.payload).is_some());
            }
            frames_out += 1;
            total_bytes += frame.payload.len();
            let pics = dec
                .decode(&frame.payload, &target(DecodedPixelFormat::I420, 1280, 720))
                .expect("decode");
            for pic in pics {
                assert_eq!((pic.width, pic.height), (1280, 720));
                assert_eq!(pic.data.len(), 1280 * 720 * 3 / 2);
                decoded += 1;
            }
        }
    }
    let elapsed = started.elapsed();
    eprintln!(
        "{frames_out} frames, {decoded} decoded, {:.1} KiB avg, {:.2} ms/frame (encode+decode), decoder hw={:?}",
        total_bytes as f64 / frames_out.max(1) as f64 / 1024.0,
        elapsed.as_secs_f64() * 1000.0 / 90.0,
        dec.hardware_name()
    );
    assert!(frames_out >= 85, "encoder dropped frames: {frames_out}");
    assert!(decoded >= 80, "decoder lost frames: {decoded}");

    // RGBA conversion path (2D canvas fallback): decode a fresh keyframe.
    let kf = enc
        .encode(&pattern(1920, 1080, 0), 1, 0, true)
        .expect("encode kf");
    let mut dec2 = H264Decoder::open(false).expect("sw decoder");
    let mut rgba = Vec::new();
    for f in &kf {
        rgba.extend(
            dec2.decode(&f.payload, &target(DecodedPixelFormat::Rgba, 640, 640))
                .expect("decode rgba"),
        );
    }
    // Some decoders hold one frame; that's fine for a single-shot check.
    if let Some(pic) = rgba.first() {
        assert_eq!((pic.width, pic.height), (640, 360));
        // Top-left pixel lies in the red band: R must dominate.
        let (r, g, b) = (pic.data[0], pic.data[1], pic.data[2]);
        assert!(
            r > 150 && g < 100 && b < 100,
            "unexpected colour {r},{g},{b}"
        );
    }
    Some(info.encoder_name)
}

#[test]
fn h264_auto_encoder_round_trip_with_hw_decode() {
    if !ffmpeg_available() {
        return;
    }
    round_trip(EncoderPreference::Auto, true);
}

#[test]
fn h264_software_encoder_round_trip() {
    if !ffmpeg_available() {
        return;
    }
    let encoder = round_trip(EncoderPreference::SoftwareOnly, false);
    // Release builds bundle an FFmpeg that must always have a CPU H.264 encoder
    // (OpenH264 in the LGPL build), so CI insists on a real software round trip.
    assert!(
        encoder.is_some() || std::env::var("MUMINA_REQUIRE_FFMPEG").as_deref() != Ok("1"),
        "MUMINA_REQUIRE_FFMPEG=1 but no software H.264 encoder is available"
    );
}

#[test]
fn every_available_encoder_honours_forced_idr() {
    if !ffmpeg_available() {
        return;
    }
    let base = H264EncoderConfig {
        width: 640,
        height: 360,
        fps: 30,
        bitrate_kbps: 2000,
        max_bitrate_kbps: 2000,
        keyframe_interval: 600,
        low_latency: true,
    };
    for name in encoder_candidates(EncoderPreference::Auto, None) {
        let Ok((mut enc, _)) = open_best_encoder(std::slice::from_ref(&name), &base) else {
            eprintln!("{name}: unavailable");
            continue;
        };
        let mut idr_at = Vec::new();
        for t in 0..24u32 {
            let force = t == 10;
            for p in enc.encode(&pattern(640, 360, t), force).expect("encode") {
                if mumina_video::h264::contains_idr(&p.data) {
                    idr_at.push(t);
                }
            }
        }
        // Some encoders (e.g. Media Foundation) emit with a fixed pipeline delay: the initial
        // IDR for input frame 0 shows up `delay` inputs later, and so does the forced one.
        let delay = idr_at.first().copied().filter(|&t| t < 10).unwrap_or(0);
        eprintln!(
            "{name}: IDR access units at input frames {idr_at:?} (forced at 10, output delay {delay})"
        );
        assert!(
            idr_at
                .iter()
                .any(|&t| (10 + delay..=11 + delay).contains(&t)),
            "{name} ignored the forced IDR request"
        );
    }
}
