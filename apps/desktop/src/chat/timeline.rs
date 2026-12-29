//! Paging, ordering and applying changes to cached channel history.
use super::*;

pub(super) fn fetch_page(app: &Rc<ChatPresenter>, channel: u16, before: Option<i64>, older: bool) {
    let epoch = app.conversation().chat.epoch;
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
                if st.chat.epoch != epoch {
                    return;
                }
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
            if app.conversation().chat.selected != Some(channel) {
                return;
            }
            app.store().set_loading_history(false);
            match added {
                Ok(_) => {
                    if app.store().get_search_query().is_empty() {
                        render(app);
                        if !older {
                            request_row(app, -2);
                        }
                    } else {
                        search::search_changed(app);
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
    // Server pages are ascending, usually strictly before the current window.
    if incoming
        .last()
        .zip(messages.first())
        .is_some_and(|(new, old)| new.id < old.id)
    {
        messages.splice(..0, incoming);
    } else {
        messages.extend(incoming);
        messages.sort_by_key(|m| m.id);
        messages.dedup_by_key(|m| m.id);
    }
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
    let tail_visible = {
        let store = app.store();
        store.get_tail_visible() && store.get_focused() && store.get_search_query().is_empty()
    };
    let (selected, changed, appended) = {
        let mut st = app.conversation_mut();
        let chat = &mut st.chat;
        if let Some(list) = chat.typing.get_mut(&channel) {
            list.retain(|(pk, _, _)| *pk != msg.sender_pubkey);
        }
        let selected = chat.selected == Some(channel);
        let unread = !own && chat.counts_as_unread(channel, msg.id, tail_visible);
        let mut appended = false;
        let mut changed = false;
        if let Some(log) = chat.logs.get_mut(&channel).filter(|log| log.live()) {
            // Keep arrivals during the initial fetch too. The history merge deduplicates them.
            if log.messages.last().is_none_or(|last| last.id < msg.id) {
                log.messages.push(msg.clone());
                appended = true;
            } else {
                let Err(pos) = log.messages.binary_search_by_key(&msg.id, |m| m.id) else {
                    return;
                };
                log.messages.insert(pos, msg.clone());
            }
            changed = log.loaded;
        }
        if unread {
            *chat.unread.entry(channel).or_default() += 1;
            if msg.mentioned {
                *chat.unread_mentions.entry(channel).or_default() += 1;
            }
        }
        app.store().set_new_messages(chat.selected_unread());
        (selected, changed, appended)
    };
    sync_typing_text(app);
    app.notify(&msg, selected);
    if selected && changed {
        if !app.store().get_search_query().is_empty() {
            search::search_changed(app);
        } else if !appended || !rows::append(app, &msg) {
            render(app);
        }
        if own {
            request_row(app, -2);
        } else {
            let store = app.store();
            store.set_scroll_request(store.get_scroll_request().wrapping_add(1));
        }
    }
    app.rebuild_tree();
}

pub fn on_updated(app: &Rc<ChatPresenter>, msg: ChatMessageView) {
    let mut changed = Vec::new();
    {
        let mut st = app.conversation_mut();
        let selected = st.chat.selected == Some(msg.channel_id);
        if selected && st.chat.reply_to == Some(msg.id) {
            app.store()
                .set_reply_label(social::label(&msg.sender_nickname, &msg.body).into());
        }
        let Some(log) = st.chat.logs.get_mut(&msg.channel_id) else {
            return;
        };
        let excerpt: String = msg.body.chars().take(120).collect();
        for row in &mut log.messages {
            if let Some(reply) = row.reply.as_mut().filter(|r| r.id == msg.id) {
                reply.excerpt = Some(excerpt.clone());
                changed.push(row.id);
            }
        }
        if let Ok(index) = log.messages.binary_search_by_key(&msg.id, |m| m.id) {
            changed.push(msg.id);
            log.messages[index] = msg;
        }
        if !selected {
            return;
        }
    }
    rows::refresh(app, &changed);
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
            st.chat.delivery.tags.clear();
            app.store().set_editing_index(-1);
            app.store().set_composer(SharedString::new());
        }
        selected
    };
    if selected {
        render(app);
    }
}
