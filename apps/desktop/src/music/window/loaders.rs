//! Async tab loaders (History, Library, Playlists) for `MusicWin`.

use super::*;

impl MusicWin {
    pub(super) fn load_tab_if_needed(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let loaded = self.local.borrow().loaded;
        let needed = match self.state().get_tab() {
            TAB_HISTORY => !loaded[0],
            TAB_LIBRARY => !loaded[1],
            TAB_PLAYLISTS => !loaded[2],
            _ => false,
        };
        if needed {
            self.load_tab(app);
        }
    }

    pub(super) fn load_tab(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        match self.state().get_tab() {
            TAB_HISTORY => self.load_history(app, false),
            TAB_LIBRARY => self.load_library(app, false),
            TAB_PLAYLISTS => self.load_playlists(app),
            _ => {}
        }
    }

    pub(super) fn next_gen(&self, list: usize) -> u64 {
        let mut l = self.local.borrow_mut();
        l.generation[list] += 1;
        l.generation[list]
    }

    pub(super) fn current_gen(&self, list: usize) -> u64 {
        self.local.borrow().generation[list]
    }

    pub(super) fn load_history(self: &Rc<Self>, app: &Rc<MusicPresenter>, more: bool) {
        let Some(bot) = self.bot() else {
            return;
        };
        let offset = if more {
            u32::try_from(self.local.borrow().history.len()).unwrap_or(u32::MAX)
        } else {
            0
        };
        let generation = self.next_gen(GEN_HISTORY);
        self.state().set_list_loading(true);
        let w = Rc::downgrade(self);
        super::super::send(
            app,
            bot,
            MusicRequest::History {
                offset,
                limit: PAGE,
            },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_HISTORY) != generation {
                    return;
                }
                ui.state().set_list_loading(false);
                match res {
                    Ok(BotPanelResponse::Music(MusicResponse::History { entries, total })) => {
                        {
                            let mut l = ui.local.borrow_mut();
                            if !more {
                                l.history.clear();
                            }
                            l.history.extend(entries);
                            l.history_total = total;
                            l.loaded[0] = true;
                        }
                        let (rows, has_more) = {
                            let l = ui.local.borrow();
                            (
                                rows::history_rows(&l.history, rows::now_ms()),
                                (l.history.len() as u64) < u64::from(l.history_total),
                            )
                        };
                        sync(&ui.history, ui.prepare(app, LIST_HISTORY, rows));
                        ui.state().set_history_more(has_more);
                    }
                    Ok(_) => ui.show_error("The bot gave an unexpected answer."),
                    Err(e) => ui.show_error(&e),
                }
            },
        );
    }

    pub(super) fn load_library(self: &Rc<Self>, app: &Rc<MusicPresenter>, more: bool) {
        let Some(bot) = self.bot() else {
            return;
        };
        let ms = self.state();
        let offset = if more {
            u32::try_from(self.local.borrow().library.len()).unwrap_or(u32::MAX)
        } else {
            0
        };
        let sort = usize::try_from(ms.get_library_sort())
            .ok()
            .and_then(|i| SORTS.get(i))
            .map_or(MusicLibrarySort::Recent, |(_, s)| *s);
        let query = ms.get_library_query().trim().to_string();
        let generation = self.next_gen(GEN_LIBRARY);
        ms.set_list_loading(true);
        let w = Rc::downgrade(self);
        super::super::send(
            app,
            bot,
            MusicRequest::Library {
                query,
                sort,
                offset,
                limit: PAGE,
            },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_LIBRARY) != generation {
                    return;
                }
                ui.state().set_list_loading(false);
                match res {
                    Ok(BotPanelResponse::Music(MusicResponse::Library {
                        entries,
                        total,
                        total_bytes,
                    })) => {
                        {
                            let mut l = ui.local.borrow_mut();
                            if !more {
                                l.library.clear();
                            }
                            l.library.extend(entries);
                            l.library_total = total;
                            l.library_bytes = total_bytes;
                            l.loaded[1] = true;
                        }
                        let (rows, has_more, summary) = {
                            let l = ui.local.borrow();
                            (
                                rows::library_rows(&l.library),
                                (l.library.len() as u64) < u64::from(l.library_total),
                                rows::library_summary(
                                    l.library.len(),
                                    l.library_total,
                                    l.library_bytes,
                                    !ui.state().get_library_query().trim().is_empty(),
                                ),
                            )
                        };
                        sync(&ui.library, ui.prepare(app, LIST_LIBRARY, rows));
                        ui.state().set_library_more(has_more);
                        ui.state().set_library_summary(summary.into());
                    }
                    Ok(_) => ui.show_error("The bot gave an unexpected answer."),
                    Err(e) => ui.show_error(&e),
                }
            },
        );
    }

    pub(super) fn load_playlists(self: &Rc<Self>, app: &Rc<MusicPresenter>) {
        let Some(bot) = self.bot() else {
            return;
        };
        let generation = self.next_gen(GEN_PLAYLISTS);
        let w = Rc::downgrade(self);
        super::super::send(app, bot, MusicRequest::Playlists, move |app, res| {
            let Some(ui) = w.upgrade() else {
                return;
            };
            if ui.current_gen(GEN_PLAYLISTS) != generation {
                return;
            }
            match res {
                Ok(BotPanelResponse::Music(MusicResponse::Playlists(lists))) => {
                    sync(&ui.playlists, rows::playlist_rows(&lists));
                    {
                        let mut l = ui.local.borrow_mut();
                        l.playlists = lists;
                        l.loaded[2] = true;
                    }
                    ui.apply_playlist_filter();
                    ui.finish_add_after_create(app);
                    // Keep the open playlist if it still exists, else open the first.
                    let selected = i64::from(ui.state().get_playlist_id());
                    let keep = {
                        let l = ui.local.borrow();
                        l.playlists
                            .iter()
                            .find(|p| p.id == selected)
                            .or_else(|| l.playlists.first())
                            .map(|p| p.id)
                    };
                    match keep {
                        Some(id) => ui.select_playlist(app, id),
                        None => {
                            ui.state().set_playlist_id(-1);
                            ui.state().set_playlist_total_items(0);
                            ui.items.set_vec(Vec::new());
                        }
                    }
                }
                Ok(_) => ui.show_error("The bot gave an unexpected answer."),
                Err(e) => ui.show_error(&e),
            }
        });
    }

    pub(super) fn select_playlist(self: &Rc<Self>, app: &Rc<MusicPresenter>, id: i64) {
        let Some(bot) = self.bot() else {
            return;
        };
        let ms = self.state();
        let previous = i64::from(ms.get_playlist_id());
        ms.set_playlist_id(i32::try_from(id).unwrap_or(-1));
        if let Some(p) = self.local.borrow().playlists.iter().find(|p| p.id == id) {
            ms.set_playlist_title(p.name.clone().into());
            ms.set_playlist_detail(rows::playlist_detail(p).into());
        }
        if previous != id {
            self.items.set_vec(Vec::new());
            ms.set_playlist_item_query("".into());
            ms.set_playlist_total_items(0);
        }
        let generation = self.next_gen(GEN_ITEMS);
        let w = Rc::downgrade(self);
        super::super::send(
            app,
            bot,
            MusicRequest::PlaylistItems { playlist_id: id },
            move |app, res| {
                let Some(ui) = w.upgrade() else {
                    return;
                };
                if ui.current_gen(GEN_ITEMS) != generation {
                    return;
                }
                match res {
                    Ok(BotPanelResponse::Music(MusicResponse::PlaylistItems { items, .. })) => {
                        ui.local.borrow_mut().items = items;
                        ui.apply_playlist_items_filter(app);
                    }
                    Ok(_) => ui.show_error("The bot gave an unexpected answer."),
                    Err(e) => ui.show_error(&e),
                }
            },
        );
    }

    pub(super) fn apply_playlist_filter(&self) {
        let query = self.state().get_playlist_query().trim().to_lowercase();
        let l = self.local.borrow();
        let matched: Vec<_> = l
            .playlists
            .iter()
            .filter(|p| query.is_empty() || p.name.to_lowercase().contains(&query))
            .cloned()
            .collect();
        drop(l);
        sync(&self.filtered_playlists, rows::playlist_rows(&matched));
    }

    pub(super) fn apply_playlist_items_filter(&self, app: &Rc<MusicPresenter>) {
        let query = self.state().get_playlist_item_query().trim().to_lowercase();
        let l = self.local.borrow();
        let total = i32::try_from(l.items.len()).unwrap_or(i32::MAX);
        let matched: Vec<_> = l
            .items
            .iter()
            .filter(|item| {
                if query.is_empty() {
                    return true;
                }
                let t = &item.track;
                t.title.to_lowercase().contains(&query)
                    || t.artist
                        .as_deref()
                        .is_some_and(|a| a.to_lowercase().contains(&query))
                    || t.url
                        .as_deref()
                        .is_some_and(|u| u.to_lowercase().contains(&query))
            })
            .cloned()
            .collect();
        drop(l);
        self.state().set_playlist_total_items(total);
        let rows = self.prepare(app, LIST_ITEMS, rows::playlist_item_rows(&matched));
        sync(&self.items, rows);
    }
}
