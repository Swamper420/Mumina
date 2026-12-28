//! Paging, ordering and applying changes to cached channel history.
use super::*;

pub(super) fn fetch_page(app: &Rc<ChatPresenter>, channel: u16, before: Option<i64>, older: bool) {
    let generation;
    let pins;
    {
        let mut st = app.conversation_mut();
        let log = st.chat.logs.entry(channel).or_default();
        log.loading = true;
        log.generation += 1;
        generation = log.generation;
        pins = log.pins;
    }
    app.store().set_loading_history(true);
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            if pins {
                ctrl.query_chat_history(
                    channel,
                    mumina_protocol::HistoryQuery::Pinned(before),
                    PAGE,
                )
                .await
            } else {
                ctrl.fetch_chat_history(channel, before, PAGE).await
            }
        },
        move |app, res| {
            let added = {
                let mut st = app.conversation_mut();
                let log = st.chat.logs.entry(channel).or_default();
                if log.generation != generation {
                    return;
                }
                log.loading = false;
                match res {
                    Ok(page) => {
                        log.loaded = true;
                        log.has_more = page.has_more;
                        Ok(merge(&mut log.messages, page.messages))
                    }
                    Err(e) => Err(e.to_string()),
                }
            };
            app.store().set_loading_history(false);
            match added {
                Ok(_n) => {
                    let latest_id = {
                        let st = app.conversation();
                        if st.chat.selected == Some(channel) && !older && !pins {
                            st.chat
                                .logs
                                .get(&channel)
                                .and_then(|l| l.messages.last())
                                .map(|m| m.id)
                        } else {
                            None
                        }
                    };
                    if let Some(latest_id) = latest_id {
                        send_mark_read(app, channel, latest_id);
                    }
                    if app.conversation().chat.selected == Some(channel) {
                        render(app);
                        if !older {
                            request_row(app, -2);
                        }
                    }
                }
                Err(e) => app.error(format!("Could not load chat history: {e}")),
            }
        },
    );
}

/// Merge `incoming` into `messages` (sorted by id, deduplicated). Returns how many were new.
pub(super) fn merge(messages: &mut Vec<ChatMessageView>, incoming: Vec<ChatMessageView>) -> usize {
    let before = messages.len();
    let known: HashSet<i64> = messages.iter().map(|m| m.id).collect();
    messages.extend(incoming.into_iter().filter(|m| !known.contains(&m.id)));
    messages.sort_by_key(|m| m.id);
    messages.len() - before
}

pub(super) fn load_older(app: &Rc<ChatPresenter>) {
    let (channel, oldest) = {
        let st = app.conversation();
        let Some(ch) = st.chat.selected else { return };
        let Some(log) = st.chat.logs.get(&ch) else {
            return;
        };
        if log.remote_search.is_some() || log.loading || !log.has_more {
            return;
        }
        (ch, log.messages.first().map(|m| m.id))
    };
    fetch_page(app, channel, oldest, true);
}

pub fn on_message(app: &Rc<ChatPresenter>, msg: ChatMessageView) {
    let channel = msg.channel_id;
    let own = msg.is_own;
    if own && app.store().get_showing_pins() && app.conversation().chat.selected == Some(channel) {
        history::latest(app);
    }
    let selected = {
        let mut st = app.conversation_mut();
        // Clear sender's typing indicator when their message arrives.
        if let Some(list) = st.chat.typing.get_mut(&channel) {
            list.retain(|(pk, _, _)| *pk != msg.sender_pubkey);
        }
        let selected = st.chat.selected == Some(channel);
        if let Some(log) = st.chat.logs.get_mut(&channel)
            && !log.pins
            && log.loaded
            && log.context.is_none()
            && log.remote_search.is_none()
        {
            merge(&mut log.messages, vec![msg.clone()]);
        }
        if !selected && !own {
            *st.chat.unread.entry(channel).or_insert(0) += 1;
            if msg.mentioned {
                *st.chat.unread_mentions.entry(channel).or_insert(0) += 1;
            }
        }
        selected
    };
    sync_typing_text(app);
    app.notify(&msg, selected);
    if selected {
        if !own && app.store().get_focused() {
            send_mark_read(app, channel, msg.id);
        }
        render(app);
        if own {
            request_row(app, -2);
        } else {
            let store = app.store();
            store.set_scroll_request(store.get_scroll_request().wrapping_add(1));
        }
    } else {
        app.rebuild_tree();
    }
}

pub fn on_updated(app: &Rc<ChatPresenter>, msg: ChatMessageView) {
    let selected = {
        let mut st = app.conversation_mut();
        let selected = st.chat.selected == Some(msg.channel_id);
        if let Some(log) = st.chat.logs.get_mut(&msg.channel_id) {
            for reply in log
                .messages
                .iter_mut()
                .filter_map(|m| m.reply.as_mut())
                .filter(|r| r.id == msg.id)
            {
                reply.excerpt = Some(msg.body.chars().take(120).collect());
            }
        }
        if st.chat.reply_to == Some(msg.id) {
            app.store()
                .set_reply_label(social::label(&msg.sender_nickname, &msg.body).into());
        }
        if let Some(log) = st.chat.logs.get_mut(&msg.channel_id)
            && let Some(slot) = log.messages.iter_mut().find(|m| m.id == msg.id)
        {
            *slot = msg;
        }
        selected
    };
    if selected {
        render(app);
    }
}

pub fn on_deleted(app: &Rc<ChatPresenter>, ev: &ChatMessageDeletedEvent) {
    let selected = {
        let mut st = app.conversation_mut();
        let selected = st.chat.selected == Some(ev.channel_id);
        if st.chat.reply_to == Some(ev.message_id) {
            st.chat.reply_to = None;
            app.store().set_reply_label("".into());
        }
        if let Some(log) = st.chat.logs.get_mut(&ev.channel_id) {
            if log.pins {
                log.messages.retain(|m| m.id != ev.message_id);
            }
            for reply in log
                .messages
                .iter_mut()
                .filter_map(|m| m.reply.as_mut())
                .filter(|r| r.id == ev.message_id)
            {
                reply.excerpt = None;
            }
        }
        if let Some(log) = st.chat.logs.get_mut(&ev.channel_id)
            && let Some(slot) = log.messages.iter_mut().find(|m| m.id == ev.message_id)
        {
            slot.deleted_at_unix_ms = Some(ev.deleted_at_unix_ms);
            slot.reactions.clear();
            slot.mentioned = false;
            slot.pinned = false;
            slot.reply = None;
            slot.body.clear();
            slot.attachments.clear();
        }
        if st.chat.editing == Some(ev.message_id) {
            st.chat.editing = None;
        }
        selected
    };
    if selected {
        render(app);
    }
}
