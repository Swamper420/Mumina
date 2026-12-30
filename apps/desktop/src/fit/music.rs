//! The music player on every screen it has, and the things done with a pointer: jumping to the
//! current song, dragging songs through a long queue, and finding the way back.
use super::*;
use crate::music::testing::{Player, song};
use mumina_protocol::{
    MusicDuplicates, MusicPlacement, MusicPlaylistKind, MusicRelease, MusicReleaseInfo,
    MusicReleaseKind, MusicRequest, MusicSource, MusicStatus,
};
use slint::Model;
use slint::platform::Key;
use std::time::{Duration, Instant};

mod drag;
mod pages;
mod phone;

const PHONE: (u32, u32) = (390, 780);
const PHONE_FLAT: (u32, u32) = (800, 390);
const EMBEDDED: (u32, u32) = (760, 500);
const SMALLEST: (u32, u32) = (720, 460);

/// A window with the player in it, and hands to use it with.
struct Stage {
    screen: Screen,
    player: Player,
    size: (u32, u32),
}

impl Stage {
    fn new(player: impl FnOnce() -> Player, size: (u32, u32), touch: bool) -> Self {
        let screen = Screen::new();
        let mut player = player();
        player.main.ui.global::<Theme>().set_touch(touch);
        player.main.ui.show().unwrap();
        player.main.store().set_connected(true);
        player.open();
        screen
            .0
            .dispatch_event(WindowEvent::WindowActiveChanged(true));
        let mut stage = Self {
            screen,
            player,
            size,
        };
        stage.look();
        stage
    }

    fn desktop(player: impl FnOnce() -> Player, size: (u32, u32)) -> Self {
        Self::new(player, size, false)
    }

    fn state(&self) -> MusicState<'_> {
        self.player.main.ui.global::<MusicState>()
    }

    /// Draw, and answer what that asks for (covers, pages), until it is all there.
    fn look(&mut self) {
        for _ in 0..3 {
            self.draw();
            self.player.answer();
        }
    }

    fn draw(&self) {
        let (w, h) = self.size;
        self.screen.0.set_size(PhysicalSize::new(w, h));
        self.screen.settle();
        self.screen.0.take_snapshot().unwrap();
    }

    fn shot(&mut self, name: &str) {
        self.look();
        self.screen
            .shot(&format!("music-{name}"), self.size.0, self.size.1);
    }

    /// Let time pass, as timers and animations see it.
    fn wait(&mut self, ms: u64) {
        let end = Instant::now() + Duration::from_millis(ms);
        while Instant::now() < end {
            std::thread::sleep(Duration::from_millis(4));
            self.screen.settle();
            self.player.answer();
        }
    }

    fn send(&self, event: WindowEvent) {
        self.screen.0.dispatch_event(event);
        self.screen.settle();
    }

    fn hover(&self, x: f32, y: f32) {
        self.send(WindowEvent::PointerMoved {
            position: LogicalPosition::new(x, y),
        });
    }

    fn press(&self, x: f32, y: f32) {
        self.hover(x, y);
        self.send(WindowEvent::PointerPressed {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
    }

    fn release(&self, x: f32, y: f32) {
        self.send(WindowEvent::PointerReleased {
            position: LogicalPosition::new(x, y),
            button: PointerEventButton::Left,
        });
    }

    fn click(&mut self, x: f32, y: f32) {
        self.press(x, y);
        self.release(x, y);
        self.look();
    }

    fn wheel(&self, x: f32, y: f32, delta_y: f32) {
        self.send(WindowEvent::PointerScrolled {
            position: LogicalPosition::new(x, y),
            delta_x: 0.,
            delta_y,
        });
    }

    fn key(&self, text: impl Into<SharedString>) {
        let text = text.into();
        self.send(WindowEvent::KeyPressed { text: text.clone() });
        self.send(WindowEvent::KeyReleased { text });
    }

    fn ctrl(&self, text: impl Into<SharedString>) {
        let ctrl: SharedString = Key::Control.into();
        self.send(WindowEvent::KeyPressed { text: ctrl.clone() });
        self.key(text);
        self.send(WindowEvent::KeyReleased { text: ctrl });
    }

    fn type_text(&self, text: &str) {
        for c in text.chars() {
            self.key(c);
        }
    }

    /// Click through the box until something is sent to the bot: that.
    fn sends(&mut self, x: (i32, i32), y: (i32, i32)) -> Option<MusicRequest> {
        self.player.sent();
        for y in (y.0..y.1).step_by(12) {
            for x in (x.0..x.1).step_by(24) {
                self.press(x as f32, y as f32);
                self.release(x as f32, y as f32);
                if let Some(first) = self.player.sent().into_iter().next() {
                    return Some(first);
                }
            }
        }
        None
    }
}

fn player(queued: usize, current: usize) -> Player {
    Player::new(queued, current).with_lists()
}

const OLD_TOOL: &str =
    "yt-dlp is 4 months old. Update it on the bot's computer, or songs may stop loading.";

fn search(stage: &mut Stage, text: &str) {
    stage.state().set_add_text(text.into());
    stage.state().invoke_add_edited();
    stage.state().invoke_add(0);
}

fn releases(n: usize) -> Vec<MusicRelease> {
    (0..n)
        .map(|n| MusicRelease {
            title: song(n * 5).title,
            url: format!("https://example.com/list/{n}"),
            track_count: Some(if n % 4 == 1 { 2 } else { 9 + n as u32 }),
            has_thumbnail: true,
            release: MusicReleaseInfo {
                kind: None,
                year: Some(2024 - n as u16),
            },
            artist: None,
        })
        .collect()
}

/// Every screen of the player at one size.
fn tour(stage: &mut Stage, prefix: &str) {
    let shot = |stage: &mut Stage, name: &str| stage.shot(&format!("{prefix}-{name}"));
    stage.state().invoke_go(MusicTab::History);
    stage.look();
    stage.state().invoke_go(MusicTab::Queue);
    shot(stage, "queue");
    stage.state().set_queue_query("harbor".into());
    stage.state().invoke_queue_query_changed();
    shot(stage, "queue-found");
    stage.state().set_queue_query("".into());
    stage.state().invoke_queue_query_changed();
    for (tab, name) in [
        (MusicTab::Playlists, "playlists"),
        (MusicTab::Artists, "artists"),
        (MusicTab::Songs, "songs"),
        (MusicTab::History, "history"),
    ] {
        stage.state().invoke_go(tab);
        shot(stage, name);
    }
    stage.state().invoke_go(MusicTab::Artists);
    stage.state().set_artist_mode(1);
    shot(stage, "albums");
    stage.state().set_artist_mode(0);
    stage.state().invoke_open_artist("Marlowe".into());
    shot(stage, "artist");
    let mut lists = stage.player.lists.iter();
    let album = lists.find(|(p, _)| p.artist.as_deref() == Some("Marlowe"));
    let album = album.unwrap().0.id;
    stage.state().invoke_open_playlist(album as i32);
    shot(stage, "album");
    stage.state().invoke_go(MusicTab::Playlists);
    stage.state().invoke_open_playlist(3);
    shot(stage, "playlist");
    let rows: Vec<_> = stage.state().get_playlist_items().iter().take(3).collect();
    stage
        .state()
        .invoke_open_song_menu(3, rows[1].id, 400., 250.);
    shot(stage, "song-menu");
    stage.state().set_menu(MusicMenu::None);
    let card = stage.state().get_detail_card();
    stage.state().invoke_open_card_menu(card, 400., 150.);
    shot(stage, "list-menu");
    stage.state().set_menu(MusicMenu::None);
    stage.state().invoke_row_click(3, rows[0].id, false, false);
    stage.state().invoke_row_click(3, rows[2].id, true, false);
    shot(stage, "picked");
    stage.state().invoke_selection_action(6);
    shot(stage, "picker");
    stage.state().set_picker_open(false);
    stage.state().invoke_clear_selection();

    search(stage, "harbor");
    shot(stage, "results");
    search(stage, "aurora");
    shot(stage, "results-artist");
    search(stage, "zebra crossing");
    shot(stage, "results-none");
    stage.state().invoke_search_online(true);
    shot(stage, "youtube-music");
    let album = stage.state().get_online_albums().row_data(2).unwrap();
    stage.state().invoke_open_card_menu(album, 200., 200.);
    shot(stage, "online-menu");
    stage.state().set_menu(MusicMenu::None);
    let artist = stage.state().get_online_artists().row_data(0).unwrap();
    stage.state().invoke_open_card_menu(artist, 0., 0.);
    shot(stage, "online-artist");
    stage.state().invoke_artist_back();
    shot(stage, "online-artists");
    stage.state().invoke_artist_close();
    stage.state().invoke_search_online(false);
    shot(stage, "youtube");
    stage.state().invoke_go(MusicTab::Queue);
    stage.player.duplicates = Some((12, 14));
    stage.state().invoke_playlist_action(3, 0);
    shot(stage, "duplicates");
    stage.state().invoke_escape();
    stage.player.duplicates = Some((51, 51));
    stage.state().invoke_playlist_action(3, 0);
    shot(stage, "all-duplicates");
    stage.state().invoke_escape();
    stage.player.releases = releases(9);
    stage.state().invoke_artist_new_releases("Marlowe".into());
    shot(stage, "new-releases");
    stage.player.releases = releases(2).split_off(1);
    stage.state().invoke_artist_new_releases("Marlowe".into());
    shot(stage, "no-new-releases");
    stage.state().invoke_artist_close();
    stage.player.panel.warning = Some(OLD_TOOL.into());
    stage.player.publish();
    shot(stage, "warning");
    stage.player.panel.warning = None;
    stage.player.panel.undo = Some("3 songs".into());
    stage.player.publish();
    let ids: Vec<_> = stage
        .state()
        .get_queue()
        .iter()
        .take(3)
        .map(|r| r.id)
        .collect();
    stage.state().invoke_row_click(0, ids[0], false, false);
    stage.state().invoke_row_click(0, ids[2], false, true);
    stage.state().invoke_selection_action(3);
    stage.player.answer();
    stage.state().invoke_clear_selection();
    shot(stage, "removed");
    stage.player.panel.undo = None;
    stage.player.publish();
    stage.player.sent();
}

#[test]
fn the_player_fits_the_main_window() {
    let mut stage = Stage::desktop(|| player(340, 170), EMBEDDED);
    tour(&mut stage, "page");
    stage.size = (1280, 800);
    stage.shot("page-queue");
}

#[test]
fn the_player_fits_its_own_window() {
    let screen = Screen::new();
    let mut player = player(340, 170);
    let own = player.open_window();
    own.show().unwrap();
    // Both windows share the one of this test: the player's own is drawn last.
    let state = own.global::<MusicState>();
    for (w, h) in [SMALLEST, (980, 660)] {
        for tab in [MusicTab::Queue, MusicTab::Playlists, MusicTab::Artists] {
            state.invoke_go(tab);
            for _ in 0..3 {
                screen.0.set_size(PhysicalSize::new(w, h));
                screen.settle();
                screen.0.take_snapshot().unwrap();
                player.answer();
            }
            let name = format!("{tab:?}").to_lowercase();
            screen.shot(&format!("music-window-{name}"), w, h);
        }
    }
    player.sent();
    // The deck's play button is there at the smallest size.
    state.invoke_go(MusicTab::Queue);
    screen.shot("music-window-queue", SMALLEST.0, SMALLEST.1);
    let (hit, raise) = flag();
    state.on_transport(move |_| raise());
    assert!(screen.reaches(&hit, (330, 420), (380, 430)));
}

#[test]
fn the_player_fits_a_phone() {
    let mut stage = Stage::new(|| player(340, 170), PHONE, true);
    tour(&mut stage, "phone");
    stage.size = PHONE_FLAT;
    tour(&mut stage, "flat");
    for (size, name) in [
        (PHONE, "phone-now"),
        ((360, 640), "phone-now"),
        (PHONE_FLAT, "flat-now"),
    ] {
        stage.size = size;
        stage.state().set_now_open(true);
        stage.shot(name);
        stage.state().set_now_open(false);
    }
    stage.size = (360, 640);
    stage.state().invoke_go(MusicTab::Artists);
    stage.state().invoke_open_artist("Marlowe".into());
    stage.shot("phone-artist");
}
