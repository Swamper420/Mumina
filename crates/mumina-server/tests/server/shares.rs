//! Screen shares as the server relays them, with made-up frames: it never looks inside.

use std::time::Duration;

use bytes::Bytes;
use mumina_net::{
    NetError, STREAM_PRIORITY_VIDEO, quinn, read_stream_kind, read_video_frame, write_stream_kind,
    write_video_frame,
};
use mumina_protocol::{
    ControlMessage, MAX_VIDEO_FRAME_BYTES, PROTOCOL_VERSION, Role, ScreenShareInfo, StreamKind,
    VIDEO_STREAM_RESTART_CODE, VideoCodec, VideoFlags, VideoFrame,
};
use tokio::sync::mpsc;
use tokio::time::Instant;

use crate::accounts::clean_up;
use crate::support::{Client, Server};

const SOON: Duration = Duration::from_secs(5);
pub const SIZE: (u16, u16) = (1280, 720);

pub fn start(generation: u32, format_rev: u16, (width, height): (u16, u16)) -> ControlMessage {
    ControlMessage::StartScreenShare {
        generation,
        format_rev,
        width,
        height,
        fps: 60,
        codec: VideoCodec::H264,
        source_name: "Screen".into(),
        encoder_name: "test".into(),
        bitrate_kbps: 0,
        has_audio: true,
        codec_profile: None,
    }
}

fn picture(generation: u32, seq: u32, payload: Bytes) -> VideoFrame {
    VideoFrame {
        version: PROTOCOL_VERSION,
        codec: VideoCodec::H264,
        flags: VideoFlags::NONE,
        channel_id: 1,
        // The server knows better.
        sender_id: 999,
        generation,
        format_rev: 0,
        seq,
        width: SIZE.0,
        height: SIZE.1,
        timestamp_us: u64::from(seq) * 16_667,
        payload,
    }
}

pub fn delta(generation: u32, seq: u32) -> VideoFrame {
    picture(generation, seq, Bytes::from_static(b"delta"))
}

pub fn key(generation: u32, seq: u32) -> VideoFrame {
    VideoFrame {
        flags: VideoFlags::KEYFRAME,
        ..picture(generation, seq, Bytes::from_static(b"key"))
    }
}

pub fn sound(generation: u32, seq: u32) -> VideoFrame {
    VideoFrame {
        codec: VideoCodec::Opus,
        width: 2,
        height: 0,
        ..picture(generation, seq, Bytes::from_static(b"sound"))
    }
}

/// Send frames on a new stream.
pub async fn stream(client: &Client, kind: StreamKind, frames: &[VideoFrame]) -> quinn::SendStream {
    let mut send = client.conn.open_uni().await.expect("stream");
    let _ = send.set_priority(STREAM_PRIORITY_VIDEO);
    write_stream_kind(&mut send, kind).await.expect("kind");
    push(&mut send, frames).await;
    send
}

pub async fn push(send: &mut quinn::SendStream, frames: &[VideoFrame]) {
    for frame in frames {
        write_video_frame(send, frame).await.expect("frame");
    }
}

/// What a watcher gets, by kind of stream.
pub struct Received {
    pub pictures: mpsc::UnboundedReceiver<VideoFrame>,
    pub sounds: mpsc::UnboundedReceiver<VideoFrame>,
}

impl Received {
    fn by(client: &Client) -> Self {
        let (picture_tx, pictures) = mpsc::unbounded_channel();
        let (sound_tx, sounds) = mpsc::unbounded_channel();
        let conn = client.conn.clone();
        tokio::spawn(async move {
            while let Ok(mut recv) = conn.accept_uni().await {
                let (picture_tx, sound_tx) = (picture_tx.clone(), sound_tx.clone());
                tokio::spawn(async move {
                    let kind = read_stream_kind(&mut recv).await?;
                    while let Some(frame) = read_video_frame(&mut recv).await? {
                        assert_eq!(frame.codec.is_audio(), kind == StreamKind::ShareAudio);
                        let tx = if frame.codec.is_audio() {
                            &sound_tx
                        } else {
                            &picture_tx
                        };
                        let _ = tx.send(frame);
                    }
                    Ok::<_, NetError>(())
                });
            }
        });
        Self { pictures, sounds }
    }

    pub async fn picture(&mut self) -> VideoFrame {
        let next = tokio::time::timeout(SOON, self.pictures.recv()).await;
        next.expect("a picture in time").expect("connected")
    }

    pub async fn sound(&mut self) -> VideoFrame {
        let next = tokio::time::timeout(SOON, self.sounds.recv()).await;
        next.expect("sound in time").expect("connected")
    }

    async fn numbers(&mut self, count: usize) -> Vec<u32> {
        let mut numbers = Vec::new();
        for _ in 0..count {
            numbers.push(self.picture().await.seq);
        }
        numbers
    }
}

pub async fn join_voice(client: &mut Client) {
    let channel_id = Some(1);
    client
        .send(ControlMessage::JoinChannel { channel_id })
        .await;
    let own = client.session_id;
    client
        .peer(own, "being in voice", |p| p.channel_id == channel_id)
        .await;
}

pub async fn started(client: &mut Client) -> ScreenShareInfo {
    client
        .until("a share to start", |message| match message {
            ControlMessage::ScreenShareStarted(info) => Some(info),
            ControlMessage::ControlError { message } => panic!("{message}"),
            _ => None,
        })
        .await
}

async fn stopped(client: &mut Client) {
    client
        .until("a share to stop", |message| match message {
            ControlMessage::ScreenShareStopped { .. } => Some(()),
            _ => None,
        })
        .await;
}

async fn watch(client: &mut Client, presenter: &Client) {
    client
        .send(ControlMessage::WatchScreenShare {
            presenter_session_id: presenter.session_id,
            watch: true,
        })
        .await;
}

pub async fn keyframe_asked(client: &mut Client) {
    client
        .until("a keyframe request", |message| match message {
            ControlMessage::RequestVideoKeyframe => Some(()),
            _ => None,
        })
        .await;
}

/// `(queue_delay_ms, delivered_bytes, sample_ms)` of the next report.
async fn report(client: &mut Client, of: u32) -> (u32, u64, u32) {
    client
        .until("a report", |message| match message {
            ControlMessage::VideoUplinkReport {
                generation,
                queue_delay_ms,
                delivered_bytes,
                sample_ms,
            } if generation == of => Some((queue_delay_ms, delivered_bytes, sample_ms)),
            _ => None,
        })
        .await
}

#[tokio::test]
async fn sound_goes_on_while_pictures_restart() {
    let server = Server::start("share-sound", |_| {}).await;
    let mut ann = server.join("ann", Role::Member).await;
    let mut bob = server.join("bob", Role::Member).await;
    let mut seen = Received::by(&bob);
    join_voice(&mut ann).await;

    // Both streams overtake the message that starts the share.
    let mut sounds = stream(&ann, StreamKind::ShareAudio, &[sound(1, 0)]).await;
    let mut pictures = stream(&ann, StreamKind::VideoTrack, &[key(1, 0)]).await;
    tokio::time::sleep(Duration::from_millis(100)).await;
    ann.send(start(1, 0, SIZE)).await;
    assert!(started(&mut bob).await.has_audio);
    let early = (key(1, 0).wire_len() + sound(1, 0).wire_len()) as u64;
    let (_, delivered, _) = report(&mut ann, 1).await;
    assert_eq!(delivered, early, "nothing that was early is lost");

    watch(&mut bob, &ann).await;
    keyframe_asked(&mut ann).await;
    push(&mut pictures, &[key(1, 1), delta(1, 2)]).await;
    push(&mut sounds, &[sound(1, 1)]).await;
    let first = seen.picture().await;
    assert!(first.is_keyframe());
    assert_eq!(first.sender_id, ann.session_id);
    assert_eq!(
        seen.picture().await,
        VideoFrame {
            sender_id: ann.session_id,
            ..delta(1, 2)
        }
    );
    assert_eq!(seen.sound().await.seq, 1);

    // Reset in the middle of a large frame, as when the uplink is congested.
    let large = picture(1, 3, Bytes::from(vec![0; MAX_VIDEO_FRAME_BYTES]));
    let encoded = large.encode().unwrap();
    pictures.write_all(&encoded[..100_000]).await.unwrap();
    let _ = pictures.reset(VIDEO_STREAM_RESTART_CODE.into());
    push(&mut sounds, &[sound(1, 2)]).await;
    assert_eq!(seen.sound().await.seq, 2);
    let mut pictures = stream(&ann, StreamKind::VideoTrack, &[delta(1, 7), key(1, 8)]).await;
    assert_eq!(seen.picture().await.seq, 8, "only a keyframe can follow");

    // The watcher starts its pictures over. Its sound does not notice.
    bob.send(ControlMessage::ResyncScreenShare {
        presenter_session_id: ann.session_id,
    })
    .await;
    keyframe_asked(&mut ann).await;
    push(&mut sounds, &[sound(1, 3)]).await;
    assert_eq!(seen.sound().await.seq, 3);
    push(&mut pictures, &[delta(1, 9), key(1, 10)]).await;
    assert_eq!(seen.picture().await.seq, 10);

    // The sound ends, the share does not. A frame that is no sound does not get through there.
    push(&mut sounds, &[delta(1, 11), sound(9, 4)]).await;
    sounds.finish().unwrap();
    tokio::time::sleep(Duration::from_millis(100)).await;
    push(&mut pictures, &[delta(1, 11)]).await;
    assert_eq!(seen.picture().await.payload, "delta");
    assert!(seen.sounds.try_recv().is_err());
    // The pictures end, and the share with them.
    pictures.finish().unwrap();
    stopped(&mut bob).await;
    clean_up(server).await;
}

#[tokio::test]
async fn an_update_keeps_the_watchers_and_a_new_generation_is_another_share() {
    let server = Server::start("share-generations", |_| {}).await;
    let mut ann = server.join("ann", Role::Member).await;
    let mut bob = server.join("bob", Role::Member).await;
    let mut seen = Received::by(&bob);
    join_voice(&mut ann).await;
    ann.send(start(7, 0, SIZE)).await;
    started(&mut bob).await;
    let mut old = stream(&ann, StreamKind::VideoTrack, &[key(7, 0)]).await;
    report(&mut ann, 7).await;
    // Too late for that keyframe, and nothing moves on the screen.
    watch(&mut bob, &ann).await;
    keyframe_asked(&mut ann).await;
    push(&mut old, &[key(7, 1)]).await;
    assert_eq!(seen.picture().await.seq, 1);

    let small = |frame: VideoFrame| VideoFrame {
        format_rev: 1,
        width: 640,
        height: 360,
        ..frame
    };
    push(&mut old, &[small(key(7, 2)), small(delta(7, 3))]).await;
    ann.send(start(7, 1, (640, 360))).await;
    let updated = started(&mut bob).await;
    assert_eq!((updated.width, updated.format_rev), (640, 1));
    assert_eq!(updated.watcher_count, 1);
    push(&mut old, &[small(delta(7, 4))]).await;
    assert_eq!(seen.numbers(3).await, [2, 3, 4]);

    // Without a word about the end of the share before.
    ann.send(start(8, 0, SIZE)).await;
    stopped(&mut bob).await;
    assert_eq!(started(&mut bob).await.watcher_count, 0);
    let mut new = stream(&ann, StreamKind::VideoTrack, &[key(8, 0)]).await;
    report(&mut ann, 8).await;
    watch(&mut bob, &ann).await;
    // Leftovers of the old share, and its end, do nothing.
    push(&mut old, &[small(key(7, 5))]).await;
    old.finish().unwrap();
    keyframe_asked(&mut ann).await;
    push(&mut new, &[key(8, 1), delta(8, 2)]).await;
    for seq in [1, 2] {
        let frame = seen.picture().await;
        assert_eq!((frame.generation, frame.seq), (8, seq));
    }

    for wrong in [
        start(9, 0, (8, 720)),
        start(8, 0, (800, 600)),
        ControlMessage::StopPeerScreenShare {
            session_id: ann.session_id,
        },
    ] {
        ann.send(wrong).await;
        ann.until("a refusal", |message| match message {
            ControlMessage::ControlError { .. } => Some(()),
            _ => None,
        })
        .await;
    }
    push(&mut new, &[delta(8, 3)]).await;
    assert_eq!(seen.picture().await.seq, 3, "the share goes on");
    clean_up(server).await;
}

#[tokio::test]
async fn reports_cover_the_last_frame_and_stop_with_the_data() {
    let server = Server::start("share-reports", |_| {}).await;
    let mut ann = server.join("ann", Role::Member).await;
    join_voice(&mut ann).await;
    ann.send(start(1, 0, SIZE)).await;
    started(&mut ann).await;
    let body = Bytes::from(vec![0; 10_000]);
    let mut sent = 0;
    let mut pictures = stream(&ann, StreamKind::VideoTrack, &[]).await;
    for round in 0..3u32 {
        // A restart in between does not begin the count anew.
        let _ = pictures.reset(VIDEO_STREAM_RESTART_CODE.into());
        pictures = stream(&ann, StreamKind::VideoTrack, &[]).await;
        for i in 0..10 {
            let frame = VideoFrame {
                flags: VideoFlags::KEYFRAME,
                ..picture(1, round * 10 + i, body.clone())
            };
            sent += frame.wire_len() as u64;
            push(&mut pictures, &[frame]).await;
        }
        let last = Instant::now();
        loop {
            let (_, delivered, sample_ms) = report(&mut ann, 1).await;
            assert!((200..400).contains(&sample_ms), "{sample_ms} ms");
            assert!(delivered <= sent);
            if delivered == sent {
                break;
            }
        }
        assert!(last.elapsed() < Duration::from_millis(400));
        let more = tokio::time::timeout(Duration::from_millis(600), report(&mut ann, 1)).await;
        assert!(more.is_err(), "nothing arrived since, yet {more:?}");
    }
    clean_up(server).await;
}

#[tokio::test]
async fn a_stuck_watcher_holds_up_nobody() {
    let server = Server::start("share-stuck", |_| {}).await;
    let mut ann = server.join("ann", Role::Member).await;
    let mut bob = server.join("bob", Role::Member).await;
    let mut cat = server.join("cat", Role::Member).await;
    join_voice(&mut ann).await;
    ann.send(start(1, 0, SIZE)).await;
    started(&mut bob).await;
    started(&mut cat).await;
    // Bob watches and never reads. Cat does.
    let mut seen = Received::by(&cat);
    watch(&mut bob, &ann).await;
    keyframe_asked(&mut ann).await;
    let mut pictures = stream(&ann, StreamKind::VideoTrack, &[key(1, 0)]).await;
    report(&mut ann, 1).await;
    watch(&mut cat, &ann).await;
    keyframe_asked(&mut ann).await;
    push(&mut pictures, &[key(1, 1)]).await;
    assert_eq!(seen.picture().await.seq, 1);

    // 24 MiB, far more than Bob's connection takes.
    let body = Bytes::from(vec![0; 100_000]);
    let count = 250;
    let mut worst = Duration::ZERO;
    for seq in 2..2 + count {
        let began = Instant::now();
        push(&mut pictures, &[picture(1, seq, body.clone())]).await;
        assert_eq!(seen.picture().await.seq, seq, "no gap");
        worst = worst.max(began.elapsed());
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    assert!(worst < Duration::from_secs(1), "{worst:?}");
    // Bob's writer is still busy, so he has not asked for a keyframe at the cost of the others.
    let asked = tokio::time::timeout(Duration::from_millis(300), keyframe_asked(&mut ann)).await;
    assert!(asked.is_err(), "asked for a watcher that cannot take it");

    // He starts over and sees the present, not 24 MiB of the past.
    let mut late = Received::by(&bob);
    bob.send(ControlMessage::ResyncScreenShare {
        presenter_session_id: ann.session_id,
    })
    .await;
    keyframe_asked(&mut ann).await;
    push(&mut pictures, &[key(1, 1_000), delta(1, 1_001)]).await;
    let resumed = tokio::time::timeout(SOON, async { while late.picture().await.seq != 1_001 {} });
    resumed.await.expect("Bob is back");
    assert_eq!(seen.numbers(2).await, [1_000, 1_001]);
    clean_up(server).await;
}

#[tokio::test]
async fn a_share_far_over_the_limit_is_stopped_and_one_within_it_is_not() {
    let limit = 1_000;
    let server = Server::start("share-limit", |cfg| {
        cfg.max_screen_share_bitrate_kbps = Some(limit);
    })
    .await;
    let mut ann = server.join("ann", Role::Member).await;
    let mut bob = server.join("bob", Role::Member).await;
    let offered = ann.capabilities.max_screen_share_bitrate_kbps;
    assert_eq!(offered, Some(limit));
    for client in [&mut ann, &mut bob] {
        join_voice(client).await;
    }
    let mut greedy = start(1, 0, SIZE);
    if let ControlMessage::StartScreenShare { bitrate_kbps, .. } = &mut greedy {
        *bitrate_kbps = limit + 1;
    }
    ann.send(greedy).await;
    let refused = ann
        .until("a refusal", |message| match message {
            ControlMessage::ControlError { message } => Some(message),
            _ => None,
        })
        .await;
    assert!(refused.contains("at most 1 Mbit/s"), "{refused}");

    for client in [&mut ann, &mut bob] {
        client.send(start(2, 0, SIZE)).await;
    }
    started(&mut ann).await;
    let mut within = stream(&bob, StreamKind::VideoTrack, &[]).await;
    let mut over = stream(&ann, StreamKind::VideoTrack, &[]).await;
    // 1 Mbit/s against 40 Mbit/s for three seconds.
    for seq in 0..30 {
        push(&mut within, &[picture(2, seq, vec![0; 12_400].into())]).await;
        if write_video_frame(&mut over, &picture(2, seq, vec![0; 500_000].into()))
            .await
            .is_err()
        {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let reason = ann
        .until("the reason", |message| match message {
            ControlMessage::ControlError { message } => Some(message),
            ControlMessage::ScreenShareStopped { .. } => panic!("stopped without a reason"),
            _ => None,
        })
        .await;
    assert!(reason.contains("at most 1 Mbit/s"), "{reason}");
    stopped(&mut ann).await;
    // Bob's still runs.
    let before = report(&mut bob, 2).await.1;
    push(&mut within, &[picture(2, 30, vec![0; 12_400].into())]).await;
    while report(&mut bob, 2).await.1 <= before {}
    clean_up(server).await;
}
