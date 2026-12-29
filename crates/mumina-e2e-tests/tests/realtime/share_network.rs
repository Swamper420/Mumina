//! The upload test and a running share over a network that is slower than loopback.

use std::time::{Duration, Instant};

use mumina_client_core::share::{SourceState, TestState, ViewerProblem};
use mumina_client_core::{
    ClientController, ClientSnapshot, Quality, Resolution, ShareAudioRequest, VideoPull,
    VideoPullMode,
};
use mumina_video::{
    CapturedFrame, PixelFormat, ScreenCapturer, ScreenSource, ScreenSourceKind, VideoError,
};

use super::screen_sharing::{
    TestServer, connect_client, ffmpeg_available, start_server, wait_for_snapshot,
};
use super::shaper::{Link, Shaper};

const MBIT: u64 = 1_000_000;

/// Coloured squares under fine noise, all of it new in every picture. An encoder can spend any
/// bitrate on it.
struct Noise {
    width: u32,
    height: u32,
    fps: u8,
    pictures: Vec<Vec<u8>>,
    count: usize,
    next: Instant,
}

impl Noise {
    fn new(width: u32, height: u32, fps: u8) -> Self {
        let mut random = 0x1234_5678_9ABC_DEF1u64;
        let mut next = move || {
            random ^= random << 13;
            random ^= random >> 7;
            random ^= random << 17;
            random
        };
        let mut picture = || {
            let across = (width / 32 + 1) as usize;
            let squares: Vec<u8> = (0..across * (height as usize / 32 + 1))
                .map(|_| (next() % 190) as u8)
                .collect();
            let mut rgb = Vec::with_capacity((width * height * 3) as usize);
            for y in 0..height as usize {
                for x in 0..width as usize {
                    let shade = squares[y / 32 * across + x / 32] + (next() % 24) as u8;
                    rgb.extend([shade, shade / 2 + 40, 230 - shade]);
                }
            }
            rgb
        };
        Self {
            width,
            height,
            fps,
            pictures: (0..6).map(|_| picture()).collect(),
            count: 0,
            next: Instant::now(),
        }
    }
}

impl ScreenCapturer for Noise {
    fn source_info(&self) -> ScreenSource {
        ScreenSource {
            id: "synthetic:noise".into(),
            name: "Noise".into(),
            width: self.width,
            height: self.height,
            is_primary: false,
            kind: ScreenSourceKind::Synthetic,
            refresh_hz: Some(self.fps.into()),
        }
    }

    fn next_frame(&mut self, _timeout: Duration) -> Result<Option<CapturedFrame>, VideoError> {
        std::thread::sleep(self.next.saturating_duration_since(Instant::now()));
        self.next = Instant::now() + Duration::from_secs(1) / u32::from(self.fps);
        self.count += 1;
        Ok(Some(CapturedFrame::cpu(
            self.width,
            self.height,
            self.width as usize * 3,
            PixelFormat::Rgb24,
            self.pictures[self.count % self.pictures.len()].clone(),
        )))
    }
}

/// A server whose clients come through a shaped link.
async fn behind(tag: &str, up: Link) -> (TestServer, Shaper) {
    // `RUST_LOG=mumina_client_core::share=debug` shows what a test did.
    let _ = tracing_subscriber::fmt()
        .with_env_filter(tracing_subscriber::EnvFilter::from_default_env())
        .with_test_writer()
        .try_init();
    let server = start_server(tag).await;
    let down = Link {
        delay: up.delay,
        ..Link::fast()
    };
    let shaper = Shaper::start(server.addr, up, down).await;
    (server, shaper)
}

async fn join_first_channel(client: &ClientController) {
    let channel = client.snapshot().await.channels[0].id;
    client.join_channel(Some(channel)).await.expect("join");
    wait_for_snapshot(client, Duration::from_secs(5), |s| {
        s.current_channel_id == Some(channel)
    })
    .await;
}

async fn finished_test(client: &ClientController) -> TestState {
    let deadline = Instant::now() + Duration::from_secs(14);
    loop {
        let test = client.share_setup().await.test;
        if !matches!(test, TestState::Running { .. }) {
            return test;
        }
        assert!(Instant::now() < deadline, "the test does not end: {test:?}");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

/// Measure a link of `mbit`, and check the result against what it carries.
async fn measures(tag: &str, mbit: u64, change: impl FnOnce(&mut Link)) {
    let mut link = Link::rate(mbit * MBIT);
    change(&mut link);
    let (server, shaper) = behind(tag, link).await;
    let (ann, _, _) = connect_client(server.at(shaper.addr), tag, "Ann", |_| {}).await;
    let begun = Instant::now();
    let setup = ann.open_share_setup(true).await;
    assert!(matches!(setup.test, TestState::Running { .. }), "{setup:?}");
    let test = finished_test(&ann).await;
    let took = begun.elapsed();
    let TestState::Ready { upload_kbps, .. } = test else {
        panic!("{mbit} Mbit/s: {test:?} after {took:?}");
    };
    println!("{tag}: {mbit} Mbit/s measured as {upload_kbps} kbit/s in {took:?}");
    assert!(took < Duration::from_secs(10), "{took:?}");
    let offered = mbit * 1_000;
    assert!(u64::from(upload_kbps) <= offered * 105 / 100, "too high");
    // QUIC, UDP and IP take 5% of the link, and a careful result may be 15% below the rest.
    assert!(u64::from(upload_kbps) >= offered * 80 / 100, "too low");
    ann.disconnect().await;
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn the_upload_test_measures_a_slow_link() {
    measures("up-5", 5, |_| {}).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn the_upload_test_measures_a_link_with_delay_jitter_and_loss() {
    measures("up-15", 15, |link| {
        link.delay = Duration::from_millis(25);
        link.jitter = Duration::from_millis(8);
        link.loss = 3;
    })
    .await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
#[ignore = "a rate of the acceptance plan, for a quiet computer"]
async fn upload_of_1_mbit() {
    measures("up-1", 1, |_| {}).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
#[ignore = "a rate of the acceptance plan, for a quiet computer"]
async fn upload_of_10_mbit() {
    measures("up-10", 10, |_| {}).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
#[ignore = "a rate of the acceptance plan, for a quiet computer"]
async fn upload_of_25_mbit() {
    measures("up-25", 25, |_| {}).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
#[ignore = "a rate of the acceptance plan, for a quiet computer"]
async fn upload_of_50_mbit() {
    measures("up-50", 50, |_| {}).await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
#[ignore = "a rate of the acceptance plan, for a quiet computer"]
async fn upload_of_65_mbit() {
    measures("up-65", 65, |_| {}).await;
}

/// The link is slow for a while and then as fast as before.
#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "takes a minute"]
async fn a_share_recovers_to_the_selected_quality() {
    if !ffmpeg_available() {
        return;
    }
    let (server, shaper) = behind("recover", Link::rate(20 * MBIT)).await;
    let quality = Quality::new(Resolution::P720, 30);
    let (ann, ann_id, _) = connect_client(server.at(shaper.addr), "recover-ann", "Ann", |s| {
        s.set_screen_share_quality(quality);
    })
    .await;
    join_first_channel(&ann).await;
    ann.start_screen_share_with_capturer(Box::new(Noise::new(1280, 720, 30)), None)
        .await
        .expect("share");
    let _ = ann_id;
    let status = async || ann.snapshot().await.local_share_status.expect("still on");
    tokio::time::sleep(Duration::from_secs(3)).await;
    shaper.set_up(Link::rate(quality.video_bps().unwrap() / 2));
    tokio::time::sleep(Duration::from_secs(8)).await;
    assert!(status().await.reduced.is_some());
    shaper.set_up(Link::rate(20 * MBIT));
    let begun = Instant::now();
    let (mut changes, mut last) = (0, status().await);
    while begun.elapsed() < Duration::from_secs(100) {
        let now = status().await;
        if (now.height, now.fps) != (last.height, last.fps) {
            changes += 1;
            println!("{:?}: {now:?}", begun.elapsed());
        }
        last = now;
        if last.reduced.is_none() {
            break;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let took = begun.elapsed();
    println!("back after {took:?} in {changes} steps");
    assert_eq!((last.width, last.height, last.fps), (1280, 720, 30));
    assert!(took >= Duration::from_secs(10), "too eager: {took:?}");
    ann.disconnect().await;
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 3)]
async fn a_cancelled_test_shares_nothing_and_the_prepared_share_keeps_its_budget() {
    if !ffmpeg_available() {
        return;
    }
    let (server, shaper) = behind("prepared", Link::rate(12 * MBIT)).await;
    let (ann, ann_id, _) = connect_client(server.at(shaper.addr), "prepared-ann", "Ann", |s| {
        s.set_screen_share_quality(Quality::new(Resolution::P720, 30));
    })
    .await;
    let (bob, _, _) = connect_client(&server, "prepared-bob", "Bob", |_| {}).await;
    join_first_channel(&ann).await;

    ann.open_share_setup(false).await;
    tokio::time::sleep(Duration::from_millis(800)).await;
    ann.cancel_share_test().await;
    assert_eq!(ann.share_setup().await.test, TestState::Needed);
    let no_sound = || ShareAudioRequest {
        enabled: false,
        app_id: None,
    };
    assert!(ann.start_prepared_share(no_sound()).await.is_err());
    assert!(bob.snapshot().await.active_screen_shares.is_empty());

    // The server wants a moment between two tests, and says so.
    tokio::time::sleep(Duration::from_millis(3_200)).await;
    ann.start_share_test().await;
    ann.set_share_source(Some("synthetic:test".into())).await;
    let test = finished_test(&ann).await;
    assert!(matches!(test, TestState::Ready { .. }), "{test:?}");
    let deadline = Instant::now() + Duration::from_secs(20);
    let setup = loop {
        let setup = ann.share_setup().await;
        if setup.source != SourceState::Checking {
            break setup;
        }
        assert!(Instant::now() < deadline);
        tokio::time::sleep(Duration::from_millis(50)).await;
    };
    assert!(setup.can_start(), "{setup:?}");
    assert_eq!(setup.selected, Some(Quality::new(Resolution::P720, 30)));
    let shared = ann.start_prepared_share(no_sound()).await.expect("share");
    let status = shared.local_share_status.expect("status");
    assert_eq!((status.width, status.height), (1280, 720));
    assert!(!ann.share_setup().await.open);
    wait_for_snapshot(&bob, Duration::from_secs(5), |s: &ClientSnapshot| {
        s.active_screen_shares
            .iter()
            .any(|s| s.session_id == ann_id)
    })
    .await;

    // The next time there is nothing to wait for.
    let again = ann.open_share_setup(false).await;
    assert!(
        matches!(again.test, TestState::Ready { reused: true, .. }),
        "{again:?}"
    );
    for client in [&ann, &bob] {
        client.disconnect().await;
    }
    server.stop().await;
}

/// Watches like a window does. Returns what it has seen until `until`.
async fn watch_until(bob: &ClientController, presenter: u16, until: Instant) -> (usize, Duration) {
    let (mut pictures, mut gap, mut last) = (0, Duration::ZERO, Instant::now());
    while Instant::now() < until {
        let pull = bob
            .pull_video(
                presenter,
                VideoPullMode::Encoded,
                0,
                Duration::from_millis(100),
            )
            .await;
        if let VideoPull::Encoded(frames) = pull {
            pictures += frames.len();
            gap = gap.max(last.elapsed());
            last = Instant::now();
        }
    }
    (pictures, gap.max(last.elapsed()))
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_share_follows_the_link_down_and_stays_within_its_budget() {
    if !ffmpeg_available() {
        return;
    }
    let (server, shaper) = behind("adapt", Link::rate(20 * MBIT)).await;
    let quality = Quality::new(Resolution::P720, 30);
    let (ann, ann_id, _) = connect_client(server.at(shaper.addr), "adapt-ann", "Ann", |s| {
        s.set_screen_share_quality(quality);
    })
    .await;
    let (bob, _, _) = connect_client(&server, "adapt-bob", "Bob", |_| {}).await;
    join_first_channel(&ann).await;
    ann.start_screen_share_with_capturer(Box::new(Noise::new(1280, 720, 30)), None)
        .await
        .expect("share");
    wait_for_snapshot(&bob, Duration::from_secs(5), |s: &ClientSnapshot| {
        s.active_screen_shares
            .iter()
            .any(|s| s.session_id == ann_id)
    })
    .await;
    bob.watch_screen_share(ann_id, true).await.expect("watch");

    let begun = Instant::now();
    let (pictures, gap) = watch_until(&bob, ann_id, begun + Duration::from_secs(6)).await;
    let wanted = quality.video_bps().unwrap();
    let busiest = shaper.busiest_second_up(begun);
    println!("full: {pictures} pictures, longest gap {gap:?}, busiest second {busiest} bit/s");
    assert!(pictures >= 130, "{pictures}");
    // The budget has 5% on top of the video, and the packets have headers.
    assert!(busiest <= wanted * 115 / 100, "{busiest} of {wanted}");
    assert!(busiest >= wanted * 70 / 100, "{busiest} of {wanted}");
    assert_eq!(
        ann.snapshot().await.local_share_status.unwrap().reduced,
        None
    );

    // The link loses most of its rate.
    shaper.set_up(Link::rate(wanted / 3));
    let begun = Instant::now();
    watch_until(&bob, ann_id, begun + Duration::from_secs(6)).await;
    let (pictures, gap) = watch_until(&bob, ann_id, begun + Duration::from_secs(12)).await;
    let status = ann.snapshot().await.local_share_status.expect("still on");
    println!("slow: {pictures} pictures, longest gap {gap:?}, {status:?}");
    assert!(status.reduced.is_some());
    assert!(
        u64::from(status.video_kbps) * 1_000 < wanted / 3,
        "{status:?}"
    );
    assert!(pictures >= 60, "{pictures}");
    assert!(gap < Duration::from_millis(1_200), "{gap:?}");
    for client in [&ann, &bob] {
        client.disconnect().await;
    }
    server.stop().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn a_slow_viewer_is_told_and_does_not_hold_up_the_others() {
    if !ffmpeg_available() {
        return;
    }
    let (server, slow) = behind("viewers", Link::fast()).await;
    let quality = Quality::new(Resolution::P720, 30);
    let (ann, ann_id, _) = connect_client(&server, "viewers-ann", "Ann", |s| {
        s.set_screen_share_quality(quality);
    })
    .await;
    let (bob, _, _) = connect_client(&server, "viewers-bob", "Bob", |_| {}).await;
    let (cat, _, _) = connect_client(server.at(slow.addr), "viewers-cat", "Cat", |_| {}).await;
    join_first_channel(&ann).await;
    ann.start_screen_share_with_capturer(Box::new(Noise::new(1280, 720, 30)), None)
        .await
        .expect("share");
    for viewer in [&bob, &cat] {
        wait_for_snapshot(viewer, Duration::from_secs(5), |s: &ClientSnapshot| {
            s.active_screen_shares
                .iter()
                .any(|s| s.session_id == ann_id)
        })
        .await;
        viewer
            .watch_screen_share(ann_id, true)
            .await
            .expect("watch");
    }
    slow.set_down(Link::rate(quality.video_bps().unwrap() / 4));
    let until = Instant::now() + Duration::from_secs(12);
    let ((pictures, gap), _) = tokio::join!(
        watch_until(&bob, ann_id, until),
        watch_until(&cat, ann_id, until)
    );
    println!("next to a slow viewer: {pictures} pictures, longest gap {gap:?}");
    assert!(pictures >= 300, "{pictures}");
    assert!(gap < Duration::from_millis(500), "{gap:?}");
    assert_eq!(
        ann.snapshot().await.local_share_status.unwrap().reduced,
        None
    );
    let told = |hub: &ClientController| hub.video_hub().telemetry()[0].problem.clone();
    assert_eq!(told(&cat), Some(ViewerProblem::SlowDownload));
    assert_eq!(told(&bob), None);
    for client in [&ann, &bob, &cat] {
        client.disconnect().await;
    }
    server.stop().await;
}
