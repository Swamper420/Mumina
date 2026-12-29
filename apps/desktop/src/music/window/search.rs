//! The top box: words search everything the bot has, links are queued, and YouTube is searched
//! only when asked to.

use super::super::find;
use super::*;

/// Queued songs shown among the results.
const QUEUE_SHOWN: usize = 3;

impl MusicWin {
    pub(super) fn add_edited(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        let text = ms.get_add_text();
        let text = text.trim();
        let link = looks_like_link(text);
        ms.set_add_is_link(link);
        if text.is_empty() || link {
            self.stop_search();
            return;
        }
        ms.set_search_return(false);
        ms.set_search_group(0);
        ms.set_found_scroll(0.0);
        if !ms.get_search_open() {
            self.clear_selection();
            ms.set_search_open(true);
        }
        self.find_cards(app);
        self.find_queued(app);
        // The songs are the bot's to search: wait for a pause in typing.
        let _ = self.next_gen(GEN_FOUND);
        ms.set_found_loading(true);
        let w = Rc::downgrade(self);
        let a = Rc::downgrade(app);
        self.search_timer
            .start(slint::TimerMode::SingleShot, SEARCH_DELAY, move || {
                if let (Some(ui), Some(app)) = (w.upgrade(), a.upgrade()) {
                    ui.find_songs(&app, false);
                }
            });
    }

    /// Close the results and empty the box.
    pub(super) fn close_search(&self) {
        let ms = self.state();
        ms.set_add_text("".into());
        ms.set_add_is_link(false);
        ms.set_search_return(false);
        self.stop_search();
    }

    fn stop_search(&self) {
        self.search_timer.stop();
        for list in [GEN_YOUTUBE, GEN_FOUND] {
            let _ = self.next_gen(list);
        }
        let picked = self.local.borrow().selection.list();
        if matches!(picked, Some(LIST_YOUTUBE | LIST_FOUND)) {
            self.clear_selection();
        }
        let ms = self.state();
        ms.set_search_open(false);
        ms.set_search_loading(false);
        ms.set_found_loading(false);
        self.found_songs.set_vec(Vec::new());
        self.found_queue.set_vec(Vec::new());
        self.local.borrow_mut().found = lists::Paged::default();
    }

    /// Artists, albums and playlists that match.
    pub(super) fn find_cards(&self, app: &Rc<MusicPresenter>) {
        let query = self.state().get_add_text();
        let found = {
            let l = self.local.borrow();
            let found = find::find(&query, &l.artists, &l.playlists);
            [
                found.artists.into_iter().map(Artist::card).collect(),
                found
                    .albums
                    .into_iter()
                    .map(|p| cards::list_card(p, true))
                    .collect(),
                found
                    .playlists
                    .into_iter()
                    .map(|p| cards::list_card(p, false))
                    .collect(),
            ]
        };
        for (model, cards) in self.found_cards.iter().zip(found) {
            Self::show_cards(model, cards);
        }
        self.fill_covers(app);
    }

    /// Queued songs that match (of those read so far: the rest is on its way).
    pub(super) fn find_queued(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        let (mut rows, total) = {
            let l = self.local.borrow();
            let places: Vec<usize> = l.queue.matching(&ms.get_add_text()).collect();
            let rows: Vec<MusicRow> = places
                .iter()
                .take(QUEUE_SHOWN)
                .map(|i| l.queue.row(*i))
                .collect();
            (rows, places.len())
        };
        self.mark(LIST_QUEUE, &mut rows);
        for (row, old) in rows.iter_mut().zip(self.found_queue.iter()) {
            lists::keep_cover(row, &old);
        }
        sync(&self.found_queue, rows);
        ms.set_found_queue_total(i32::try_from(total).unwrap_or(i32::MAX));
        self.load_queue_page(app);
    }

    pub(super) fn find_songs(self: &Rc<Self>, app: &Rc<MusicPresenter>, more: bool) {
        let offset = {
            let mut l = self.local.borrow_mut();
            l.found.loading = true;
            if more { l.found.shown } else { 0 }
        };
        let request = MusicRequest::Library {
            query: self.state().get_add_text().trim().to_string(),
            sort: MusicLibrarySort::Recent,
            offset: u32::try_from(offset).unwrap_or(u32::MAX),
            limit: PAGE,
        };
        self.read(app, GEN_FOUND, request, move |ui, app, res| {
            let ms = ui.state();
            ms.set_found_loading(false);
            match res {
                Ok(MusicResponse::Library { entries, total, .. }) => {
                    ui.local
                        .borrow_mut()
                        .found
                        .arrived(entries.len(), total, more);
                    ms.set_found_songs_total(i32::try_from(total).unwrap_or(i32::MAX));
                    ui.show_page(app, LIST_FOUND, rows::library_rows(&entries), more);
                }
                Ok(_) => ui.show_error(UNEXPECTED),
                Err(e) => ui.show_error(&e),
            }
        });
    }

    /// One kind of result in full, or (0) the best of each.
    pub(super) fn show_group(&self, app: &Rc<MusicPresenter>, group: i32) {
        self.clear_selection();
        if group == 0 {
            let _ = self.next_gen(GEN_YOUTUBE);
            self.state().set_search_loading(false);
        }
        self.state().set_search_group(group);
        self.fill_covers(app);
    }

    /// Every match in the queue, in the queue.
    pub(super) fn show_found_queue(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        let query = ms.get_add_text();
        ms.invoke_go(MusicTab::Queue);
        ms.set_queue_query(query);
        self.show_queue(app);
        self.load_queue_page(app);
    }

    pub(super) fn search_youtube(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let ms = self.state();
        let query = ms.get_add_text().trim().to_string();
        if query.is_empty() || ms.get_add_is_link() {
            return;
        }
        self.clear_selection();
        self.youtube.set_vec(Vec::new());
        self.local.borrow_mut().youtube.clear();
        ms.set_error("".into());
        ms.set_search_query(query.clone().into());
        ms.set_search_open(true);
        ms.set_search_group(5);
        ms.set_search_loading(true);
        let request = MusicRequest::Search {
            query,
            limit: mumina_protocol::MAX_SEARCH_RESULTS,
        };
        self.read(app, GEN_YOUTUBE, request, |ui, app, res| {
            ui.state().set_search_loading(false);
            match res {
                Ok(MusicResponse::SearchResults { tracks, .. }) => {
                    let rows = rows::search_rows(&tracks);
                    ui.local.borrow_mut().youtube = tracks;
                    ui.show_rows(app, LIST_YOUTUBE, rows);
                }
                Ok(_) => ui.show_error(UNEXPECTED),
                Err(e) => ui.show_error(&e),
            }
        });
    }
}
