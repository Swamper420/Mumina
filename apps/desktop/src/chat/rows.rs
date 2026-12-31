//! Chat row rendering: turns the selected channel's cached history into `ChatRow`s (sender
//! grouping, search hits, attachment kinds, invite cards) and diffs them into the list model.

use std::collections::HashSet;
use std::rc::Rc;

use jiff::{Timestamp, ZonedDateTime, civil::Date, tz::TimeZone};
use mumina_client_core::{ChatMessageView, MediaCompatibility, check_media_compatibility};
use slint::Model;

use super::{ChatState, GROUP_MS};
use crate::app::ChatPresenter;
use crate::{ChatRow, ExtraAttachment};

/// Re-render the selected channel's rows, updating only the rows that changed.
pub fn render(app: &Rc<ChatPresenter>) {
    let store = app.store();
    super::delivery::sync(app);
    let filter = store.get_search_filter() && !store.get_search_query().trim().is_empty();
    let rows = {
        let mut st = app.conversation_mut();
        let chat = &mut st.chat;
        let active = chat.selected.and_then(|ch| chat.logs.get(&ch));
        store.set_new_messages(chat.selected_unread());
        store.set_loading_history(active.is_some_and(|log| log.loading));
        store.set_showing_pins(active.is_some_and(|l| l.pins));
        store.set_context_window(active.is_some_and(|l| l.context.is_some()));
        store.set_remote_results(active.is_some_and(|l| l.remote_search.is_some()));
        store.set_has_more(active.is_some_and(|l| l.has_more));
        build_rows(chat, filter)
    };
    apply_rows(app, rows);
}

/// Every row of the selected channel (only the search hits with `filter`), with the row and
/// thumbnail indices to match.
fn build_rows(chat: &mut ChatState, filter: bool) -> Vec<ChatRow> {
    let empty = Vec::new();
    let messages = chat
        .selected
        .and_then(|ch| chat.logs.get(&ch))
        .map_or(&empty, |log| &log.messages);
    let hits: HashSet<i64> = chat.hits.iter().copied().collect();
    let current = chat.hits.get(chat.hit_index).copied();
    let mut ids = Vec::with_capacity(messages.len());
    let mut rows = Vec::with_capacity(messages.len());
    let mut prev: Option<&ChatMessageView> = None;
    let mut thumb_rows = std::collections::HashMap::<String, Vec<usize>>::new();
    let divider_after = chat.unread_divider_after;
    let mut divider_placed = false;
    let today = today();
    for m in messages {
        if filter && !hits.contains(&m.id) {
            continue;
        }
        let unread_divider =
            !divider_placed && divider_after.is_some_and(|after| m.id > after && !m.is_own);
        if unread_divider {
            divider_placed = true;
        }
        let day = new_day(prev, m);
        let header = day.is_some() || starts_group(prev, m);
        let mut row = message_row(chat, m, header || unread_divider);
        row.day = day_label(day, today);
        row.unread_divider = unread_divider;
        row.hit = hits.contains(&m.id);
        row.current_hit = current == Some(m.id) || chat.highlighted == Some(m.id);
        if matches!(row.att_kind, 1 | 2) {
            thumb_rows
                .entry(row.att_media_id.to_string())
                .or_default()
                .push(rows.len());
        }
        ids.push(m.id);
        rows.push(row);
        prev = Some(m);
    }
    chat.row_ids = ids;
    chat.thumb_rows = thumb_rows;
    chat.rendered_on = Some(today);
    rows
}

/// "Today" is another day after midnight.
pub fn refresh_days(app: &Rc<ChatPresenter>) {
    let rendered_on = app.conversation().chat.rendered_on;
    if rendered_on.is_some_and(|day| day != today()) {
        render(app);
    }
}

fn today() -> Date {
    ZonedDateTime::now().date()
}

fn day_of(msg: &ChatMessageView) -> Option<Date> {
    let sent = Timestamp::from_millisecond(msg.created_at_unix_ms).ok()?;
    Some(sent.to_zoned_datetime(TimeZone::system()).date())
}

/// The day of `msg`, if it is the first message of that day.
fn new_day(prev: Option<&ChatMessageView>, msg: &ChatMessageView) -> Option<Date> {
    let day = day_of(msg)?;
    (prev.and_then(day_of) != Some(day)).then_some(day)
}

fn day_label(day: Option<Date>, today: Date) -> slint::SharedString {
    let Some(day) = day else {
        return slint::SharedString::default();
    };
    if day == today {
        "Today".into()
    } else if today.yesterday().is_ok_and(|yesterday| day == yesterday) {
        "Yesterday".into()
    } else if day.year() == today.year() {
        day.strftime("%A, %-d %B").to_string().into()
    } else {
        day.strftime("%A, %-d %B %Y").to_string().into()
    }
}

fn starts_group(prev: Option<&ChatMessageView>, msg: &ChatMessageView) -> bool {
    prev.is_none_or(|prev| {
        prev.sender_pubkey != msg.sender_pubkey
            || msg
                .created_at_unix_ms
                .saturating_sub(prev.created_at_unix_ms)
                > GROUP_MS
    })
}

/// The common live path needs only the new message and its preceding grouping boundary.
pub(super) fn append(app: &ChatPresenter, msg: &ChatMessageView) -> bool {
    let row = append_row(
        &mut app.conversation_mut().chat,
        msg,
        app.model.rows.row_count(),
    );
    let Some(row) = row else {
        return false;
    };
    app.model.rows.push(row);
    true
}

/// The row of `msg`, already last in its log, or `None` if the `shown` rows don't match the log.
fn append_row(chat: &mut ChatState, msg: &ChatMessageView, shown: usize) -> Option<ChatRow> {
    let log = chat.logs.get(&msg.channel_id)?;
    let idx = chat.row_ids.len();
    if log.messages.len() != idx + 1 || shown != idx {
        return None;
    }
    let prev = idx.checked_sub(1).map(|i| &log.messages[i]);
    let today = today();
    if chat.rendered_on.is_some_and(|day| day != today) {
        return None;
    }
    let day = new_day(prev, msg);
    let mut row = message_row(chat, msg, day.is_some() || starts_group(prev, msg));
    row.day = day_label(day, today);
    if matches!(row.att_kind, 1 | 2) {
        chat.thumb_rows
            .entry(row.att_media_id.to_string())
            .or_default()
            .push(idx);
    }
    row.current_hit = chat.highlighted == Some(msg.id);
    chat.row_ids.push(msg.id);
    Some(row)
}

/// Edits, replies, pins and reactions preserve the message order and attachments.
/// Rebuild the full model only for a changed search/filter or attachment index.
pub(super) fn refresh(app: &Rc<ChatPresenter>, ids: &[i64]) {
    if !app.store().get_search_query().is_empty() {
        render(app);
        return;
    }
    let changes = {
        let st = app.conversation();
        let chat = &st.chat;
        let Some(log) = chat.selected.and_then(|id| chat.logs.get(&id)) else {
            return;
        };
        let mut changes = Vec::new();
        for id in ids {
            let Ok(index) = chat.row_ids.binary_search(id) else {
                continue;
            };
            let Some(msg) = log.messages.get(index).filter(|msg| msg.id == *id) else {
                drop(st);
                render(app);
                return;
            };
            let Some(old) = app.model.rows.row_data(index) else {
                continue;
            };
            let prev = index.checked_sub(1).map(|i| &log.messages[i]);
            let starts = old.unread_divider || !old.day.is_empty() || starts_group(prev, msg);
            let mut row = message_row(chat, msg, starts);
            if row.att_media_id != old.att_media_id {
                drop(st);
                render(app);
                return;
            }
            row.current_hit = old.current_hit;
            row.unread_divider = old.unread_divider;
            row.day = old.day;
            changes.push((index, row));
        }
        changes
    };
    for (index, row) in changes {
        app.model.rows.set_row_data(index, row);
    }
}

fn set_thumb(row: &mut ChatRow, thumbs: &crate::thumbs::Thumbs) {
    if let Some(image) = thumbs.get(&row.att_media_id) {
        let size = image.size();
        row.thumb_state = 2;
        row.thumb_width = i32::try_from(size.width).unwrap_or(0);
        row.thumb_height = i32::try_from(size.height).unwrap_or(0);
        row.thumb = image;
    } else {
        row.thumb_state = if thumbs.failed(&row.att_media_id) {
            3
        } else if row.att_kind == 1 {
            // Pictures keep room for themselves, so history doesn't jump as they load.
            1
        } else {
            0
        };
        row.thumb_width = 0;
        row.thumb_height = 0;
        row.thumb = slint::Image::default();
    }
}

pub(crate) fn update_thumb(app: &ChatPresenter, id: &str) {
    let indices = app
        .conversation()
        .chat
        .thumb_rows
        .get(id)
        .cloned()
        .unwrap_or_default();
    for index in indices {
        if let Some(mut row) = app.model.rows.row_data(index)
            && row.att_media_id == id
        {
            set_thumb(&mut row, &app.conversation().chat.thumbs);
            app.model.rows.set_row_data(index, row);
        }
    }
}

fn apply_rows(app: &ChatPresenter, rows: Vec<ChatRow>) {
    let model = &app.model.rows;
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
            app.ui.invoke_before_chat_prepend(
                rows[0].id.clone(),
                i32::try_from(prepend).unwrap_or(i32::MAX),
            );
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
    let (body, invite) = match strip_invite(&m.body) {
        Some((text, invite)) if chat.is_open(&invite) => (text, invite),
        Some((text, _)) => (format!("{text} {NO_GAME}"), String::new()),
        None => (m.body.clone(), String::new()),
    };
    let mentioned = !m.is_own && m.mentioned;
    let (body_emojis, emoji_only) = if deleted {
        (slint::ModelRc::default(), false)
    } else {
        chat.emoji.body_emojis(&body)
    };
    let mut row = ChatRow {
        reactions: chat.emoji.rows(&m.reactions),
        body_emojis,
        emoji_only,
        unread_divider: false,
        avatar: chat
            .avatars
            .get(&m.sender_pubkey_fingerprint)
            .cloned()
            .unwrap_or_default(),
        initial: initial(&m.sender_nickname),
        nickname: m.sender_nickname.clone().into(),
        username: chat
            .usernames
            .get(&m.sender_pubkey)
            .cloned()
            .unwrap_or_default()
            .into(),
        mentioned,
        pinned: m.pinned,
        reply: m
            .reply
            .as_ref()
            .map(|r| {
                super::social::label(&r.author, r.excerpt.as_deref().unwrap_or("Message deleted"))
                    .into()
            })
            .unwrap_or_default(),
        id: m.id.to_string().into(),
        author: if m.is_own {
            format!("{} (you)", m.sender_nickname)
        } else {
            m.sender_nickname.clone()
        }
        .into(),
        time: local_time(m.created_at_unix_ms, "%H:%M").into(),
        sent: local_time(m.created_at_unix_ms, "%A, %-d %B %Y, %H:%M:%S").into(),
        rich: crate::links::styled(&body),
        body: body.into(),
        own: m.is_own,
        edited: m.edited_at_unix_ms.is_some(),
        deleted,
        bot: chat.bots.contains(&m.sender_pubkey_fingerprint),
        header: header || m.pinned || mentioned,
        invite: invite.into(),
        ..ChatRow::default()
    };
    if let Some(att) = m.attachments.first().filter(|_| !deleted) {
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
        if matches!(row.att_kind, 1 | 2) {
            set_thumb(&mut row, &chat.thumbs);
        }
    }
    if !deleted && m.attachments.len() > 1 {
        let extras: Vec<ExtraAttachment> = m.attachments[1..]
            .iter()
            .map(|att| {
                let warning =
                    match check_media_compatibility(&att.filename, &att.mime_type, att.byte_len) {
                        MediaCompatibility::Compatible => String::new(),
                        MediaCompatibility::IncompatibleMedia { reason } => reason,
                    };
                ExtraAttachment {
                    kind: attachment_kind(&att.mime_type, att.byte_len),
                    name: att.filename.clone().into(),
                    size: format_bytes(att.byte_len).into(),
                    media_id: att.media_id.clone().into(),
                    warning: warning.into(),
                }
            })
            .collect();
        row.extra_attachments = slint::ModelRc::new(slint::VecModel::from(extras));
    }
    row
}

/// What stands in for the avatar of someone without one.
fn initial(nickname: &str) -> slint::SharedString {
    nickname
        .trim_start()
        .chars()
        .next()
        .map(|c| c.to_uppercase().collect::<String>())
        .unwrap_or_default()
        .into()
}

/// Largest image previewed inline.
pub const MAX_INLINE_PREVIEW_BYTES: u64 = 10 * 1024 * 1024;

/// 0 none, 1 previewable image, 2 video, 3 audio, 4 other file.
pub fn attachment_kind(mime: &str, byte_len: u64) -> i32 {
    let mime = mime.to_ascii_lowercase();
    let raster = matches!(
        mime.as_str(),
        "image/png"
            | "image/jpeg"
            | "image/jpg"
            | "image/gif"
            | "image/webp"
            | "image/bmp"
            | "image/avif"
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

pub use crate::ui_util::format_bytes;

fn local_time(unix_ms: i64, format: &str) -> String {
    Timestamp::from_millisecond(unix_ms).map_or_else(
        |_| String::new(),
        |sent| {
            sent.to_zoned_datetime(TimeZone::system())
                .strftime(format)
                .to_string()
        },
    )
}

pub fn format_time(unix_ms: i64) -> String {
    let Ok(ts) = Timestamp::from_millisecond(unix_ms) else {
        return String::new();
    };
    let t = ts.to_zoned_datetime(TimeZone::system());
    if t.date() == ZonedDateTime::now().date() {
        t.strftime("%H:%M:%S").to_string()
    } else {
        t.strftime("%Y-%m-%d %H:%M").to_string()
    }
}

/// Follows an invite that can't be joined.
const NO_GAME: &str = if cfg!(feature = "arcade") {
    "(room closed)"
} else {
    "(this version of Mumina has no games)"
};

/// If `body` ends in an invite to a game (`[arcade:<game>:<number>]`), the text before it and
/// `<game>:<number>`. The rooms of `[draw-game:<hex>]` are from before there was an arcade, and
/// all closed.
pub fn strip_invite(body: &str) -> Option<(String, String)> {
    let inner = body.trim_end().strip_suffix(']')?;
    let start = inner.rfind('[')?;
    let (kind, rest) = inner[start + 1..].split_once(':')?;
    let digits = |text: &str, radix| {
        (1..=10).contains(&text.len()) && text.chars().all(|c| c.is_digit(radix))
    };
    let valid = match kind {
        "arcade" => {
            let (game, number) = rest.split_once(':')?;
            let id = |c: char| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-';
            !game.is_empty() && game.chars().all(id) && digits(number, 10)
        }
        "draw-game" => digits(rest, 16),
        _ => false,
    };
    valid.then(|| (inner[..start].trim_end().to_owned(), rest.to_owned()))
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;

    pub(in crate::chat) fn message(id: i64, sender: u8, at_ms: i64) -> ChatMessageView {
        ChatMessageView {
            id,
            sender_pubkey: [sender; 32],
            mentioned: false,
            mentions: vec![],
            reactions: vec![],
            reply: None,
            pinned: false,
            channel_id: 1,
            sender_pubkey_fingerprint: String::new(),
            sender_nickname: String::new(),
            is_own: false,
            created_at_unix_ms: at_ms,
            edited_at_unix_ms: None,
            deleted_at_unix_ms: None,
            body: format!("message {id}"),
            attachments: vec![],
        }
    }

    #[test]
    fn appending_groups_messages_like_a_full_render() {
        let mut chat = ChatState {
            selected: Some(1),
            ..Default::default()
        };
        let mut appended = Vec::new();
        for (id, sender, at_ms) in [
            (1, 1, 0),
            (2, 1, GROUP_MS),
            (3, 2, GROUP_MS),
            (4, 2, 2 * GROUP_MS + 1),
        ] {
            let msg = message(id, sender, at_ms);
            chat.logs.entry(1).or_default().messages.push(msg.clone());
            appended.push(append_row(&mut chat, &msg, appended.len()).expect("rows match the log"));
        }
        let key = |rows: &[ChatRow]| {
            rows.iter()
                .map(|r| (r.id.to_string(), r.header))
                .collect::<Vec<_>>()
        };
        assert_eq!(
            appended.iter().map(|r| r.header).collect::<Vec<_>>(),
            [true, false, true, true]
        );
        assert_eq!(chat.row_ids, [1, 2, 3, 4]);
        let rendered = build_rows(&mut chat, false);
        assert_eq!(key(&appended), key(&rendered));

        // Rows that lag behind the log need the full render.
        let msg = message(5, 2, 2 * GROUP_MS + 2);
        chat.logs.entry(1).or_default().messages.push(msg.clone());
        assert!(append_row(&mut chat, &msg, 3).is_none());
    }

    #[test]
    fn days_are_told_apart() {
        const DAY_MS: i64 = 24 * 60 * 60 * 1000;
        let mut chat = ChatState {
            selected: Some(1),
            ..Default::default()
        };
        let noon = ZonedDateTime::now()
            .with()
            .hour(12)
            .build()
            .unwrap()
            .timestamp()
            .as_millisecond();
        for (id, at_ms) in [
            (1, noon - 400 * DAY_MS),
            (2, noon - DAY_MS),
            (3, noon),
            (4, noon + 1),
        ] {
            let log = chat.logs.entry(1).or_default();
            log.messages.push(message(id, 1, at_ms));
        }
        let rows = build_rows(&mut chat, false);
        let days: Vec<_> = rows.iter().map(|r| r.day.as_str()).collect();
        assert!(days[0].contains(", "), "{days:?}");
        assert_eq!(days[1..], ["Yesterday", "Today", ""]);
        assert!(rows[1].header && rows[2].header && !rows[3].header);

        // After midnight every label has to be looked at again.
        chat.rendered_on = Some(today().yesterday().unwrap());
        let msg = message(5, 1, noon + 2);
        chat.logs.entry(1).or_default().messages.push(msg.clone());
        assert!(append_row(&mut chat, &msg, 4).is_none());
    }

    #[test]
    fn people_without_an_avatar_get_their_initial() {
        assert_eq!(initial(" åsa"), "Å");
        assert_eq!(initial(""), "");
    }

    #[test]
    fn pictures_reserve_room_until_they_load_or_fail() {
        let mut thumbs = crate::thumbs::Thumbs::default();
        let state = |kind, thumbs: &crate::thumbs::Thumbs| {
            let mut row = ChatRow {
                att_kind: kind,
                att_media_id: "a".into(),
                ..ChatRow::default()
            };
            set_thumb(&mut row, thumbs);
            row.thumb_state
        };
        assert_eq!(state(1, &thumbs), 1);
        assert_eq!(state(2, &thumbs), 0);
        thumbs.done("a", None);
        assert_eq!(state(1, &thumbs), 3);
        thumbs.done("a", Some(slint::Image::default()));
        assert_eq!(state(1, &thumbs), 2);
    }

    #[test]
    fn invites_are_told_from_other_brackets() {
        let strip = |body| strip_invite(body).map(|(text, invite)| format!("{text}|{invite}"));
        let found = strip("Join \"a\" in Pong! [arcade:pong-2:17] ");
        assert_eq!(found.as_deref(), Some("Join \"a\" in Pong!|pong-2:17"));
        let old = strip("Join my Draw & Guess game! [draw-game:beef]");
        assert_eq!(old.as_deref(), Some("Join my Draw & Guess game!|beef"));
        for other in [
            "hello [arcade:Pong:1]",
            "hello [arcade:pong:x]",
            "hello [arcade:pong]",
            "[arcade:pong:1] trailing",
            "hello [draw-game:XYZ]",
            "a list [1]",
        ] {
            assert_eq!(strip(other), None, "{other}");
        }
    }

    #[test]
    fn kinds_and_sizes() {
        assert_eq!(attachment_kind("image/png", 10), 1);
        assert_eq!(attachment_kind("image/avif", 10), 1);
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
