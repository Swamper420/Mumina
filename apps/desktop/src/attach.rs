//! Chat attachments: picking / dropping / pasting files, uploads, inline image previews, the
//! image lightbox, saving to Downloads, and per-attachment actions.

use std::path::PathBuf;
use std::rc::Rc;

use base64::Engine as _;
use mumina_client_core::{
    AttachmentMetaDto, ClipboardAttachment, MediaCompatibility, TransferObserver, TransferPhase,
    TransferProgress, check_media_compatibility,
};
use slint::{ComponentHandle, SharedString};
use std::sync::Arc;
use tokio::sync::watch;

use crate::app::{App, UiState};
use crate::chat::{Thumb, format_bytes};
use crate::{MediaState, pixels};

/// Inline preview bounds (physical pixels of the decoded thumbnail).
const THUMB_W: u32 = 480;
const THUMB_H: u32 = 360;
/// Lightbox decode bounds.
const FULL_W: u32 = 2560;
const FULL_H: u32 = 1600;

/// An attachment staged in the composer.
pub enum Pending {
    File {
        path: PathBuf,
        name: String,
        mime: String,
        size: u64,
    },
    Bytes {
        name: String,
        mime: String,
        bytes: Vec<u8>,
    },
}

impl Pending {
    fn name(&self) -> &str {
        match self {
            Self::File { name, .. } | Self::Bytes { name, .. } => name,
        }
    }

    fn size(&self) -> u64 {
        match self {
            Self::File { size, .. } => *size,
            Self::Bytes { bytes, .. } => bytes.len() as u64,
        }
    }
}

pub fn has_pending(st: &UiState) -> bool {
    st.media.pending.is_some()
}

pub fn install(app: &Rc<App>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_attach_file(move || pick_file(&a));
    let a = Rc::clone(app);
    store.on_paste_attachment(move || {
        paste(&a);
        // Let the text paste go through; a file or image found on the clipboard is attached
        // asynchronously.
        false
    });
    let a = Rc::clone(app);
    store.on_clear_attachment(move || set_pending(&a, None));
    let a = Rc::clone(app);
    store.on_open_attachment(move |row| open_attachment(&a, row));
    let a = Rc::clone(app);
    store.on_want_video_thumb(move |id| {
        a.st.borrow_mut().chat.video_thumbs.want(&id);
        pump_video_thumbs(&a);
    });
    let a = Rc::clone(app);
    store.on_save_attachment(move |row| {
        if let Some(att) = attachment_at(&a, row) {
            save(&a, att.media_id);
        }
    });
    let a = Rc::clone(app);
    store.on_toggle_collapse(move |row| {
        if let Some(att) = attachment_at(&a, row) {
            {
                let mut st = a.st.borrow_mut();
                if !st.chat.collapsed.remove(&att.media_id) {
                    st.chat.collapsed.insert(att.media_id);
                }
            }
            crate::chat::render(&a);
        }
    });
    let a = Rc::clone(app);
    store.on_watch_together(move |row| {
        if let Some(att) = attachment_at(&a, row) {
            let ctrl = a.ctrl();
            a.spawn_try(async move { ctrl.start_watch_party(att.media_id).await });
        }
    });

    let media = app.ui.global::<MediaState>();
    let a = Rc::clone(app);
    media.on_close_lightbox(move || {
        a.ui.global::<MediaState>().set_lightbox_open(false);
        a.ui.global::<MediaState>()
            .set_lightbox_image(slint::Image::default());
        a.st.borrow_mut().media.lightbox_media = None;
    });
    let a = Rc::clone(app);
    media.on_save_lightbox(move || {
        let id = a.st.borrow().media.lightbox_media.clone();
        if let Some(id) = id {
            save(&a, id);
        }
    });
}

fn attachment_at(app: &App, row: i32) -> Option<AttachmentMetaDto> {
    app.st
        .borrow()
        .chat
        .message_at(row)
        .and_then(|m| m.attachment.clone())
}

fn set_pending(app: &Rc<App>, pending: Option<Pending>) {
    let store = app.store();
    match &pending {
        Some(p) => {
            store.set_attachment_name(format!("{} ({})", p.name(), format_bytes(p.size())).into());
            let limit = app.snapshot().and_then(|s| s.max_upload_bytes);
            let warning = match limit {
                Some(max) if p.size() > max => format!(
                    "Larger than this server's upload limit ({}).",
                    format_bytes(max)
                ),
                _ => {
                    let mime = match p {
                        Pending::File { mime, .. } | Pending::Bytes { mime, .. } => mime,
                    };
                    match check_media_compatibility(p.name(), mime, p.size()) {
                        MediaCompatibility::Compatible => String::new(),
                        MediaCompatibility::IncompatibleMedia { reason } => reason,
                    }
                }
            };
            store.set_attachment_warning(warning.into());
        }
        None => {
            store.set_attachment_name(SharedString::new());
            store.set_attachment_warning(SharedString::new());
        }
    }
    app.st.borrow_mut().media.pending = pending;
}

fn pick_file(app: &Rc<App>) {
    app.spawn(
        async move {
            tokio::task::spawn_blocking(|| {
                rfd::FileDialog::new()
                    .set_title("Attach a file")
                    .pick_file()
            })
            .await
            .ok()
            .flatten()
        },
        |app, path| {
            if let Some(path) = path {
                attach_path(app, path);
            }
        },
    );
}

/// Stage a local file (from the picker, a drop, or the clipboard).
pub fn attach_path(app: &Rc<App>, path: PathBuf) {
    if !app.store().get_connected() {
        return;
    }
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.inspect_local_file(path).await },
        |app, res| match res {
            Ok(info) => set_pending(
                app,
                Some(Pending::File {
                    path: PathBuf::from(info.path),
                    name: info.filename,
                    mime: info.mime_type,
                    size: info.byte_len,
                }),
            ),
            Err(e) => app.error(format!("Cannot attach file: {e}")),
        },
    );
}

fn paste(app: &Rc<App>) {
    let read = crate::clipboard::reader(app);
    app.spawn(
        async move { tokio::task::spawn_blocking(read).await.ok().flatten() },
        |app, found| match found {
            Some(ClipboardAttachment::FilePath { path }) => {
                // The text paste may have inserted the path or URI as well; drop it again.
                let store = app.store();
                let text = store.get_composer().to_string();
                let cleaned = text
                    .replace(&format!("file://{path}"), "")
                    .replace(&path, "");
                if cleaned != text {
                    store.set_composer(cleaned.trim().to_string().into());
                }
                attach_path(app, PathBuf::from(path));
            }
            Some(ClipboardAttachment::Image {
                filename,
                mime_type,
                data_base64,
            }) => match base64::engine::general_purpose::STANDARD.decode(data_base64) {
                Ok(bytes) => set_pending(
                    app,
                    Some(Pending::Bytes {
                        name: filename,
                        mime: mime_type,
                        bytes,
                    }),
                ),
                Err(e) => app.error(format!("Clipboard image is invalid: {e}")),
            },
            None => {}
        },
    );
}

/// Upload the staged attachment, then post it with `body`.
pub fn send_with_attachment(app: &Rc<App>, channel: u16, body: String) {
    let Some(pending) = app.st.borrow_mut().media.pending.take() else {
        return;
    };
    let store = app.store();
    store.set_uploading(true);
    store.set_upload_text(
        format!(
            "Uploading {} ({})...",
            pending.name(),
            format_bytes(pending.size())
        )
        .into(),
    );
    store.set_attachment_name(SharedString::new());
    store.set_attachment_warning(SharedString::new());
    store.set_composer(SharedString::new());
    let ctrl = app.ctrl();
    let restore = body.clone();
    let upload_name = pending.name().to_string();
    let (prog_tx, mut prog_rx) = watch::channel::<Option<TransferProgress>>(None);
    let weak_app = Rc::downgrade(app);
    let _ = slint::spawn_local(async move {
        while prog_rx.changed().await.is_ok() {
            let p = *prog_rx.borrow_and_update();
            let (Some(app), Some(p)) = (weak_app.upgrade(), p) else {
                continue;
            };
            #[allow(
                clippy::cast_precision_loss,
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss
            )]
            let pct = if p.total_bytes == 0 {
                0
            } else {
                ((p.bytes_done as f64 / p.total_bytes as f64).clamp(0.0, 1.0) * 100.0).round()
                    as u32
            };
            let text = match p.phase {
                TransferPhase::Hashing => format!("Hashing {upload_name} ({pct}%)..."),
                TransferPhase::Uploading => format!(
                    "Uploading {upload_name}: {} / {} ({pct}%)",
                    format_bytes(p.bytes_done),
                    format_bytes(p.total_bytes)
                ),
                TransferPhase::Deduplicated => format!("Deduplicated {upload_name}!"),
                TransferPhase::Downloading => format!("Downloading {upload_name} ({pct}%)"),
            };
            app.store().set_upload_text(text.into());
        }
    });
    let observer = TransferObserver {
        control: None,
        speed_limit_bps: None,
        on_progress: Some(Arc::new(move |p| {
            let _ = prog_tx.send(Some(p));
        })),
    };
    app.spawn(
        async move {
            let meta = match pending {
                Pending::File { path, mime, .. } => {
                    ctrl.upload_media_file_with_progress(channel, &path, Some(mime), &observer)
                        .await?
                        .meta
                }
                Pending::Bytes { name, mime, bytes } => {
                    ctrl.upload_media_bytes(channel, name, mime, bytes).await?
                }
            };
            ctrl.send_chat_message(channel, body, Some(meta.media_id))
                .await
        },
        move |app, res| {
            let store = app.store();
            store.set_uploading(false);
            store.set_upload_text(SharedString::new());
            if let Err(e) = res {
                if store.get_composer().is_empty() {
                    store.set_composer(restore.into());
                }
                app.error(format!("Upload failed: {e}"));
            }
        },
    );
}

/// Download and decode an inline preview once per media id.
pub fn load_thumb(app: &Rc<App>, att: AttachmentMetaDto) {
    {
        let mut st = app.st.borrow_mut();
        if st.chat.thumbs.contains_key(&att.media_id) {
            return;
        }
        st.chat.thumbs.insert(att.media_id.clone(), Thumb::Loading);
    }
    let ctrl = app.ctrl();
    let id = att.media_id.clone();
    app.spawn(
        async move { download_decoded(&ctrl, &att.media_id, THUMB_W, THUMB_H).await },
        move |app, res| {
            let thumb = match res {
                Ok(buf) => Thumb::Ready {
                    width: buf.width(),
                    height: buf.height(),
                    image: slint::Image::from_rgba8(buf),
                },
                Err(e) => {
                    tracing::debug!("preview of {id} failed: {e}");
                    Thumb::Failed
                }
            };
            app.st.borrow_mut().chat.thumbs.insert(id, thumb);
            crate::chat::render(app);
        },
    );
}

fn pump_video_thumbs(app: &Rc<App>) {
    loop {
        let Some(id) = app.st.borrow_mut().chat.video_thumbs.next() else {
            return;
        };
        let ctrl = app.ctrl();
        let media_id = id.clone();
        app.spawn(
            async move { pixels::download_video_thumb(&ctrl, &media_id, 320, 240).await },
            move |app, result| {
                let image = match result {
                    Ok(buf) => Some(slint::Image::from_rgba8(buf)),
                    Err(error) => {
                        tracing::debug!("video preview of {id} failed: {error}");
                        None
                    }
                };
                let ready = image.is_some();
                app.st.borrow_mut().chat.video_thumbs.done(&id, image);
                if ready {
                    crate::chat::render(app);
                }
                pump_video_thumbs(app);
            },
        );
    }
}

async fn download_decoded(
    ctrl: &mumina_client_core::ClientController,
    media_id: &str,
    max_w: u32,
    max_h: u32,
) -> Result<pixels::Rgba, String> {
    let media = ctrl
        .download_media_bytes(media_id)
        .await
        .map_err(|e| e.to_string())?;
    tokio::task::spawn_blocking(move || pixels::decode_image(&media.bytes, max_w, max_h))
        .await
        .map_err(|e| e.to_string())?
}

fn open_attachment(app: &Rc<App>, row: i32) {
    let Some(att) = attachment_at(app, row) else {
        return;
    };
    match crate::chat::attachment_kind(&att.mime_type, att.byte_len) {
        1 => open_lightbox(app, att),
        2 | 3 => crate::media::open_player(app, &att),
        _ => save(app, att.media_id),
    }
}

pub fn open_lightbox(app: &Rc<App>, att: AttachmentMetaDto) {
    let media = app.ui.global::<MediaState>();
    media.set_lightbox_title(format!("{} ({})", att.filename, format_bytes(att.byte_len)).into());
    media.set_lightbox_error(SharedString::new());
    media.set_lightbox_loading(true);
    media.set_lightbox_image(slint::Image::default());
    media.set_lightbox_open(true);
    app.st.borrow_mut().media.lightbox_media = Some(att.media_id.clone());
    let ctrl = app.ctrl();
    let id = att.media_id.clone();
    app.spawn(
        async move { download_decoded(&ctrl, &att.media_id, FULL_W, FULL_H).await },
        move |app, res| {
            if app.st.borrow().media.lightbox_media.as_deref() != Some(id.as_str()) {
                return;
            }
            let media = app.ui.global::<MediaState>();
            media.set_lightbox_loading(false);
            match res {
                Ok(buf) => media.set_lightbox_image(slint::Image::from_rgba8(buf)),
                Err(e) => media.set_lightbox_error(format!("Could not open image: {e}").into()),
            }
        },
    );
}

pub fn save(app: &Rc<App>, media_id: String) {
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.save_media_to_downloads(&media_id).await },
        |app, res| match res {
            Ok(info) => app.notice(format!(
                "Saved {} ({}) to {}",
                info.filename,
                format_bytes(info.byte_len),
                info.path
            )),
            Err(e) => app.error(format!("Save failed: {e}")),
        },
    );
}
