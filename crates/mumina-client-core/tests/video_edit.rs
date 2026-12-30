//! The video editor's background work on a real file, made by the `ffmpeg` program. Skips
//! without it.

use std::path::Path;
use std::process::Command;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use mumina_client_core::video_edit::{EditableVideo, EditedVideo, convert_video, video_strip};
use mumina_client_core::{ClientError, Size, Wish, media_playback_status};
use tokio::sync::watch;

/// Red for a second, then blue, with sound.
fn clip(dir: &Path) -> Option<EditableVideo> {
    let path = dir.join("4.7. lake.mov");
    let made = media_playback_status().is_ok()
        && Command::new("ffmpeg")
            .args(["-v", "error", "-y", "-f", "lavfi", "-i"])
            .arg("color=red:s=960x540:r=30:d=3,drawbox=enable='gte(t,1)':color=blue:t=fill")
            .args(["-f", "lavfi", "-i", "sine=duration=3", "-c:v", "mpeg4"])
            .args([
                "-b:v", "4M", "-g", "300", "-pix_fmt", "yuv420p", "-c:a", "aac",
            ])
            .arg(&path)
            .status()
            .is_ok_and(|s| s.success());
    if !made {
        eprintln!("skipping: this machine cannot make the clip");
        return None;
    }
    Some(EditableVideo::inspect(&path).unwrap())
}

async fn run(
    video: &EditableVideo,
    wish: Wish,
    cancel: bool,
) -> Result<Option<EditedVideo>, ClientError> {
    let (progress, _) = watch::channel(0.0);
    let cancel = Arc::new(AtomicBool::new(cancel));
    convert_video(video.clone(), wish, true, cancel, progress).await
}

#[tokio::test]
async fn cuts_shrinks_and_cleans_up() {
    let dir = tempfile::tempdir().unwrap();
    let Some(video) = clip(dir.path()) else {
        return;
    };
    assert_eq!(video.sizes(), [540, 480]);
    assert!(!video.worth_shrinking());
    assert_eq!(video.source.audio_codec.as_deref(), Some("aac"));
    let wish = Wish {
        size: Size::Lines(480),
        start_ms: 500,
        end_ms: Some(2_000),
        sound: false,
        ..Wish::default()
    };
    if video.codec.is_none() {
        eprintln!("skipping: no encoder");
        return;
    }
    let (progress, seen) = watch::channel(0.0);
    let cancel = Arc::new(AtomicBool::new(false));
    let edited = convert_video(video.clone(), wish, true, cancel, progress)
        .await
        .unwrap()
        .expect("a cut video counts, whatever its size");
    assert!(*seen.borrow() > 0.9);
    assert_eq!(edited.path.file_name().unwrap(), "4.7. lake.mp4");
    assert_eq!(edited.path.metadata().unwrap().len(), edited.bytes);
    let result = EditableVideo::inspect(&edited.path).unwrap();
    assert_eq!(result.source.lines(), 480);
    assert_eq!(result.source.audio_codec, None);
    assert!(result.source.duration_ms.abs_diff(1_500) < 100);
    let path = edited.path.clone();
    drop(edited);
    assert!(!path.exists());

    assert!(matches!(
        run(&video, wish, true).await,
        Err(ClientError::Cancelled)
    ));
}

#[tokio::test]
async fn the_original_wins_when_nothing_is_gained() {
    let dir = tempfile::tempdir().unwrap();
    let Some(video) = clip(dir.path()) else {
        return;
    };
    // Kept as it is, only the container changes; that saves next to nothing or costs a little.
    let mut same = video.clone();
    same.source.bytes = 1;
    assert!(run(&same, Wish::default(), false).await.unwrap().is_none());
    let muted = Wish {
        sound: false,
        ..Wish::default()
    };
    assert!(run(&same, muted, false).await.unwrap().is_some());
}

#[test]
fn the_timeline_shows_what_is_there_even_without_keyframes() {
    let dir = tempfile::tempdir().unwrap();
    let Some(video) = clip(dir.path()) else {
        return;
    };
    let mut reds = Vec::new();
    video_strip(&video.path, 6, (120, 68), |i, w, h, pixels| {
        assert_eq!(pixels.len(), usize::from(w) * usize::from(h) * 4);
        assert!(w <= 120 && h <= 68);
        reds.push((i, pixels[0] > 128));
        true
    })
    .unwrap();
    assert_eq!(
        reds,
        [
            (0, true),
            (1, true),
            (2, false),
            (3, false),
            (4, false),
            (5, false)
        ]
    );
    let stop = AtomicBool::new(false);
    video_strip(&video.path, 6, (120, 68), |i, _, _, _| {
        assert!(!stop.swap(true, Ordering::Relaxed), "went on after {i}");
        false
    })
    .unwrap();
}
