//! Everything a thumb has to reach, on phones upright and sideways.
use super::*;

/// The section bar of the app under the player.
const DOCK: f32 = 54.;

fn phone(size: (u32, u32)) -> Stage {
    Stage::new(|| player(40, 3), size, true)
}

impl Stage {
    fn space(&self) -> (f32, f32) {
        (self.size.0 as f32, self.size.1 as f32 - DOCK)
    }

    /// Tap through the box, row by row, until a request like this goes out.
    fn finds(
        &mut self,
        x: (f32, f32),
        y: (f32, f32),
        wanted: impl Fn(&MusicRequest) -> bool,
    ) -> bool {
        self.player.sent();
        let (mut at_y, mut others) = (y.0, Vec::new());
        while at_y <= y.1 {
            let mut at_x = x.0;
            while at_x <= x.1 {
                self.press(at_x, at_y);
                self.release(at_x, at_y);
                for request in self.player.sent() {
                    if wanted(&request) {
                        return true;
                    }
                    others.push(request);
                }
                at_x += 24.;
            }
            at_y += 8.;
        }
        println!("only {others:?}");
        false
    }

    fn back(&mut self) {
        self.player.main.ui.invoke_handle_back();
        self.look();
    }
}

fn dialogs_and_pages(size: (u32, u32)) {
    let mut stage = phone(size);
    let (w, h) = stage.space();

    // "Skip duplicates", right in a card in the middle.
    stage.player.duplicates = Some((12, 14));
    stage.state().invoke_playlist_action(3, 0);
    stage.look();
    let right = (w + (w - 24.).min(420.)) / 2. - 60.;
    let skip = |r: &MusicRequest| {
        matches!(
            r,
            MusicRequest::ResolveDuplicates {
                choice: MusicDuplicates::Skip,
                ..
            }
        )
    };
    assert!(stage.finds((right, right), (h / 2., h - 8.), skip));

    // "New releases" of an artist, and the import button of its dialog.
    stage.player.releases = releases(9);
    stage.state().invoke_go(MusicTab::Artists);
    stage.look();
    stage.state().invoke_open_artist("Marlowe".into());
    stage.look();
    let asks = |r: &MusicRequest| matches!(r, MusicRequest::NewReleases { .. });
    // The same row of buttons, under the cover or next to it.
    let y = if w > h { 125. } else { 285. };
    assert!(stage.finds((w * 0.5, w * 0.85), (y, y), asks));
    stage.look();
    let card = (h - 12.).min(490.);
    let (right, bottom) = ((w + (w - 12.).min(540.)) / 2. - 60., (h + card) / 2.);
    let import = |r: &MusicRequest| matches!(r, MusicRequest::CreatePlaylistFromLink { .. });
    assert!(stage.finds((right, right), (bottom - 45., bottom - 8.), import));
    stage.state().invoke_artist_close();

    // The buttons at the end of the results. (What the import said is gone after a while.)
    stage.state().set_status_text("".into());
    stage.state().invoke_go(MusicTab::Queue);
    search(&mut stage, "harbor");
    stage.look();
    stage.screen.scroll_down(w / 2., h * 0.7);
    stage.look();
    let videos = |r: &MusicRequest| matches!(r, MusicRequest::Search { music: false, .. });
    let music = |r: &MusicRequest| matches!(r, MusicRequest::Search { music: true, .. });
    let end = if w > h { h - 52. } else { h - 64. };
    assert!(stage.finds((w / 2., w / 2.), (end - 40., end - 10.), videos));
    stage.back();
    stage.look();
    stage.screen.scroll_down(w / 2., h * 0.7);
    stage.look();
    assert!(stage.finds((w / 2., w / 2.), (end - 100., end - 60.), music));
    stage.back();
    stage.back();
    assert!(!stage.state().get_search_open());

    // The mini player opens the large one, which has the controls.
    stage.state().invoke_go(MusicTab::Queue);
    stage.look();
    stage.click(120., h - 25.);
    assert!(stage.state().get_now_open());
    let next = |r: &MusicRequest| matches!(r, MusicRequest::Next);
    let controls = if w > h {
        (h * 0.5, h * 0.85)
    } else {
        (h * 0.66, h * 0.88)
    };
    assert!(stage.finds((w * 0.62, w * 0.86), controls, next));
    stage.back();
    assert!(!stage.state().get_now_open());

    // Tapping a song opens its sheet; the last entry is there, and Back closes it.
    stage.state().invoke_go(MusicTab::Playlists);
    stage.state().invoke_open_playlist(3);
    stage.look();
    let row = if w > h { 230. } else { 420. };
    stage.click(200., row);
    assert_eq!(stage.state().get_menu(), MusicMenu::Song);
    stage.screen.scroll_down(w / 2., h - 60.);
    stage.look();
    let remove = |r: &MusicRequest| matches!(r, MusicRequest::RemoveFromPlaylist { .. });
    assert!(stage.finds((w / 2., w / 2.), (h - 30., h - 20.), remove));
    stage.click(200., row);
    assert_eq!(stage.state().get_menu(), MusicMenu::Song);
    stage.back();
    assert_eq!(stage.state().get_menu(), MusicMenu::None);
    assert_eq!(stage.state().get_playlist_id(), 3);
    stage.back();
    assert_eq!(stage.state().get_playlist_id(), -1);
}

#[test]
fn an_upright_phone_reaches_everything() {
    dialogs_and_pages(PHONE);
}

#[test]
fn a_small_phone_reaches_everything() {
    dialogs_and_pages((360, 640));
}

#[test]
fn a_phone_held_sideways_reaches_everything() {
    dialogs_and_pages(PHONE_FLAT);
}
