use std::time::{Duration, Instant};

use super::*;

fn playback_available() -> bool {
    match mumina_video::media_playback_status() {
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

/// `frames` frames of 64x48 video at 10 fps, as an in-memory Y4M file.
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

fn video_only(autoplay: bool) -> MediaPlayerOptions {
    MediaPlayerOptions {
        audio: false,
        autoplay,
        ..MediaPlayerOptions::default()
    }
}

fn pull_frame(hub: &MediaPlayerHub, id: u32, after: u64, ms: u64) -> Option<MediaFrame> {
    match hub.pull(id, after, Duration::from_millis(ms)) {
        MediaFramePull::Frame(f) => Some(f),
        MediaFramePull::Empty => None,
        MediaFramePull::Gone => panic!("player closed"),
    }
}

#[test]
fn plays_video_paced_to_the_clock_until_the_end() {
    if !playback_available() {
        return;
    }
    let hub = MediaPlayerHub::new();
    let info = hub.open(y4m(10), &video_only(true)).expect("open");
    assert!(info.has_video && !info.has_audio);
    assert_eq!((info.width, info.height), (64, 48));
    assert_eq!(info.audio_error, None);

    let started = Instant::now();
    let mut after = 0;
    let mut pts = Vec::new();
    while started.elapsed() < Duration::from_secs(5) {
        if let Some(f) = pull_frame(&hub, info.player_id, after, 300) {
            assert!(f.counter > after);
            assert_eq!(f.data.len(), DecodedPixelFormat::I420.buffer_len(64, 48));
            after = f.counter;
            pts.push(f.pts_ms);
        }
        if hub.status(info.player_id).expect("status").ended {
            break;
        }
    }
    let elapsed = started.elapsed();
    assert!(pts.len() >= 8, "pulled {} frames", pts.len());
    assert!(pts.windows(2).all(|w| w[1] > w[0]), "pts increase: {pts:?}");
    // 1 s of media must not be dumped instantly: frames are paced to the playback clock.
    assert!(
        elapsed >= Duration::from_millis(800),
        "played in {elapsed:?}"
    );
    let status = hub.status(info.player_id).expect("status");
    assert!(status.ended && !status.playing);
    assert_eq!(status.error, None);
}

#[test]
fn paused_player_shows_first_picture_then_seeks() {
    if !playback_available() {
        return;
    }
    let hub = MediaPlayerHub::new();
    let info = hub.open(y4m(10), &video_only(false)).expect("open");
    let id = info.player_id;

    let first = pull_frame(&hub, id, 0, 1_000).expect("poster frame while paused");
    assert_eq!(first.pts_ms, 0);
    assert!(
        pull_frame(&hub, id, first.counter, 200).is_none(),
        "paused: no more frames"
    );
    let status = hub.status(id).expect("status");
    assert!(!status.playing && !status.ended);
    assert_eq!(status.position_ms, 0);

    hub.control(id, MediaPlayerCommand::Seek { position_ms: 500 })
        .expect("seek");
    let after_seek = pull_frame(&hub, id, first.counter, 1_000).expect("frame at seek target");
    assert_eq!(after_seek.pts_ms, 500);
    assert_eq!(hub.status(id).expect("status").position_ms, 500);

    let status = hub.control(id, MediaPlayerCommand::Play).expect("play");
    assert!(status.playing);
    let next = pull_frame(&hub, id, after_seek.counter, 1_000).expect("playing again");
    assert!(next.pts_ms > 500);
}

#[test]
fn rejects_unplayable_data_and_unknown_players() {
    if !playback_available() {
        return;
    }
    let hub = MediaPlayerHub::new();
    let garbage: Vec<u8> = (0..4096u32).map(|i| (i * 7919 % 251) as u8).collect();
    assert!(hub.open(garbage, &video_only(true)).is_err());
    assert_eq!(hub.open_count(), 0);
    assert!(hub.status(999).is_err());
    assert!(matches!(
        hub.pull(999, 0, Duration::ZERO),
        MediaFramePull::Gone
    ));
}

#[test]
fn caps_open_players_and_closes_on_request() {
    if !playback_available() {
        return;
    }
    let hub = MediaPlayerHub::new();
    let ids: Vec<u32> = (0..MAX_MEDIA_PLAYERS + 2)
        .map(|_| {
            hub.open(y4m(3), &video_only(false))
                .expect("open")
                .player_id
        })
        .collect();
    assert_eq!(hub.open_count(), MAX_MEDIA_PLAYERS);
    assert!(hub.status(ids[0]).is_err(), "oldest player was evicted");
    let last = *ids.last().expect("ids");
    hub.close(last);
    assert!(hub.status(last).is_err());
    assert!(matches!(
        hub.pull(last, 0, Duration::ZERO),
        MediaFramePull::Gone
    ));
}

/// Real H.264 + AAC clip through the audio-master clock (muted), when both the `ffmpeg` CLI
/// and an output device exist.
/// Phones start the sound first. A paused player takes no sound off the device's queue, and must
/// still get to the first picture.
#[test]
fn paused_player_shows_a_picture_that_comes_after_much_sound() {
    if !playback_available() {
        return;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("late.mkv");
    let made = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("sine=frequency=440:sample_rate=48000:duration=6")
        .args(["-itsoffset", "4", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=320x240:rate=25:duration=2")
        .args(["-c:v", "mpeg4", "-c:a", "aac"])
        .arg(&path)
        .status()
        .is_ok_and(|s| s.success());
    if !made {
        eprintln!("skipping: ffmpeg CLI unavailable");
        return;
    }
    let hub = MediaPlayerHub::new();
    let options = MediaPlayerOptions {
        volume: 0.0,
        autoplay: false,
        ..MediaPlayerOptions::default()
    };
    let info = hub.open(std::fs::read(&path).unwrap(), &options).unwrap();
    if info.audio_device.is_none() {
        eprintln!("skipping: {:?}", info.audio_error);
        return;
    }
    let first = pull_frame(&hub, info.player_id, 0, 3_000).expect("a picture while paused");
    assert_eq!(first.pts_ms / 100, 40);
    // Nothing of the sound is lost: it starts at the beginning.
    hub.control(info.player_id, MediaPlayerCommand::Play)
        .unwrap();
    std::thread::sleep(Duration::from_millis(600));
    let status = hub.status(info.player_id).unwrap();
    assert!(
        status.playing && (200..1_500).contains(&status.position_ms),
        "{status:?}"
    );
}

#[test]
fn audio_clock_drives_real_mp4_playback() {
    if !playback_available() {
        return;
    }
    let dir = std::env::temp_dir().join(format!("mumina-player-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).expect("tmp dir");
    let path = dir.join("clip.mp4");
    let ok = std::process::Command::new("ffmpeg")
        .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
        .arg("testsrc2=size=320x240:rate=25:duration=1.5")
        .args([
            "-f",
            "lavfi",
            "-i",
            "sine=frequency=440:sample_rate=44100:duration=1.5",
        ])
        .args([
            "-c:v",
            "libx264",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "aac",
            "-shortest",
        ])
        .arg(&path)
        .status()
        .is_ok_and(|s| s.success());
    let bytes = std::fs::read(&path).ok();
    let _ = std::fs::remove_dir_all(&dir);
    let (true, Some(bytes)) = (ok, bytes) else {
        eprintln!("skipping: ffmpeg CLI unavailable");
        return;
    };

    let hub = MediaPlayerHub::new();
    let options = MediaPlayerOptions {
        volume: 0.0,
        ..MediaPlayerOptions::default()
    };
    if let Err(err) = mumina_audio::media_output::MediaAudioOutput::open(
        options.output_device.as_ref(),
        options.audio_buffer_ms,
    ) {
        eprintln!("skipping audio clock check: {err}");
        return;
    }
    let info = hub.open(bytes, &options).expect("open mp4");
    assert!(info.has_video && info.has_audio);
    if info.audio_device.is_none() {
        eprintln!("skipping audio clock check: {:?}", info.audio_error);
        return;
    }
    let started = Instant::now();
    let mut after = 0;
    let mut frames = 0;
    while started.elapsed() < Duration::from_secs(6) {
        if let Some(f) = pull_frame(&hub, info.player_id, after, 200) {
            after = f.counter;
            frames += 1;
            if frames == 8 {
                hub.change_output(None, options.audio_buffer_ms + 5);
            }
        }
        if hub.status(info.player_id).expect("status").ended {
            break;
        }
    }
    let status = hub.status(info.player_id).expect("status");
    assert!(status.ended, "playback finished: {status:?}");
    assert_eq!(status.audio_error, None);
    assert_eq!(status.error, None);
    assert_eq!(status.volume, 0.0);
    assert!(frames >= 30, "showed {frames} of ~37 frames");
    assert!(started.elapsed() >= Duration::from_millis(1_200));
}
