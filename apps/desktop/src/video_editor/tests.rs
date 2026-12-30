use super::*;
use mumina_client_core::VideoFormat;

/// A minute from a phone, 4K at 60.
fn phone(bytes: u64) -> EditableVideo {
    EditableVideo {
        path: "a.mp4".into(),
        source: mumina_video::convert::Source {
            bytes,
            duration_ms: 60_000,
            width: 2160,
            height: 3840,
            fps_milli: 60_000,
            video_kbps: 44_800,
            audio_kbps: 192,
            video_codec: "hevc".into(),
            audio_codec: Some("aac".into()),
        },
        hdr: true,
        codec: Some(VideoFormat::Hevc),
    }
}

#[test]
fn starts_with_the_original_or_with_what_the_server_takes() {
    let video = phone(340 * MB);
    let first = |limit, smaller| first_choice(&video, limit, smaller).size;
    assert_eq!(first(None, false), Size::Original);
    assert_eq!(first(None, true), Size::Lines(1080));
    assert_eq!(first(Some(500 * MB), true), Size::Lines(1080));
    assert_eq!(first(Some(20 * MB + 5), true), Size::Under(20 * MB));
    let only_cuts = EditableVideo {
        codec: None,
        ..phone(1)
    };
    assert_eq!(first_choice(&only_cuts, None, true).size, Size::Original);
}

#[test]
fn says_what_it_comes_to() {
    let video = phone(340 * MB);
    let plan = |wish: Wish| video.plan(&wish, false).unwrap();
    let whole = plan(Wish::default());
    let (size, note) = describe(&video, &whole, true, Some(100 * MB));
    assert!(size.ends_with("sent as it is"));
    assert!(note.contains("This server takes"));

    let cut = plan(Wish {
        start_ms: 1_000,
        ..Wish::default()
    });
    assert!(describe(&video, &cut, false, None).1.contains("earlier"));

    let small = plan(Wish {
        size: Size::Lines(720),
        start_ms: 1_000,
        ..Wish::default()
    });
    let (size, note) = describe(&video, &small, false, None);
    assert!(size.contains("720 × 1280"), "{size}");
    assert_eq!(note, "HDR colours become normal ones.");
}

#[test]
fn clocks_show_tenths() {
    assert_eq!(clock(0), "0:00.0");
    assert_eq!(clock(61_249), "1:01.2");
    assert_eq!(clock(59_960), "1:00.0");
}
