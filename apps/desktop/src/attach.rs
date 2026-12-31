//! Chat attachments: picking / dropping / pasting files, uploads, inline image previews, the
//! image lightbox, saving to Downloads, and per-attachment actions.

use std::path::PathBuf;
use std::rc::Rc;

use mumina_client_core::{
    AttachmentMetaDto, ClipboardAttachment, SOUND_PACK_EXTENSION, TransferObserver, TransferPhase,
    TransferProgress,
};
use slint::{ComponentHandle, SharedString};
use std::sync::Arc;
use tokio::sync::watch;

use crate::app::MainPresenter;
use crate::chat::{delivery, format_bytes};
use crate::clipboard::paste_kind;
use crate::staged::{self, Pending};
use crate::{MediaState, pixels};

/// Inline preview bounds (physical pixels of the decoded thumbnail).
const THUMB_W: u32 = 480;
const THUMB_H: u32 = 360;
/// Lightbox decode bounds.
pub const FULL_W: u32 = 2560;
pub const FULL_H: u32 = 1600;

pub fn install(app: &Rc<MainPresenter>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_attach_file(move || pick(&a, crate::dialogs::pick_files("Attach files")));
    #[cfg(target_os = "android")]
    {
        store.set_has_camera(crate::android::has_camera());
        let a = Rc::clone(app);
        store.on_take_picture(move || pick(&a, crate::android::take_picture()));
    }
    let a = Rc::clone(app);
    store.on_paste_attachment(move || {
        let kind = paste_kind();
        if kind.attach {
            paste(&a);
        }
        !kind.text
    });
    crate::staged::install(app);
    let a = Rc::clone(app);
    store.on_open_attachment(move |row| open_attachment(&a, row));
    let a = Rc::clone(app);
    store.on_open_media(move |media_id, kind| open_media_by_id(&a, media_id.as_str(), kind));
    let a = Rc::clone(app);
    store.on_want_chat_thumb(move |id| {
        a.model.chat.conversation_mut().chat.thumbs.want(&id);
        pump_thumbs(&a);
    });
    let a = Rc::clone(app);
    store.on_save_attachment(move |row| {
        if let Some(att) = attachment_at(&a, row) {
            save(&a, att.media_id);
        }
    });
    let a = Rc::clone(app);
    store.on_save_media(move |media_id| save(&a, media_id.to_string()));
    let a = Rc::clone(app);
    store.on_toggle_collapse(move |row| {
        if let Some(att) = attachment_at(&a, row) {
            {
                let mut st = a.model.chat.conversation_mut();
                if !st.chat.collapsed.remove(&att.media_id) {
                    st.chat.collapsed.insert(att.media_id);
                }
            }
            crate::chat::render(&a.model.chat);
        }
    });
    let a = Rc::clone(app);
    store.on_watch_together(move |row| {
        if let Some(att) = attachment_at(&a, row) {
            let ctrl = a.ctrl();
            a.spawn_try(async move { ctrl.watch_together(att.media_id).await });
        }
    });
    let a = Rc::clone(app);
    store.on_watch_media(move |media_id| {
        let ctrl = a.ctrl();
        let id = media_id.to_string();
        a.spawn_try(async move { ctrl.watch_together(id).await });
    });

    let media = app.ui.global::<MediaState>();
    let a = Rc::clone(app);
    media.on_close_lightbox(move || {
        a.ui.global::<MediaState>().set_lightbox_open(false);
        a.ui.global::<MediaState>()
            .set_lightbox_image(slint::Image::default());
        a.model.st.borrow_mut().media.lightbox_media = None;
    });
    let a = Rc::clone(app);
    media.on_save_lightbox(move || {
        let id = a.model.st.borrow().media.lightbox_media.clone();
        if let Some(id) = id {
            save(&a, id);
        }
    });
}

fn attachment_at(app: &MainPresenter, row: i32) -> Option<AttachmentMetaDto> {
    app.model
        .chat
        .conversation()
        .chat
        .message_at(row)
        .and_then(|m| m.attachments.first().cloned())
}

fn find_attachment_by_id(app: &MainPresenter, media_id: &str) -> Option<AttachmentMetaDto> {
    app.model
        .chat
        .conversation()
        .chat
        .attachment_by_id(media_id)
}

fn open_media_by_id(app: &Rc<MainPresenter>, media_id: &str, kind: i32) {
    let Some(att) = find_attachment_by_id(app, media_id) else {
        save(app, media_id.to_string());
        return;
    };
    match kind {
        1 => open_lightbox(app, att),
        2 | 3 => crate::media::open_player(app, &att),
        _ => save(app, att.media_id),
    }
}

fn pick(app: &Rc<MainPresenter>, files: impl Future<Output = Vec<PathBuf>> + Send + 'static) {
    let key = app.model.chat.conversation().chat.draft_key().cloned();
    app.spawn(files, move |app, paths| {
        if app.model.chat.conversation().chat.draft_key() != key.as_ref() {
            return;
        }
        attach_paths(app, paths);
    });
}

/// Stage local files (from the picker, a drop, or the clipboard) in their order.
pub fn attach_paths(app: &Rc<MainPresenter>, mut paths: Vec<PathBuf>) {
    if !app.store().get_connected() {
        return;
    }
    let ctrl = app.ctrl();
    let key = app.model.chat.conversation().chat.draft_key().cloned();
    // One more than fits: staging it says how many do.
    paths.truncate(mumina_protocol::MAX_MESSAGE_ATTACHMENTS + 1);
    app.spawn(
        async move {
            let mut files = Vec::with_capacity(paths.len());
            for path in paths {
                files.push(ctrl.inspect_local_file(path).await);
            }
            files
        },
        move |app, files| {
            if app.model.chat.conversation().chat.draft_key() != key.as_ref() {
                return;
            }
            for file in files {
                match file {
                    Ok(info) => staged::add(
                        app,
                        Pending::file(
                            PathBuf::from(info.path),
                            info.filename,
                            info.mime_type,
                            info.byte_len,
                        ),
                    ),
                    Err(e) => app.error(format!("Cannot attach file: {e}")),
                }
            }
        },
    );
}

/// Attach the files or the picture on the clipboard, if there are any.
fn paste(app: &Rc<MainPresenter>) {
    let key = app.model.chat.conversation().chat.draft_key().cloned();
    let read = crate::clipboard::reader(app);
    app.spawn(
        async move { tokio::task::spawn_blocking(read).await },
        move |app, found| match found {
            _ if app.model.chat.conversation().chat.draft_key() != key.as_ref() => {}
            Ok(Ok(Some(ClipboardAttachment::Files(paths)))) => {
                // The text paste may have inserted the paths or URIs as well; drop them again.
                let store = app.store();
                let text = store.get_composer().to_string();
                let mut cleaned = text.clone();
                for path in paths.iter().map(|p| p.display().to_string()) {
                    cleaned = cleaned
                        .replace(&format!("file://{path}"), "")
                        .replace(&path, "");
                }
                if cleaned != text {
                    store.set_composer(cleaned.trim().into());
                }
                attach_paths(app, paths);
            }
            Ok(Ok(Some(ClipboardAttachment::Image {
                filename,
                mime_type,
                bytes,
            }))) => staged::add(app, Pending::bytes(filename, mime_type, bytes)),
            Ok(Ok(None)) => {}
            Ok(Err(e)) => app.error(e.to_string()),
            Err(e) => tracing::warn!("reading the clipboard failed: {e}"),
        },
    );
}

/// Keep the submitted draft separate from anything typed while uploading.
/// Retry starts at the first unfinished file, retaining the original post ID.
pub fn send_with_attachment(app: &Rc<MainPresenter>, mut message: delivery::Outgoing) {
    let channel = message.key.channel;
    if message.remaining.is_empty() {
        message.remaining = staged::take(app).into();
    }
    let pending = &message.remaining;
    if pending.is_empty() {
        return;
    }
    let count = pending.len();
    let total_bytes: u64 = pending.iter().map(|p| p.size).sum();
    let first_name = pending[0].name.clone();
    let key = message.key.clone();
    let id = message.post.client_id;
    delivery::upload_started(
        &app.model.chat,
        &message,
        if count == 1 {
            format!("Uploading {first_name} ({})...", format_bytes(total_bytes))
        } else {
            format!("Uploading {count} files ({})...", format_bytes(total_bytes))
        }
        .into(),
    );
    let ctrl = app.ctrl();
    let (prog_tx, mut prog_rx) = watch::channel::<Option<(usize, String, TransferProgress)>>(None);
    let weak_app = Rc::downgrade(app);
    let _ = slint::spawn_local(async move {
        while prog_rx.changed().await.is_ok() {
            let item = prog_rx.borrow_and_update().clone();
            let (Some(app), Some((idx, upload_name, p))) = (weak_app.upgrade(), item) else {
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
            let prefix = if count > 1 {
                format!("[{}/{count}] ", idx + 1)
            } else {
                String::new()
            };
            let text = match p.phase {
                TransferPhase::Hashing => format!("{prefix}Hashing {upload_name} ({pct}%)..."),
                TransferPhase::Uploading => format!(
                    "{prefix}Uploading {upload_name}: {} / {} ({pct}%)",
                    format_bytes(p.bytes_done),
                    format_bytes(p.total_bytes)
                ),
                TransferPhase::Deduplicated => format!("{prefix}Deduplicated {upload_name}!"),
                TransferPhase::Downloading => {
                    format!("{prefix}Downloading {upload_name} ({pct}%)")
                }
            };
            delivery::upload_progress(&app.model.chat, &key, id, text.into());
        }
    });
    app.spawn(
        async move {
            let result = async {
                let batch = ctrl
                    .chat_upload_batch(message.key.server, &message.key.identity)
                    .await?;
                while let Some(item) = message.remaining.front() {
                    let idx = count - message.remaining.len();
                    let item_name = item.name.clone();
                    let tx = prog_tx.clone();
                    let observer = TransferObserver {
                        control: None,
                        speed_limit_bps: None,
                        on_progress: Some(Arc::new(move |p| {
                            let _ = tx.send(Some((idx, item_name.clone(), p)));
                        })),
                    };
                    let meta = match (&item.source, item.source.path()) {
                        (_, Some(path)) => {
                            batch
                                .upload_media_file_with_progress(
                                    channel,
                                    path,
                                    Some(item.mime.clone()),
                                    &observer,
                                )
                                .await?
                                .meta
                        }
                        (source, None) => {
                            let bytes = source
                                .read()
                                .map_err(mumina_client_core::ClientError::MediaError)?;
                            batch
                                .upload_media_bytes(
                                    channel,
                                    item.name.clone(),
                                    item.mime.clone(),
                                    bytes.to_vec(),
                                )
                                .await?
                        }
                    };
                    message.uploaded(meta.media_id);
                }
                Ok::<_, mumina_client_core::ClientError>(())
            }
            .await;
            (message, result)
        },
        move |app, (post, res)| {
            delivery::upload_finished(&app.model.chat, &post);
            staged::sync(app);
            match res {
                Ok(()) => delivery::submit(&app.model.chat, post),
                Err(e) => {
                    delivery::failed(&app.model.chat, post);
                    app.error(format!("Upload failed: {e}"));
                }
            }
        },
    );
}

/// Virtualized chat rows share one three-slot queue, scoped to the current
/// connection. Old completions cannot repopulate the cache after a session change.
fn pump_thumbs(app: &Rc<MainPresenter>) {
    const DECODED_BUDGET: u64 = 24 * 1024 * 1024;
    loop {
        let (id, kind, original, epoch, server) = {
            let mut st = app.model.chat.conversation_mut();
            let Some(id) = st.chat.thumbs.next() else {
                return;
            };
            let Some((kind, original)) = st.chat.thumb_kind(&id) else {
                st.chat.thumbs.cancel(&id);
                continue;
            };
            let server = st
                .snap
                .as_deref()
                .map(crate::thumb_cache::server_key)
                .unwrap_or_default();
            (id, kind, original, st.chat.epoch, server)
        };
        let ctrl = app.ctrl();
        let media_id = id.clone();
        app.spawn(
            async move {
                // Older servers and servers without FFmpeg may lack image previews.
                let (w, h) = if kind == 1 {
                    (THUMB_W, THUMB_H)
                } else {
                    (320, 240)
                };
                if original
                    && let Ok(picture) = pixels::download_inline(&ctrl, &media_id, w, h).await
                {
                    return Ok(picture);
                }
                match crate::thumb_cache::preview(&ctrl, &server, &media_id, w, h).await {
                    Err(_) if kind == 1 && !original => {
                        pixels::download_inline(&ctrl, &media_id, w, h).await
                    }
                    other => other,
                }
            },
            move |app, result| {
                let chat = &app.model.chat;
                if chat.conversation().chat.epoch != epoch {
                    return;
                }
                let image = match result {
                    Ok(buf) => Some(slint::Image::from_rgba8(buf)),
                    Err(error) => {
                        tracing::debug!("preview of {id} failed: {error}");
                        None
                    }
                };
                let evicted =
                    chat.conversation_mut()
                        .chat
                        .thumbs
                        .finish(&id, image, DECODED_BUDGET);
                for old in evicted {
                    crate::chat::update_thumb(chat, &old);
                }
                crate::chat::update_thumb(chat, &id);
                pump_thumbs(app);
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
    pixels::download_decoded(ctrl, media_id, max_w, max_h).await
}

fn open_attachment(app: &Rc<MainPresenter>, row: i32) {
    let Some(att) = attachment_at(app, row) else {
        return;
    };
    match crate::chat::attachment_kind(&att.mime_type, att.byte_len) {
        1 => open_lightbox(app, att),
        2 | 3 => crate::media::open_player(app, &att),
        _ => save(app, att.media_id),
    }
}

pub fn open_lightbox(app: &Rc<MainPresenter>, att: AttachmentMetaDto) {
    let media = app.ui.global::<MediaState>();
    media.set_lightbox_title(format!("{} ({})", att.filename, format_bytes(att.byte_len)).into());
    media.set_lightbox_error(SharedString::new());
    media.set_lightbox_loading(true);
    media.set_lightbox_image(slint::Image::default());
    media.set_lightbox_can_save(true);
    media.set_lightbox_open(true);
    app.model.st.borrow_mut().media.lightbox_media = Some(att.media_id.clone());
    let ctrl = app.ctrl();
    let id = att.media_id.clone();
    app.spawn(
        async move { download_decoded(&ctrl, &att.media_id, FULL_W, FULL_H).await },
        move |app, res| {
            if app.model.st.borrow().media.lightbox_media.as_deref() != Some(id.as_str()) {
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

pub fn save(app: &Rc<MainPresenter>, media_id: String) {
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.save_media_to_downloads(&media_id).await },
        |app, res| match res {
            Ok(info) => {
                app.notice(format!(
                    "Saved {} ({}) to {}",
                    info.filename,
                    format_bytes(info.byte_len),
                    info.path
                ));
                // Somebody's sounds: offer to use them right away.
                let path = PathBuf::from(info.path);
                if path.extension().is_some_and(|e| e == SOUND_PACK_EXTENSION) {
                    crate::settings_ui::sound_packs::offer_pack(&app.model.settings, path);
                }
            }
            Err(e) => app.error(format!("Save failed: {e}")),
        },
    );
}
