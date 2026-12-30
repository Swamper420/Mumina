//! What a context menu is about.

use super::*;

impl MusicWin {
    pub(super) fn open_song_menu(&self, list: i32, id: i32, x: f32, y: f32) {
        let Some(row) = self.row_of(list, id) else {
            return;
        };
        let ms = self.state();
        let (artist, picked) = {
            let l = self.local.borrow();
            let artist = cards::find_artist(&l.artists, &row.artist)
                .map(|a| a.name.clone())
                .unwrap_or_default();
            let picked = l.selection.contains(list, id).then(|| l.selection.len());
            (artist, picked.unwrap_or(1))
        };
        // Already on that page: nowhere to go.
        let here = !ms.get_search_open() && ms.get_artist_name() == artist.as_str();
        ms.set_menu_artist(if here { "".into() } else { artist.into() });
        ms.set_menu_list(list);
        ms.set_menu_row(row);
        ms.set_menu_count(i32::try_from(picked).unwrap_or(i32::MAX));
        self.open_menu(MusicMenu::Song, x, y);
    }

    pub(super) fn open_card_menu(&self, card: MusicCard, x: f32, y: f32) {
        let menu = match card.kind {
            cards::ARTIST => MusicMenu::Artist,
            cards::ONLINE_ALBUM => {
                let artist = self.online_artist_of(card.id).unwrap_or_default();
                self.state().set_menu_artist(artist.into());
                MusicMenu::Online
            }
            _ => MusicMenu::Playlist,
        };
        self.state().set_menu_card(card);
        self.open_menu(menu, x, y);
    }

    fn open_menu(&self, menu: MusicMenu, x: f32, y: f32) {
        let ms = self.state();
        ms.set_menu_x(x);
        ms.set_menu_y(y);
        ms.set_menu(menu);
    }
}
