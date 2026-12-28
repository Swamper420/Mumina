use super::*;
use bytes::Bytes;
use mumina_protocol::PROTOCOL_VERSION;

fn frame(seq: u32, key: bool) -> VideoFrame {
    VideoFrame {
        version: PROTOCOL_VERSION,
        codec: VideoCodec::JpegTiles,
        flags: if key {
            VideoFlags::KEYFRAME
        } else {
            VideoFlags::NONE
        },
        channel_id: 1,
        sender_id: 7,
        seq,
        width: 64,
        height: 64,
        timestamp_ms: seq * 16,
        payload: Bytes::from_static(b"x"),
    }
}

fn rx(stream_id: u64, f: VideoFrame) -> ReceivedVideoFrame {
    ReceivedVideoFrame {
        stream_id,
        arrived: Instant::now(),
        frame: f,
    }
}

#[tokio::test]
async fn chain_validation_drops_until_keyframe_and_ignores_stale_streams() {
    let hub = VideoSinkHub::new();
    hub.open_sink(7, false);
    // Delta before any keyframe is dropped.
    hub.push_remote(rx(1, frame(0, false)));
    hub.push_remote(rx(1, frame(1, true)));
    hub.push_remote(rx(1, frame(2, false)));
    // Gap (seq 4 after 2) breaks the chain.
    hub.push_remote(rx(1, frame(4, false)));
    let VideoPull::Encoded(frames) = hub
        .pull(7, VideoPullMode::Encoded, 0, Duration::from_millis(50))
        .await
    else {
        panic!("expected frames");
    };
    assert_eq!(frames.iter().map(|f| f.seq).collect::<Vec<_>>(), vec![1, 2]);

    // A resync stream (id 2) starts at a keyframe; late frames from stream 1 are ignored.
    hub.push_remote(rx(2, frame(10, true)));
    hub.push_remote(rx(1, frame(5, false)));
    hub.push_remote(rx(2, frame(11, false)));
    let VideoPull::Encoded(frames) = hub
        .pull(7, VideoPullMode::Encoded, 0, Duration::from_millis(50))
        .await
    else {
        panic!("expected frames");
    };
    assert_eq!(
        frames.iter().map(|f| f.seq).collect::<Vec<_>>(),
        vec![10, 11]
    );

    // Nothing pending -> Empty; unknown presenter -> Gone.
    assert!(matches!(
        hub.pull(7, VideoPullMode::Encoded, 0, Duration::from_millis(20))
            .await,
        VideoPull::Empty
    ));
    assert!(matches!(
        hub.pull(9, VideoPullMode::Encoded, 0, Duration::from_millis(20))
            .await,
        VideoPull::Gone
    ));
    let telemetry = hub.telemetry();
    assert_eq!(telemetry.len(), 1);
    assert_eq!(telemetry[0].dropped_frames, 2);
}

#[tokio::test]
async fn pull_wakes_when_a_frame_arrives() {
    let hub = VideoSinkHub::new();
    hub.open_sink(7, false);
    let hub2 = Arc::clone(&hub);
    let waiter = tokio::spawn(async move {
        hub2.pull(7, VideoPullMode::Encoded, 0, Duration::from_secs(5))
            .await
    });
    tokio::time::sleep(Duration::from_millis(50)).await;
    hub.push_remote(rx(1, frame(0, true)));
    let got = tokio::time::timeout(Duration::from_secs(1), waiter)
        .await
        .expect("woke")
        .expect("join");
    assert!(matches!(got, VideoPull::Encoded(ref f) if f.len() == 1));
    let bytes = got.to_bytes();
    assert_eq!(bytes[0], PULL_KIND_ENCODED);
    assert_eq!(u16::from_be_bytes([bytes[2], bytes[3]]), 1);
}
