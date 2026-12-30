//! The song lists: their rows, which ones are picked, playing and on screen.

use super::*;

/// How much of a list the bot pages out has been read.
#[derive(Debug, Default)]
pub(super) struct Paged {
    pub loaded: bool,
    pub loading: bool,
    pub shown: usize,
    pub total: u32,
}

impl Paged {
    /// A page of `n` arrived (`more`: after the ones before it).
    pub(super) fn arrived(&mut self, n: usize, total: u32, more: bool) {
        self.shown = if more { self.shown + n } else { n };
        // A page that brings nothing ends the list, whatever its total says.
        self.total = if n == 0 {
            u32::try_from(self.shown).unwrap_or(u32::MAX)
        } else {
            total
        };
        self.loaded = true;
        self.loading = false;
    }

    /// The end of what is there is nearly on screen, and there is more.
    fn wants_more(&self, last: usize) -> bool {
        self.loaded && !self.loading && self.shown < self.total as usize && last + 40 >= self.shown
    }
}

impl MusicWin {
    pub(super) fn model(&self, list: i32) -> &VecModel<MusicRow> {
        match list {
            LIST_HISTORY => &self.history,
            LIST_LIBRARY => &self.library,
            LIST_ITEMS => &self.items,
            LIST_ONLINE => &self.online_songs,
            LIST_FOUND => &self.found_songs,
            _ => &self.queue,
        }
    }

    pub(super) fn row_of(&self, list: i32, id: i32) -> Option<MusicRow> {
        self.model(list)
            .iter()
            .chain(self.found_queue.iter().filter(|_| list == LIST_QUEUE))
            .find(|r| r.id == id)
    }

    pub(super) fn ids(&self, list: i32) -> Vec<i32> {
        self.model(list).iter().map(|r| r.id).collect()
    }

    /// Selection and "playing now" marks for a fresh row (the queue marks its own).
    pub(super) fn mark(&self, list: i32, rows: &mut [MusicRow]) {
        let l = self.local.borrow();
        for row in rows {
            row.selected = l.selection.contains(list, row.id);
            if list != LIST_QUEUE {
                row.current = is_current(&l, row);
            }
        }
    }

    /// Show `rows` in `list`, keeping covers and picks of the songs that stay.
    pub(super) fn show_rows(&self, app: &Rc<MusicPresenter>, list: i32, mut rows: Vec<MusicRow>) {
        self.local
            .borrow_mut()
            .selection
            .retain_shown(list, rows.iter().map(|r| r.id));
        self.mark(list, &mut rows);
        let model = self.model(list);
        for (row, old) in rows.iter_mut().zip(model.iter()) {
            keep_cover(row, &old);
        }
        sync(model, rows);
        self.show_selected_count();
        self.fill_covers(app);
    }

    pub(super) fn append_rows(&self, app: &Rc<MusicPresenter>, list: i32, mut rows: Vec<MusicRow>) {
        self.mark(list, &mut rows);
        self.model(list).extend(rows);
        self.fill_covers(app);
    }

    /// Another song plays: mark it in every list that shows it.
    pub(super) fn mark_current(&self) {
        let l = self.local.borrow();
        for list in LISTS {
            if list != LIST_QUEUE {
                let l = &l;
                update(self.model(list), |row| {
                    let current = is_current(l, row);
                    std::mem::replace(&mut row.current, current) != current
                });
            }
        }
        drop(l);
        self.show_playlist_current();
    }

    pub(super) fn show_playlist_current(&self) {
        let at = self.items.iter().position(|r| r.current);
        self.state()
            .set_playlist_current(at.map_or(-1, |i| i32::try_from(i).unwrap_or(-1)));
    }

    // ---- Picking rows ----

    fn show_selected_count(&self) {
        let count = self.local.borrow().selection.len();
        self.state()
            .set_selected_count(i32::try_from(count).unwrap_or(i32::MAX));
    }

    /// Change the selection, then put its marks on the rows it touches.
    fn reselect(&self, change: impl FnOnce(&mut Selection)) {
        let before = self.local.borrow().selection.list();
        change(&mut self.local.borrow_mut().selection);
        let l = self.local.borrow();
        let after = l.selection.list();
        for list in LISTS {
            if before != Some(list) && after != Some(list) {
                continue;
            }
            let set = |row: &mut MusicRow| {
                let selected = l.selection.contains(list, row.id);
                std::mem::replace(&mut row.selected, selected) != selected
            };
            update(self.model(list), set);
            if list == LIST_QUEUE {
                update(&self.found_queue, set);
            }
        }
        drop(l);
        self.show_selected_count();
    }

    pub(super) fn row_click(&self, list: i32, id: i32, ctrl: bool, shift: bool) {
        let ids = self.ids(list);
        self.reselect(|s| s.click(list, id, ctrl, shift, &ids));
    }

    /// The list on screen.
    fn shown_list(&self) -> Option<i32> {
        let ms = self.state();
        if ms.get_search_open() {
            return match ms.get_search_group() {
                4 => Some(LIST_FOUND),
                online::MUSIC | online::VIDEOS => Some(LIST_ONLINE),
                _ => None,
            };
        }
        match ms.get_tab() {
            MusicTab::Queue => Some(LIST_QUEUE),
            MusicTab::History => Some(LIST_HISTORY),
            MusicTab::Songs => Some(LIST_LIBRARY),
            MusicTab::Playlists | MusicTab::Artists => {
                (ms.get_playlist_id() >= 0).then_some(LIST_ITEMS)
            }
        }
    }

    pub(super) fn select_all(&self) {
        if let Some(list) = self.shown_list() {
            let ids = self.ids(list);
            self.reselect(|s| s.select_all(list, &ids));
        }
    }

    pub(super) fn clear_selection(&self) {
        self.reselect(Selection::clear);
    }

    // ---- What is on screen ----

    pub(super) fn viewport(
        self: &Rc<Self>,
        app: &Rc<MusicPresenter>,
        list: i32,
        first: i32,
        last: i32,
    ) {
        let at = |v: i32| usize::try_from(v).unwrap_or(0);
        if let Some(slot) = self.local.borrow_mut().on_screen.get_mut(at(list)) {
            *slot = (at(first), at(last));
        }
        self.fill_covers(app);
        self.load_more(app, list);
    }

    /// Read on when the end of a paged list comes into view.
    pub(super) fn load_more(self: &Rc<Self>, app: &Rc<MusicPresenter>, list: i32) {
        let wanted = {
            let l = self.local.borrow();
            let last = |list: i32| l.on_screen[list as usize].1;
            match list {
                LIST_HISTORY => l.history.wants_more(last(list)),
                LIST_LIBRARY => l.library.wants_more(last(list)),
                LIST_FOUND => l.found.wants_more(last(list)),
                _ => false,
            }
        };
        match list {
            LIST_QUEUE => self.load_queue_page(app),
            LIST_HISTORY if wanted => self.load_history(app, true),
            LIST_LIBRARY if wanted => self.load_library(app, true),
            LIST_FOUND if wanted => self.find_songs(app, true),
            _ => {}
        }
    }
}

fn is_current(l: &WinLocal, row: &MusicRow) -> bool {
    l.seen_current
        .as_deref()
        .is_some_and(|key| row.key.as_str() == key)
}

/// The same song keeps the picture it has.
pub(super) fn keep_cover(row: &mut MusicRow, old: &MusicRow) {
    if old.has_thumb && old.key == row.key {
        row.thumb = old.thumb.clone();
        row.has_thumb = true;
    }
}

/// Run `change` on every row, writing back those it says it changed.
fn update(model: &VecModel<MusicRow>, change: impl Fn(&mut MusicRow) -> bool) {
    for i in 0..model.row_count() {
        if let Some(mut row) = model.row_data(i)
            && change(&mut row)
        {
            model.set_row_data(i, row);
        }
    }
}
