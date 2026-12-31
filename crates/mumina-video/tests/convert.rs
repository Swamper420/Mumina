//! The video editor's converter on real files, made by the `ffmpeg` program. Skips without it.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};

use mumina_video::convert::{
    AudioPlan, Codec, Converted, Encoder, Fidelity, Size, Source, Wish, convert, convert_with,
    plan, working_encoders,
};
use mumina_video::{
    DecodedPixelFormat, MediaDecoder, MediaDecoderConfig, MediaInfo, MediaItem, VideoError,
};

#[cfg(target_os = "android")]
#[path = "common/binder.rs"]
mod binder;

static NO: AtomicBool = AtomicBool::new(false);

struct Clip {
    dir: tempfile::TempDir,
    path: PathBuf,
}

impl Clip {
    fn out(&self, name: &str) -> PathBuf {
        self.dir.path().join(name)
    }
}

/// Runs `ffmpeg <args> <file>`. With `MUMINA_CLIPS=<folder>` its files are kept there and used
/// again, also on a phone, which has no `ffmpeg`.
fn make(path: &Path, args: &[&str]) -> bool {
    let kept = std::env::var_os("MUMINA_CLIPS").map(|dir| {
        let test = std::thread::current().name().unwrap_or("clip").to_owned();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        PathBuf::from(dir).join(format!("{test}-{file}"))
    });
    if let Some(kept) = &kept
        && std::fs::copy(kept, path).is_ok()
    {
        return true;
    }
    let status = Command::new("ffmpeg")
        .args(["-v", "error", "-y"])
        .args(args)
        .arg(path)
        .status();
    let made = status.is_ok_and(|s| s.success());
    if made && let Some(kept) = kept {
        std::fs::copy(path, kept).unwrap();
    }
    made
}

/// `None` if this machine can't.
fn clip(name: &str, args: &[&str]) -> Option<Clip> {
    #[cfg(target_os = "android")]
    binder::start_binder();
    if mumina_video::media_playback_status().is_err() {
        eprintln!("skipping: FFmpeg libraries unavailable");
        return None;
    }
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join(name);
    if !make(&path, args) {
        eprintln!("skipping: the ffmpeg program cannot make this clip");
        return None;
    }
    Some(Clip { dir, path })
}

/// Red, green, blue and white quarters, with a tone.
const QUARTERS: &str = "color=red:s=640x360:r=30:d=3,drawbox=320:0:320:180:lime:fill,\
    drawbox=0:180:320:180:blue:fill,drawbox=320:180:320:180:white:fill,scale=out_color_matrix=bt709";
const TONE: &str = "sine=frequency=440:sample_rate=48000:duration=3";

fn quarters(extra: &[&str]) -> Option<Clip> {
    let mut args = vec!["-f", "lavfi", "-i", QUARTERS, "-f", "lavfi", "-i", TONE];
    args.extend(["-c:v", "libx264", "-pix_fmt", "yuv420p", "-g", "30"]);
    args.extend(["-colorspace", "bt709", "-c:a", "aac", "-b:a", "96k"]);
    args.extend(["-metadata", "location=+60.1699+024.9384/"]);
    args.extend(extra);
    clip("in.mp4", &args)
}

fn open(path: &Path) -> (MediaDecoder, MediaInfo) {
    let file = std::fs::File::open(path).unwrap();
    let len = file.metadata().unwrap().len();
    let config = MediaDecoderConfig {
        format: DecodedPixelFormat::Rgba,
        prefer_hardware: true,
        max_width: 4096,
        max_height: 4096,
        ..MediaDecoderConfig::default()
    };
    MediaDecoder::open_reader(file, len, &config).unwrap()
}

fn source(path: &Path) -> Source {
    Source::new(&open(path).1, path.metadata().unwrap().len()).expect("a video")
}

struct Seen {
    info: MediaInfo,
    /// The colours in the middle of the four quarters of the first picture.
    corners: [[u8; 3]; 4],
    times: Vec<i64>,
    sound_ms: i64,
    peak: f32,
}

fn watch(path: &Path) -> Seen {
    let (mut decoder, info) = open(path);
    let mut seen = Seen {
        info,
        corners: [[0; 3]; 4],
        times: Vec::new(),
        sound_ms: 0,
        peak: 0.0,
    };
    loop {
        match decoder.next_item().unwrap() {
            MediaItem::Video {
                pts_ms,
                width,
                height,
                data,
                ..
            } => {
                if seen.times.is_empty() {
                    let (w, h) = (usize::from(width), usize::from(height));
                    seen.corners = [(1, 1), (3, 1), (1, 3), (3, 3)].map(|(x, y)| {
                        let at = (h * y / 4 * w + w * x / 4) * 4;
                        [data[at], data[at + 1], data[at + 2]]
                    });
                }
                seen.times.push(pts_ms);
            }
            MediaItem::Audio { samples, .. } => {
                seen.sound_ms += samples.len() as i64 / 2 * 1000 / 48_000;
                seen.peak = samples.iter().fold(seen.peak, |p, s| p.max(s.abs()));
            }
            MediaItem::End => return seen,
        }
    }
}

const RED: [u8; 3] = [255, 0, 0];
const GREEN: [u8; 3] = [0, 255, 0];
const BLUE: [u8; 3] = [0, 0, 255];
const WHITE: [u8; 3] = [255; 3];

#[track_caller]
fn assert_corners(seen: &Seen, want: [[u8; 3]; 4]) {
    for (got, want) in seen.corners.iter().zip(want) {
        let near = got.iter().zip(want).all(|(a, b)| a.abs_diff(b) < 40);
        assert!(near, "{:?} instead of {want:?}", seen.corners);
    }
}

fn run(clip: &Clip, wish: Wish, codec: Codec) -> (PathBuf, Converted) {
    let source = source(&clip.path);
    let plan = plan(&source, &wish, codec).unwrap();
    let out = clip.out("out.mp4");
    let mut last = 0.0;
    let done = convert(&clip.path, &out, &plan, codec, &NO, |p| {
        assert!((0.0..=1.0).contains(&p));
        last = p;
    })
    .unwrap();
    assert!(last > 0.0 || source.fps_milli < 5_000, "no progress");
    assert_eq!(done.bytes, out.metadata().unwrap().len());
    eprintln!("{codec:?} {:?}: {} bytes", done.encoder, done.bytes);
    (out, done)
}

fn cut(size: Size) -> Wish {
    Wish {
        size,
        start_ms: 500,
        end_ms: Some(2_000),
        ..Wish::default()
    }
}

/// Where the boxes of an MP4 begin.
fn boxes(bytes: &[u8]) -> Vec<String> {
    let mut at = 0;
    let mut out = Vec::new();
    while at + 8 <= bytes.len() {
        let len = u32::from_be_bytes(bytes[at..at + 4].try_into().unwrap()) as usize;
        out.push(String::from_utf8_lossy(&bytes[at + 4..at + 8]).into_owned());
        at += len.max(8);
    }
    out
}

#[test]
fn cuts_exactly_and_shrinks_with_every_codec() {
    let Some(clip) = quarters(&[]) else { return };
    for codec in [Codec::Hevc, Codec::H264] {
        if working_encoders(codec, 426, 240).is_empty() {
            eprintln!("no {codec:?} encoder here");
            continue;
        }
        let (out, done) = run(&clip, cut(Size::Lines(240)), codec);
        let seen = watch(&out);
        assert!(done.encoder.is_some());
        assert_eq!(
            (seen.info.source_width, seen.info.source_height),
            (426, 240)
        );
        let codec_name = seen.info.video_codec.as_deref();
        assert!(
            matches!(codec_name, Some("hevc" | "h264")),
            "{codec_name:?}"
        );
        assert_corners(&seen, [RED, GREEN, BLUE, WHITE]);
        assert_eq!(seen.times.len(), 45, "{:?}", seen.times);
        assert_eq!(seen.times[0], 0);
        assert!(
            (1_400..=1_600).contains(&seen.sound_ms),
            "{} ms",
            seen.sound_ms
        );
        assert!(seen.peak > 0.05);
        // Starts playing before all of it is there, and says nothing about its past.
        let bytes = std::fs::read(&out).unwrap();
        let order = boxes(&bytes);
        let at = |kind: &str| order.iter().position(|b| b == kind).unwrap();
        assert!(at("moov") < at("mdat"), "{order:?}");
        for hidden in [&b"60.16"[..], b"Lavf"] {
            assert!(!bytes.windows(hidden.len()).any(|w| w == hidden));
        }
    }
}

/// Not only the best one: each has its own habits, and other machines have fewer.
#[test]
fn every_encoder_of_this_machine_makes_a_good_file() {
    let Some(clip) = quarters(&[]) else { return };
    let source = source(&clip.path);
    let plan = plan(&source, &cut(Size::Lines(360)), Codec::H264).unwrap();
    let mut encoders = working_encoders(Codec::Hevc, 640, 360);
    encoders.extend(working_encoders(Codec::H264, 640, 360));
    let software = |e: &Encoder| e.name.starts_with("lib") || e.name.ends_with("mediacodec");
    assert!(encoders.iter().any(software), "{encoders:?}");
    for encoder in encoders {
        for plain in [encoder.plain, true] {
            let encoder = Encoder { plain, ..encoder };
            let out = clip.out("each.mp4");
            let done = convert_with(&clip.path, &out, &plan, &[encoder], &NO, |_| {}).unwrap();
            eprintln!("{encoder:?}: {} bytes", done.bytes);
            assert_eq!(done.encoder, Some(encoder));
            let seen = watch(&out);
            assert_corners(&seen, [RED, GREEN, BLUE, WHITE]);
            assert_eq!((seen.times.len(), seen.times[0]), (45, 0), "{encoder:?}");
        }
    }
}

/// Phones pad the rows of an encoder's input to a round number: a Pixel 9a makes 512 out of 480.
/// FFmpeg has to leave that room too (see `apps/android/patches`).
#[test]
fn widths_that_phones_pad_stay_readable() {
    let upright = "color=red:s=1080x1920:r=30:d=1,drawbox=540:0:540:960:lime:fill,\
        drawbox=0:960:540:960:blue:fill,drawbox=540:960:540:960:white:fill,scale=out_color_matrix=bt709";
    let args = ["-f", "lavfi", "-i", upright, "-c:v", "libx264"];
    let args = [&args[..], &["-pix_fmt", "yuv420p", "-colorspace", "bt709"]].concat();
    let Some(clip) = clip("upright.mp4", &args) else {
        return;
    };
    let source = source(&clip.path);
    for (lines, size) in [(720, (720, 1280)), (480, (480, 854))] {
        let wish = Wish {
            size: Size::Lines(lines),
            ..Wish::default()
        };
        for codec in [Codec::Hevc, Codec::H264] {
            let plan = plan(&source, &wish, codec).unwrap();
            for encoder in working_encoders(codec, size.0, size.1) {
                let out = clip.out("padded.mp4");
                convert_with(&clip.path, &out, &plan, &[encoder], &NO, |_| {}).unwrap();
                let seen = watch(&out);
                let got = (seen.info.source_width, seen.info.source_height);
                assert_eq!(got, size, "{encoder:?}");
                assert_corners(&seen, [RED, GREEN, BLUE, WHITE]);
            }
        }
        assert!(!working_encoders(Codec::H264, size.0, size.1).is_empty());
    }
}

#[test]
fn turned_videos_come_out_upright() {
    let Some(clip) = quarters(&[]) else { return };
    // As a phone stores a portrait video: sideways, with a note.
    for (degrees, corners) in [
        ("90", [GREEN, WHITE, RED, BLUE]),
        ("-90", [BLUE, RED, WHITE, GREEN]),
        ("180", [WHITE, BLUE, GREEN, RED]),
    ] {
        let turned = clip.out(&format!("turned{degrees}.mp4"));
        let input = clip.path.to_str().unwrap();
        let note = ["-display_rotation:v:0", degrees, "-i", input, "-c", "copy"];
        assert!(make(&turned, &note));
        let size = if degrees == "180" {
            (640, 360)
        } else {
            (360, 640)
        };
        // The player.
        let seen = watch(&turned);
        assert_eq!((seen.info.source_width, seen.info.source_height), size);
        assert_corners(&seen, corners);
        // A smaller one, turned for good.
        let wish = Wish {
            size: Size::Lines(240),
            ..Wish::default()
        };
        let source = source(&turned);
        let plan_ = plan(&source, &wish, Codec::H264).unwrap();
        let out = clip.out("upright.mp4");
        convert(&turned, &out, &plan_, Codec::H264, &NO, |_| {}).unwrap();
        let seen = watch(&out);
        assert_corners(&seen, corners);
        assert_eq!(
            seen.info.source_width < seen.info.source_height,
            degrees != "180"
        );
        // Only cut: the note is copied.
        let plan_ = plan(&source, &cut(Size::Original), Codec::H264).unwrap();
        convert(&turned, &out, &plan_, Codec::H264, &NO, |_| {}).unwrap();
        assert_corners(&watch(&out), corners);
    }
}

#[test]
fn original_keeps_every_bit_and_starts_at_a_keyframe() {
    let Some(clip) = quarters(&["-bf", "2"]) else {
        return;
    };
    let wish = Wish {
        start_ms: 1_200,
        end_ms: Some(2_500),
        ..Wish::default()
    };
    let (out, done) = run(&clip, wish, Codec::Hevc);
    assert_eq!(done.encoder, None);
    let seen = watch(&out);
    // The keyframe before 1.2 s is at 1.0 s; pictures from there to 2.5 s.
    assert!(
        (45..=48).contains(&seen.times.len()),
        "{}",
        seen.times.len()
    );
    assert!(seen.times[0] <= 1, "{:?}", &seen.times[..3]);
    assert!(
        (1_400..=1_600).contains(&seen.sound_ms),
        "{} ms",
        seen.sound_ms
    );
    assert_corners(&seen, [RED, GREEN, BLUE, WHITE]);

    // From start to end only the sound goes.
    let silent = Wish {
        sound: false,
        ..Wish::default()
    };
    let (out, _) = run(&clip, silent, Codec::Hevc);
    let seen = watch(&out);
    assert!(!seen.info.has_audio);
    assert_eq!(seen.times.len(), 90);
}

#[test]
fn other_containers_rates_and_sounds() {
    // 60 pictures a second, mono sound at a rate AAC videos don't have, in Matroska.
    let video = "testsrc2=s=1280x720:r=60:d=2";
    let tone = "sine=frequency=300:sample_rate=22050:duration=2";
    let Some(clip) = clip(
        "in.mkv",
        &[
            "-f",
            "lavfi",
            "-i",
            video,
            "-f",
            "lavfi",
            "-i",
            tone,
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-pix_fmt",
            "yuv420p",
            "-c:a",
            "pcm_s16le",
        ],
    ) else {
        return;
    };
    let wish = Wish {
        size: Size::Lines(480),
        fidelity: Fidelity::Small,
        ..Wish::default()
    };
    let plan = plan(&source(&clip.path), &wish, Codec::H264).unwrap();
    assert_eq!(plan.audio, AudioPlan::Encode { kbps: 96 });
    let (out, _) = run(&clip, wish, Codec::H264);
    let seen = watch(&out);
    assert!(
        (59..=61).contains(&seen.times.len()),
        "{} pictures",
        seen.times.len()
    );
    assert!(
        (1_900..=2_100).contains(&seen.sound_ms),
        "{} ms",
        seen.sound_ms
    );
    assert_eq!(seen.info.audio_codec.as_deref(), Some("aac"));
}

#[test]
fn long_still_pictures_are_there_from_the_first_moment() {
    // One picture a second, like a recording of a slide: the cut starts between two.
    let Some(clip) = clip(
        "in.mp4",
        &[
            "-f", "lavfi", "-i", QUARTERS, "-r", "1", "-c:v", "libx264", "-pix_fmt", "yuv420p",
        ],
    ) else {
        return;
    };
    let wish = Wish {
        size: Size::Lines(360),
        start_ms: 1_500,
        ..Wish::default()
    };
    let (out, _) = run(&clip, wish, Codec::H264);
    let seen = watch(&out);
    assert_eq!(seen.times.first(), Some(&0), "{:?}", seen.times);
    assert!((450..=550).contains(&seen.times[1]), "{:?}", seen.times);
}

#[test]
fn stays_under_the_limit() {
    let video = "testsrc2=s=1920x1080:r=30:d=4,noise=alls=30:allf=t";
    let Some(clip) = clip(
        "in.mp4",
        &[
            "-f",
            "lavfi",
            "-i",
            video,
            "-c:v",
            "libx264",
            "-preset",
            "ultrafast",
            "-b:v",
            "30M",
            "-pix_fmt",
            "yuv420p",
        ],
    ) else {
        return;
    };
    let limit = 1_500_000;
    assert!(source(&clip.path).bytes > 3 * limit);
    let wish = Wish {
        size: Size::Under(limit),
        ..Wish::default()
    };
    for codec in [Codec::Hevc, Codec::H264] {
        let (_, done) = run(&clip, wish, codec);
        assert!(done.bytes <= limit, "{} > {limit}", done.bytes);
        assert!(done.bytes > limit / 4, "{} wastes the room", done.bytes);
    }
}

#[test]
fn hdr_becomes_watchable_on_a_normal_screen() {
    // Mid grey as HLG stores it, in 10 bits.
    let video = "color=gray:s=640x360:r=30:d=1,format=yuv420p10le,\
        setparams=color_primaries=bt2020:color_trc=arib-std-b67:colorspace=bt2020nc";
    let Some(clip) = clip("in.mp4", &["-f", "lavfi", "-i", video, "-c:v", "libx264"]) else {
        return;
    };
    assert!(open(&clip.path).1.hdr);
    let wish = Wish {
        size: Size::Lines(360),
        ..Wish::default()
    };
    let (out, _) = run(&clip, wish, Codec::H264);
    let seen = watch(&out);
    assert!(!seen.info.hdr);
    let [r, g, b] = seen.corners[0];
    eprintln!("HLG grey became {r} {g} {b}");
    assert!((90..=235).contains(&r) && r.abs_diff(g) < 8 && g.abs_diff(b) < 8);
}

#[test]
fn cancelling_and_failing_leave_nothing_behind() {
    let Some(clip) = quarters(&[]) else { return };
    let source = source(&clip.path);
    let plan = plan(&source, &cut(Size::Lines(360)), Codec::H264).unwrap();
    let out = clip.out("out.mp4");
    let cancel = AtomicBool::new(false);
    let result = convert(&clip.path, &out, &plan, Codec::H264, &cancel, |_| {
        cancel.store(true, Ordering::Relaxed);
    });
    assert!(matches!(result, Err(VideoError::Cancelled)));
    assert!(!out.exists());

    let text = clip.out("notes.txt");
    std::fs::write(&text, b"not a video at all").unwrap();
    let result = convert(&text, &out, &plan, Codec::H264, &NO, |_| {});
    assert!(matches!(result, Err(VideoError::EncodeFailed(_))));
    assert!(!out.exists());
}

/// How long a real video takes: `MUMINA_CLIP=film.mp4 cargo test --release -- --ignored speed`.
#[test]
#[ignore = "needs a video of your own"]
fn speed() {
    let Some(path) = std::env::var_os("MUMINA_CLIP").map(PathBuf::from) else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let out = std::env::var_os("MUMINA_OUT").map_or(dir.path().join("out.mp4"), PathBuf::from);
    let source = source(&path);
    eprintln!("{source:?}");
    for lines in [1080, 720] {
        let wish = Wish {
            size: Size::Lines(lines),
            ..Wish::default()
        };
        let codec = mumina_video::convert::best_codec(false);
        let plan = plan(&source, &wish, codec).unwrap();
        let start = std::time::Instant::now();
        let done = convert(&path, &out, &plan, codec, &NO, |_| {}).unwrap();
        let secs = start.elapsed().as_secs_f64();
        let length = plan.duration_ms as f64 / 1000.0;
        eprintln!(
            "{lines}p with {:?}: {} bytes ({} expected), {:.1}x real time",
            done.encoder,
            done.bytes,
            plan.bytes,
            length / secs
        );
    }
}
