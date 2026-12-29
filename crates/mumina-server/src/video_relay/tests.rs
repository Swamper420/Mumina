use std::time::Duration;

use mumina_protocol::PROTOCOL_VERSION;

use super::*;

const FEED: u64 = 6;

fn info() -> ScreenShareInfo {
    ScreenShareInfo {
        session_id: 1,
        channel_id: 3,
        codec: VideoCodec::H264,
        generation: 9,
        format_rev: 4,
        width: 1280,
        height: 720,
        fps: 60,
        source_name: "Screen".into(),
        watcher_count: 0,
        encoder_name: String::new(),
        bitrate_kbps: 0,
        has_audio: true,
        codec_profile: None,
    }
}

fn relay() -> (ShareRelay, mpsc::Receiver<ControlMessage>) {
    let (tx, rx) = mpsc::channel(16);
    (ShareRelay::new(&info(), tx, None), rx)
}

fn picture(seq: u32, keyframe: bool) -> VideoFrameHeader {
    VideoFrameHeader {
        version: PROTOCOL_VERSION,
        codec: VideoCodec::H264,
        flags: if keyframe {
            VideoFlags::KEYFRAME
        } else {
            VideoFlags::NONE
        },
        channel_id: 3,
        sender_id: 1,
        generation: 9,
        format_rev: 4,
        seq,
        width: 1280,
        height: 720,
        timestamp_us: u64::from(seq) * 16_667,
        payload_len: 10,
    }
}

fn sound(seq: u32) -> VideoFrameHeader {
    VideoFrameHeader {
        codec: VideoCodec::Opus,
        width: 2,
        height: 0,
        ..picture(seq, false)
    }
}

fn send(relay: &ShareRelay, header: &VideoFrameHeader, stream: u64) -> bool {
    let admitted = relay.admit_picture(header, stream);
    if admitted {
        relay.forward_picture(header, stream, &Bytes::from(header.seq.to_string()));
    }
    admitted
}

/// The frames that wait, without the keyframe requests in between.
async fn received(queue: &PictureQueue) -> Vec<String> {
    let mut frames = Vec::new();
    while let Ok(Some(next)) = tokio::time::timeout(Duration::from_millis(5), queue.next()).await {
        if let Next::Frame(frame) = next {
            frames.push(String::from_utf8(frame.to_vec()).unwrap());
        }
    }
    frames
}

#[test]
fn frames_that_do_not_belong_to_the_share_are_refused() {
    let (relay, _rx) = relay();
    let good = picture(1, true);
    assert!(relay.admit_picture(&good, FEED));
    let wrong = [
        VideoFrameHeader {
            generation: 8,
            ..good
        },
        VideoFrameHeader {
            channel_id: 4,
            ..good
        },
        VideoFrameHeader {
            codec: VideoCodec::Opus,
            ..good
        },
        VideoFrameHeader {
            payload_len: 0,
            ..good
        },
        VideoFrameHeader { width: 0, ..good },
        VideoFrameHeader {
            height: 9_000,
            ..good
        },
        // Not the size that was announced for this revision.
        VideoFrameHeader {
            width: 1920,
            ..good
        },
    ];
    for header in wrong {
        assert!(!relay.admit_picture(&header, FEED), "{header:?}");
    }
    assert!(!relay.admit_picture(&good, FEED - 4), "a stream it left");

    let good = sound(1);
    assert!(relay.admit_sound(&good, FEED + 4));
    let wrong = [
        VideoFrameHeader {
            generation: 10,
            ..good
        },
        VideoFrameHeader {
            channel_id: 4,
            ..good
        },
        VideoFrameHeader {
            codec: VideoCodec::H264,
            ..good
        },
        VideoFrameHeader {
            payload_len: 0,
            ..good
        },
        VideoFrameHeader {
            payload_len: MAX_SOUND_PACKET_BYTES + 1,
            ..good
        },
        VideoFrameHeader { width: 3, ..good },
        VideoFrameHeader {
            height: 720,
            ..good
        },
    ];
    for header in wrong {
        assert!(!relay.admit_sound(&header, FEED + 4), "{header:?}");
    }
    assert!(!relay.admit_sound(&good, FEED), "a stream it left");

    let silent = ScreenShareInfo {
        has_audio: false,
        ..info()
    };
    relay.update(&silent).unwrap();
    assert!(
        !relay.admit_sound(&good, FEED + 4),
        "announced without sound"
    );
    relay.close();
    assert!(!relay.admit_picture(&picture(2, true), FEED));
}

#[tokio::test]
async fn a_new_size_may_come_before_its_announcement_or_after() {
    let larger = |seq, keyframe| VideoFrameHeader {
        format_rev: 5,
        width: 1920,
        height: 1080,
        ..picture(seq, keyframe)
    };
    let announced = ScreenShareInfo {
        format_rev: 5,
        width: 1920,
        height: 1080,
        ..info()
    };
    for announced_first in [false, true] {
        let (relay, _rx) = relay();
        let (queue, _sound) = relay.watch(2);
        assert!(send(&relay, &picture(1, true), FEED));
        if announced_first {
            relay.update(&announced).unwrap();
        }
        assert!(send(&relay, &picture(2, false), FEED), "still on its way");
        assert!(!send(&relay, &larger(3, false), FEED), "needs a keyframe");
        assert!(send(&relay, &larger(3, true), FEED));
        relay.update(&announced).unwrap();
        assert!(send(&relay, &larger(4, false), FEED));
        assert!(!send(&relay, &picture(5, true), FEED), "no way back");
        assert_eq!(received(&queue).await, ["1", "2", "3", "4"]);
        assert_eq!(relay.watcher_count(), 1);

        assert!(relay.update(&info()).is_err(), "an older revision");
        let odd = ScreenShareInfo {
            width: 800,
            ..announced.clone()
        };
        assert!(relay.update(&odd).is_err(), "another size, same revision");
    }
}

#[tokio::test]
async fn a_restarted_stream_resumes_at_its_keyframe_and_sound_goes_on() {
    let (relay, mut presenter) = relay();
    let (queue, sounds) = relay.watch(2);
    assert!(send(&relay, &picture(1, true), FEED));
    // The presenter gives up on a stream. A frame of the broken chain gets into the next one.
    assert!(send(&relay, &picture(4, false), FEED + 4));
    assert!(send(&relay, &picture(5, false), FEED + 4));
    assert!(!send(&relay, &picture(2, false), FEED));
    assert!(!relay.is_fed_by(FEED) && relay.is_fed_by(FEED + 4));
    relay.forward_sound(&sound(7), &Bytes::from_static(b"sound"));
    assert_eq!(received(&queue).await, ["1"]);
    relay.request_keyframe_for(&queue);
    assert_eq!(
        presenter.try_recv(),
        Ok(ControlMessage::RequestVideoKeyframe)
    );
    assert!(send(&relay, &picture(6, true), FEED + 4));
    assert!(send(&relay, &picture(7, false), FEED + 4));
    assert_eq!(received(&queue).await, ["6", "7"]);
    assert_eq!(sounds.next().await.unwrap(), "sound");
}

#[tokio::test]
async fn one_watcher_starting_over_changes_nothing_for_the_others() {
    let (relay, mut presenter) = relay();
    let (ann, ann_sound) = relay.watch(2);
    let (bob, _bob_sound) = relay.watch(3);
    assert!(send(&relay, &picture(1, true), FEED));
    let ann_again = relay.resync(2).expect("ann is watching");
    assert_eq!(ann.next().await, None, "her old stream ends");
    assert!(relay.resync(9).is_none());
    assert_eq!(relay.watcher_count(), 2);
    assert!(send(&relay, &picture(2, false), FEED));
    relay.arrived(500);
    relay.forward_sound(&sound(1), &Bytes::from_static(b"sound"));
    assert_eq!(ann_sound.next().await.unwrap(), "sound");
    assert!(send(&relay, &picture(3, true), FEED));
    assert_eq!(received(&ann_again).await, ["3"]);
    assert_eq!(received(&bob).await, ["1", "2", "3"]);

    // Her trouble is not in the presenter's report.
    assert!(!relay.report());
    let Ok(ControlMessage::VideoUplinkReport {
        generation,
        queue_delay_ms,
        delivered_bytes,
        ..
    }) = presenter.try_recv()
    else {
        panic!("no report");
    };
    assert_eq!((generation, delivered_bytes), (9, 500));
    assert!(queue_delay_ms < 50, "{queue_delay_ms}");
    assert!(!relay.report());
    assert!(presenter.try_recv().is_err(), "nothing arrived since");

    assert!(relay.unwatch(2) && !relay.unwatch(2));
    assert_eq!(ann_again.next().await, None);
    assert_eq!(ann_sound.next().await, None);
    relay.close();
    assert_eq!(bob.next().await, None);
}
