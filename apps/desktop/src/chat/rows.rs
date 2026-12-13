//! Chat row rendering: turns the selected channel's cached history into `ChatRow`s (sender
//! grouping, search hits, attachment kinds, invite cards) and diffs them into the list model.

use std::collections::HashSet;
use std::rc::Rc;

use chrono::TimeZone;
use mumina_client_core::{ChatMessageView, MediaCompatibility, check_media_compatibility};
use slint::Model;

use super::{ChatState, GROUP_MS, Thumb};
use crate::ChatRow;
use crate::app::App;

/// Re-render the selected channel's rows, updating only the rows that changed.
pub fn render(app: &Rc<App>) {
    let store = app.store();
    let filter = store.get_search_filter() && !store.get_search_query().trim().is_empty();
    let rows = {
        let mut st = app.st.borrow_mut();
        let chat = &mut st.chat;
        let empty = Vec::new();
        let active = chat.selected.and_then(|ch| chat.logs.get(&ch));
        store.set_context_window(active.is_some_and(|l| l.context.is_some()));
        store.set_remote_results(active.is_some_and(|l| l.remote_search.is_some()));
        let (messages, has_more) = chat
            .selected
            .and_then(|ch| chat.logs.get(&ch))
            .map_or((&empty, false), |log| (&log.messages, log.has_more));
        let hits: HashSet<i64> = chat.hits.iter().copied().collect();
        let current = chat.hits.get(chat.hit_index).copied();
        let mut ids = Vec::with_capacity(messages.len());
        let mut rows = Vec::with_capacity(messages.len());
        let mut prev: Option<&ChatMessageView> = None;
        let mut wanted_thumbs = Vec::new();
        for m in messages {
            if filter && !hits.contains(&m.id) {
                continue;
            }
            let header = prev.is_none_or(|p| {
                p.sender_pubkey_fingerprint != m.sender_pubkey_fingerprint
                    || m.created_at_unix_ms - p.created_at_unix_ms > GROUP_MS
            });
            let mut row = message_row(chat, m, header);
            row.hit = hits.contains(&m.id);
            row.current_hit = current == Some(m.id) || chat.highlighted == Some(m.id);
            if row.att_kind == 1 && row.thumb_state == 0 && !row.collapsed {
                wanted_thumbs.push((m.attachment.clone(), m.id));
            }
            ids.push(m.id);
            rows.push(row);
            prev = Some(m);
        }
        chat.row_ids = ids;
        store.set_has_more(has_more);
        drop(st);
        for (att, _) in wanted_thumbs {
            if let Some(att) = att {
                crate::attach::load_thumb(app, att);
            }
        }
        rows
    };
    apply_rows(app, rows);
}

fn apply_rows(app: &App, rows: Vec<ChatRow>) {
    let model = &app.chat_rows;
    let old = model.row_count();
    let common = old.min(rows.len());
    let prefix_same = (0..common).all(|i| model.row_data(i).is_some_and(|r| r.id == rows[i].id));
    if prefix_same {
        for (i, row) in rows.iter().enumerate().take(common) {
            if model.row_data(i).as_ref() != Some(row) {
                model.set_row_data(i, row.clone());
            }
        }
        if rows.len() > old {
            for row in rows.into_iter().skip(old) {
                model.push(row);
            }
        } else {
            for i in (rows.len()..old).rev() {
                model.remove(i);
            }
        }
        return;
    }

    // Older history prepended at the front: insert the new prefix instead of tearing down
    // the whole model so the virtualized ListView preserves instantiated rows and scroll state.
    if rows.len() > old && old > 0 {
        let prepend = rows.len() - old;
        let suffix_same = (0..old).all(|i| {
            model
                .row_data(i)
                .is_some_and(|r| r.id == rows[prepend + i].id)
        });
        if suffix_same {
            for (i, row) in rows.iter().take(prepend).enumerate() {
                model.insert(i, row.clone());
            }
            for (i, row) in rows.iter().enumerate().skip(prepend) {
                if model.row_data(i).as_ref() != Some(row) {
                    model.set_row_data(i, row.clone());
                }
            }
            return;
        }
    }

    model.set_vec(rows);
}

fn message_row(chat: &ChatState, m: &ChatMessageView, header: bool) -> ChatRow {
    let deleted = m.deleted_at_unix_ms.is_some();
    let (body, game_channel) = match strip_invite(&m.body) {
        Some(text) if chat.games.contains(&m.channel_id) => (text, i32::from(m.channel_id)),
        Some(text) => (format!("{text} (game ended)"), -1),
        None => (m.body.clone(), -1),
    };
    let mut row = ChatRow {
        id: m.id.to_string().into(),
        author: if m.is_own {
            format!("{} (you)", m.sender_nickname)
        } else {
            m.sender_nickname.clone()
        }
        .into(),
        time: format_time(m.created_at_unix_ms).into(),
        rich: crate::links::styled(&body),
        body: body.into(),
        own: m.is_own,
        edited: m.edited_at_unix_ms.is_some(),
        deleted,
        bot: chat.bots.contains(&m.sender_pubkey_fingerprint),
        header,
        game_channel,
        ..ChatRow::default()
    };
    if let Some(att) = m.attachment.as_ref().filter(|_| !deleted) {
        row.att_kind = attachment_kind(&att.mime_type, att.byte_len);
        row.att_name = att.filename.clone().into();
        row.att_size = format_bytes(att.byte_len).into();
        row.att_media_id = att.media_id.clone().into();
        if let MediaCompatibility::IncompatibleMedia { reason } =
            check_media_compatibility(&att.filename, &att.mime_type, att.byte_len)
        {
            row.att_warning = reason.into();
        }
        row.collapsed = chat.collapsed.contains(&att.media_id);
        if row.att_kind == 1 {
            match chat.thumbs.get(&att.media_id) {
                None => row.thumb_state = 0,
                Some(Thumb::Loading) => row.thumb_state = 1,
                Some(Thumb::Ready {
                    image,
                    width,
                    height,
                }) => {
                    row.thumb_state = 2;
                    row.thumb = image.clone();
                    row.thumb_width = i32::try_from(*width).unwrap_or(0);
                    row.thumb_height = i32::try_from(*height).unwrap_or(0);
                }
                Some(Thumb::Failed) => row.thumb_state = 3,
            }
        } else if row.att_kind == 2
            && let Some(image) = chat.video_thumbs.get(&att.media_id)
        {
            let size = image.size();
            row.thumb_state = 2;
            row.thumb_width = i32::try_from(size.width).unwrap_or(0);
            row.thumb_height = i32::try_from(size.height).unwrap_or(0);
            row.thumb = image;
        }
    }
    row
}

/// Largest image previewed inline.
pub const MAX_INLINE_PREVIEW_BYTES: u64 = 10 * 1024 * 1024;

/// 0 none, 1 previewable image, 2 video, 3 audio, 4 other file.
pub fn attachment_kind(mime: &str, byte_len: u64) -> i32 {
    let mime = mime.to_ascii_lowercase();
    let raster = matches!(
        mime.as_str(),
        "image/png" | "image/jpeg" | "image/jpg" | "image/gif" | "image/webp" | "image/bmp"
    );
    if raster && byte_len <= MAX_INLINE_PREVIEW_BYTES {
        1
    } else if mime.starts_with("video/") {
        2
    } else if mime.starts_with("audio/") {
        3
    } else {
        4
    }
}

pub fn format_bytes(n: u64) -> String {
    const KIB: f64 = 1024.0;
    #[allow(clippy::cast_precision_loss)] // Display only.
    let v = n as f64;
    if v < KIB {
        format!("{n} B")
    } else if v < KIB * KIB {
        format!("{:.1} KiB", v / KIB)
    } else if v < KIB * KIB * KIB {
        format!("{:.1} MiB", v / (KIB * KIB))
    } else {
        format!("{:.2} GiB", v / (KIB * KIB * KIB))
    }
}

pub fn format_time(unix_ms: i64) -> String {
    let Some(t) = chrono::Local.timestamp_millis_opt(unix_ms).single() else {
        return String::new();
    };
    if t.date_naive() == chrono::Local::now().date_naive() {
        t.format("%H:%M:%S").to_string()
    } else {
        t.format("%Y-%m-%d %H:%M").to_string()
    }
}

/// Chat body of a Draw & Guess invite for `game_id`.
pub fn invite_body(game_id: u32) -> String {
    format!("\u{1F3A8} Join my Draw & Guess game! [draw-game:{game_id:x}]")
}

/// If `body` ends in a `[draw-game:<hex>]` invite tag, the text before it.
pub fn strip_invite(body: &str) -> Option<String> {
    let trimmed = body.trim_end();
    let inner = trimmed.strip_suffix(']')?;
    let start = inner.rfind("[draw-game:")?;
    let id = &inner[start + "[draw-game:".len()..];
    let valid = (1..=8).contains(&id.len())
        && id
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c));
    valid.then(|| inner[..start].trim_end().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn invite_round_trip() {
        let body = invite_body(0xbeef);
        assert_eq!(
            strip_invite(&body).as_deref(),
            Some("\u{1F3A8} Join my Draw & Guess game!")
        );
        assert!(strip_invite("hello [draw-game:XYZ]").is_none());
        assert!(strip_invite("hello [draw-game:123456789]").is_none());
        assert!(strip_invite("[draw-game:1] trailing").is_none());
    }

    #[test]
    fn kinds_and_sizes() {
        assert_eq!(attachment_kind("image/png", 10), 1);
        assert_eq!(
            attachment_kind("image/png", MAX_INLINE_PREVIEW_BYTES + 1),
            4
        );
        assert_eq!(attachment_kind("image/svg+xml", 10), 4);
        assert_eq!(attachment_kind("video/mp4", 10), 2);
        assert_eq!(attachment_kind("audio/ogg", 10), 3);
        assert_eq!(format_bytes(512), "512 B");
        assert_eq!(format_bytes(2048), "2.0 KiB");
        assert_eq!(format_bytes(5 * 1024 * 1024), "5.0 MiB");
    }
}
