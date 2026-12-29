//! Long queues: opening at the current song, coming back to it, and moving songs by hand.
use super::*;

/// Room for a dozen rows, with the current song's picture next to them.
const ROOMY: (u32, u32) = (1000, 800);
/// Where the list is at that size, and a place across it.
const TOP: f32 = 137.;
const BOTTOM: f32 = 721.;
const X: f32 = 420.;
const ROW: f32 = 46.;
/// Both captions around a current song that is the first.
const CAPTIONS: f32 = 46.;
const FIRST_ID: u64 = 1000;

/// Middle of row `n` of a queue that plays its first song and is not scrolled.
fn row_y(n: usize) -> f32 {
    TOP + CAPTIONS + (n as f32 + 0.5) * ROW
}

fn queue(songs: usize) -> Stage {
    Stage::desktop(move || Player::new(songs, 0), ROOMY)
}

impl Stage {
    /// Pick up the song at `y` and move far enough to be dragging it.
    fn grab(&self, x: f32, y: f32) {
        self.press(x, y);
        self.hover(x, y + 5.);
        self.hover(x, y + 10.);
    }

    fn first(&self) -> usize {
        self.player.on_screen(0).start
    }

    /// The only request sent: songs moved, and the place they went to.
    fn moved(&mut self) -> Option<(Vec<u64>, usize)> {
        let sent = self.player.sent();
        assert!(sent.len() <= 1, "{sent:?}");
        match sent.into_iter().next()? {
            MusicRequest::MoveQueued {
                entry_ids,
                before,
                revision,
            } => {
                assert_eq!(revision, self.player.panel.queue_revision);
                Some((entry_ids, before as usize))
            }
            other => panic!("{other:?}"),
        }
    }

    fn row_ids(&self) -> Vec<i32> {
        self.state().get_queue().iter().map(|r| r.id).collect()
    }
}

#[test]
fn a_long_queue_opens_at_the_current_song_and_finds_back_to_it() {
    // Longer than what is read up front, so that part of it is not there yet.
    let mut stage = Stage::desktop(|| Player::new(3000, 2500), EMBEDDED);
    let shows = |stage: &Stage, row: usize| stage.player.on_screen(0).contains(&row);
    let loaded =
        |stage: &Stage, row: usize| !stage.state().get_queue().row_data(row).unwrap().loading;
    assert!(shows(&stage, 2500) && loaded(&stage, 2500));
    assert!(!loaded(&stage, 700));

    let pill = |stage: &mut Stage, y: f32| {
        stage.click(460., y);
        stage.wait(30);
    };
    // Below the current song: the way back is at the top, and the click does nothing else.
    stage.wheel(460., 300., -9000.);
    stage.shot("jump-up");
    assert!(stage.first() > 2600, "{}", stage.first());
    pill(&mut stage, 163.);
    assert!(shows(&stage, 2500));
    // Above it: at the bottom.
    stage.wheel(460., 300., 50_000.);
    stage.shot("jump-down");
    assert!(stage.first() < 1500);
    pill(&mut stage, 396.);
    assert!(shows(&stage, 2500));
    // No pill while the song is in view: the same places pick songs.
    stage.click(460., 163.);
    assert_eq!(stage.state().get_selected_count(), 1);

    // From another section, by keyboard and by clicking the song in the deck.
    for from_deck in [false, true] {
        stage.state().invoke_go(MusicTab::Playlists);
        stage.look();
        if from_deck {
            stage.click(120., 443.);
        } else {
            stage.ctrl("j");
            stage.look();
        }
        assert_eq!(stage.state().get_tab(), MusicTab::Queue);
        assert!(shows(&stage, 2500));
    }
    // The next song comes along while the current one is in view, and not otherwise.
    stage.player.play(2510);
    stage.player.publish();
    stage.look();
    assert!(shows(&stage, 2510));
    stage.wheel(460., 300., 50_000.);
    stage.look();
    let first = stage.first();
    stage.player.play(2511);
    stage.player.publish();
    stage.look();
    assert_eq!(stage.first(), first);
    assert!(stage.player.sent().is_empty());
}

#[test]
fn a_dragged_song_scrolls_the_queue_and_lands_where_the_line_was() {
    let mut stage = queue(340);
    stage.grab(X, row_y(5));
    assert!(stage.state().get_drag_active());
    assert_eq!(stage.state().get_drag_row().id, 5 + FIRST_ID as i32);
    // Away from the edges nothing scrolls.
    stage.hover(X, 420.);
    stage.wait(150);
    assert_eq!(stage.first(), 0);

    // Held still near the bottom edge it does, and faster further out.
    let speed = |stage: &mut Stage, y: f32| {
        let (from, at) = (stage.first(), Instant::now());
        stage.hover(X, y);
        stage.wait(500);
        (stage.first() - from) as f32 / at.elapsed().as_secs_f32()
    };
    let slow = speed(&mut stage, BOTTOM - 20.);
    let fast = speed(&mut stage, BOTTOM + 25.);
    assert!(slow > 2. && fast > slow * 1.8, "{slow} {fast}");
    stage.shot("dragging");
    let first = stage.first();
    assert!(first > 13, "still among the first songs: {first}");

    // Back in the middle it stops, and the song lands there.
    stage.hover(X, 420.);
    stage.wait(50);
    let shown = stage.player.on_screen(0);
    stage.wait(150);
    assert_eq!(stage.player.on_screen(0), shown);
    stage.release(X, 420.);
    let (ids, before) = stage.moved().expect("a move");
    assert_eq!(ids, [FIRST_ID + 5]);
    // The pointer is six rows below the top of the list.
    assert!(
        (shown.start + 5..=shown.start + 8).contains(&before),
        "{before} {shown:?}"
    );
    let rows = stage.row_ids();
    let at = rows
        .iter()
        .position(|id| *id == 5 + FIRST_ID as i32)
        .unwrap();
    assert_eq!(rows[at + 1], before as i32 + FIRST_ID as i32);
    assert!(!stage.state().get_drag_active());
}

#[test]
fn dragging_stops_at_both_ends_and_the_wheel_works_meanwhile() {
    let mut stage = queue(120);
    stage.grab(X, row_y(4));
    // The wheel scrolls under the song, which stays in the hand.
    stage.wheel(X, 420., -400.);
    let first = stage.first();
    assert!(first >= 6, "{first}");
    assert!(stage.state().get_drag_active());
    stage.wheel(X, 420., 200.);
    assert!(stage.first() < first);
    // Far below the window: all the way down, and no further.
    stage.hover(X, 795.);
    stage.wait(3000);
    assert_eq!(stage.player.on_screen(0).end, 120);
    let end = stage.player.on_screen(0);
    stage.wait(100);
    assert_eq!(stage.player.on_screen(0), end);
    stage.release(X, 795.);
    assert_eq!(stage.moved(), Some((vec![FIRST_ID + 4], 120)));

    // And up again.
    stage.grab(X, 420.);
    let id = stage.state().get_drag_row().id as u64;
    stage.hover(X, 40.);
    stage.wait(3000);
    assert_eq!(stage.first(), 0);
    stage.release(X, 40.);
    assert_eq!(stage.moved(), Some((vec![id], 0)));
}

#[test]
fn picked_songs_move_together_and_escape_lets_go() {
    let mut stage = queue(80);
    stage.click(X, row_y(2));
    let ctrl: SharedString = Key::Control.into();
    stage.send(WindowEvent::KeyPressed { text: ctrl.clone() });
    stage.click(X, row_y(4));
    stage.click(X, row_y(5));
    stage.send(WindowEvent::KeyReleased { text: ctrl });
    assert_eq!(stage.state().get_selected_count(), 3);

    // Esc puts them back, and letting go afterwards sends nothing.
    stage.grab(X, row_y(4));
    assert_eq!(stage.state().get_drag_count(), 3);
    stage.hover(X, row_y(8));
    stage.shot("dragging-three");
    stage.key(Key::Escape);
    assert!(!stage.state().get_drag_active());
    stage.hover(X, row_y(9));
    stage.release(X, row_y(9));
    assert_eq!(stage.moved(), None);
    assert_eq!(stage.state().get_selected_count(), 3);

    stage.grab(X, row_y(4));
    stage.hover(X, row_y(8) + 12.);
    stage.release(X, row_y(8) + 12.);
    let ids = [2, 4, 5].map(|n| n + FIRST_ID).to_vec();
    assert_eq!(stage.moved(), Some((ids, 9)));
    // A click on one of them picks only that one.
    stage.click(X, row_y(1));
    assert_eq!(stage.state().get_selected_count(), 1);
    // One that is not picked moves alone.
    stage.grab(X, row_y(10));
    assert_eq!(stage.state().get_drag_count(), 1);
    stage.key(Key::Escape);
    stage.release(X, row_y(10));
    assert_eq!(stage.moved(), None);
}

#[test]
fn a_queue_that_changes_under_a_drag_stays_right() {
    let mut stage = queue(80);
    stage.grab(X, row_y(5));
    stage.hover(X, row_y(9));
    // Someone removes a song above and adds one at the end; time passes in the song.
    stage.player.requeue(|all| {
        all.remove(2);
        all.push((5000, song(500)));
    });
    stage.player.panel.position_ms += 1000;
    stage.player.publish();
    stage.look();
    assert!(stage.state().get_drag_active());
    stage.hover(X, row_y(9) + 12.);
    stage.release(X, row_y(9) + 12.);
    // Counted in the new queue.
    assert_eq!(stage.moved(), Some((vec![FIRST_ID + 5], 10)));

    // The song in the hand itself goes: nothing is left to move.
    stage.player.publish();
    stage.look();
    stage.grab(X, row_y(6));
    let id = stage.state().get_drag_row().id as u64;
    stage
        .player
        .requeue(|all| all.retain(|(entry, _)| *entry != id));
    stage.player.publish();
    stage.look();
    assert!(!stage.state().get_drag_active());
    stage.release(X, row_y(9));
    assert_eq!(stage.moved(), None);
}

#[test]
fn a_phone_moves_songs_by_their_handle() {
    let mut stage = Stage::new(|| Player::new(300, 0), PHONE, true);
    let (x, y) = (366., 460.);
    // Anywhere else a finger scrolls the list.
    stage.press(150., y);
    for step in 1..=12 {
        stage.hover(150., y - step as f32 * 15.);
        stage.wait(8);
    }
    stage.release(150., y - 180.);
    stage.wait(400);
    assert!(stage.first() > 0);
    assert_eq!(stage.moved(), None);
    stage.state().invoke_show_current();
    stage.wait(50);
    assert_eq!(stage.first(), 0);

    stage.press(x, y);
    assert!(stage.state().get_drag_active());
    let id = stage.state().get_drag_row().id as u64;
    stage.hover(x, 650.);
    stage.wait(900);
    stage.shot("phone-dragging");
    let first = stage.first();
    assert!(first > 8, "{first}");
    stage.hover(x, y);
    stage.wait(30);
    stage.release(x, y);
    let (ids, before) = stage.moved().expect("a move");
    assert_eq!(ids, [id]);
    assert!(stage.player.on_screen(0).contains(&before));
}

#[test]
fn playlist_songs_are_dragged_too_unless_the_list_is_filtered() {
    let mut stage = Stage::desktop(|| player(5, 0), ROOMY);
    stage.state().invoke_go(MusicTab::Playlists);
    stage.state().invoke_open_playlist(3);
    stage.look();
    // Below the header and the filter; the list is the lower part of the page.
    let (from, to) = (400., 400. + 3. * ROW);
    stage.grab(X, from);
    assert!(stage.state().get_drag_active());
    let id = i64::from(stage.state().get_drag_row().id);
    let start = stage.player.on_screen(3).start;
    assert_eq!(start, 0);
    stage.hover(X, to);
    stage.release(X, to);
    let sent = stage.player.sent();
    let [
        MusicRequest::MovePlaylistItems {
            playlist_id: 3,
            item_ids,
            before: Some(before),
        },
    ] = &sent[..]
    else {
        panic!("{sent:?}");
    };
    assert_eq!(item_ids[..], [id]);
    assert!((id + 3..=id + 4).contains(before), "{id} {before}");

    stage.state().set_playlist_item_query("a".into());
    stage.state().invoke_playlist_item_query_changed();
    stage.look();
    stage.grab(X, from);
    assert!(!stage.state().get_drag_active());
    stage.hover(X, to);
    stage.release(X, to);
    assert!(stage.player.sent().is_empty());
}

#[test]
fn matches_are_shown_from_the_first_one() {
    let mut stage = Stage::desktop(|| Player::new(900, 800), EMBEDDED);
    assert!(stage.first() > 700);
    let filter = |stage: &mut Stage, text: &str| {
        stage.state().set_queue_query(text.into());
        stage.state().invoke_queue_query_changed();
        stage.look();
    };
    filter(&mut stage, "harbor");
    assert_eq!(stage.first(), 0);
    let row = stage.state().get_queue().row_data(0).unwrap();
    assert_eq!(row.number, 1);
    // Without the filter it is back at the current song.
    filter(&mut stage, "");
    assert!(stage.player.on_screen(0).contains(&800));
}
