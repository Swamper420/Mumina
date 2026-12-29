//! Finding things and the way back, and what the player asks before it adds songs.
use super::*;

fn embedded(player: impl FnOnce() -> Player) -> Stage {
    Stage::desktop(player, EMBEDDED)
}

#[test]
fn grids_open_pages_and_back_returns() {
    let mut stage = embedded(|| player(20, 3));
    stage.state().invoke_go(MusicTab::Playlists);
    stage.look();
    // Only handmade playlists; the first is "Covers".
    assert_eq!(stage.state().get_playlist_cards().row_count(), 10);
    stage.click(270., 230.);
    assert_eq!(stage.state().get_detail_card().title, "Covers");
    assert!(stage.state().get_playlist_items().row_count() > 0);
    stage.key(Key::Escape);
    assert_eq!(stage.state().get_playlist_id(), -1);
    assert_eq!(stage.state().get_tab(), MusicTab::Playlists);

    // Artist, album, and back one step at a time.
    stage.state().invoke_go(MusicTab::Artists);
    stage.look();
    stage.click(640., 230.);
    assert_eq!(stage.state().get_artist_name(), "Marlowe");
    stage.click(270., 300.);
    assert!(stage.state().get_playlist_id() >= 0);
    assert_eq!(stage.state().get_detail_artist(), "Marlowe");
    // The arrow in the page's corner does what Esc does.
    stage.click(191., 122.);
    assert_eq!(stage.state().get_playlist_id(), -1);
    assert_eq!(stage.state().get_artist_name(), "Marlowe");
    stage.key(Key::Escape);
    assert_eq!(stage.state().get_artist_name(), "");
    assert!(stage.player.sent().is_empty());
}

#[test]
fn searching_stays_with_what_we_have_until_youtube_is_asked_for() {
    let youtube = |stage: &mut Stage| {
        stage.player.sent().into_iter().find_map(|r| match r {
            MusicRequest::Search { query, .. } => Some(query),
            _ => None,
        })
    };
    let mut stage = embedded(|| player(200, 3));
    stage.ctrl("l");
    stage.type_text("aurora");
    stage.wait(350);
    stage.look();
    let ms = stage.state();
    assert!(ms.get_search_open());
    assert_eq!(
        ms.get_found_artists().row_data(0).unwrap().title,
        "Aurora Lane"
    );
    assert_eq!(ms.get_found_songs_total(), 36);
    assert!(ms.get_found_queue_total() > 0);
    // Enter only searches here.
    stage.key(Key::Return);
    stage.wait(50);
    assert_eq!(youtube(&mut stage), None);

    // To the artist, an album, and back to the results.
    stage.click(320., 195.);
    assert_eq!(stage.state().get_artist_name(), "Aurora Lane");
    assert!(!stage.state().get_search_open());
    stage.click(270., 300.);
    assert!(stage.state().get_playlist_id() >= 0);
    stage.key(Key::Escape);
    assert_eq!(stage.state().get_artist_name(), "Aurora Lane");
    stage.key(Key::Escape);
    stage.look();
    assert!(stage.state().get_search_open());
    assert_eq!(stage.state().get_add_text(), "aurora");
    stage.key(Key::Escape);
    assert!(!stage.state().get_search_open());
    assert_eq!(stage.state().get_tab(), MusicTab::Queue);

    // Ctrl+Enter, and the button where nothing matched, go to YouTube.
    stage.ctrl("l");
    stage.type_text("zebra");
    stage.wait(350);
    assert_eq!(youtube(&mut stage), None);
    stage.ctrl(Key::Return);
    stage.look();
    assert_eq!(youtube(&mut stage).as_deref(), Some("zebra"));
    stage.key(Key::Escape);
    stage.look();
    assert_eq!(stage.state().get_search_group(), 0);
    stage.click(460., 331.);
    assert_eq!(youtube(&mut stage).as_deref(), Some("zebra"));

    // The button is also at the end of results there are.
    search(&mut stage, "harbor");
    stage.look();
    stage.screen.scroll_down(460., 300.);
    stage.shot("page-results-end");
    stage.click(460., 392.);
    assert_eq!(youtube(&mut stage).as_deref(), Some("harbor"));

    // A link is queued, not searched.
    stage.state().invoke_go(MusicTab::Queue);
    stage.ctrl("l");
    stage.state().set_add_text("https://youtu.be/abc".into());
    stage.state().invoke_add_edited();
    stage.look();
    stage.shot("page-link");
    assert!(!stage.state().get_search_open());
    stage.key(Key::Return);
    let sent = stage.player.sent();
    assert!(
        matches!(&sent[..], [MusicRequest::Enqueue { sources, placement: MusicPlacement::End, ask_duplicates: true, .. }]
            if matches!(&sources[..], [MusicSource::Link { url }] if url == "https://youtu.be/abc")),
        "{sent:?}"
    );
}

#[test]
fn songs_that_are_already_there_are_asked_about() {
    let mut stage = embedded(|| player(20, 3));
    let ask = |stage: &mut Stage, d: u32, t: u32| {
        stage.player.duplicates = Some((d, t));
        stage.state().invoke_playlist_action(3, 0);
        stage.look();
        stage.player.sent();
        assert!(stage.state().get_duplicates_open());
    };
    let resolved = |stage: &mut Stage| match &stage.player.sent()[..] {
        [] => None,
        [MusicRequest::ResolveDuplicates { ticket: 42, choice }] => Some(*choice),
        other => panic!("{other:?}"),
    };
    // Cancel, Add all, Skip duplicates; Enter is the last.
    for (x, wanted) in [
        (367., None),
        (430., Some(MusicDuplicates::AddAll)),
        (520., Some(MusicDuplicates::Skip)),
    ] {
        ask(&mut stage, 12, 14);
        stage.click(x, 342.);
        assert!(!stage.state().get_duplicates_open(), "at {x}");
        assert_eq!(resolved(&mut stage), wanted);
    }
    ask(&mut stage, 12, 14);
    stage.key(Key::Return);
    assert_eq!(resolved(&mut stage), Some(MusicDuplicates::Skip));
    ask(&mut stage, 12, 14);
    stage.key(Key::Escape);
    assert!(!stage.state().get_duplicates_open());
    assert_eq!(resolved(&mut stage), None);
    // Nothing is new: there is nothing to skip to.
    ask(&mut stage, 51, 51);
    assert!(stage.state().get_duplicates_all());
    assert!(
        stage
            .state()
            .get_duplicates_text()
            .starts_with("All 51 songs")
    );
    stage.key(Key::Return);
    assert_eq!(resolved(&mut stage), None);

    // Playing at once never asks.
    stage.state().invoke_playlist_action(3, 1);
    let sent = stage.player.sent();
    assert!(matches!(
        &sent[..],
        [MusicRequest::Enqueue {
            placement: MusicPlacement::Now,
            ask_duplicates: false,
            ..
        }]
    ));
}

#[test]
fn new_releases_are_saved_under_the_artist() {
    let mut stage = embedded(|| player(20, 3));
    // Differs from the channel's name in case only.
    stage.player.lists.clear();
    stage.player.add_list(
        "marLOWE - One",
        MusicPlaylistKind::Album,
        Some("marLOWE"),
        9,
        1,
    );
    stage.state().invoke_go(MusicTab::Artists);
    stage.look();
    stage.state().invoke_open_artist("marLOWE".into());
    stage.look();
    stage.player.sent();
    stage.player.releases = releases(6);
    // "New releases" in the header of the page.
    let sent = stage.sends((470, 580), (172, 190));
    assert_eq!(
        sent,
        Some(MusicRequest::NewReleases {
            artist: "marLOWE".into()
        })
    );
    stage.look();
    assert!(stage.state().get_artist_open());
    assert_eq!(stage.state().get_artist_releases().row_count(), 4);
    assert_eq!(stage.state().get_artist_short_count(), 2);
    // Singles and EPs are listed on request, not picked, and unpicked when they are hidden again.
    stage.state().invoke_artist_toggle_short();
    stage.look();
    let rows = stage.state().get_artist_releases();
    let short: Vec<_> = rows
        .iter()
        .filter(|r| !r.checked)
        .map(|r| r.index)
        .collect();
    assert_eq!((rows.row_count(), &short[..]), (6, &[1, 5][..]));
    stage.state().invoke_artist_toggle_release(1);
    assert_eq!(stage.state().get_artist_selected_count(), 5);
    stage.state().invoke_artist_toggle_short();
    stage.look();
    assert_eq!(stage.state().get_artist_selected_count(), 4);
    assert_eq!(stage.state().get_artist_releases().row_count(), 4);
    stage.state().invoke_artist_toggle_release(2);
    // The button in the corner of the dialog.
    stage.click(580., 456.);
    let all = stage.player.sent();
    assert_eq!(all.len(), 3, "{all:?}");
    for request in all {
        let MusicRequest::CreatePlaylistFromLink {
            name, kind, artist, ..
        } = request
        else {
            panic!("{request:?}");
        };
        assert!(name.starts_with("marLOWE - "), "{name}");
        assert_eq!(kind, MusicPlaylistKind::Album);
        assert_eq!(artist.as_deref(), Some("marLOWE"));
    }
}

#[test]
fn the_volume_follows_the_hand_and_not_the_bot() {
    let volumes = |stage: &mut Stage| -> Vec<u8> {
        let sent = stage.player.sent();
        sent.into_iter()
            .map(|r| match r {
                MusicRequest::SetVolume { pct } => pct,
                other => panic!("{other:?}"),
            })
            .collect()
    };
    let mut stage = embedded(|| player(20, 3));
    // Along the slider of the deck.
    let y = 461.;
    stage.press(650., y);
    let start = Instant::now();
    for step in 0..60 {
        stage.hover(650. - step as f32 * 0.5, y);
        stage.wait(8);
        // The bot reports the volume it had.
        stage.player.publish();
    }
    let most = start.elapsed().as_millis() / 100 + 2;
    stage.release(620., y);
    stage.wait(150);
    let shown = stage.state().get_volume();
    let sent = volumes(&mut stage);
    assert!(sent.len() >= 3 && sent.len() as u128 <= most, "{sent:?}");
    assert_eq!(f32::from(*sent.last().unwrap()), shown.round());
    assert!(shown < 40., "{shown}");
    stage.player.publish();
    assert_eq!(stage.state().get_volume(), shown);

    // Ctrl+Down and the wheel take small steps.
    stage.ctrl(Key::DownArrow);
    stage.wait(150);
    assert_eq!(volumes(&mut stage), [shown.round() as u8 - 2]);
    let before = stage.state().get_volume();
    stage.wheel(640., y, 60.);
    stage.wait(150);
    let step = stage.state().get_volume() - before;
    assert!((1. ..=3.).contains(&step), "{step}");
}

#[test]
fn removed_songs_come_back() {
    let mut stage = embedded(|| player(40, 3));
    let ids: Vec<_> = stage
        .state()
        .get_queue()
        .iter()
        .skip(5)
        .take(3)
        .map(|r| r.id)
        .collect();
    stage.state().invoke_row_click(0, ids[0], false, false);
    stage.state().invoke_row_click(0, ids[2], false, true);
    stage.key(Key::Delete);
    let sent = stage.player.sent();
    assert!(
        matches!(&sent[..], [MusicRequest::RemoveQueued { entry_ids, .. }] if entry_ids.len() == 3)
    );
    stage.player.panel.undo = Some("3 songs".into());
    stage.player.publish();
    stage.look();
    stage.shot("page-undo");
    assert!(stage.state().get_status_undo());
    // The button in the strip above the deck.
    let sent = stage.sends((640, 755), (396, 420));
    assert_eq!(sent, Some(MusicRequest::UndoQueue));
    stage.ctrl("z");
    assert_eq!(stage.player.sent(), [MusicRequest::UndoQueue]);
}

#[test]
fn a_grid_of_many_albums_gets_every_cover() {
    let mut stage = Stage::desktop(
        || {
            let mut player = Player::new(5, 0);
            for n in 0..130 {
                let name = format!("Kite Parade - Volume {n}");
                player.add_list(
                    &name,
                    MusicPlaylistKind::Album,
                    Some("Kite Parade"),
                    3,
                    n * 5 + 2,
                );
            }
            player
        },
        EMBEDDED,
    );
    stage.state().invoke_go(MusicTab::Artists);
    stage.state().set_artist_mode(1);
    stage.look();
    assert_eq!(stage.state().get_album_cards().row_count(), 130);
    // Down to the end without waiting for anything, then back over it.
    for _ in 0..6 {
        stage.wheel(460., 300., -2500.);
    }
    stage.look();
    let done = |stage: &Stage| {
        let cards = stage.state().get_album_cards();
        cards.iter().map(|c| c.has_a).collect::<Vec<_>>()
    };
    assert!(*done(&stage).last().unwrap(), "the last ones show theirs");
    let missing = |stage: &Stage| done(stage).iter().filter(|has| !**has).count();
    // Less than a screen at a time, however slow the machine is: what is skipped is not loaded.
    for _ in 0..75 {
        if missing(&stage) == 0 {
            break;
        }
        stage.wheel(460., 300., 160.);
        stage.draw();
        stage.player.answer();
    }
    assert_eq!(missing(&stage), 0);
}

#[test]
fn a_playlist_of_thousands_is_read_page_by_page_and_searched_whole() {
    let mut stage = embedded(|| {
        let mut player = Player::new(5, 0);
        player.add_list("Everything", MusicPlaylistKind::Playlist, None, 3000, 0);
        player
    });
    stage.state().invoke_go(MusicTab::Playlists);
    stage.state().invoke_open_playlist(1);
    stage.look();
    let ms = stage.state();
    assert_eq!(ms.get_playlist_total_items(), 3000);
    assert_eq!(ms.get_playlist_loaded_items(), 3000);
    let wanted = |t: &str| (0..3000).filter(|n| song(*n).title.contains(t)).count();
    ms.set_playlist_item_query("velvet".into());
    ms.invoke_playlist_item_query_changed();
    assert_eq!(ms.get_playlist_items().row_count(), wanted("Velvet"));
    // Numbered as in the whole list.
    let last = ms.get_playlist_items().iter().last().unwrap();
    assert!(last.number > 2900, "{}", last.number);
}

/// What a panel update, a cover, a pick and a filter cost with as many songs as there can be.
#[test]
fn ten_thousand_songs_stay_quick() {
    const SONGS: usize = 10_000;
    let mut stage = embedded(|| {
        let mut player = Player::new(SONGS, 6000);
        player.add_list("Everything", MusicPlaylistKind::Playlist, None, SONGS, 0);
        player
    });
    let timed = |what: &str, stage: &mut Stage, run: &dyn Fn(&mut Stage)| {
        let start = Instant::now();
        run(stage);
        let took = start.elapsed();
        println!("{what}: {:.1} ms", took.as_secs_f32() * 1000.);
        // Generous: tests are built without optimization and share the machine.
        assert!(took < Duration::from_secs(4), "{what} took {took:?}");
    };
    // Filtering reads the whole queue first.
    timed("filter, reading all", &mut stage, &|s| {
        s.state().set_queue_query("velvet".into());
        s.state().invoke_queue_query_changed();
        s.player.answer();
    });
    timed("filter gone", &mut stage, &|s| {
        s.state().set_queue_query("".into());
        s.state().invoke_queue_query_changed();
    });
    stage.look();
    timed("panel, nothing new", &mut stage, &|s| {
        s.player.panel.position_ms += 1000;
        s.player.publish();
    });
    timed("panel, next song", &mut stage, &|s| {
        s.player.play(6001);
        s.player.publish();
    });
    timed("panel, first song gone", &mut stage, &|s| {
        s.player.requeue(|all| {
            all.remove(0);
        });
        s.player.publish();
    });
    let id = stage.state().get_queue().row_data(10).unwrap().id;
    let far = stage.state().get_queue().row_data(9000).unwrap().id;
    timed("pick one", &mut stage, &|s| {
        s.state().invoke_row_click(0, id, false, false)
    });
    timed("pick thousands", &mut stage, &|s| {
        s.state().invoke_row_click(0, far, false, true)
    });
    timed("move thousands", &mut stage, &|s| {
        s.state().invoke_drag_begin(0, id);
        s.state().invoke_drag_drop(0, 9500);
    });
    stage.state().invoke_clear_selection();
    stage.look();
    timed("one screen drawn with its covers", &mut stage, &|s| {
        s.wheel(460., 300., 9000.);
        s.look();
    });
    timed("a playlist read whole", &mut stage, &|s| {
        s.state().invoke_go(MusicTab::Playlists);
        s.state().invoke_open_playlist(1);
        s.player.answer();
    });
    assert_eq!(stage.state().get_playlist_items().row_count(), SONGS);
    timed("a playlist filtered", &mut stage, &|s| {
        s.state().set_playlist_item_query("velvet".into());
        s.state().invoke_playlist_item_query_changed();
    });
}

/// After a restart the bot has its queue and its place in it, and plays nothing.
#[test]
fn a_queue_kept_over_a_restart_can_go_on() {
    let mut stage = embedded(|| {
        let mut player = player(340, 170);
        player.panel.status = MusicStatus::Stopped;
        player.panel.position_ms = 0;
        player
    });
    let ms = stage.state();
    assert!(ms.get_has_current() && ms.get_has_art());
    assert_eq!(ms.get_title(), song(170).title);
    assert_eq!(ms.get_position_in_queue(), "Stopped · 171 of 340");
    assert!(ms.get_queue().row_data(170).unwrap().current);
    assert!(stage.player.on_screen(0).contains(&170));
    stage.shot("page-stopped");
    // A panel that says the same changes nothing.
    stage.player.publish();
    assert!(stage.state().get_has_art());

    stage.wheel(460., 300., 9000.);
    stage.look();
    assert!(!stage.player.on_screen(0).contains(&170));
    stage.ctrl("j");
    stage.look();
    assert!(stage.player.on_screen(0).contains(&170));
    assert!(stage.player.sent().is_empty());
    // The play button of the deck.
    stage.click(395., 450.);
    assert_eq!(stage.player.sent(), [MusicRequest::Resume]);
}

#[test]
fn hundreds_of_releases_scroll_and_ask_only_for_covers_on_screen() {
    let mut stage = embedded(|| Player::new(5, 0));
    stage.player.releases = (0..500)
        .map(|n| MusicRelease {
            title: format!("Release {n}"),
            url: format!("https://example.com/list/{n}"),
            track_count: Some(12),
            has_thumbnail: true,
        })
        .collect();
    stage.state().invoke_artist_new_releases("Marlowe".into());
    let before = stage.player.covers;
    stage.look();
    assert_eq!(stage.state().get_artist_releases().row_count(), 500);
    let asked = stage.player.covers - before;
    assert!((5..30).contains(&asked), "{asked}");
    let has = |stage: &Stage, n: usize| {
        let rows = stage.state().get_artist_releases();
        rows.row_data(n).unwrap().has_thumb
    };
    assert!(has(&stage, 0) && !has(&stage, 100));
    for _ in 0..12 {
        stage.wheel(380., 300., -3000.);
    }
    stage.look();
    stage.shot("page-many-releases");
    assert!(has(&stage, 499) && !has(&stage, 250));
    // The last one can be unchecked.
    stage.click(300., 420.);
    assert_eq!(stage.state().get_artist_selected_count(), 499);
    // Filtering brings others up, with their covers.
    stage.state().set_artist_release_query("release 25".into());
    stage.state().invoke_artist_release_filter_changed();
    stage.look();
    assert_eq!(stage.state().get_artist_releases().row_count(), 11);
    assert!(has(&stage, 0) && has(&stage, 3));
}

#[test]
fn a_warning_about_the_bot_stays_until_it_is_closed_or_fixed() {
    let mut stage = embedded(|| player(20, 3));
    stage.look();
    stage.player.panel.warning = Some(OLD_TOOL.into());
    stage.player.publish();
    stage.look();
    assert_eq!(stage.state().get_bot_warning(), OLD_TOOL);
    // The cross at the end of the banner, under the search box.
    stage.click(747., 111.);
    assert_eq!(stage.state().get_closed_warning(), OLD_TOOL);
    // Another warning is news again, and a fixed one goes away by itself.
    stage.player.panel.warning = Some("Something else".into());
    stage.player.publish();
    stage.look();
    assert_ne!(
        stage.state().get_bot_warning(),
        stage.state().get_closed_warning()
    );
    stage.player.panel.warning = None;
    stage.player.publish();
    stage.look();
    assert_eq!(stage.state().get_bot_warning(), "");
}
