//! Moving files and folders: by dragging them onto a folder, or with the Move dialog.
use std::collections::HashSet;
use std::rc::Rc;

use mumina_client_core::{FilesPlace, FolderId, SharedFileView};
use slint::{ModelRc, VecModel};

use super::tree::{Place, Tree};
use super::{FilesUi, actions, render};
use crate::app::FilesPresenter;

/// The Move dialog, and the last move for Undo.
#[derive(Default)]
pub(super) struct Moving {
    ids: Vec<String>,
    target: Option<Place>,
    expanded: HashSet<Place>,
    undo: Vec<Step>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct Step {
    files: Vec<String>,
    folders: Vec<FolderId>,
    to: FilesPlace,
}

/// What moving something somewhere comes down to.
#[derive(Debug, PartialEq, Eq)]
struct Plan {
    step: Step,
    /// What belongs to other people and stays where it is.
    kept: usize,
    /// How to take it back. Empty when that is not possible: moving a file that was only posted
    /// in chat shares it here as well.
    undo: Vec<Step>,
}

/// `None` when nothing can go there, or everything is there already.
fn plan(tree: &Tree<'_>, all: &[SharedFileView], ids: &[String], to: Place) -> Option<Plan> {
    let target = tree.target(to)?;
    let mut kept = 0;
    let mut undo: Vec<Step> = Vec::new();
    let mut can_undo = true;
    let mut back = |from: Place, file: Option<&str>, folder: Option<FolderId>| {
        let Some(from) = tree.target(from) else {
            can_undo = false;
            return;
        };
        let at = undo.iter().position(|s| s.to == from).unwrap_or_else(|| {
            undo.push(Step {
                files: Vec::new(),
                folders: Vec::new(),
                to: from,
            });
            undo.len() - 1
        });
        undo[at].files.extend(file.map(str::to_owned));
        undo[at].folders.extend(folder);
    };

    let mut folders = Vec::new();
    for place in ids.iter().filter_map(|id| Place::parse(id)) {
        let (Place::Folder(id), Some(folder)) = (place, tree.folder(place)) else {
            continue;
        };
        if tree.parent(place) == to || tree.is_in(to, place) {
            continue;
        }
        if folder.can_manage {
            back(tree.parent(place), None, Some(id));
            folders.push(id);
        } else {
            kept += 1;
        }
    }
    let mut files = Vec::new();
    let chosen: HashSet<&str> = ids.iter().map(String::as_str).collect();
    for file in all.iter().filter(|f| chosen.contains(f.media_id.as_str())) {
        let from = Place::of(file);
        // Files in a folder that moves go with it.
        let along = tree.path(from).iter().any(|p| match p {
            Place::Folder(id) => folders.contains(id),
            _ => false,
        });
        if from == to || along {
            continue;
        }
        if file.can_manage {
            back(from, Some(&file.media_id), None);
            files.push(file.media_id.clone());
        } else {
            kept += 1;
        }
    }
    if files.is_empty() && folders.is_empty() {
        return None;
    }
    Some(Plan {
        step: Step {
            files,
            folders,
            to: target,
        },
        kept,
        undo: if can_undo { undo } else { Vec::new() },
    })
}

impl FilesUi {
    fn plan(&self, ids: &[String], to: Place) -> Option<Plan> {
        self.with_tree(|tree, l| {
            let files = l.view.as_ref().map_or(&[][..], |v| &v.files);
            plan(tree, files, ids, to)
        })
    }

    pub(super) fn drag_begin(self: &Rc<Self>, app: &Rc<FilesPresenter>, id: &str) {
        if !self.local.borrow().selected.contains(id) {
            self.choose(app, id, false, false);
        }
        let fs = self.state();
        let subject = fs.get_subject();
        fs.set_drag_item(subject.item);
        fs.set_drag_count(subject.count);
        fs.set_drag_target("".into());
        fs.set_drag_active(true);
    }

    pub(super) fn can_drop(&self, key: &str) -> bool {
        Place::parse(key).is_some_and(|to| self.plan(&self.selection(), to).is_some())
    }

    pub(super) fn drop_dragged(self: &Rc<Self>, app: &Rc<FilesPresenter>) {
        let fs = self.state();
        let target = fs.get_drag_target();
        fs.set_drag_active(false);
        fs.set_drag_target("".into());
        if let Some(to) = Place::parse(&target) {
            self.move_to(app, &self.selection(), to);
        }
    }

    fn move_to(self: &Rc<Self>, app: &Rc<FilesPresenter>, ids: &[String], to: Place) {
        let Some(plan) = self.plan(ids, to) else {
            return;
        };
        let n = plan.step.files.len() + plan.step.folders.len();
        let what = if n == 1 {
            let subject = self.subject(ids);
            if subject.count == 1 {
                format!("“{}”", subject.item.name)
            } else {
                "1 item".into()
            }
        } else {
            format!("{n} items")
        };
        let place = self.with_tree(|tree, _| tree.path_text(to));
        let mut text = format!("Moved {what} to {place}.");
        match plan.kept {
            0 => {}
            1 => text.push_str(" 1 item belongs to someone else and stayed."),
            kept => text.push_str(&format!(" {kept} items belong to others and stayed.")),
        }
        self.run(app, vec![plan.step], text, plan.undo);
    }

    fn run(
        self: &Rc<Self>,
        app: &Rc<FilesPresenter>,
        steps: Vec<Step>,
        text: String,
        undo: Vec<Step>,
    ) {
        let ctrl = app.ctrl();
        let me = Rc::clone(self);
        let generation = self.local.borrow().generation;
        app.spawn(
            async move {
                for step in steps {
                    for id in step.folders {
                        ctrl.move_shared_folder(id, step.to).await?;
                    }
                    if !step.files.is_empty() {
                        ctrl.move_shared_files(step.files, step.to).await?;
                    }
                }
                Ok::<_, mumina_client_core::ClientError>(())
            },
            move |_, result| {
                if generation != me.local.borrow().generation {
                    return;
                }
                match result {
                    Ok(()) => {
                        actions::notice(&me, text);
                        me.state().set_can_undo(!undo.is_empty());
                        me.local.borrow_mut().moving.undo = undo;
                    }
                    Err(e) => actions::error(&me, format!("Could not move everything: {e}")),
                }
            },
        );
    }

    pub(super) fn undo_move(self: &Rc<Self>, app: &Rc<FilesPresenter>) {
        let steps = std::mem::take(&mut self.local.borrow_mut().moving.undo);
        if !steps.is_empty() {
            self.state().set_can_undo(false);
            self.run(app, steps, "Moved back.".into(), Vec::new());
        }
    }

    pub(super) fn move_ask(&self, ids: Vec<String>) {
        let subject = self.subject(&ids);
        if !subject.can_move {
            return;
        }
        // Open the tree where these are now.
        let from = match ids.iter().find_map(|id| Place::parse(id)) {
            Some(folder) => self.with_tree(|tree, _| tree.parent(folder)),
            None => self
                .files_of(&ids)
                .first()
                .map(Place::of)
                .unwrap_or_default(),
        };
        let path = self.with_tree(|tree, _| tree.path(from));
        {
            let mut l = self.local.borrow_mut();
            l.moving.ids = ids;
            l.moving.expanded = path.into_iter().collect();
        }
        let fs = self.state();
        let title = if subject.count == 1 {
            format!("Move “{}”", subject.item.name)
        } else {
            format!("Move {} items", subject.count)
        };
        fs.set_move_title(title.into());
        self.move_pick(match from {
            Place::Chat(id) => Place::Channel(id),
            place => place,
        });
        fs.set_move_open(true);
    }

    pub(super) fn move_pick(&self, place: Place) {
        self.local.borrow_mut().moving.target = Some(place);
        self.render_move();
    }

    pub(super) fn move_fold(&self, key: &str) {
        let Some(place) = Place::parse(key) else {
            return;
        };
        let mut l = self.local.borrow_mut();
        if !l.moving.expanded.remove(&place) {
            l.moving.expanded.insert(place);
        }
        drop(l);
        self.render_move();
    }

    /// Fold the dialog's tree out so that `place` shows, and pick it.
    pub(super) fn move_reveal(&self, place: Place) {
        let mut path = self.with_tree(|tree, _| tree.path(place));
        path.pop();
        self.local.borrow_mut().moving.expanded.extend(path);
        self.move_pick(place);
    }

    pub(super) fn render_move(&self) {
        let fs = self.state();
        let (rows, target, where_to, ok) = self.with_tree(|tree, l| {
            // Nothing moves into chat, or into itself.
            let moving = |p: Place| l.moving.ids.iter().any(|id| Place::parse(id) == Some(p));
            let shown = |p: Place| !matches!(p, Place::Chat(_)) && !moving(p);
            let rows = tree.rows(&l.moving.expanded, &shown).into_iter();
            let target = l.moving.target.filter(|p| tree.exists(*p));
            let files = l.view.as_ref().map_or(&[][..], |v| &v.files);
            let ok = target.is_some_and(|to| plan(tree, files, &l.moving.ids, to).is_some());
            (
                rows.map(render::tree_row).collect::<Vec<_>>(),
                target.map(Place::key).unwrap_or_default(),
                target.map(|p| tree.path_text(p)).unwrap_or_default(),
                ok,
            )
        });
        fs.set_move_tree(ModelRc::new(VecModel::from(rows)));
        fs.set_move_target(target.into());
        fs.set_move_where(where_to.into());
        fs.set_move_ok(ok);
    }

    pub(super) fn move_accept(self: &Rc<Self>, app: &Rc<FilesPresenter>) {
        self.state().set_move_open(false);
        let (ids, target) = {
            let mut l = self.local.borrow_mut();
            (std::mem::take(&mut l.moving.ids), l.moving.target)
        };
        if let Some(to) = target {
            self.move_to(app, &ids, to);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tree::tests::library;

    #[test]
    fn only_what_is_ours_moves_and_nothing_into_itself() {
        // #Lobby holds folders 2 and 3, and 3 holds 10.
        let (channels, mut view) = library();
        for file in &mut view.files {
            file.can_manage = file.filename != "side";
        }
        let id = |name: &str| {
            let mut files = view.files.iter();
            files.find(|f| f.filename == name).unwrap().media_id.clone()
        };
        let tree = Tree::new(&channels, Some(&view), |_| true);
        let to = |ids: &[String], to| plan(&tree, &view.files, ids, to);
        let (two, three, ten) = (Place::Folder(2), Place::Folder(3), Place::Folder(10));

        assert_eq!(to(&[three.key()], ten), None);
        assert_eq!(to(&[three.key()], three), None);
        assert_eq!(to(&[three.key()], Place::Channel(1)), None);
        assert_eq!(to(&[id("top")], Place::Channel(1)), None);
        assert_eq!(to(&[id("side")], three), None);
        assert_eq!(to(&[id("top")], Place::Chat(1)), None);
        assert_eq!(to(&[id("top")], Place::All), None);

        // "deep" is in folder 10, which goes along with folder 3.
        let ids = [three.key(), id("deep"), id("top"), id("side")];
        let plan = to(&ids, Place::Channel(2)).expect("plan");
        assert_eq!(plan.step.folders, [3]);
        assert_eq!(plan.step.files, [id("top")]);
        assert_eq!(plan.step.to, FilesPlace::channel(2));
        assert_eq!(plan.kept, 1);
        let back = Step {
            to: FilesPlace::channel(1),
            ..plan.step
        };
        assert_eq!(plan.undo, [back]);

        // What was only in chat is shared by moving it: that cannot be undone.
        let posted = to(&[id("posted")], two).expect("plan");
        assert_eq!((posted.step.files.len(), posted.undo.len()), (1, 0));
    }
}
