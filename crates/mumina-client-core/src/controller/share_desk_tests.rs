use mumina_video::{ScreenSource, ScreenSourceKind};

use super::*;
use crate::share::Resolution::{P720, P1080};
use crate::share::device::Speeds;
use crate::share::eligible::Source;
use crate::share::quality::required_bps;

fn path(route: &str) -> NetPath {
    NetPath {
        session: Weak::new(),
        server: [1; 32],
        endpoint: "192.0.2.1:7474".into(),
        route: Some(route.into()),
    }
}

fn screen() -> Checked {
    Checked {
        id: None,
        info: ScreenSource {
            id: "screen".into(),
            name: "Screen".into(),
            width: 1920,
            height: 1080,
            is_primary: true,
            kind: ScreenSourceKind::Monitor,
            refresh_hz: Some(60),
        },
        source: Source {
            width: 1920,
            height: 1080,
            refresh_hz: Some(60),
            capture_fps: None,
        },
        speeds: Speeds::unlimited(),
        capturer: None,
    }
}

struct Dialog {
    desk: ShareDesk,
    _dir: tempfile::TempDir,
}

fn dialog() -> Dialog {
    let dir = tempfile::tempdir().expect("dir");
    let desk = ShareDesk::new(
        broadcast::channel(64).0,
        dir.path().join(crate::share::results::FILE_NAME),
    );
    Dialog { desk, _dir: dir }
}

const FULL_HD: Quality = Quality::new(P1080, 60);

fn ready(dialog: &Dialog) {
    let desk = &dialog.desk;
    desk.open(true, FULL_HD);
    assert!(desk.set_path(Some(path("home")), None));
    let (turn, _) = desk.begin_test().expect("test");
    desk.end_test(turn, &path("home"), Ok(20_000_000));
    let turn = desk.begin_source(None, SourceState::Checking);
    desk.source_checked(turn, Ok(screen()));
    assert!(desk.view().can_start(), "{:?}", desk.view());
}

#[test]
fn nothing_is_offered_before_test_and_source_are_done() {
    let dialog = dialog();
    let desk = &dialog.desk;
    desk.open(true, FULL_HD);
    assert!(matches!(
        desk.view().test,
        TestState::Failed {
            reason: TestFailure::NotConnected,
            ..
        }
    ));
    desk.set_path(Some(path("home")), None);
    assert_eq!(desk.view().test, TestState::Needed);
    let (turn, _) = desk.begin_test().expect("test");
    assert!(desk.begin_test().is_none(), "one at a time");
    let source = desk.begin_source(None, SourceState::Checking);
    desk.source_checked(source, Ok(screen()));
    assert!(desk.view().choices.is_empty());
    assert!(desk.take_ready(true).is_err());
    desk.end_test(turn, &path("home"), Ok(20_000_000));
    let view = desk.view();
    assert_eq!(view.selected, Some(FULL_HD));
    assert!(desk.take_ready(true).is_ok());
}

#[test]
fn a_failure_offers_no_preset() {
    let dialog = dialog();
    let desk = &dialog.desk;
    ready(&dialog);
    let (turn, _) = desk.begin_test().expect("retest");
    desk.end_test(
        turn,
        &path("home"),
        Err(TestError {
            reason: TestFailure::ServerBusy,
            retry_after: Duration::from_secs(4),
        }),
    );
    let view = desk.view();
    assert_eq!(
        view.test,
        TestState::Failed {
            reason: TestFailure::ServerBusy,
            retry_after_secs: 4
        }
    );
    assert!(view.choices.is_empty() && !view.can_start());
}

#[test]
fn cancelling_a_retest_keeps_the_result_from_before() {
    let dialog = dialog();
    let desk = &dialog.desk;
    ready(&dialog);
    let (turn, _) = desk.begin_test().expect("retest");
    assert!(!desk.view().can_start());
    desk.cancel_test();
    assert!(desk.view().can_start());
    // The task had just finished when it was cancelled.
    desk.end_test(turn, &path("home"), Ok(900_000));
    desk.test_progress(turn, 50, 1);
    assert!(desk.view().choices.iter().any(|c| c.quality == FULL_HD));
}

#[test]
fn a_slower_retest_counts_and_is_remembered() {
    let dialog = dialog();
    let desk = &dialog.desk;
    ready(&dialog);
    let (turn, _) = desk.begin_test().expect("retest");
    desk.end_test(turn, &path("home"), Ok(10_000_000));
    assert_eq!(desk.view().selected, Some(Quality::new(P720, 60)));
    desk.close();
    desk.open(true, FULL_HD);
    assert!(!desk.set_path(Some(path("home")), None), "known");
    assert!(matches!(
        desk.view().test,
        TestState::Ready {
            upload_kbps: 10_000,
            reused: true,
            ..
        }
    ));
}

#[test]
fn another_network_needs_another_test() {
    let dialog = dialog();
    let desk = &dialog.desk;
    ready(&dialog);
    assert!(desk.set_path(Some(path("vpn")), None));
    assert!(!desk.view().can_start());
    assert_eq!(desk.view().test, TestState::Needed);
    assert!(!desk.set_path(Some(path("home")), None), "and back again");
    assert!(desk.view().can_start());
    desk.set_path(None, None);
    assert!(!desk.view().can_start());
}

#[test]
fn an_unknown_network_lasts_as_long_as_the_connection() {
    let mut unknown = path("");
    unknown.route = None;
    assert!(unknown.is_same(&unknown.clone()));
    let dialog = dialog();
    assert!(dialog.desk.stored(&unknown).is_none());
}

#[test]
fn late_answers_for_another_source_or_dialog_are_dropped() {
    let dialog = dialog();
    let desk = &dialog.desk;
    ready(&dialog);
    let old = desk.begin_source(None, SourceState::Checking);
    let new = desk.begin_source(None, SourceState::Checking);
    desk.source_checked(old, Ok(screen()));
    assert_eq!(desk.view().source, SourceState::Checking);
    desk.source_checked(new, Err("gone".into()));
    assert!(matches!(desk.view().source, SourceState::Failed { .. }));
    let turn = desk.begin_source(None, SourceState::Checking);
    desk.close();
    desk.source_checked(turn, Ok(screen()));
    assert_eq!(desk.view(), ShareSetup::default());
}

#[test]
fn server_cap_and_sound_change_the_list_while_it_is_open() {
    let dialog = dialog();
    let desk = &dialog.desk;
    ready(&dialog);
    let count = || desk.view().choices.len();
    let all = count();
    // Room for 720p at 30 fps, but not with sound.
    let silent = required_bps(Quality::new(P720, 30).video_bps().unwrap(), false);
    let limit = u32::try_from(silent / 1_000 + 1).unwrap();
    desk.set_path(Some(path("home")), Some(limit));
    let capped = count();
    assert!(capped < all);
    desk.set_sound(false);
    assert!(count() > capped, "sound needs its share");
    desk.set_path(Some(path("home")), Some(100));
    assert_eq!(count(), 0);
    assert!(desk.take_ready(false).is_err());
}

#[test]
fn a_picked_quality_stays_while_it_is_possible() {
    let dialog = dialog();
    let desk = &dialog.desk;
    ready(&dialog);
    let low = Quality::new(P720, 30);
    desk.select(low);
    assert_eq!(desk.view().selected, Some(low));
    desk.set_sound(false);
    assert_eq!(desk.view().selected, Some(low));
    desk.select(Quality::new(crate::share::Resolution::P2160, 60));
    let selected = desk.view().selected;
    assert_eq!(selected, Some(FULL_HD), "not offered, so not selected");
}
