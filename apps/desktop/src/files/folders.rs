//! Making, renaming and deleting: the dialogs for folders, and those they share with files.
use std::rc::Rc;

use mumina_client_core::{ClientError, FilesPlace, SharedFileView};
use slint::SharedString;

use super::FilesUi;
use super::actions::{error, notice};
use super::tree::Place;
use super::view::amount;
use crate::FilesPrompt;
use crate::app::FilesPresenter;

/// What the text prompt is about.
pub(super) enum Prompt {
    Rename(String),
    NewFolder(FilesPlace),
}

/// What the Delete dialog asks about.
#[derive(Default)]
pub(super) struct Removal {
    folders: Vec<Place>,
    files: Vec<SharedFileView>,
    /// The folders hold files that may be deleted: the box in the dialog is about those.
    holds_files: bool,
}

fn place_of(place: FilesPlace) -> Place {
    match place.folder_id {
        Some(id) => Place::Folder(id),
        None => Place::Channel(place.channel_id),
    }
}

/// What the Delete dialog says. `inside` is what the folders hold, `foreign` how many files in
/// them are not ours, `kept` how much of the selection is not.
fn removal_text(
    folders: &[String],
    files: &[SharedFileView],
    inside: &str,
    foreign: usize,
    kept: usize,
) -> String {
    let mut text = match (folders, files) {
        ([folder], []) => format!("Delete the folder “{folder}”?"),
        ([], [file]) => format!("Delete “{}” for everyone?", file.filename),
        (folders, files) => {
            let what = amount(folders.len(), files.len(), 0);
            // Without the size.
            let what = what.rsplit_once(" · ").filter(|_| !files.is_empty());
            let what = what.map_or_else(|| amount(folders.len(), 0, 0), |(what, _)| what.into());
            format!("Delete {} for everyone?", what.replace(" · ", " and "))
        }
    };
    if !inside.is_empty() {
        let it = if folders.len() == 1 { "it" } else { "them" };
        text.push_str(&format!(
            " What is in {it} ({inside}) moves up one folder, unless you delete it too."
        ));
        match foreign {
            0 => {}
            1 => text.push_str(" 1 file in there belongs to someone else and always moves up."),
            n => text.push_str(&format!(
                " {n} files in there belong to others and always move up."
            )),
        }
    }
    // Library files leave the library, and posts are deleted where they were posted.
    let (kept_in_chat, posts): (Vec<_>, Vec<_>) = files
        .iter()
        .filter(|f| f.message_id.is_some())
        .partition(|f| f.in_library);
    match posts.len() {
        0 => {}
        _ if files.len() == 1 => text.push_str(" It disappears from the chat too."),
        1 => text.push_str(" 1 of the files is posted in chat and disappears there too."),
        n => text.push_str(&format!(
            " {n} of the files are posted in chat and disappear there too."
        )),
    }
    match kept_in_chat.len() {
        0 => {}
        _ if files.len() == 1 => text.push_str(" It stays in the chat it was posted in."),
        1 => text.push_str(" 1 of the files stays in the chat it was posted in."),
        n => text.push_str(&format!(
            " {n} of the files stay in the chats they were posted in."
        )),
    }
    match kept {
        0 => {}
        1 => text.push_str(" 1 selected item is not yours to delete and stays."),
        n => text.push_str(&format!(
            " {n} selected items are not yours to delete and stay."
        )),
    }
    text
}

impl FilesUi {
    /// Where uploads and new folders go from `place`, and what that is called. Lists that are no
    /// folder use the channel open in the main window, else the default one.
    pub(super) fn upload_target(&self, place: Place) -> Option<(FilesPlace, String)> {
        let main = self
            .app
            .upgrade()
            .and_then(|app| u16::try_from(app.store().get_selected_channel()).ok());
        self.with_tree(|tree, l| {
            let place = match place {
                Place::Chat(id) => Place::Channel(id),
                Place::All | Place::Mine | Place::Opened => main
                    .map(Place::Channel)
                    .filter(|p| tree.exists(*p))
                    .or(l.default_channel.map(Place::Channel))?,
                place => place,
            };
            Some((tree.target(place)?, tree.path_text(place)))
        })
    }

    /// Ask for the name of a new folder in `place`.
    pub(super) fn new_folder_ask(&self, place: Place) {
        let Some((target, name)) = self.upload_target(place) else {
            return error(self, "There is no channel to make a folder in.");
        };
        self.local.borrow_mut().prompt = Some(Prompt::NewFolder(target));
        let fs = self.state();
        fs.set_prompt_title(format!("New folder in {name}").into());
        fs.set_prompt_text(SharedString::new());
        fs.set_prompt(FilesPrompt::NewFolder);
    }

    pub(super) fn rename_ask(&self, ids: &[String]) {
        let subject = self.subject(ids);
        let ([id], true) = (ids, subject.can_rename) else {
            return;
        };
        self.local.borrow_mut().prompt = Some(Prompt::Rename(id.clone()));
        let fs = self.state();
        let what = if subject.item.kind == 0 {
            "Rename folder"
        } else {
            "Rename file"
        };
        fs.set_prompt_title(what.into());
        fs.set_prompt_text(subject.item.name);
        fs.set_prompt(FilesPrompt::Rename);
    }

    pub(super) fn prompt_accept(self: &Rc<Self>, app: &Rc<FilesPresenter>) {
        let fs = self.state();
        let name = fs.get_prompt_text().trim().to_string();
        fs.set_prompt(FilesPrompt::None);
        let Some(prompt) = self.local.borrow_mut().prompt.take() else {
            return;
        };
        if name.is_empty() {
            return;
        }
        let ctrl = app.ctrl();
        let me = Rc::clone(self);
        match prompt {
            Prompt::NewFolder(place) => app.spawn(
                async move { ctrl.create_shared_folder(place, name).await },
                move |app, res| match res {
                    Ok(made) => me.made(app, place, made),
                    Err(e) => error(&me, format!("Could not make the folder: {e}")),
                },
            ),
            Prompt::Rename(id) => app.spawn(
                async move {
                    match Place::parse(&id) {
                        Some(Place::Folder(folder)) => {
                            ctrl.rename_shared_folder(folder, name).await
                        }
                        _ => ctrl.rename_shared_file(id, name).await,
                    }
                },
                move |_, res| {
                    if let Err(e) = res {
                        error(&me, format!("Could not rename it: {e}"));
                    }
                },
            ),
        }
    }

    /// A folder was made: show it, or pick it when something is being moved.
    fn made(self: &Rc<Self>, app: &Rc<FilesPresenter>, place: FilesPlace, made: FilesPlace) {
        let (parent, folder) = (place_of(place), place_of(made));
        if self.state().get_move_open() {
            self.move_reveal(folder);
        } else if self.place() == parent {
            self.local.borrow_mut().select_next = Some(folder.key());
        } else {
            self.show_in(parent, folder.key());
        }
        self.reload(app);
    }

    pub(super) fn remove_ask(&self, ids: &[String]) {
        let (removal, kept, text) = self.with_tree(|tree, l| {
            let mut folders = Vec::new();
            let mut names = Vec::new();
            for place in ids.iter().filter_map(|id| Place::parse(id)) {
                if let Some(folder) = tree.folder(place).filter(|f| f.can_manage) {
                    folders.push(place);
                    names.push(folder.name.clone());
                }
            }
            let empty = Vec::new();
            let all = l.view.as_ref().map_or(&empty, |v| &v.files);
            let files = all.iter().filter(|f| ids.contains(&f.media_id));
            let files: Vec<_> = files.filter(|f| f.can_manage).cloned().collect();
            let (mut inner, mut held, mut bytes) = (0, 0, 0);
            for place in &folders {
                let totals = tree.totals(*place);
                inner += totals.folders;
                held += totals.files;
                bytes += totals.bytes;
            }
            let foreign = all.iter().filter(|f| {
                let way = tree.path(Place::of(f));
                !f.can_manage && folders.iter().any(|p| way.contains(p))
            });
            let foreign = foreign.count();
            let inside = if inner + held > 0 {
                amount(inner, held, bytes)
            } else {
                String::new()
            };
            let kept = ids.len() - folders.len() - files.len();
            let text = removal_text(&names, &files, &inside, foreign, kept);
            // Folders with only other people's files offer nothing to delete.
            let holds_files = held > foreign;
            let removal = Removal {
                folders,
                files,
                holds_files,
            };
            (removal, kept, text)
        });
        if removal.folders.len() + removal.files.len() == 0 {
            if kept > 0 {
                notice(
                    self,
                    "Only the person who shared it, or an admin, can delete that.",
                );
            }
            return;
        }
        let fs = self.state();
        let title = match (removal.folders.len(), removal.files.len()) {
            (1, 0) => "Delete folder",
            (0, 1) => "Delete file",
            _ => "Delete selected",
        };
        let stays = |f: &SharedFileView| f.in_library && f.message_id.is_some();
        let option = if removal.holds_files {
            "Also delete the files in it"
        } else if removal.files.iter().any(stays) {
            "Also delete from the chat"
        } else {
            ""
        };
        self.local.borrow_mut().remove = removal;
        fs.set_confirm_title(title.into());
        fs.set_confirm_text(text.into());
        fs.set_confirm_button("Delete".into());
        fs.set_confirm_option(option.into());
        fs.set_confirm_files(false);
        fs.set_confirm_open(true);
    }

    pub(super) fn remove_accept(self: &Rc<Self>, app: &Rc<FilesPresenter>) {
        let fs = self.state();
        let ticked = !fs.get_confirm_option().is_empty() && fs.get_confirm_files();
        fs.set_confirm_open(false);
        let Removal {
            folders,
            files,
            holds_files,
        } = std::mem::take(&mut self.local.borrow_mut().remove);
        let (with_files, from_chat) = (ticked && holds_files, ticked && !holds_files);
        let same = |f: &SharedFileView| {
            self.file(&f.media_id).is_some_and(|now| {
                now.message_id == f.message_id && now.can_manage && now.in_library == f.in_library
            })
        };
        if !files.iter().all(same) {
            return error(
                self,
                "Something changed on the server. Look again before deleting.",
            );
        }
        let count = folders.len() + files.len();
        if count == 0 {
            return;
        }
        let ctrl = app.ctrl();
        let me = Rc::clone(self);
        app.spawn(
            async move {
                for file in files {
                    let everywhere = from_chat || !file.in_library;
                    ctrl.remove_shared_file(file.media_id, everywhere).await?;
                }
                for place in folders {
                    if let Place::Folder(id) = place {
                        ctrl.remove_shared_folder(id, with_files).await?;
                    }
                }
                Ok::<_, ClientError>(())
            },
            move |_, result| match result {
                Ok(()) if count == 1 => notice(&me, "Deleted 1 item."),
                Ok(()) => notice(&me, format!("Deleted {count} items.")),
                Err(e) => error(&me, format!("Could not delete everything: {e}")),
            },
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::files::tree::tests::file;

    #[test]
    fn the_delete_dialog_says_what_happens() {
        let one = [file("a.txt", 1, None)];
        let folder = ["Trip".to_string()];
        assert_eq!(
            removal_text(&[], &one, "", 0, 0),
            "Delete “a.txt” for everyone?"
        );
        assert_eq!(
            removal_text(&folder, &[], "", 0, 0),
            "Delete the folder “Trip”?"
        );
        assert_eq!(
            removal_text(&folder, &[], "2 files · 3 B", 1, 0),
            "Delete the folder “Trip”? What is in it (2 files · 3 B) moves up one folder, unless \
             you delete it too. 1 file in there belongs to someone else and always moves up."
        );
        let mut posted = file("b.txt", 1, None);
        posted.message_id = Some(1);
        let files = [one[0].clone(), posted];
        assert_eq!(
            removal_text(&folder, &files, "", 0, 2),
            "Delete 1 folder and 2 files for everyone? 1 of the files stays in the chat it was \
             posted in. 2 selected items are not yours to delete and stay."
        );
        // Posted, and not in the library.
        let mut post = file("c.txt", 1, None);
        post.message_id = Some(2);
        post.in_library = false;
        assert_eq!(
            removal_text(&[], &[post.clone()], "", 0, 0),
            "Delete “c.txt” for everyone? It disappears from the chat too."
        );
        assert_eq!(
            removal_text(&[], &[post, files[1].clone()], "", 0, 0),
            "Delete 2 files for everyone? 1 of the files is posted in chat and disappears there \
             too. 1 of the files stays in the chat it was posted in."
        );
        let folders = ["A".to_string(), "B".to_string()];
        assert_eq!(
            removal_text(&folders, &[], "", 0, 0),
            "Delete 2 folders for everyone?"
        );
    }
}
