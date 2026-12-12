//! Files window actions: chunked uploads & downloads with live progress/cancel, in-window
//! playback/viewing, Go to message, Play for everyone (Watch Party), publish, rename, and remove.

use std::path::PathBuf;
use std::rc::Rc;
use std::sync::Arc;

use mumina_client_core::{
    SharedFileView, TransferControl, TransferObserver, TransferPhase, TransferProgress,
};
use slint::SharedString;
use tokio::sync::watch;

use super::{FilesUi, player, view};
use crate::app::App;
use crate::chat::format_bytes;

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

#[allow(clippy::cast_precision_loss)]
fn fraction(done: u64, total: u64) -> f32 {
    if total == 0 {
        0.0
    } else {
        (done as f64 / total as f64).clamp(0.0, 1.0) as f32
    }
}

fn format_speed(bps: u64) -> String {
    if bps == 0 {
        String::new()
    } else {
        format!(" · {}/s", format_bytes(bps))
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
        (false, false) => "Speed".to_string(),
        (true, false) => format!("↑{}", short_limit(up_kib)),
        (false, true) => format!("↓{}", short_limit(down_kib)),
        (true, true) => format!("↑{} ↓{}", short_limit(up_kib), short_limit(down_kib)),
    };
    fs.set_limits_label(label.into());
}

pub fn apply_speed_limits(app: &Rc<App>, ui: &Rc<FilesUi>) {
    let fs = ui.state();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let up_kib = fs.get_upload_limit_kib().round().max(0.0) as u32;
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let down_kib = fs.get_download_limit_kib().round().max(0.0) as u32;
    sync_speed_limits(ui, up_kib, down_kib);
    let ctrl = app.ctrl();
    app.spawn_try(async move { ctrl.set_transfer_speed_limits(up_kib, down_kib).await });
}

fn start_transfer_observer(
    ui: &Rc<FilesUi>,
    label_fn: impl Fn(TransferProgress) -> String + 'static,
) -> (TransferObserver, Arc<TransferControl>) {
    let control = TransferControl::new();
    ui.local.borrow_mut().transfer_control = Some(Arc::clone(&control));
    ui.state().set_transfer_paused(false);
    let (tx, mut rx) = watch::channel::<Option<TransferProgress>>(None);
    let weak = Rc::downgrade(ui);
    let _ = slint::spawn_local(async move {
        while rx.changed().await.is_ok() {
            let progress = *rx.borrow_and_update();
            let (Some(ui), Some(p)) = (weak.upgrade(), progress) else {
                continue;
            };
            let fs = ui.state();
            fs.set_transfer_active(true);
            fs.set_transfer_paused(p.paused);
            fs.set_transfer_progress(fraction(p.bytes_done, p.total_bytes));
            fs.set_transfer_text(label_fn(p).into());
        }
    });
    let observer = TransferObserver {
        control: Some(Arc::clone(&control)),
        speed_limit_bps: None,
        on_progress: Some(Arc::new(move |p| {
            let _ = tx.send(Some(p));
        })),
    };
    (observer, control)
}

fn clear_transfer_if(ui: &FilesUi, token: &Arc<TransferControl>) {
    let mut l = ui.local.borrow_mut();
    let is_current = l
        .transfer_control
        .as_ref()
        .is_some_and(|cur| Arc::ptr_eq(cur, token));
    if is_current {
        l.transfer_control = None;
        drop(l);
        let fs = ui.state();
        fs.set_transfer_active(false);
        fs.set_transfer_paused(false);
        fs.set_transfer_progress(0.0);
        fs.set_transfer_text(SharedString::new());
    }
}

pub fn toggle_pause_transfer(ui: &FilesUi) {
    let paused = ui
        .local
        .borrow()
        .transfer_control
        .as_ref()
        .map(|ctrl| ctrl.toggle_pause());
    if let Some(paused) = paused {
        let fs = ui.state();
        fs.set_transfer_paused(paused);
        if paused {
            let text = fs.get_transfer_text().to_string();
            if !text.starts_with("Paused") {
                fs.set_transfer_text(format!("Paused — {text}").into());
            }
        }
    }
}

pub fn cancel_transfer(ui: &FilesUi) {
    let mut l = ui.local.borrow_mut();
    l.uploads.clear();
    if let Some(ctrl) = &l.transfer_control {
        ctrl.cancel();
    }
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
            l.upload_dedup = 0;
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
        let (done, dedup, failed) = {
            let l = ui.local.borrow();
            (l.upload_done, l.upload_dedup, l.upload_failed)
        };
        if done > 0 && failed == 0 {
            let msg = if dedup == done {
                format!(
                    "Uploaded {done} file{} (already on server — no extra storage used).",
                    if done == 1 { "" } else { "s" }
                )
            } else if dedup > 0 {
                format!("Uploaded {done} files ({dedup} deduplicated — no extra storage used).")
            } else {
                format!("Uploaded {done} file{}.", if done == 1 { "" } else { "s" })
            };
            notice(ui, msg);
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
    fs.set_transfer_active(true);
    fs.set_transfer_progress(0.0);
    fs.set_transfer_text(format!("Preparing {index}/{total}: {name} (#{channel_name})...").into());

    let label_name = name.clone();
    let (observer, token) = start_transfer_observer(ui, move |p| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pct = (fraction(p.bytes_done, p.total_bytes) * 100.0).round() as u32;
        if p.paused {
            return format!(
                "Paused {index}/{total}: {label_name} — {} / {} ({pct}%)",
                format_bytes(p.bytes_done),
                format_bytes(p.total_bytes)
            );
        }
        let speed = format_speed(p.bytes_per_sec);
        match p.phase {
            TransferPhase::Hashing => {
                format!("Hashing {index}/{total}: {label_name} ({pct}%){speed}")
            }
            TransferPhase::Uploading => format!(
                "Uploading {index}/{total}: {label_name} — {} / {} ({pct}%){speed}",
                format_bytes(p.bytes_done),
                format_bytes(p.total_bytes)
            ),
            TransferPhase::Deduplicated => {
                format!("Deduplicated {index}/{total}: {label_name}")
            }
            TransferPhase::Downloading => format!("Downloading {label_name} ({pct}%){speed}"),
        }
    });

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
            ctrl.upload_to_library_with_progress(channel, &path, &observer)
                .await
                .map_err(|e| e.to_string())
        },
        move |app, res| {
            clear_transfer_if(&me, &token);
            match res {
                Ok(outcome) => {
                    let mut l = me.local.borrow_mut();
                    l.upload_done += 1;
                    if outcome.deduplicated {
                        l.upload_dedup += 1;
                    }
                }
                Err(e) => {
                    me.local.borrow_mut().upload_failed += 1;
                    if e == "Upload cancelled" {
                        notice(&me, "Upload cancelled.");
                    } else {
                        error(&me, format!("Could not upload {name}: {e}"));
                    }
                }
            }
            next_upload(app, &me);
        },
    );
}

/// Open a file RIGHT INSIDE the Files window (images in the Files lightbox, videos/audio in the
/// Files media player, other files saved to Downloads).
pub fn open(app: &Rc<App>, ui: &Rc<FilesUi>, id: &str) {
    let Some(file) = ui.file(id) else { return };
    match view::kind_of(&file.mime_type, &file.filename) {
        view::IMAGE => player::open_image(app, ui, &file),
        view::VIDEO | view::AUDIO => player::open_media(app, ui, &file),
        _ => save_file(app, ui, &file),
    }
}

/// Jump to the chat message carrying `id`, loading older history if needed, and focus main chat.
pub fn go_to_message(app: &Rc<App>, ui: &Rc<FilesUi>, id: &str) {
    let Some(file) = ui.file(id) else { return };
    let Some(message_id) = file.message_id else {
        notice(
            ui,
            "This file is only in the library (not attached to a chat message).",
        );
        return;
    };
    crate::chat::jump_to_message(app, file.channel_id, message_id);
}

/// Start a synchronized watch party for everyone in the user's current voice channel (or queue
/// the file in the party already running there).
pub fn play_for_everyone(app: &Rc<App>, ui: &Rc<FilesUi>, id: &str) {
    let Some(file) = ui.file(id) else { return };
    let kind = view::kind_of(&file.mime_type, &file.filename);
    if kind != view::VIDEO && kind != view::AUDIO {
        error(ui, "Only video and audio files can be played for everyone.");
        return;
    }
    let queued = app.snapshot().is_some_and(|s| {
        s.watch_parties
            .iter()
            .any(|p| Some(p.channel_id) == s.current_channel_id && p.queue_supported)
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

pub fn save_by_id(app: &Rc<App>, ui: &Rc<FilesUi>, id: &str) {
    if let Some(file) = ui.file(id) {
        save_file(app, ui, &file);
    }
}

fn save_file(app: &Rc<App>, ui: &Rc<FilesUi>, file: &SharedFileView) {
    let fs = ui.state();
    fs.set_transfer_active(true);
    fs.set_transfer_progress(0.0);
    fs.set_transfer_text(format!("Downloading {}...", file.filename).into());

    let label_name = file.filename.clone();
    let (observer, token) = start_transfer_observer(ui, move |p| {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pct = (fraction(p.bytes_done, p.total_bytes) * 100.0).round() as u32;
        if p.paused {
            return format!(
                "Paused: {label_name} — {} / {} ({pct}%)",
                format_bytes(p.bytes_done),
                format_bytes(p.total_bytes)
            );
        }
        let speed = format_speed(p.bytes_per_sec);
        format!(
            "Downloading {label_name} — {} / {} ({pct}%){speed}",
            format_bytes(p.bytes_done),
            format_bytes(p.total_bytes)
        )
    });

    let ctrl = app.ctrl();
    let id = file.media_id.clone();
    let me = Rc::clone(ui);
    app.spawn(
        async move {
            ctrl.save_media_to_downloads_with_progress(&id, &observer)
                .await
        },
        move |_, res| {
            clear_transfer_if(&me, &token);
            match res {
                Ok(info) => notice(
                    &me,
                    format!(
                        "Saved {} ({}) to {}",
                        info.filename,
                        format_bytes(info.byte_len),
                        info.path
                    ),
                ),
                Err(e) => {
                    let msg = e.to_string();
                    if msg.contains("Download cancelled") {
                        notice(&me, "Download cancelled.");
                    } else {
                        error(&me, format!("Save failed: {msg}"));
                    }
                }
            }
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
