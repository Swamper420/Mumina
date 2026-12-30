//! Selection, history and the way through the folders. All of it uses ids, whatever order the items
//! are shown in.
use super::tree::Place;
use super::{FilesUi, SharedFileView, preferences, view::Spot};
use crate::app::FilesPresenter;
use slint::SharedString;
use std::{collections::HashSet, rc::Rc};

#[derive(Default)]
pub(super) struct History {
    past: Vec<Spot>,
    current: Option<Spot>,
    future: Vec<Spot>,
}
impl History {
    pub(super) fn visit(&mut self, next: Spot) {
        if let Some(old) = self.current.replace(next.clone())
            && old != next
        {
            self.future.clear();
            // Typing on in a search is one step.
            let typed = old.place == next.place && old.category == next.category;
            if !typed || old.query.is_empty() || next.query.is_empty() {
                self.past.push(old);
                if self.past.len() > 64 {
                    self.past.remove(0);
                }
            }
        }
    }
    fn step(&mut self, dir: i32) -> Option<Spot> {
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

    /// Open a folder. A search or filter belongs to the folder it was made in.
    pub(super) fn go(&self, place: Place) {
        self.local.borrow_mut().select_next = None;
        self.enter(Spot {
            place,
            ..Spot::default()
        });
    }

    /// Open the folder of `id` and select it there.
    pub(super) fn show_in(&self, place: Place, id: String) {
        self.local.borrow_mut().select_next = Some(id);
        self.enter(Spot {
            place,
            ..Spot::default()
        });
    }

    /// Open the folder this one is in. Except on phones, where a selection takes over the taps,
    /// the folder one came from is selected there.
    pub(super) fn go_up(&self, touch: bool) {
        let place = self.place();
        if place != Place::All {
            let up = self.with_tree(|tree, _| tree.parent(place));
            if touch {
                self.go(up);
            } else {
                self.show_in(up, place.key());
            }
        }
    }

    pub(super) fn history(&self, dir: i32) {
        let step = self.local.borrow_mut().history.step(dir);
        if let Some(spot) = step {
            self.enter(spot);
        }
    }

    /// The page is left: when it opens again, Back leaves it at once. Forward still leads on.
    pub(super) fn forget_past(&self) {
        self.local.borrow_mut().history.past.clear();
        self.state().set_can_back(false);
    }

    fn enter(&self, spot: Spot) {
        let fs = self.state();
        let moved = self.place() != spot.place;
        fs.set_place(spot.place.key().into());
        fs.set_category(spot.category);
        fs.set_search_open(!spot.query.is_empty());
        fs.set_query(spot.query.into());
        fs.set_nav_open(false);
        fs.set_details_page(false);
        if moved {
            // Fold the tree out as far as the open folder.
            let mut path = self.with_tree(|tree, _| tree.path(spot.place));
            path.pop();
            let mut l = self.local.borrow_mut();
            l.expanded.extend(path);
            l.selected.clear();
            l.anchor.clear();
        }
        self.render();
    }

    pub(super) fn fold(&self, key: &str) {
        let Some(place) = Place::parse(key) else {
            return;
        };
        let mut l = self.local.borrow_mut();
        if !l.expanded.remove(&place) {
            l.expanded.insert(place);
        }
        drop(l);
        self.render_tree();
    }

    pub(super) fn record(&self, id: &str) {
        let mut l = self.local.borrow_mut();
        l.opened.retain(|i| i != id);
        l.opened.insert(0, id.to_owned());
        l.opened.truncate(100);
        drop(l);
        if self.place() == Place::Opened {
            self.render();
        }
    }

    /// Ids of everything selected, in display order.
    pub(super) fn selection(&self) -> Vec<String> {
        let l = self.local.borrow();
        let selected = |id: &&String| l.selected.contains(*id);
        l.shown.iter().filter(selected).cloned().collect()
    }

    /// The files among `ids`.
    pub(super) fn files_of(&self, ids: &[String]) -> Vec<SharedFileView> {
        let l = self.local.borrow();
        let files = l.view.iter().flat_map(|v| &v.files);
        files
            .filter(|f| ids.contains(&f.media_id))
            .cloned()
            .collect()
    }

    /// Forget what is not on screen any more, and bring the buttons and details up to date.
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
        fs.set_can_back(!history.past.is_empty());
        fs.set_can_forward(!history.future.is_empty());
        if selected.is_empty() {
            fs.set_cursor(-1);
        } else if usize::try_from(fs.get_cursor())
            .ok()
            .and_then(|at| shown.get(at))
            .is_none_or(|id| !selected.contains(id))
        {
            let at = shown
                .iter()
                .position(|id| id == anchor)
                .or_else(|| shown.iter().position(|id| selected.contains(id)));
            fs.set_cursor(at.and_then(|at| i32::try_from(at).ok()).unwrap_or(-1));
        }
        drop(l);
        self.show_subject();
    }

    pub(super) fn show_subject(&self) {
        let fs = self.state();
        let ids = self.selection();
        fs.set_selection_count(i32::try_from(ids.len()).unwrap_or_default());
        fs.set_subject(self.subject(&ids));
        if ids.is_empty() && crate::FilesMenu::Items == fs.get_menu() {
            let of_selection = self.local.borrow().menu_place.is_none();
            if of_selection {
                fs.set_menu(crate::FilesMenu::None);
            }
        }
    }

    pub(super) fn choose(
        self: &Rc<Self>,
        app: &Rc<FilesPresenter>,
        id: &str,
        ctrl: bool,
        shift: bool,
    ) {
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
        let at = shown.iter().position(|s| s == id);
        drop(l);
        let at = at.and_then(|at| i32::try_from(at).ok()).unwrap_or(-1);
        self.state().set_cursor(at);
        for key in changed {
            self.mark(&key);
        }
        self.reconcile();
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

    pub(super) fn clear_filters(&self) {
        let fs = self.state();
        fs.set_query(SharedString::new());
        fs.set_search_open(false);
        fs.set_category(0);
        self.render();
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
            h.visit(Spot {
                query: q.into(),
                ..Spot::default()
            });
        }
        assert!(h.step(-1).unwrap().query.is_empty());
        assert_eq!(h.step(1).unwrap().query, "ab");
        h.visit(Spot {
            place: Place::Channel(1),
            ..Spot::default()
        });
        assert_eq!(h.step(-1).unwrap().query, "ab");
        assert!(h.step(1).is_some_and(|s| s.place == Place::Channel(1)));
        assert!(h.step(1).is_none());
    }
}
