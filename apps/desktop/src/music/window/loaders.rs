//! Reading the history and the saved songs, page by page.

use super::*;

impl MusicWin {
    /// Read what the shown section needs. Playlists are read again every time: others change
    /// them too, and nothing tells us.
    pub(super) fn load_tab(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let (history, library) = {
            let l = self.local.borrow();
            (l.history.loaded, l.library.loaded)
        };
        match self.state().get_tab() {
            MusicTab::History if !history => self.load_history(app, false),
            MusicTab::Songs if !library => self.load_library(app, false),
            MusicTab::Playlists | MusicTab::Artists => self.load_playlists(app),
            _ => {}
        }
    }

    /// Read history and saved songs again when the bot played or saved something new.
    pub(super) fn refresh_stale_lists(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        music: &MusicPanel,
    ) {
        let current = music
            .current
            .as_ref()
            .filter(|_| music.status != MusicStatus::Stopped)
            .map(|t| t.key.clone());
        let (played, saved, first) = {
            let mut l = self.local.borrow_mut();
            let played = l.seen_current != current;
            let saved = l.seen_library != music.library_count;
            l.seen_current = current;
            l.seen_library = music.library_count;
            l.history.loaded &= !played;
            l.library.loaded &= !saved;
            let first = !std::mem::replace(&mut l.playlists_asked, true);
            (played, saved, first)
        };
        if played {
            self.mark_current();
        }
        if saved {
            // Songs that had no cover may have one now.
            app.model.local.borrow_mut().thumbs.retry();
        }
        let tab = self.state().get_tab();
        if (played && tab == MusicTab::History) || (saved && tab == MusicTab::Songs) {
            self.load_tab(app);
        }
        if first {
            self.load_playlists(app);
        }
    }

    pub(super) fn load_history(self: &Rc<Self>, app: &Rc<MusicPresenter>, more: bool) {
        let offset = {
            let mut l = self.local.borrow_mut();
            l.history.loading = true;
            if more { l.history.shown } else { 0 }
        };
        let request = MusicRequest::History {
            offset: u32::try_from(offset).unwrap_or(u32::MAX),
            limit: PAGE,
        };
        self.state().set_list_loading(true);
        self.read(app, GEN_HISTORY, request, move |ui, app, res| {
            ui.state().set_list_loading(false);
            match res {
                Ok(MusicResponse::History { entries, total }) => {
                    ui.local
                        .borrow_mut()
                        .history
                        .arrived(entries.len(), total, more);
                    let rows = rows::history_rows(&entries, rows::now_ms());
                    ui.show_page(app, LIST_HISTORY, rows, more);
                }
                Ok(_) => ui.show_error(UNEXPECTED),
                Err(e) => ui.show_error(&e),
            }
        });
    }

    pub(super) fn load_library(self: &Rc<Self>, app: &Rc<MusicPresenter>, more: bool) {
        let ms = self.state();
        let offset = {
            let mut l = self.local.borrow_mut();
            l.library.loading = true;
            if more { l.library.shown } else { 0 }
        };
        let query = ms.get_library_query().trim().to_string();
        let searching = !query.is_empty();
        let request = MusicRequest::Library {
            query,
            sort: usize::try_from(ms.get_library_sort())
                .ok()
                .and_then(|i| SORTS.get(i))
                .map_or(MusicLibrarySort::Recent, |(_, s)| *s),
            offset: u32::try_from(offset).unwrap_or(u32::MAX),
            limit: PAGE,
        };
        ms.set_list_loading(true);
        self.read(app, GEN_LIBRARY, request, move |ui, app, res| {
            ui.state().set_list_loading(false);
            match res {
                Ok(MusicResponse::Library {
                    entries,
                    total,
                    total_bytes,
                }) => {
                    ui.local
                        .borrow_mut()
                        .library
                        .arrived(entries.len(), total, more);
                    ui.state().set_library_summary(
                        rows::library_summary(total, total_bytes, searching).into(),
                    );
                    ui.show_page(app, LIST_LIBRARY, rows::library_rows(&entries), more);
                }
                Ok(_) => ui.show_error(UNEXPECTED),
                Err(e) => ui.show_error(&e),
            }
        });
    }

    pub(super) fn show_page(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        list: i32,
        rows: Vec<MusicRow>,
        more: bool,
    ) {
        if more {
            self.append_rows(app, list, rows);
        } else {
            self.show_rows(app, list, rows);
        }
        self.load_more(app, list);
    }
}
