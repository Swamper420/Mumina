//! Native media-file playback through the runtime-loaded FFmpeg (chat video attachments).
//!
//! Inputs are synthesised in memory (Y4M video, WAV audio) so no binary fixtures are committed.
//! When the `ffmpeg` CLI is installed, a real H.264 + AAC MP4 is generated and played as well.
//! Skips when FFmpeg is unavailable unless `MUMINA_REQUIRE_FFMPEG=1` (CI).

use mumina_video::{
    DecodedPixelFormat, MediaDecoder, MediaDecoderConfig, MediaItem, media_playback_status,
};

fn playback_available() -> bool {
    match media_playback_status() {
        Ok(()) => true,
        Err(err) => {
            assert!(
                std::env::var("MUMINA_REQUIRE_FFMPEG").as_deref() != Ok("1"),
                "MUMINA_REQUIRE_FFMPEG=1 but media playback failed to load: {err}"
            );
            eprintln!("skipping: {err}");
            false
        }
    }
}

/// `frames` frames of 64x48 4:2:0 video at 10 fps; luma encodes the frame index.
fn y4m(frames: u8) -> Vec<u8> {
    let (w, h) = (64usize, 48usize);
    let mut out = format!("YUV4MPEG2 W{w} H{h} F10:1 Ip A1:1 C420jpeg\n").into_bytes();
    for i in 0..frames {
        out.extend_from_slice(b"FRAME\n");
        out.extend(std::iter::repeat_n(16 + i * 20, w * h));
        out.extend(std::iter::repeat_n(128u8, w * h / 2));
    }
    out
}

/// `ms` milliseconds of a 440 Hz stereo 16-bit tone at `rate`.
fn wav(rate: u32, ms: u32) -> Vec<u8> {
    let frames = rate * ms / 1000;
    let data_len = frames * 4;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 4).to_le_bytes());
    out.extend_from_slice(&4u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for n in 0..frames {
        let t = n as f32 / rate as f32;
        let s = ((t * 440.0 * std::f32::consts::TAU).sin() * 12_000.0) as i16;
        out.extend_from_slice(&s.to_le_bytes());
        out.extend_from_slice(&s.to_le_bytes());
    }
    out
}

#[test]
fn plays_raw_video_frames_in_order_with_timestamps() {
    if !playback_available() {
        return;
    }
    let cfg = MediaDecoderConfig {
        audio_rate: None,
        ..MediaDecoderConfig::default()
    };
    let (mut dec, info) = MediaDecoder::open(y4m(10), &cfg).expect("open y4m");
    assert!(info.has_video && !info.has_audio);
    assert_eq!((info.width, info.height), (64, 48));

    let mut pts = Vec::new();
    loop {
        match dec.next_item().expect("decode") {
            MediaItem::Video {
                pts_ms,
                width,
                height,
                data,
                ..
            } => {
                assert_eq!((width, height), (64, 48));
                assert_eq!(data.len(), DecodedPixelFormat::I420.buffer_len(64, 48));
                // Full-range luma 16 + 20*i is remapped to limited range: strictly increasing.
                pts.push((pts_ms, data[0]));
            }
            MediaItem::Audio { .. } => panic!("audio disabled"),
            MediaItem::End => break,
        }
    }
    assert_eq!(pts.len(), 10);
    for (i, (ms, _)) in pts.iter().enumerate() {
        assert_eq!(*ms, i as i64 * 100);
    }
    assert!(pts.windows(2).all(|w| w[1].1 > w[0].1));

    dec.seek(500).expect("seek");
    let first_after_seek = loop {
        if let MediaItem::Video { pts_ms, .. } = dec.next_item().expect("decode") {
            break pts_ms;
        }
    };
    assert!(first_after_seek <= 500, "seek lands at or before target");
}

#[test]
fn scales_pictures_into_requested_box() {
    if !playback_available() {
        return;
    }
    let cfg = MediaDecoderConfig {
        prefer_hardware: false,
        allow_gpu: false,
        max_width: 32,
        max_height: 32,
        format: DecodedPixelFormat::Rgba,
        audio_rate: None,
    };
    let (mut dec, info) = MediaDecoder::open(y4m(2), &cfg).expect("open");
    assert_eq!((info.width, info.height), (32, 24));
    match dec.next_item().expect("decode") {
        MediaItem::Video { data, .. } => assert_eq!(data.len(), 32 * 24 * 4),
        other => panic!("expected video, got {other:?}"),
    }
}

#[test]
fn resamples_audio_to_output_rate() {
    if !playback_available() {
        return;
    }
    let cfg = MediaDecoderConfig {
        audio_rate: Some(48_000),
        ..MediaDecoderConfig::default()
    };
    let (mut dec, info) = MediaDecoder::open(wav(44_100, 1_000), &cfg).expect("open wav");
    assert!(info.has_audio && !info.has_video);
    assert_eq!(info.duration_ms, Some(1_000));
    let mut frames = 0usize;
    let mut peak = 0.0f32;
    while let MediaItem::Audio { samples, .. } = dec.next_item().expect("decode") {
        assert!(samples.iter().all(|s| s.is_finite()));
        peak = samples.iter().fold(peak, |m, s| m.max(s.abs()));
        frames += samples.len() / 2;
    }
    // ~1 s at 48 kHz (the resampler may hold back its final filter delay).
    assert!((47_000..=48_100).contains(&frames), "got {frames} frames");
    assert!((0.3..0.45).contains(&peak), "peak {peak}");
}

#[test]
fn rejects_garbage_input() {
    if !playback_available() {
        return;
    }
    let garbage: Vec<u8> = (0..4096u32).map(|i| (i * 7919 % 251) as u8).collect();
    assert!(MediaDecoder::open(garbage, &MediaDecoderConfig::default()).is_err());
    assert!(MediaDecoder::open(Vec::new(), &MediaDecoderConfig::default()).is_err());
}

#[test]
fn plays_real_h264_aac_mp4_when_ffmpeg_cli_exists() {
    if !playback_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("mumina-media-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir");
    let path = dir.join("clip.mp4");
    let status = std::process::Command::new("ffmpeg")
        .args([
            "-v",
            "error",
            "-y",
            "-f",
            "lavfi",
            "-i",
            "testsrc2=size=320x240:rate=25:duration=1",
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=44100:duration=1",
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&path)
        .status();
    let Ok(status) = status else {
        eprintln!("skipping: ffmpeg CLI not installed");
        return;
    };
    if !status.success() {
        eprintln!("skipping: ffmpeg CLI could not encode H.264/AAC");
        let _ = std::fs::remove_dir_all(&dir);
        return;
    }
    let bytes = std::fs::read(&path).expect("read clip");
    let _ = std::fs::remove_dir_all(&dir);

    let mut hardware = MediaDecoder::open(
        bytes.clone(),
        &MediaDecoderConfig {
            prefer_hardware: true,
            format: DecodedPixelFormat::Nv12,
            audio_rate: None,
            ..Default::default()
        },
    )
    .unwrap()
    .0;
    let mut software = MediaDecoder::open(
        bytes.clone(),
        &MediaDecoderConfig {
            prefer_hardware: false,
            format: DecodedPixelFormat::Nv12,
            audio_rate: None,
            ..Default::default()
        },
    )
    .unwrap()
    .0;
    let MediaItem::Video {
        data: reference, ..
    } = software.next_item().unwrap()
    else {
        panic!()
    };
    let MediaItem::Video { data: pixels, .. } = hardware.next_item().unwrap() else {
        panic!()
    };
    assert_eq!(pixels.len(), reference.len());
    let difference: usize = pixels
        .iter()
        .zip(reference)
        .map(|(a, b)| usize::from(a.abs_diff(*b)))
        .sum();
    assert!(difference <= pixels.len() * 2);
    eprintln!("active decoder: {:?}", hardware.hardware_name());
    for i in 0..24 {
        let gpu = i % 3 == 0;
        let format = if i % 3 == 1 {
            DecodedPixelFormat::Rgba
        } else {
            DecodedPixelFormat::Nv12
        };
        hardware.set_target(mumina_video::DecodeTarget {
            format,
            allow_gpu: gpu,
            max_width: 160,
            max_height: 120,
        });
        hardware.seek(0).unwrap();
        let MediaItem::Video {
            width,
            height,
            format: actual,
            surface,
            data,
            ..
        } = hardware.next_item().unwrap()
        else {
            panic!()
        };
        assert_eq!(actual, format);
        if surface.is_some() {
            assert!(gpu && data.is_empty());
            assert_eq!((width, height), (320, 240));
        } else {
            assert_eq!((width, height), (160, 120));
            assert_eq!(data.len(), format.buffer_len(width, height));
        }
    }
    let (mut dec, info) = MediaDecoder::open(bytes, &MediaDecoderConfig::default()).expect("open");
    assert!(info.has_video && info.has_audio);
    assert_eq!(info.video_codec.as_deref(), Some("h264"));
    assert_eq!(info.audio_codec.as_deref(), Some("aac"));
    assert_eq!((info.width, info.height), (320, 240));
    let (mut video, mut audio_frames) = (0, 0usize);
    loop {
        match dec.next_item().expect("decode") {
            MediaItem::Video { .. } => video += 1,
            MediaItem::Audio { samples, .. } => audio_frames += samples.len() / 2,
            MediaItem::End => break,
        }
    }
    assert_eq!(video, 25);
    assert!(audio_frames > 40_000, "audio frames {audio_frames}");
}

#[test]
fn ten_bit_software_fallback_and_resize_without_seeking() {
    if !playback_available() {
        return;
    }
    let mut clip = b"YUV4MPEG2 W64 H48 F10:1 Ip A1:1 C420p10\n".to_vec();
    for _ in 0..3 {
        clip.extend_from_slice(b"FRAME\n");
        clip.extend_from_slice(&512u16.to_le_bytes().repeat(64 * 48 * 3 / 2));
    }
    let (mut decoder, _) = MediaDecoder::open(
        clip,
        &MediaDecoderConfig {
            prefer_hardware: true,
            ..Default::default()
        },
    )
    .unwrap();
    for (i, format) in [
        DecodedPixelFormat::Nv12,
        DecodedPixelFormat::Rgba,
        DecodedPixelFormat::I420,
    ]
    .into_iter()
    .enumerate()
    {
        let w = if i == 1 { 32 } else { 64 };
        decoder.set_target(mumina_video::DecodeTarget {
            format,
            max_width: w,
            max_height: 48,
            allow_gpu: true,
        });
        let MediaItem::Video {
            pts_ms,
            width,
            height,
            format: actual,
            data,
            surface,
            ..
        } = decoder.next_item().unwrap()
        else {
            panic!()
        };
        assert_eq!(actual, format);
        assert!(surface.is_none());
        assert_eq!(pts_ms, i64::try_from(i).unwrap() * 100);
        assert_eq!(width, w);
        assert_eq!(data.len(), format.buffer_len(width, height));
    }
}
