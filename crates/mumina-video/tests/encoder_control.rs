//! What a share asks of every encoder that opens here: the right level and colours in the stream,
//! live bitrate changes, and a still picture that costs next to nothing.
//!
//! Skips when FFmpeg is unavailable, unless `MUMINA_REQUIRE_FFMPEG=1` is set (CI).

use std::time::Duration;

use mumina_protocol::{MAX_VIDEO_FRAME_BYTES, VideoFrame};
use mumina_video::hw::{EncoderPreference, encoder_candidates};
use mumina_video::sps::required_level;
use mumina_video::{
    CapturedFrame, LiveBitrate, PixelFormat, ScreenEncoder, ScreenEncoderConfig,
    codec_runtime_status, encode_trial,
};

fn ffmpeg_available() -> bool {
    let status = codec_runtime_status();
    assert!(
        status.loaded || std::env::var("MUMINA_REQUIRE_FFMPEG").as_deref() != Ok("1"),
        "MUMINA_REQUIRE_FFMPEG=1 but FFmpeg failed to load: {:?}",
        status.error
    );
    status.loaded
}

/// Every encoder that opens on this machine.
fn each_encoder(cfg: &ScreenEncoderConfig, mut run: impl FnMut(&str, ScreenEncoder)) {
    if !ffmpeg_available() {
        return;
    }
    for name in encoder_candidates(EncoderPreference::Auto, None) {
        let cfg = ScreenEncoderConfig {
            forced_encoder: Some(name.clone()),
            ..cfg.clone()
        };
        eprintln!(
            "probing {name} at {}x{}@{} ({} kbit/s)",
            cfg.max_width, cfg.max_height, cfg.fps, cfg.bitrate_kbps
        );
        match ScreenEncoder::open(&cfg, cfg.max_width.into(), cfg.max_height.into()) {
            Ok(enc) if enc.info().encoder_name == name => {
                eprintln!("testing {name}");
                run(&name, enc);
            }
            Ok(enc) => eprintln!(
                "{name}: unavailable, fell back to {}",
                enc.info().encoder_name
            ),
            Err(err) => eprintln!("{name}: unavailable ({err})"),
        }
    }
}

fn cfg(width: u16, height: u16, fps: u8, bitrate_kbps: u32) -> ScreenEncoderConfig {
    ScreenEncoderConfig {
        encoder_preference: EncoderPreference::Auto,
        forced_encoder: None,
        max_width: width,
        max_height: height,
        fps,
        bitrate_kbps,
        keyframe_interval_secs: 10,
        low_latency: true,
    }
}

/// Fine blocks that all change in every picture, so that the target rate decides the size.
fn noise(w: u32, h: u32, t: u32) -> CapturedFrame {
    blocks(w, h, t, 4)
}

fn blocks(w: u32, h: u32, t: u32, size: u32) -> CapturedFrame {
    let mut data = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        for x in 0..w {
            let v = (x / size + (y / size) * w + t * w * h).wrapping_mul(2_654_435_761);
            let v = (v ^ v >> 15).wrapping_mul(2_246_822_519);
            let c = 100 + (v >> 26) as u8;
            data.extend_from_slice(&[c, 200 - c, c, 255]);
        }
    }
    CapturedFrame::cpu(w, h, w as usize * 4, PixelFormat::Bgra, data)
}

fn run(enc: &mut ScreenEncoder, pictures: &[CapturedFrame], frames: u32) -> Vec<VideoFrame> {
    (0..frames)
        .flat_map(|t| {
            enc.encode(
                &pictures[t as usize % pictures.len()],
                1,
                u64::from(t),
                false,
            )
            .expect("encode")
        })
        .collect()
}

fn kbps(frames: &[VideoFrame], fps: u32) -> u32 {
    let bytes: usize = frames.iter().map(|f| f.payload.len()).sum();
    (bytes as u64 * 8 * u64::from(fps) / frames.len().max(1) as u64 / 1000) as u32
}

#[test]
fn streams_declare_profile_level_colours_and_order() {
    for (w, h, fps, rate) in [(1280, 720, 60, 4_000), (2560, 1440, 120, 28_000)] {
        each_encoder(&cfg(w, h, fps, rate), |name, mut enc| {
            let blank = CapturedFrame::cpu(
                w.into(),
                h.into(),
                w as usize * 4,
                PixelFormat::Bgra,
                vec![90; w as usize * h as usize * 4],
            );
            let out = run(&mut enc, std::slice::from_ref(&blank), 20);
            assert!(out[0].is_keyframe(), "{name}");
            let sps = enc.sps_info().expect("SPS");
            eprintln!("{name} {w}x{h}@{fps}: {sps:?} {:?}", enc.codec_profile());
            assert_eq!((sps.width, sps.height), (w.into(), h.into()), "{name}");
            assert!(sps.bt709_limited && sps.no_reordering, "{name}: {sps:?}");
            let needed = required_level(w.into(), h.into(), fps.into(), rate).expect("level");
            // OpenH264 knows no level above 5.1. The encode trial rejects it for such formats.
            let known = if name == "libopenh264" { 51 } else { 52 };
            assert!(
                sps.level_idc >= needed.min(known),
                "{name}: {sps:?}, needs {needed}"
            );
            assert_eq!(
                enc.codec_profile().map(|p| p[5..7].to_string()),
                Some(format!("{:02X}", sps.profile_idc)),
                "{name}"
            );
        });
    }
}

#[test]
fn bitrate_follows_the_target() {
    const FPS: u32 = 60;
    let pictures: Vec<_> = (0..4).map(|t| noise(640, 360, t)).collect();
    each_encoder(&cfg(640, 360, 60, 4_000), |name, mut enc| {
        run(&mut enc, &pictures, FPS);
        let live = enc.live_bitrate();
        for target in [4_000, 2_800, 1_500, 4_000] {
            enc.set_bitrate_kbps(target);
            // Let the rate control settle for half a second, then look at one second.
            let settling = run(&mut enc, &pictures, FPS / 2);
            let settled = run(&mut enc, &pictures, FPS);
            let got = kbps(&settled, FPS);
            let restarts = settling.iter().filter(|f| f.is_keyframe()).count();
            eprintln!("{name} ({live:?}): target {target}, got {got} kbit/s, {restarts} keyframes");
            if live == LiveBitrate::Seamless {
                assert_eq!(restarts, 0, "{name} broke the reference chain");
            }
            // OpenH264 can't squeeze this pattern any further at the lowest rate.
            let slack = if name == "libopenh264" { 160 } else { 115 };
            assert!(
                got <= target * slack / 100 && got >= target * 70 / 100,
                "{name}: {got} kbit/s for a target of {target}"
            );
        }
        assert_eq!(enc.format_rev(), 0);
    });
}

#[test]
fn a_still_picture_costs_little_and_a_scene_cut_stays_bounded() {
    let still = blocks(1280, 720, 0, 40);
    let cut = noise(1280, 720, 99);
    each_encoder(&cfg(1280, 720, 60, 8_000), |name, mut enc| {
        run(&mut enc, std::slice::from_ref(&still), 120);
        let quiet = kbps(&run(&mut enc, std::slice::from_ref(&still), 60), 60);
        // Constant-rate encoders fill up to the target with padding, which must not be sent.
        assert!(quiet < 1_000, "{name} pads a still picture: {quiet} kbit/s");
        let after_cut = run(&mut enc, std::slice::from_ref(&cut), 5);
        let largest = after_cut.iter().map(|f| f.payload.len()).max().unwrap_or(0);
        eprintln!("{name}: still picture {quiet} kbit/s, scene cut {largest} bytes");
        assert!(largest < MAX_VIDEO_FRAME_BYTES / 4, "{name}: {largest}");
    });
}

#[test]
fn trial_reports_a_plausible_rate_within_its_budget() {
    if !ffmpeg_available() {
        return;
    }
    let started = std::time::Instant::now();
    let budget = Duration::from_millis(400);
    let trial = match encode_trial(&cfg(640, 360, 30, 1_000), 1280, 720, budget) {
        Ok(trial) => trial,
        Err(err) => {
            eprintln!("no encoder: {err}");
            return;
        }
    };
    eprintln!("{trial:?} in {:?}", started.elapsed());
    assert!(trial.frames >= 6 && trial.sustained_fps > 1.0 && trial.level_ok);
    assert!(trial.p95_ms > 0.0);
    assert!(started.elapsed() < budget * 5);
}
