//! Files window actions: chunked uploads & downloads with live progress/cancel, in-window
//! playback/viewing, Go to message, Play for everyone (Watch Party), publish, rename, and remove.

use mumina_client_core::SharedFileView;
use slint::SharedString;
use std::rc::Rc;

use super::transfers;
use super::{FilesUi, player, view};
use crate::app::FilesPresenter;

fn notice(ui: &FilesUi, text: impl Into<SharedString>) {
    let fs = ui.state();
    fs.set_error(SharedString::new());
    fs.set_notice(text.into());
}

pub(super) fn error(ui: &FilesUi, text: impl Into<SharedString>) {
    let fs = ui.state();
    fs.set_notice(SharedString::new());
    fs.set_error(text.into());
}

fn selected(ui: &FilesUi) -> Option<SharedFileView> {
    ui.selected()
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
        (false, false) => "Speed".to_string(),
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

/// Open a file RIGHT INSIDE the Files window (images in the Files lightbox, videos/audio in the
/// Files media player, other files saved to Downloads).
pub fn open(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, id: &str) {
    let Some(file) = ui.file(id) else { return };
    match view::kind_of(&file.mime_type, &file.filename) {
        view::IMAGE => player::open_image(app, ui, &file),
        view::VIDEO | view::AUDIO => player::open_media(app, ui, &file),
        _ => save_file(app, ui, &file),
    }
}

/// Jump to the chat message carrying `id`, loading older history if needed, and focus main chat.
pub fn go_to_message(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, id: &str) {
    let Some(file) = ui.file(id) else { return };
    let Some(message_id) = file.message_id else {
        notice(
            ui,
            "This file is only in the library (not attached to a chat message).",
        );
        return;
    };
    app.go_to_message(file.channel_id, message_id);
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
    if let Some(file) = ui.file(id) {
        save_file(app, ui, &file);
    }
}

fn save_file(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>, file: &SharedFileView) {
    transfers::download(app, ui, std::slice::from_ref(file));
}

pub fn post(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
    let Some(file) = selected(ui) else { return };
    let channel = ui.channel_name(file.channel_id);
    let ctrl = app.ctrl();
    let me = Rc::clone(ui);
    app.spawn(
        async move { ctrl.post_shared_file(file.media_id, String::new()).await },
        move |_, res| match res {
            Ok(()) => notice(&me, format!("Posted {} in #{channel}.", file.filename)),
            Err(e) => error(&me, format!("Could not post the file: {e}")),
        },
    );
}

pub fn publish(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
    let Some(file) = selected(ui) else { return };
    let ctrl = app.ctrl();
    let me = Rc::clone(ui);
    app.spawn(
        async move { ctrl.add_to_library(file.media_id).await },
        move |_, res| match res {
            Ok(()) => notice(&me, format!("Added {} to the library.", file.filename)),
            Err(e) => error(&me, format!("Could not add the file: {e}")),
        },
    );
}

pub fn rename_start(ui: &Rc<FilesUi>) {
    let Some(file) = selected(ui) else { return };
    let fs = ui.state();
    ui.local.borrow_mut().rename = Some(file.media_id);
    fs.set_rename_text(file.filename.into());
    fs.set_rename_open(true);
}

pub fn rename_commit(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
    let fs = ui.state();
    let name = fs.get_rename_text().trim().to_string();
    fs.set_rename_open(false);
    let Some(id) = ui.local.borrow_mut().rename.take() else {
        return;
    };
    let Some(file) = ui.file(&id) else { return };
    if name.is_empty() || name == file.filename {
        return;
    }
    let ctrl = app.ctrl();
    let me = Rc::clone(ui);
    app.spawn(
        async move { ctrl.rename_shared_file(file.media_id, name).await },
        move |_, res| {
            if let Err(e) = res {
                error(&me, format!("Could not rename the file: {e}"));
            }
        },
    );
}

pub fn remove_ask(ui: &Rc<FilesUi>) {
    let files = ui.selection();
    if files.is_empty() || files.iter().any(|f| !f.can_manage || !f.in_library) {
        return;
    }
    let deleted = files.iter().filter(|f| f.message_id.is_none()).count();
    let subject = if files.len() == 1 {
        format!("“{}”", files[0].filename)
    } else {
        format!("{} files", files.len())
    };
    let text = format!(
        "Remove {subject} from the library? {deleted} will be deleted for everyone. {} will stay attached to chat.",
        files.len() - deleted
    );
    ui.local.borrow_mut().remove = files;
    let fs = ui.state();
    fs.set_confirm_text(text.into());
    fs.set_confirm_open(true);
}

pub fn remove_confirm(app: &Rc<FilesPresenter>, ui: &Rc<FilesUi>) {
    ui.state().set_confirm_open(false);
    let files = std::mem::take(&mut ui.local.borrow_mut().remove);
    if files.is_empty()
        || files.iter().any(|f| {
            ui.file(&f.media_id).is_none_or(|now| {
                now.message_id != f.message_id || !now.can_manage || !now.in_library
            })
        })
    {
        return error(
            ui,
            "The selection changed on the server. Review it before removing files.",
        );
    }
    let ctrl = app.ctrl();
    let me = ui.clone();
    app.spawn(
        async move {
            let mut done = 0;
            for f in files {
                ctrl.remove_shared_file(f.media_id)
                    .await
                    .map_err(|e| format!("Removed {done}. Stopped at {} — {e}", f.filename))?;
                done += 1;
            }
            Ok(done)
        },
        move |_, result: Result<usize, String>| match result {
            Ok(n) => notice(&me, format!("Removed {n} from the library.")),
            Err(e) => error(&me, e),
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
