//! What the menus, buttons and keys of Files do: open and play things in the window, download, post,
//! Go to message, Play for everyone (Watch Party), and hand the rest to `folders` and `moving`.

use slint::SharedString;
use std::rc::Rc;

use super::tree::Place;
use super::{FilesUi, player, transfers, view};
use crate::FileAction;
use crate::app::FilesPresenter;

pub(super) fn notice(ui: &FilesUi, text: impl Into<SharedString>) {
    let fs = ui.state();
    fs.set_error(SharedString::new());
    fs.set_can_undo(false);
    fs.set_notice(text.into());
}

pub(super) fn error(ui: &FilesUi, text: impl Into<SharedString>) {
    let fs = ui.state();
    fs.set_notice(SharedString::new());
    fs.set_error(text.into());
}

impl FilesUi {
    /// What the next menu is about: one folder, or the selection ("").
    pub(super) fn menu_for(&self, key: &str) {
        self.local.borrow_mut().menu_place = Place::parse(key);
        let ids = self.menu_ids();
        self.state().set_menu_subject(self.subject(&ids));
    }

    pub(super) fn menu_ids(&self) -> Vec<String> {
        let place = self.local.borrow().menu_place;
        place.map_or_else(|| self.selection(), |place| vec![place.key()])
    }
}

/// Do something with `ids`; without any, with the open folder.
pub fn act(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, action: FileAction, ids: Vec<String>) {
    let first = ids.first().cloned().unwrap_or_default();
    let place = match (Place::parse(&first), ids.len()) {
        (Some(place), 1) => place,
        _ => ui.place(),
    };
    match action {
        FileAction::Open => open(app, ui, &first),
        FileAction::Download => transfers::download(app, ui, &ids),
        FileAction::Move => ui.move_ask(ids),
        FileAction::Rename => ui.rename_ask(&ids),
        FileAction::Delete => ui.remove_ask(&ids),
        FileAction::Post => post(app, ui, &first),
        FileAction::Jump => go_to_message(app, ui, &first),
        FileAction::Party => play_for_everyone(app, ui, &first),
        FileAction::CopyName => crate::clipboard::copy_text(app, ui.subject(&ids).item.name),
        FileAction::ByUploader => {
            if let Some(file) = ui.file(&first) {
                // Search terms end at a space.
                let name = file.uploader_nickname.split_whitespace().next();
                let fs = ui.state();
                fs.set_query(format!("from:{}", name.unwrap_or_default()).into());
                fs.set_search_open(true);
                ui.changed();
            }
        }
        FileAction::ShowFolder => match (Place::parse(&first), ui.file(&first)) {
            (Some(folder), _) => {
                let parent = ui.with_tree(|tree, _| tree.parent(folder));
                ui.show_in(parent, first);
            }
            (None, Some(file)) => ui.show_in(Place::of(&file), first),
            _ => {}
        },
        FileAction::NewFolder => ui.new_folder_ask(place),
        FileAction::Upload => transfers::pick_uploads(app, ui, place),
        FileAction::UploadFolder => transfers::pick_upload_folder(app, ui, place),
    }
}

fn short_limit(kib_s: u32) -> String {
    if kib_s < 1024 {
        format!("{kib_s}K")
    } else if kib_s.is_multiple_of(1024) {
        format!("{}M", kib_s / 1024)
    } else {
        #[allow(clippy::cast_precision_loss)]
        let m = f64::from(kib_s) / 1024.0;
        format!("{m:.1}M")
    }
}

pub fn sync_speed_limits(ui: &FilesUi, up_kib: u32, down_kib: u32) {
    let fs = ui.state();
    #[allow(clippy::cast_precision_loss)]
    {
        fs.set_upload_limit_kib(up_kib as f32);
        fs.set_download_limit_kib(down_kib as f32);
    }
    let label = match (up_kib > 0, down_kib > 0) {
        (false, false) => String::new(),
        (true, false) => format!("↑{}", short_limit(up_kib)),
        (false, true) => format!("↓{}", short_limit(down_kib)),
        (true, true) => format!("↑{} ↓{}", short_limit(up_kib), short_limit(down_kib)),
    };
    fs.set_limits_label(label.into());
}

pub fn apply_speed_limits(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
    let fs = ui.state();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let up_kib = fs.get_upload_limit_kib().round().max(0.0) as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let down_kib = fs.get_download_limit_kib().round().max(0.0) as u32;
    sync_speed_limits(ui, up_kib, down_kib);
    let ctrl = app.ctrl();
    app.spawn_try(async move { ctrl.set_transfer_speed_limits(up_kib, down_kib).await });
}

/// Go into a folder, or open a file inside Files (images in the lightbox, videos and audio in the
/// media player). Other files are saved to Downloads.
pub fn open(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, id: &str) {
    if let Some(place) = Place::parse(id) {
        return ui.go(place);
    }
    let Some(file) = ui.file(id) else { return };
    match view::kind_of(&file.mime_type, &file.filename) {
        view::IMAGE => player::open_image(app, ui, &file),
        view::VIDEO | view::AUDIO => player::open_media(app, ui, &file),
        _ => save_by_id(app, ui, id),
    }
}

/// Jump to the chat message carrying `id`, loading older history if needed, and focus main chat.
pub fn go_to_message(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, id: &str) {
    let Some(file) = ui.file(id) else { return };
    let Some(message_id) = file.message_id else {
        return notice(ui, "This file is not attached to a chat message.");
    };
    // It may have been moved to another channel's folder since.
    let channel = file.message_channel_id.unwrap_or(file.channel_id);
    app.go_to_message(channel, message_id);
}

/// Start a synchronized watch party for everyone in the user's current voice channel (or queue
/// the file in the party already running there).
pub fn play_for_everyone(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, id: &str) {
    let Some(file) = ui.file(id) else { return };
    let kind = view::kind_of(&file.mime_type, &file.filename);
    if kind != view::VIDEO && kind != view::AUDIO {
        error(ui, "Only video and audio files can be played for everyone.");
        return;
    }
    let queued = app.snapshot().is_some_and(|s| {
        s.watch_parties
            .iter()
            .any(|p| Some(p.channel_id) == s.current_channel_id)
    });
    let voice_channel = app.snapshot().and_then(|s| {
        let cid = s.current_channel_id?;
        let name = s
            .channels
            .iter()
            .find(|c| c.id == cid)
            .map(|c| c.name.clone())
            .unwrap_or_else(|| format!("channel {cid}"));
        Some(name)
    });
    let Some(voice_name) = voice_channel else {
        error(ui, "Join a voice channel first to play for everyone.");
        return;
    };

    // Stop any local Files window playback so audio doesn't double up when the watch party starts.
    player::close_media(app, ui);

    let ctrl = app.ctrl();
    let media_id = file.media_id.clone();
    let filename = file.filename.clone();
    let me = Rc::clone(ui);
    app.spawn(
        async move { ctrl.watch_together(media_id).await },
        move |_, res| match res {
            Ok(()) if queued => notice(
                &me,
                format!("Queued {filename} in the watch party of #{voice_name}."),
            ),
            Ok(()) => notice(
                &me,
                format!("Playing {filename} for everyone in #{voice_name}."),
            ),
            Err(e) => error(&me, format!("Could not start watch party: {e}")),
        },
    );
}

pub fn save_by_id(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, id: &str) {
    transfers::download(app, ui, &[id.to_owned()]);
}

fn post(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, id: &str) {
    let Some(file) = ui.file(id) else { return };
    let channel = ui.channel_name(file.channel_id);
    let ctrl = app.ctrl();
    let me = Rc::clone(ui);
    app.spawn(
        async move { ctrl.post_shared_file(file.media_id, String::new()).await },
        move |_, res| match res {
            Ok(()) => notice(&me, format!("Posted {} in {channel}.", file.filename)),
            Err(e) => error(&me, format!("Could not post the file: {e}")),
        },
    );
}

pub fn refresh(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
    ui.state().set_error(SharedString::new());
    ui.local.borrow_mut().load_error = None;
    ui.local.borrow_mut().thumbs.retry();
    let (first, count) = ui.local.borrow().viewport;
    ui.viewport(app, first, count);
    let ctrl = app.ctrl();
    let me = Rc::clone(ui);
    app.spawn(
        async move { ctrl.refresh_shared_files().await },
        move |app, res| {
            if let Err(e) = res {
                error(&me, format!("Could not reload: {e}"));
            }
            me.reload(app);
        },
    );
}
