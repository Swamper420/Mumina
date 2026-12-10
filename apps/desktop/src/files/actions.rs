//! Files window actions: uploads (picker and drag-and-drop), open / save / post, publishing a
//! chat attachment, rename and remove.

use std::path::PathBuf;
use std::rc::Rc;

use mumina_client_core::{AttachmentMetaDto, SharedFileView};
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, SharedString};

use super::FilesUi;
use crate::app::App;
use crate::chat::{attachment_kind, format_bytes};

fn notice(ui: &FilesUi, text: impl Into<SharedString>) {
    let fs = ui.state();
    fs.set_error(SharedString::new());
    fs.set_notice(text.into());
}

fn error(ui: &FilesUi, text: impl Into<SharedString>) {
    let fs = ui.state();
    fs.set_notice(SharedString::new());
    fs.set_error(text.into());
}

fn selected(ui: &FilesUi) -> Option<SharedFileView> {
    ui.selected()
}

pub fn pick_uploads(app: &Rc<App>, ui: &Rc<FilesUi>) {
    let me = Rc::clone(ui);
    app.spawn(
        async move {
            tokio::task::spawn_blocking(|| {
                rfd::FileDialog::new()
                    .set_title("Upload files to the library")
                    .pick_files()
            })
            .await
            .ok()
            .flatten()
            .unwrap_or_default()
        },
        move |app, paths| queue_uploads(app, &me, paths),
    );
}

/// Add files to the upload queue and start it if idle.
pub fn queue_uploads(app: &Rc<App>, ui: &Rc<FilesUi>, paths: Vec<PathBuf>) {
    if paths.is_empty() {
        return;
    }
    if ui.state().get_status() != 1 {
        error(ui, "The library is not available right now.");
        return;
    }
    let start = {
        let mut l = ui.local.borrow_mut();
        let idle = l.uploads.is_empty() && !ui.state().get_uploading();
        if idle {
            l.upload_done = 0;
            l.upload_total = 0;
            l.upload_failed = 0;
        }
        l.upload_total += paths.len();
        l.uploads.extend(paths);
        idle
    };
    if start {
        next_upload(app, ui);
    }
}

fn next_upload(app: &Rc<App>, ui: &Rc<FilesUi>) {
    let fs = ui.state();
    let next = ui.local.borrow_mut().uploads.pop_front();
    let Some(path) = next else {
        fs.set_uploading(false);
        fs.set_upload_text(SharedString::new());
        let (done, failed) = {
            let l = ui.local.borrow();
            (l.upload_done, l.upload_failed)
        };
        if done > 0 && failed == 0 {
            notice(
                ui,
                format!("Uploaded {done} file{}.", if done == 1 { "" } else { "s" }),
            );
        }
        return;
    };
    let Some((channel, channel_name)) = ui.upload_target(app) else {
        ui.local.borrow_mut().uploads.clear();
        fs.set_uploading(false);
        error(ui, "There is no channel to upload into.");
        return;
    };
    let name = path
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let (index, total) = {
        let l = ui.local.borrow();
        (l.upload_done + l.upload_failed + 1, l.upload_total)
    };
    fs.set_uploading(true);
    fs.set_upload_text(format!("Uploading {index}/{total}: {name} into #{channel_name}...").into());
    let limit = app.snapshot().and_then(|s| s.max_upload_bytes);
    let ctrl = app.ctrl();
    let me = Rc::clone(ui);
    app.spawn(
        async move {
            let meta = tokio::fs::metadata(&path)
                .await
                .map_err(|e| e.to_string())?;
            if !meta.is_file() {
                return Err("not a file".to_string());
            }
            if let Some(max) = limit
                && meta.len() > max
            {
                return Err(format!(
                    "{} is larger than this server's upload limit ({})",
                    format_bytes(meta.len()),
                    format_bytes(max)
                ));
            }
            ctrl.upload_to_library(channel, &path)
                .await
                .map_err(|e| e.to_string())
        },
        move |app, res| {
            match res {
                Ok(()) => me.local.borrow_mut().upload_done += 1,
                Err(e) => {
                    me.local.borrow_mut().upload_failed += 1;
                    error(&me, format!("Could not upload {name}: {e}"));
                }
            }
            next_upload(app, &me);
        },
    );
}

/// Bring the main window forward (it shows the image viewer and the player).
fn raise_main(app: &App) {
    let window = app.ui.window();
    window.set_minimized(false);
    window.with_winit_window(|w| w.focus_window());
}

fn attachment(file: &SharedFileView) -> AttachmentMetaDto {
    AttachmentMetaDto {
        media_id: file.media_id.clone(),
        filename: file.filename.clone(),
        mime_type: file.mime_type.clone(),
        byte_len: file.byte_len,
    }
}

pub fn open(app: &Rc<App>, ui: &Rc<FilesUi>, id: &str) {
    let Some(file) = ui.file(id) else { return };
    match attachment_kind(&file.mime_type, file.byte_len) {
        1 => {
            crate::attach::open_lightbox(app, attachment(&file));
            raise_main(app);
        }
        2 | 3 => {
            crate::media::open_player(app, &attachment(&file));
            raise_main(app);
        }
        _ => save_file(app, ui, &file),
    }
}

pub fn save(app: &Rc<App>, ui: &Rc<FilesUi>) {
    if let Some(file) = selected(ui) {
        save_file(app, ui, &file);
    }
}

fn save_file(app: &Rc<App>, ui: &Rc<FilesUi>, file: &SharedFileView) {
    notice(ui, format!("Saving {}...", file.filename));
    let ctrl = app.ctrl();
    let id = file.media_id.clone();
    let me = Rc::clone(ui);
    app.spawn(
        async move { ctrl.save_media_to_downloads(&id).await },
        move |_, res| match res {
            Ok(info) => notice(
                &me,
                format!(
                    "Saved {} ({}) to {}",
                    info.filename,
                    format_bytes(info.byte_len),
                    info.path
                ),
            ),
            Err(e) => error(&me, format!("Save failed: {e}")),
        },
    );
}

pub fn post(app: &Rc<App>, ui: &Rc<FilesUi>) {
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

pub fn publish(app: &Rc<App>, ui: &Rc<FilesUi>) {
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
    fs.set_rename_text(file.filename.into());
    fs.set_rename_open(true);
}

pub fn rename_commit(app: &Rc<App>, ui: &Rc<FilesUi>) {
    let fs = ui.state();
    let name = fs.get_rename_text().trim().to_string();
    fs.set_rename_open(false);
    let Some(file) = selected(ui) else { return };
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
    let Some(file) = selected(ui) else { return };
    let text = if file.message_id.is_some() {
        format!(
            "Remove \u{201c}{}\u{201d} from the library? It stays attached to its message in #{}.",
            file.filename,
            ui.channel_name(file.channel_id)
        )
    } else {
        format!(
            "Remove \u{201c}{}\u{201d} from the library? It is deleted from the server for \
             everyone.",
            file.filename
        )
    };
    let fs = ui.state();
    fs.set_confirm_text(text.into());
    fs.set_confirm_open(true);
}

pub fn remove_confirm(app: &Rc<App>, ui: &Rc<FilesUi>) {
    ui.state().set_confirm_open(false);
    let Some(file) = selected(ui) else { return };
    let ctrl = app.ctrl();
    let me = Rc::clone(ui);
    app.spawn(
        async move { ctrl.remove_shared_file(file.media_id).await },
        move |_, res| match res {
            Ok(()) => notice(&me, format!("Removed {} from the library.", file.filename)),
            Err(e) => error(&me, format!("Could not remove the file: {e}")),
        },
    );
}

pub fn refresh(app: &Rc<App>, ui: &Rc<FilesUi>) {
    ui.state().set_error(SharedString::new());
    ui.local.borrow_mut().load_error = None;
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
