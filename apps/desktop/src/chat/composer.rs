//! Editing and sending messages, typing indicators and read receipts.
use super::*;

pub(super) fn send_message(app: &Rc<ChatPresenter>) {
    let store = app.store();
    let body = store.get_composer().trim().to_string();
    let (channel, editing, has_attachment) = {
        let st = app.conversation();
        (st.chat.selected, st.chat.editing, app.has_pending())
    };
    let Some(channel) = channel else { return };
    if let Some(id) = editing {
        if body.is_empty() {
            return;
        }
        app.sound(mumina_client_core::SoundCue::ChatSend);
        let tags = std::mem::take(&mut app.conversation_mut().chat.delivery.tags);
        cancel_edit(app);
        let ctrl = app.ctrl();
        app.spawn_try(async move { ctrl.edit_with_mentions(id, body, tags).await });
        return;
    }
    if body.is_empty() && !has_attachment {
        return;
    }
    let Some(msg) = delivery::prepare(app, channel, body.clone()) else {
        return;
    };
    if has_attachment {
        app.sound(mumina_client_core::SoundCue::ChatImageSend);
        mentions::clear(app);
        app.send_attached(channel, body, msg);
        return;
    }
    app.sound(mumina_client_core::SoundCue::ChatSend);
    stop_local_typing(app);
    app.conversation_mut().chat.unread_divider_after = None;
    store.set_emoji_picker_open(false);
    store.set_emoji_autocomplete(slint::ModelRc::default());
    mentions::clear(app);
    store.set_composer(SharedString::new());
    delivery::submit(app, msg);
}

pub(super) fn start_edit(app: &Rc<ChatPresenter>, row: i32) {
    let found = {
        let st = app.conversation();
        let chat = &st.chat;
        let row = if row < 0 {
            // Last own, non-deleted message (Up arrow in an empty composer).
            chat.row_ids
                .iter()
                .rposition(|id| {
                    chat.message(*id)
                        .is_some_and(|m| m.is_own && m.deleted_at_unix_ms.is_none())
                })
                .and_then(|i| i32::try_from(i).ok())
        } else {
            Some(row)
        };
        row.and_then(|r| {
            chat.message_at(r)
                .filter(|m| m.is_own && m.deleted_at_unix_ms.is_none())
                .map(|m| (r, m.id, m.body.clone()))
        })
    };
    let Some((row, id, body)) = found else { return };
    social::take_reply(app);
    app.conversation_mut().chat.delivery.tags.clear();
    app.conversation_mut().chat.editing = Some(id);
    let store = app.store();
    store.set_editing_index(row);
    store.set_composer(body.into());
    app.ui.invoke_focus_composer();
}

pub(super) fn cancel_edit(app: &Rc<ChatPresenter>) {
    app.conversation_mut().chat.delivery.tags.clear();
    app.conversation_mut().chat.editing = None;
    let store = app.store();
    store.set_editing_index(-1);
    store.set_composer(SharedString::new());
    mentions::clear(app);
}

/// Handle composer text changes: update `:emoji` autocomplete and send throttled typing state.
pub(super) fn on_composer_edited(app: &Rc<ChatPresenter>, text: &str) {
    emoji::update_autocomplete(app, text);
    mentions::update(app, text);
    let selected = app.conversation().chat.selected;
    let Some(channel) = selected else { return };
    if text.trim().is_empty() {
        stop_local_typing(app);
        return;
    }
    let now = Instant::now();
    let should_send = {
        let mut st = app.conversation_mut();
        match st.chat.local_typing {
            Some((ch, last))
                if ch == channel && now.duration_since(last) < Duration::from_secs(3) =>
            {
                false
            }
            _ => {
                st.chat.local_typing = Some((channel, now));
                true
            }
        }
    };
    if should_send {
        let ctrl = app.ctrl();
        app.spawn(
            async move { ctrl.set_typing(channel, true).await },
            |_, _| {},
        );
    }
    // Auto-stop typing indicator after 5 seconds of inactivity.
    let timer = Timer::default();
    let weak = Rc::downgrade(app);
    timer.start(TimerMode::SingleShot, Duration::from_secs(5), move || {
        if let Some(app) = weak.upgrade() {
            stop_local_typing(&app);
        }
    });
    app.conversation_mut().chat.local_typing_timer = Some(timer);
}

pub(super) fn stop_local_typing(app: &Rc<ChatPresenter>) {
    let prev = {
        let mut st = app.conversation_mut();
        st.chat.local_typing_timer = None;
        st.chat.local_typing.take()
    };
    if let Some((channel, _)) = prev {
        let ctrl = app.ctrl();
        app.spawn(
            async move { ctrl.set_typing(channel, false).await },
            |_, _| {},
        );
    }
}

pub(super) fn on_typing(
    app: &Rc<ChatPresenter>,
    channel_id: u16,
    pubkey: AccountId,
    nickname: String,
    typing: bool,
) {
    {
        let mut st = app.conversation_mut();
        // Our own typing on another device is not news.
        let own = st.snap.as_ref().and_then(|s| s.account.as_ref());
        if own.is_some_and(|a| a.account_id == pubkey) {
            return;
        }
        let list = st.chat.typing.entry(channel_id).or_default();
        list.retain(|(pk, _, _)| *pk != pubkey);
        if typing {
            list.push((pubkey, nickname, Instant::now()));
        }
        if list.is_empty() {
            st.chat.typing.remove(&channel_id);
        }
    }
    sync_typing_text(app);
    ensure_typing_expiry_timer(app);
}

fn ensure_typing_expiry_timer(app: &Rc<ChatPresenter>) {
    let has_any = !app.conversation().chat.typing.is_empty();
    if !has_any {
        app.conversation_mut().chat.typing_expiry_timer = None;
        return;
    }
    if app.conversation().chat.typing_expiry_timer.is_some() {
        return;
    }
    let timer = Timer::default();
    let weak = Rc::downgrade(app);
    timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(app) = weak.upgrade() else { return };
        let cutoff = Duration::from_secs(6);
        let empty = {
            let mut st = app.conversation_mut();
            let now = Instant::now();
            st.chat.typing.retain(|_, list| {
                list.retain(|(_, _, ts)| now.duration_since(*ts) < cutoff);
                !list.is_empty()
            });
            st.chat.typing.is_empty()
        };
        sync_typing_text(&app);
        if empty {
            app.conversation_mut().chat.typing_expiry_timer = None;
        }
    });
    app.conversation_mut().chat.typing_expiry_timer = Some(timer);
}

pub(super) fn sync_typing_text(app: &ChatPresenter) {
    let text = {
        let st = app.conversation();
        let names: Vec<&str> = st
            .chat
            .selected
            .and_then(|ch| st.chat.typing.get(&ch))
            .map(|list| list.iter().map(|(_, n, _)| n.as_str()).collect())
            .unwrap_or_default();
        match names.as_slice() {
            [] => String::new(),
            [a] => format!("{a} is typing…"),
            [a, b] => format!("{a} and {b} are typing…"),
            [a, b, c] => format!("{a}, {b} and {c} are typing…"),
            _ => "Several people are typing…".to_string(),
        }
    };
    app.store().set_typing_text(text.into());
}

pub(super) fn on_read_state(app: &Rc<ChatPresenter>, states: Vec<ChannelReadState>) {
    let mut need_render = false;
    {
        let mut st = app.conversation_mut();
        for s in states {
            st.chat
                .last_read_id
                .insert(s.channel_id, s.last_read_message_id);
            if st.chat.selected == Some(s.channel_id) {
                if s.unread_count > 0 && st.chat.unread_divider_after.is_none() {
                    st.chat.unread_divider_after = Some(s.last_read_message_id);
                    need_render = true;
                }
                st.chat.unread.remove(&s.channel_id);
                st.chat.unread_mentions.remove(&s.channel_id);
            } else if s.unread_count > 0 {
                st.chat.unread.insert(s.channel_id, s.unread_count);
                if s.mention_count > 0 {
                    st.chat
                        .unread_mentions
                        .insert(s.channel_id, s.mention_count);
                } else {
                    st.chat.unread_mentions.remove(&s.channel_id);
                }
            } else {
                st.chat.unread.remove(&s.channel_id);
                st.chat.unread_mentions.remove(&s.channel_id);
            }
        }
    }
    app.rebuild_tree();
    if need_render {
        render(app);
    }
}

pub(super) fn send_mark_read(app: &Rc<ChatPresenter>, channel_id: u16, last_read_message_id: i64) {
    let should_send = {
        let mut st = app.conversation_mut();
        let prev = st.chat.last_read_id.get(&channel_id).copied().unwrap_or(0);
        if last_read_message_id > prev {
            st.chat
                .last_read_id
                .insert(channel_id, last_read_message_id);
            true
        } else {
            false
        }
    };
    if should_send {
        let ctrl = app.ctrl();
        app.spawn(
            async move {
                ctrl.mark_channel_read(channel_id, last_read_message_id)
                    .await
            },
            |_, _| {},
        );
    }
}

pub(super) fn mark_channel_read(app: &Rc<ChatPresenter>, channel_id: u16) {
    let latest_id = {
        let mut st = app.conversation_mut();
        st.chat.unread.remove(&channel_id);
        st.chat.unread_mentions.remove(&channel_id);
        if st.chat.selected == Some(channel_id) {
            st.chat.unread_divider_after = None;
        }
        st.chat
            .logs
            .get(&channel_id)
            .and_then(|l| l.messages.last())
            .map(|m| m.id)
    };
    app.rebuild_tree();
    if app.conversation().chat.selected == Some(channel_id) {
        render(app);
    }
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            let target = match latest_id {
                Some(id) => Some(id),
                None => ctrl
                    .fetch_chat_history(channel_id, None, 1)
                    .await
                    .ok()
                    .and_then(|p| p.messages.last().map(|m| m.id)),
            };
            if let Some(id) = target {
                let _ = ctrl.mark_channel_read(channel_id, id).await;
            }
        },
        |_, _| {},
    );
}

pub(super) fn on_chat_at_bottom(app: &Rc<ChatPresenter>) {
    let info = {
        let mut st = app.conversation_mut();
        let Some(ch) = st.chat.selected else {
            return;
        };
        st.chat.unread.remove(&ch);
        st.chat.unread_mentions.remove(&ch);
        st.chat.unread_divider_after = None;
        st.chat
            .logs
            .get(&ch)
            .and_then(|l| l.messages.last())
            .map(|m| (ch, m.id))
    };
    if let Some((ch, latest_id)) = info {
        send_mark_read(app, ch, latest_id);
        render(app);
        app.rebuild_tree();
    }
}
