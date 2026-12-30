//! What YouTube Music has (songs, artists, albums), and plain videos on YouTube.

use mumina_protocol::{MusicChannel, MusicRelease};

use super::super::cards::{ONLINE_ALBUM, ONLINE_ARTIST};
use super::*;

/// The pages of results (`MusicState.search-group`).
pub(super) const MUSIC: i32 = 5;
pub(super) const VIDEOS: i32 = 6;

/// What was last found online.
#[derive(Default)]
pub(super) struct Online {
    pub(super) songs: Vec<MusicTrack>,
    artists: Vec<MusicChannel>,
    albums: Vec<MusicRelease>,
}

impl MusicWin {
    /// Look for the words in the box on YouTube Music, or for videos on YouTube.
    pub(super) fn search_online(self: &Rc<Self>, app: &Rc<MusicPresenter>, music: bool) {
        let ms = self.state();
        let query = ms.get_add_text().trim().to_string();
        if query.is_empty() || ms.get_add_is_link() {
            return;
        }
        self.clear_selection();
        self.show_online(app, Online::default());
        ms.set_error("".into());
        ms.set_search_query(query.clone().into());
        ms.set_search_music(music);
        ms.set_search_open(true);
        ms.set_search_group(if music { MUSIC } else { VIDEOS });
        ms.set_search_loading(true);
        let request = MusicRequest::Search {
            query,
            limit: mumina_protocol::MAX_SEARCH_RESULTS,
            music,
        };
        self.read(app, GEN_ONLINE, request, |ui, app, res| {
            ui.state().set_search_loading(false);
            match res {
                Ok(MusicResponse::SearchResults {
                    tracks,
                    artists,
                    albums,
                    ..
                }) => {
                    let found = Online {
                        songs: tracks,
                        artists,
                        albums,
                    };
                    ui.show_online(app, found);
                }
                Ok(_) => ui.show_error(UNEXPECTED),
                Err(e) => ui.show_error(&e),
            }
        });
    }

    fn show_online(&self, app: &Rc<MusicPresenter>, found: Online) {
        let artists = found.artists.iter().enumerate().map(artist_card).collect();
        let albums = found.albums.iter().enumerate().map(album_card).collect();
        let songs = rows::search_rows(&found.songs);
        self.local.borrow_mut().online = found;
        let [artist_cards, album_cards] = &self.online_cards;
        Self::show_cards(artist_cards, artists);
        Self::show_cards(album_cards, albums);
        self.show_rows(app, LIST_ONLINE, songs);
        self.fill_covers(app);
    }

    /// A page of results as it was left, looked for again if it holds something else by now.
    pub(super) fn return_online(self: &Rc<Self>, app: &Rc<MusicPresenter>, group: i32) {
        let ms = self.state();
        let music = group == MUSIC;
        let same = ms.get_search_query() == ms.get_add_text().trim();
        let found = {
            let online = &self.local.borrow().online;
            !online.songs.is_empty() || !online.artists.is_empty() || !online.albums.is_empty()
        };
        if same && found && ms.get_search_music() == music {
            self.show_group(app, group);
        } else {
            self.search_online(app, music);
        }
    }

    /// Open the releases of an artist found online.
    pub(super) fn open_online_artist(self: &Rc<Self>, app: &Rc<MusicPresenter>, index: i32) {
        let (index, artists) = {
            let l = self.local.borrow();
            let index = usize::try_from(index).ok();
            let index = index.filter(|i| *i < l.online.artists.len());
            (index, l.online.artists.clone())
        };
        if let Some(index) = index {
            self.artist_open_found(app, artists, index);
        }
    }

    pub(super) fn online_artist_of(&self, index: i32) -> Option<String> {
        self.online_album(index)?.artist
    }

    fn online_album(&self, index: i32) -> Option<MusicRelease> {
        let index = usize::try_from(index).ok()?;
        self.local.borrow().online.albums.get(index).cloned()
    }

    /// Do something with an album found online.
    pub(super) fn online_action(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        index: i32,
        action: i32,
    ) {
        let Some(album) = self.online_album(index) else {
            return;
        };
        match action {
            0..=3 => {
                let url = album.url;
                self.play_lists(app, vec![MusicSource::Link { url }], action);
            }
            4 => {
                self.show_status(&format!("Saving \"{}\"…", album.title), false);
                let artist = album.artist.unwrap_or_default();
                let request = MusicRequest::CreatePlaylistFromLink {
                    name: import::album_name(&artist, &album.title),
                    url: album.url,
                    kind: MusicPlaylistKind::Album,
                    artist: Some(artist),
                    release: album.release,
                };
                self.act(app, request, |ui, app| ui.load_playlists(app));
            }
            5 => app.open_link(&album.url),
            6 => self.state().invoke_copy_link(album.url.into()),
            7 => {
                if let Some(artist) = album.artist {
                    self.artist_open_dialog(app, &artist);
                }
            }
            _ => {}
        }
    }
}

fn artist_card((i, artist): (usize, &MusicChannel)) -> MusicCard {
    let detail = artist.description.clone().unwrap_or_default();
    let picture: Vec<_> = artist
        .has_thumbnail
        .then_some(&artist.url)
        .into_iter()
        .collect();
    let id = i32::try_from(i).unwrap_or(-1);
    cards::card(id, &artist.name, detail, ONLINE_ARTIST, &picture)
}

fn album_card((i, album): (usize, &MusicRelease)) -> MusicCard {
    // As on the cards of saved ones, an album need not say that it is one.
    let kind = album.release.kind.map(cards::Shelf::from);
    let kind = kind.filter(|k| *k != cards::Shelf::Album);
    let detail = [
        album.artist.clone(),
        kind.map(|k| k.noun().to_string()),
        album.release.year.map(|y| y.to_string()),
    ];
    let detail = detail.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    let cover: Vec<_> = album
        .has_thumbnail
        .then_some(&album.url)
        .into_iter()
        .collect();
    let id = i32::try_from(i).unwrap_or(-1);
    cards::card(id, &album.title, detail, ONLINE_ALBUM, &cover)
}
