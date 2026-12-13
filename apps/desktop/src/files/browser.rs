//! Selection and navigation use media IDs, independent of sort order or recycled Slint rows.
use super::{FilesUi, SharedFileView, preferences, view::Filters};
use crate::{FileRow, FileTile, app::App, chat::format_bytes};
use slint::{Model, SharedString};
use std::{collections::HashSet, rc::Rc};

#[derive(Default)]
pub(super) struct History {
    past: Vec<Filters>,
    current: Option<Filters>,
    future: Vec<Filters>,
}
impl History {
    pub(super) fn visit(&mut self, mut next: Filters) {
        // Store only whether the shortcut is enabled, not a copy of the access log.
        if let Some(ids) = &mut next.accessed {
            ids.clear();
        }
        if let Some(old) = self.current.replace(next.clone())
            && old != next
        {
            self.future.clear();
            let mut without_query = old.clone();
            without_query.query.clone_from(&next.query);
            if without_query != next || old.query.is_empty() || next.query.is_empty() {
                self.past.push(old);
                if self.past.len() > 64 {
                    self.past.remove(0);
                }
            }
        }
    }
    fn step(&mut self, dir: i32) -> Option<Filters> {
        let (from, to) = if dir < 0 {
            (&mut self.past, &mut self.future)
        } else {
            (&mut self.future, &mut self.past)
        };
        let next = from.pop()?;
        if let Some(old) = self.current.replace(next.clone()) {
            to.push(old);
        }
        Some(next)
    }
}

fn choose(
    shown: &[String],
    selected: &mut HashSet<String>,
    anchor: &mut String,
    id: &str,
    ctrl: bool,
    shift: bool,
) {
    if !ctrl {
        selected.clear();
    }
    let Some(end) = shown.iter().position(|v| v == id) else {
        anchor.clear();
        return;
    };
    if shift && let Some(start) = shown.iter().position(|v| v == anchor) {
        selected.extend(shown[start.min(end)..=start.max(end)].iter().cloned());
    } else {
        if !ctrl || !selected.remove(id) {
            selected.insert(id.to_owned());
        }
        *anchor = id.to_owned();
    }
}

impl FilesUi {
    pub(super) fn changed(&self) {
        self.render();
        preferences::save(self);
    }
    pub(super) fn history(&self, dir: i32) {
        let Some(f) = self.local.borrow_mut().history.step(dir) else {
            return;
        };
        let fs = self.state();
        fs.set_folder(f.folder);
        fs.set_category(f.category);
        fs.set_query(f.query.into());
        fs.set_mine(f.mine);
        fs.set_recent(f.recent);
        fs.set_accessed(f.accessed.is_some());
        fs.set_library_only(f.library_only);
        fs.set_show_bots(f.show_bots);
        fs.set_sort_index(i32::try_from(f.sort).unwrap_or_default());
        preferences::save(self);
        self.render();
    }
    pub(super) fn record(&self, id: &str) {
        let mut l = self.local.borrow_mut();
        l.accessed.retain(|i| i != id);
        l.accessed.insert(0, id.to_owned());
        l.accessed.truncate(100);
        drop(l);
        if self.state().get_accessed() {
            self.render();
        }
    }
    pub(super) fn selection(&self) -> Vec<SharedFileView> {
        let l = self.local.borrow();
        l.view
            .iter()
            .flat_map(|v| &v.files)
            .filter(|f| l.selected.contains(&f.media_id))
            .cloned()
            .collect()
    }
    pub(super) fn reconcile(&self) {
        let fs = self.state();
        let mut l = self.local.borrow_mut();
        let super::Local {
            selected,
            shown,
            history,
            anchor,
            requests,
            thumbs,
            ..
        } = &mut *l;
        let visible: HashSet<_> = shown.iter().map(String::as_str).collect();
        selected.retain(|id| visible.contains(id.as_str()));
        if !visible.contains(anchor.as_str()) {
            anchor.clear();
        }
        requests.retain(|id, _| visible.contains(id.as_str()));
        thumbs.retain_requests(&visible);
        let current = fs.get_selected_id();
        let pos = shown
            .iter()
            .position(|id| id == current.as_str() && selected.contains(id))
            .or_else(|| shown.iter().position(|id| selected.contains(id)));
        let id = pos
            .map(|p| SharedString::from(shown[p].as_str()))
            .unwrap_or_default();
        let back = !history.past.is_empty();
        let forward = !history.future.is_empty();
        drop(l);
        fs.set_can_back(back);
        fs.set_can_forward(forward);
        fs.set_selected_id(id);
        fs.set_cursor(pos.and_then(|p| i32::try_from(p).ok()).unwrap_or(-1));
        let files = self.selection();
        fs.set_selection_count(i32::try_from(files.len()).unwrap_or_default());
        fs.set_selection_summary(
            format!(
                "{} selected · {}",
                files.len(),
                format_bytes(files.iter().map(|f| f.byte_len).sum())
            )
            .into(),
        );
        fs.set_removable(!files.is_empty() && files.iter().all(|f| f.can_manage && f.in_library));
        if files.is_empty() {
            fs.set_menu(false);
        }
    }
    pub(super) fn choose(self: &Rc<Self>, app: &Rc<App>, id: &str, ctrl: bool, shift: bool) {
        let mut l = self.local.borrow_mut();
        let super::Local {
            selected,
            shown,
            anchor,
            ..
        } = &mut *l;
        let old = selected.clone();
        choose(shown, selected, anchor, id, ctrl, shift);
        let changed: Vec<_> = old.symmetric_difference(selected).cloned().collect();
        drop(l);
        self.state().set_selected_id(id.into());
        self.reconcile();
        if changed.len() > 32 {
            self.render();
            return;
        }
        for key in changed {
            self.update_tile(&key);
        }
        self.render_details();
        if !id.is_empty() {
            self.want_thumb(app, id);
        }
    }
    pub(super) fn select_all(&self) {
        let mut l = self.local.borrow_mut();
        l.selected = l.shown.iter().cloned().collect();
        drop(l);
        self.render();
    }
    pub(super) fn navigate(self: &Rc<Self>, app: &Rc<App>, delta: i32, shift: bool) {
        let l = self.local.borrow();
        let fs = self.state();
        let cur = fs.get_cursor();
        let step = if delta.abs() == 2 {
            if fs.get_view_mode() == 0 {
                i32::try_from(l.columns).unwrap_or(1)
            } else {
                1
            }
        } else {
            1
        };
        let pos = if cur < 0 {
            0
        } else {
            (cur + delta.signum() * step).max(0)
        };
        let Some(id) = l
            .shown
            .get(usize::try_from(pos).unwrap_or_default())
            .cloned()
        else {
            return;
        };
        drop(l);
        self.choose(app, &id, false, shift);
    }
}

pub(super) fn sync_models(ui: &FilesUi, tiles: Vec<FileTile>, rows: Vec<FileRow>) {
    for (i, tile) in tiles.iter().enumerate() {
        if i >= ui.list.row_count() {
            ui.list.push(tile.clone());
        } else if ui.list.row_data(i).as_ref() != Some(tile) {
            ui.list.set_row_data(i, tile.clone());
        }
    }
    while ui.list.row_count() > tiles.len() {
        ui.list.remove(ui.list.row_count() - 1);
    }
    let n = rows.len();
    for (i, row) in rows.into_iter().enumerate() {
        if let Some(old) = ui.rows.row_data(i) {
            if !old.tiles.iter().eq(row.tiles.iter()) {
                ui.rows.set_row_data(i, row);
            }
        } else {
            ui.rows.push(row);
        }
    }
    while ui.rows.row_count() > n {
        ui.rows.remove(ui.rows.row_count() - 1);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn range_toggle_and_reverse() {
        let ids = ["a", "b", "c", "d"].map(String::from);
        let mut set = HashSet::new();
        let mut anchor = String::new();
        choose(&ids, &mut set, &mut anchor, "c", false, false);
        choose(&ids, &mut set, &mut anchor, "a", false, true);
        assert_eq!(set.len(), 3);
        choose(&ids, &mut set, &mut anchor, "b", true, false);
        assert_eq!(set, HashSet::from(["a".into(), "c".into()]));
        choose(&ids, &mut set, &mut anchor, "", false, false);
        assert!(set.is_empty());
    }
    #[test]
    fn history_groups_typing() {
        let mut h = History::default();
        for q in ["", "a", "ab"] {
            h.visit(Filters {
                query: q.into(),
                ..Default::default()
            });
        }
        assert!(h.step(-1).unwrap().query.is_empty());
        assert_eq!(h.step(1).unwrap().query, "ab");
    }
}
