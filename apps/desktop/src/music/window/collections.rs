//! Playlists, artists and albums: their grids, the page each opens, and what can be done with
//! them.

use super::*;

impl MusicWin {
    pub(super) fn load_playlists(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        ms.set_list_loading(self.local.borrow().playlists.is_empty());
        self.read(
            app,
            GEN_PLAYLISTS,
            MusicRequest::Playlists,
            |ui, app, res| {
                ui.state().set_list_loading(false);
                match res {
                    Ok(MusicResponse::Playlists(lists)) => {
                        {
                            let mut l = ui.local.borrow_mut();
                            l.artists = cards::artists(&lists);
                            l.playlists = lists;
                        }
                        ui.show_collections(app);
                        ui.use_created(app);
                    }
                    Ok(_) => ui.show_error(UNEXPECTED),
                    Err(e) => ui.show_error(&e),
                }
            },
        );
    }

    /// Redraw everything made of playlists, and leave pages of those that are gone.
    fn show_collections(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        let count = |n: usize| i32::try_from(n).unwrap_or(i32::MAX);
        let (rail, handmade, open, artist_left) = {
            let l = self.local.borrow();
            let handmade = l.playlists.iter().filter(|p| cards::is_handmade(p));
            let rail: Vec<_> = cards::pick(handmade, "", false)
                .into_iter()
                .map(|p| cards::list_card(p, false))
                .collect();
            let id = i64::from(ms.get_playlist_id());
            let open = l.playlists.iter().find(|p| p.id == id);
            ms.set_artist_count(count(l.artists.len()));
            ms.set_album_count(count(l.playlists.len() - rail.len()));
            (
                rail.clone(),
                rail.len(),
                open.cloned(),
                cards::find_artist(&l.artists, &ms.get_artist_name()).is_some(),
            )
        };
        ms.set_playlist_count(count(handmade));
        Self::show_cards(&self.rail, rail);
        if !artist_left && !ms.get_artist_name().is_empty() {
            ms.set_artist_name("".into());
        }
        self.show_grids(app);
        self.show_library_artist(app);
        match open {
            Some(p) => {
                self.show_detail(&p);
                let read = self.local.borrow().items_of;
                if read != Some((p.id, p.track_count, p.updated_at_unix_ms)) {
                    self.read_items(app, &p);
                }
            }
            None if ms.get_playlist_id() >= 0 => {
                ms.set_playlist_id(-1);
                self.clear_selection();
            }
            None => {}
        }
        if ms.get_search_open() {
            self.find_cards(app);
        }
        self.fill_covers(app);
    }

    /// The three cover grids, filtered and sorted.
    pub(super) fn show_grids(&self, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        let open = ms.get_artist_name();
        let (playlists, artists, albums, sections, page) = {
            let l = self.local.borrow();
            let handmade = l.playlists.iter().filter(|p| cards::is_handmade(p));
            let playlists = cards::pick(
                handmade,
                &ms.get_playlist_query(),
                ms.get_playlist_sort() == 1,
            );
            let playlists: Vec<_> = playlists
                .into_iter()
                .map(|p| cards::list_card(p, false))
                .collect();
            let filter = ms.get_artist_filter().trim().to_lowercase();
            let artists: Vec<_> = l
                .artists
                .iter()
                .filter(|a| a.name.to_lowercase().contains(&filter))
                .map(Artist::card)
                .collect();
            let page = cards::find_artist(&l.artists, &open);
            let releases: Vec<_> = match page {
                Some(artist) => artist.lists.iter().collect(),
                None => {
                    let by_year = ms.get_album_sort() == 1;
                    cards::pick_releases(l.playlists.iter(), &filter, by_year)
                }
            };
            let albums: Vec<_> = releases
                .iter()
                .map(|p| cards::list_card(p, page.is_none()))
                .collect();
            let page = page.map(|a| (a.card(), a.facts()));
            (playlists, artists, albums, cards::sections(&releases), page)
        };
        Self::show_cards(&self.playlist_cards, playlists);
        Self::show_cards(&self.artist_cards, artists);
        Self::show_cards(&self.album_cards, albums);
        sync(&self.album_sections, sections);
        if let Some((mut card, facts)) = page {
            ms.set_artist_facts(facts.into());
            covers::keep_covers(&mut card, &ms.get_artist_card());
            ms.set_artist_card(card);
        }
        self.fill_covers(app);
    }

    /// Whose name in "now playing" leads to an artist page.
    pub(super) fn show_library_artist(&self, app: &MusicPresenter) {
        let panel = self.panel(app);
        let track = panel.as_ref().and_then(|m| m.current.as_ref());
        let name = cards::library_artist(&self.local.borrow().artists, track);
        self.state().set_current_library_artist(name.into());
    }

    /// Open an artist's page; an empty name goes back to all of them.
    pub(super) fn open_artist(self: &Rc<Self>, app: &Rc<MusicPresenter>, name: &str) {
        let ms = self.state();
        ms.set_playlist_id(-1);
        ms.set_artist_name(name.into());
        ms.set_albums_scroll(0.0);
        self.clear_selection();
        self.show_grids(app);
    }

    pub(super) fn open_playlist(self: &Rc<Self>, app: &Rc<MusicPresenter>, id: i32) {
        let Some(list) = self.list(i64::from(id)) else {
            return;
        };
        self.clear_selection();
        self.state().set_playlist_item_query("".into());
        self.state().set_playlist_id(id);
        self.show_detail(&list);
        let read = self.local.borrow().items_of;
        if read.map(|(id, ..)| id) == Some(list.id) {
            self.show_items(app);
        }
        self.read_items(app, &list);
    }

    pub(super) fn list(&self, id: i64) -> Option<MusicPlaylistSummary> {
        let l = self.local.borrow();
        l.playlists.iter().find(|p| p.id == id).cloned()
    }

    fn show_detail(&self, p: &MusicPlaylistSummary) {
        let ms = self.state();
        let mut card = cards::list_card(p, false);
        covers::keep_covers(&mut card, &ms.get_detail_card());
        ms.set_detail_card(card);
        ms.set_detail_facts(rows::playlist_facts(p, rows::now_ms()).into());
        let artist = cards::find_artist(
            &self.local.borrow().artists,
            p.artist.as_deref().unwrap_or_default(),
        )
        .map(|a| a.name.clone())
        .unwrap_or_default();
        ms.set_detail_artist(artist.into());
    }

    // ---- Songs of the open playlist ----

    /// Read every song of `p`, page by page. A list that is already shown stays as it is until
    /// all of the new one is here.
    fn read_items(self: &Rc<Self>, app: &Rc<MusicPresenter>, p: &MusicPlaylistSummary) {
        let of = (p.id, p.track_count, p.updated_at_unix_ms);
        let ms = self.state();
        let refresh = {
            let mut l = self.local.borrow_mut();
            let refresh = l.items_of.is_some_and(|(id, ..)| id == p.id) && !l.items.is_empty();
            l.items_of = Some(of);
            if !refresh {
                l.items.clear();
            }
            refresh
        };
        if !refresh {
            self.items.set_vec(Vec::new());
            ms.set_playlist_current(-1);
            ms.set_playlist_loaded_items(0);
            ms.set_playlist_total_items(i32::try_from(p.track_count).unwrap_or(i32::MAX));
        }
        self.read_items_page(app, p.id, refresh.then(Vec::new), 0);
    }

    fn read_items_page(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        playlist_id: i64,
        aside: Option<Vec<MusicPlaylistItem>>,
        offset: u32,
    ) {
        let request = MusicRequest::PlaylistItems {
            playlist_id,
            offset,
            limit: MAX_PANEL_PAGE,
        };
        self.state().set_list_loading(true);
        self.read(app, GEN_ITEMS, request, move |ui, app, res| {
            let ms = ui.state();
            ms.set_list_loading(false);
            let (items, total) = match res {
                Ok(MusicResponse::PlaylistItems { items, total, .. }) => (items, total),
                Ok(_) => return ui.show_error(UNEXPECTED),
                Err(e) => return ui.show_error(&e),
            };
            let next = offset.saturating_add(u32::try_from(items.len()).unwrap_or(u32::MAX));
            let more = !items.is_empty() && next < total;
            let aside = match aside {
                Some(mut all) => {
                    all.extend(items);
                    if more {
                        Some(all)
                    } else {
                        ui.local.borrow_mut().items = all;
                        ui.show_items(app);
                        None
                    }
                }
                None => {
                    let filter = ms.get_playlist_item_query();
                    let from = {
                        let mut l = ui.local.borrow_mut();
                        let from = l.items.len();
                        l.items.extend(items);
                        from
                    };
                    let rows = rows::playlist_item_rows(&ui.local.borrow().items, from, &filter);
                    ui.append_rows(app, LIST_ITEMS, rows);
                    ui.show_playlist_current();
                    ms.set_playlist_loaded_items(i32::try_from(next).unwrap_or(i32::MAX));
                    ms.set_playlist_total_items(
                        i32::try_from(if more { total } else { next }).unwrap_or(i32::MAX),
                    );
                    None
                }
            };
            if more {
                ui.read_items_page(app, playlist_id, aside, next);
            }
        });
    }

    /// Show the songs read so far through the filter.
    pub(super) fn show_items(&self, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        let rows = {
            let l = self.local.borrow();
            let count = i32::try_from(l.items.len()).unwrap_or(i32::MAX);
            // Still reading a long list: its total stands.
            if ms.get_playlist_loaded_items() >= ms.get_playlist_total_items() {
                ms.set_playlist_total_items(count);
            }
            ms.set_playlist_loaded_items(count);
            rows::playlist_item_rows(&l.items, 0, &ms.get_playlist_item_query())
        };
        self.show_rows(app, LIST_ITEMS, rows);
        self.show_playlist_current();
    }

    // ---- Actions ----

    /// Put whole lists in the queue: 0 at the end, 1 play now, 2 next, 3 play now, mixed.
    pub(super) fn play_lists(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        sources: Vec<MusicSource>,
        how: i32,
    ) {
        let placement = match how {
            0 => MusicPlacement::End,
            2 => MusicPlacement::Next,
            _ => MusicPlacement::Now,
        };
        self.enqueue(app, sources, placement, how == 3);
    }

    pub(super) fn playlist_action(self: &Rc<Self>, app: &Rc<MusicPresenter>, id: i32, action: i32) {
        let Some(p) = self.list(i64::from(id)) else {
            return;
        };
        let ms = self.state();
        self.local.borrow_mut().asked_about = p.id;
        match action {
            0..=3 => {
                let playlist_id = p.id;
                self.play_lists(app, vec![MusicSource::Playlist { playlist_id }], action);
            }
            4 => {
                ms.set_prompt_text(p.title().into());
                ms.set_prompt(MusicPrompt::Rename);
            }
            5 if cards::is_handmade(&p) => {
                ms.set_prompt_text(cards::guess_artist(&p).into());
                ms.set_prompt(MusicPrompt::AlbumArtist);
            }
            5 => self.file_as(app, p.id, MusicPlaylistKind::Playlist, None, None),
            6 => {
                let what = if cards::is_handmade(&p) {
                    "playlist"
                } else {
                    cards::Shelf::of(&p).noun()
                };
                ms.set_confirm_text(
                    format!(
                        "Delete the {what} “{}” with {}? The songs themselves stay saved.",
                        p.title(),
                        rows::songs(p.track_count)
                    )
                    .into(),
                );
                ms.set_confirm_open(true);
            }
            7..=9 => {
                let release = match action {
                    7 => MusicReleaseKind::Album,
                    8 => MusicReleaseKind::Ep,
                    _ => MusicReleaseKind::Single,
                };
                let kind = MusicPlaylistKind::Album;
                self.file_as(app, p.id, kind, p.artist.clone(), Some(release));
            }
            _ => {}
        }
    }

    pub(super) fn file_as(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        playlist_id: i64,
        kind: MusicPlaylistKind,
        artist: Option<String>,
        release: Option<MusicReleaseKind>,
    ) {
        let request = MusicRequest::SetPlaylistKind {
            playlist_id,
            kind,
            artist,
            release: MusicReleaseInfo {
                kind: release,
                year: None,
            },
        };
        let was = self.list(playlist_id).map(|p| p.kind);
        self.act(app, request, move |ui, app| {
            // Another kind of release stays where it is.
            if was == Some(kind) {
                return ui.load_playlists(app);
            }
            // Its page moves along to the other section.
            let ms = ui.state();
            if i64::from(ms.get_playlist_id()) == playlist_id && !ms.get_search_open() {
                ms.set_artist_name("".into());
                ms.set_tab(if kind == MusicPlaylistKind::Playlist {
                    MusicTab::Playlists
                } else {
                    MusicTab::Artists
                });
            }
            ui.load_playlists(app);
        });
    }

    pub(super) fn artist_action(self: &Rc<Self>, app: &Rc<MusicPresenter>, name: &str, how: i32) {
        let sources = cards::find_artist(&self.local.borrow().artists, name).map(Artist::sources);
        if let Some(sources) = sources {
            self.play_lists(app, sources, how);
        }
    }
}
