//! Chat actions that reference other messages or identities.
use super::*;
use crate::{EditHistoryRow, EditHistoryState};
use mumina_protocol::AVATAR_SIDE;
use slint::{ModelRc, VecModel};

pub(super) fn install(app: &Rc<ChatPresenter>) {
    let store = app.store();
    let a = app.clone();
    store.on_reply(move |row| {
        let msg = a.conversation().chat.message_at(row).cloned();
        if let Some(m) = msg {
            if a.conversation().chat.editing.is_some() {
                cancel_edit(&a)
            }
            a.conversation_mut().chat.reply_to = Some(m.id);
            a.store()
                .set_reply_label(label(&m.sender_nickname, &m.body).into());
        }
    });
    let a = app.clone();
    store.on_cancel_reply(move || {
        take_reply(&a);
    });
    let a = app.clone();
    store.on_jump_message(move |row, original| {
        let target = a.conversation().chat.message_at(row).and_then(|m| {
            Some((
                m.channel_id,
                if original { m.reply.as_ref()?.id } else { m.id },
            ))
        });
        if let Some((ch, id)) = target {
            jump_to_message(&a, ch, id)
        }
    });
    let a = app.clone();
    store.on_toggle_pin(move |row| {
        let target = a
            .conversation()
            .chat
            .message_at(row)
            .map(|m| (m.channel_id, m.id, !m.pinned));
        if let Some((ch, id, pin)) = target {
            let ctrl = a.ctrl();
            a.spawn_try(async move { ctrl.set_chat_pin(ch, id, pin).await });
        }
    });
    let a = app.clone();
    store.on_show_pins(move || pins(&a));
    let a = app.clone();
    store.on_open_edit_history(move |row| open_edit_history(&a, row));
    let a = app.clone();
    app.ui.global::<EditHistoryState>().on_close(move || {
        a.ui.global::<EditHistoryState>().set_open(false);
    });
    let a = app.clone();
    store.on_change_avatar(move |clear| {
        let ctrl = a.ctrl();
        a.spawn_try(async move {
            let rgba = if clear {
                vec![]
            } else {
                let Some(path) = crate::dialogs::pick_file("Choose an avatar").await else {
                    return Ok::<(), String>(());
                };
                tokio::task::spawn_blocking(move || {
                    let img = read_image(path)?;
                    Ok::<_, String>(
                        img.resize_to_fill(
                            AVATAR_SIDE,
                            AVATAR_SIDE,
                            image::imageops::FilterType::Triangle,
                        )
                        .into_rgba8()
                        .into_raw(),
                    )
                })
                .await
                .map_err(|e| e.to_string())??
            };
            ctrl.set_avatar(rgba).await.map_err(|e| e.to_string())
        });
    });
}

pub(super) fn label(author: &str, text: &str) -> String {
    let excerpt = if text.trim().is_empty() {
        "Attachment"
    } else {
        text
    };
    format!(
        "↩ {author} · {}",
        excerpt
            .chars()
            .take(120)
            .collect::<String>()
            .replace(['\n', '\r'], " ")
    )
}

pub(super) fn take_reply(app: &ChatPresenter) -> Option<i64> {
    app.store().set_reply_label("".into());
    app.conversation_mut().chat.reply_to.take()
}

fn pins(app: &Rc<ChatPresenter>) {
    let Some(ch) = app.conversation().chat.selected else {
        return;
    };
    let store = app.store();
    store.set_search_query("".into());
    store.set_search_filter(false);
    store.set_search_open(false);
    {
        let mut st = app.conversation_mut();
        st.chat.hits.clear();
        let log = st.chat.logs.entry(ch).or_default();
        *log = ChannelLog {
            pins: true,
            generation: log.generation + 1,
            ..Default::default()
        };
    }
    render(app);
    fetch_page(app, ch, None, false);
}

pub fn pin_changed(app: &Rc<ChatPresenter>, ch: u16, id: i64, pinned: bool) {
    let refresh = {
        let mut st = app.conversation_mut();
        let selected = st.chat.selected == Some(ch);
        let Some(log) = st.chat.logs.get_mut(&ch) else {
            return;
        };
        if let Some(msg) = log.messages.iter_mut().find(|m| m.id == id) {
            msg.pinned = pinned;
        }
        if !selected {
            return;
        }
        log.pins
    };
    if refresh {
        pins(app)
    } else {
        rows::refresh(app, &[id])
    }
}

pub fn avatar_changed(app: &Rc<ChatPresenter>, fp: String, rgba: &[u8]) {
    {
        let mut st = app.conversation_mut();
        if let Some(buf) = crate::pixels::rgba_from_bytes(rgba, AVATAR_SIDE, AVATAR_SIDE) {
            st.chat.avatars.insert(fp, slint::Image::from_rgba8(buf));
        } else {
            st.chat.avatars.remove(&fp);
        }
    }
    app.rebuild_tree();
    render(app);
}

pub(super) fn read_image(path: std::path::PathBuf) -> Result<image::DynamicImage, String> {
    let reader = image::ImageReader::open(path)
        .map_err(|e| e.to_string())?
        .with_guessed_format()
        .map_err(|e| e.to_string())?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(96 * 1024 * 1024);
    limits.max_image_width = Some(16384);
    limits.max_image_height = Some(16384);
    mumina_photo::decode_upright(reader, limits)
        .map(|(image, _)| image)
        .map_err(|e| e.to_string())
}

fn open_edit_history(app: &Rc<ChatPresenter>, row: i32) {
    let target = app.conversation().chat.message_at(row).cloned();
    let Some(msg) = target else { return };
    if msg.deleted_at_unix_ms.is_some() {
        return;
    }
    let dialog = app.ui.global::<EditHistoryState>();
    dialog.set_author(msg.sender_nickname.clone().into());
    dialog.set_loading(true);
    dialog.set_error("".into());
    dialog.set_rows(ModelRc::default());
    dialog.set_open(true);

    let ctrl = app.ctrl();
    let message_id = msg.id;
    let current_body = msg.body;
    let current_time = msg.edited_at_unix_ms.unwrap_or(msg.created_at_unix_ms);
    let created_time = msg.created_at_unix_ms;
    app.spawn(
        async move { ctrl.fetch_edit_history(message_id).await },
        move |app, res| {
            let dialog = app.ui.global::<EditHistoryState>();
            dialog.set_loading(false);
            match res {
                Ok(edits) => {
                    let mut rows = Vec::with_capacity(edits.len() + 1);
                    rows.push(EditHistoryRow {
                        label: "Current".into(),
                        time: format_time(current_time).into(),
                        body: current_body.into(),
                    });
                    // Show previous revisions newest-first, with the earliest labelled "Original".
                    for (idx, edit) in edits.iter().enumerate().rev() {
                        let label = if idx == 0 {
                            "Original".to_string()
                        } else {
                            format!("Edit {idx}")
                        };
                        let time_ms = if idx == 0 {
                            created_time
                        } else {
                            edits[idx - 1].edited_at_unix_ms
                        };
                        rows.push(EditHistoryRow {
                            label: label.into(),
                            time: format_time(time_ms).into(),
                            body: edit.body.clone().into(),
                        });
                    }
                    dialog.set_rows(ModelRc::new(VecModel::from(rows)));
                }
                Err(e) => {
                    dialog.set_error(format!("Could not load edit history: {e}").into());
                }
            }
        },
    );
}
