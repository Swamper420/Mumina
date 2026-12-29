//! Chat search navigation and jump-to-message context loading.

use std::rc::Rc;

use slint::SharedString;

use super::*;

pub(super) fn search_changed(app: &Rc<ChatPresenter>) {
    let query = app.store().get_search_query().to_string();
    let reset = {
        let mut st = app.conversation_mut();
        if let Some(ch) = st.chat.selected
            && let Some(log) = st.chat.logs.get_mut(&ch)
            && log.pending_search.as_ref().is_some_and(|q| q != &query)
        {
            log.pending_search = None;
            log.loading = false;
            log.generation += 1;
            app.store().set_loading_history(false);
        }
        st.chat
            .selected
            .and_then(|id| st.chat.logs.get(&id))
            .and_then(|l| l.remote_search.as_ref())
            .is_some_and(|q| q != &query)
    };
    if reset {
        history::latest(app);
    }
    let count = {
        let mut st = app.conversation_mut();
        let chat = &mut st.chat;
        let hits = match chat.selected.and_then(|ch| chat.logs.get(&ch)) {
            Some(log) if !query.trim().is_empty() => {
                crate::fuzzy::search_messages(&log.messages, &query)
            }
            _ => Vec::new(),
        };
        chat.hits = hits;
        // Start from the newest match.
        chat.hit_index = chat.hits.len().saturating_sub(1);
        chat.hits.len()
    };
    let store = app.store();
    store.set_search_count(i32::try_from(count).unwrap_or(i32::MAX));
    render(app);
    jump_to_hit(app);
}

pub(super) fn search_step(app: &Rc<ChatPresenter>, delta: i32) {
    {
        let mut st = app.conversation_mut();
        let chat = &mut st.chat;
        let n = chat.hits.len();
        if n == 0 {
            return;
        }
        let cur = i64::try_from(chat.hit_index).unwrap_or(0);
        let n_i = i64::try_from(n).unwrap_or(1);
        chat.hit_index = usize::try_from((cur + i64::from(delta)).rem_euclid(n_i)).unwrap_or(0);
    }
    render(app);
    jump_to_hit(app);
}

pub(super) fn jump_to_hit(app: &Rc<ChatPresenter>) {
    let (row, index) = {
        let st = app.conversation();
        let chat = &st.chat;
        let Some(id) = chat.hits.get(chat.hit_index) else {
            return;
        };
        (chat.row_ids.iter().position(|r| r == id), chat.hit_index)
    };
    app.store()
        .set_search_index(i32::try_from(index).unwrap_or(0));
    if let Some(row) = row {
        request_row(app, i32::try_from(row).unwrap_or(0));
    }
}

/// Fetch a window around the target message, scroll to it,
/// highlight it briefly, and focus the main chat window.
pub fn jump_to_message(app: &Rc<ChatPresenter>, channel_id: u16, message_id: i64) {
    let window = app.ui.window();
    window.set_minimized(false);
    crate::window::focus_native(window);

    stop_local_typing(app);
    let key = app
        .conversation()
        .snap
        .as_deref()
        .and_then(|s| DraftKey::new(s, channel_id));
    drafts::select(app, key);
    let epoch = app.conversation().chat.epoch;
    let (already_loaded, generation, can_load_more) = {
        let mut st = app.conversation_mut();
        let chat = &mut st.chat;
        if chat.selected != Some(channel_id) {
            chat.unread_divider_after = None;
        }
        chat.selected = Some(channel_id);

        chat.hits.clear();
        chat.hit_index = 0;
        chat.highlighted = Some(message_id);
        let log = chat.logs.entry(channel_id).or_default();
        let found = !log.pins
            && log.remote_search.is_none()
            && log.messages.iter().any(|m| m.id == message_id);
        let more = log.pins
            || !log.loaded
            || log.has_more
            || log.context.is_some()
            || log.remote_search.is_some();
        log.generation += 1;
        log.pending_search = None;
        log.loading = false;
        if !found && more {
            log.loading = true;
        }
        (found, log.generation, more)
    };

    let store = app.store();
    store.set_search_filter(false);
    store.set_search_query(SharedString::new());
    store.set_search_count(0);
    render(app);
    app.rebuild_tree();
    if let Some(snap) = app.snapshot() {
        update_header(app, &snap);
    }

    // Clear the jump highlight after a few seconds so the row returns to normal.
    let clear_app = Rc::clone(app);
    slint::Timer::single_shot(std::time::Duration::from_secs(4), move || {
        let changed = {
            let mut st = clear_app.conversation_mut();
            if st.chat.highlighted == Some(message_id) {
                st.chat.highlighted = None;
                true
            } else {
                false
            }
        };
        if changed {
            render(&clear_app);
        }
    });

    store.set_loading_history(!already_loaded && can_load_more);
    if already_loaded {
        scroll_to_message_id(app, message_id);
        return;
    }
    if !can_load_more {
        app.notice("That message is no longer in this channel.");
        return;
    }

    store.set_loading_history(true);
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            ctrl.query_chat_history(
                channel_id,
                mumina_protocol::HistoryQuery::Around(message_id),
                PAGE,
            )
            .await
        },
        move |app, res| {
            {
                let mut st = app.conversation_mut();
                if st.chat.epoch != epoch {
                    return;
                }
                let log = st.chat.logs.entry(channel_id).or_default();
                if log.generation != generation {
                    return;
                }
                log.loading = false;
                if let Ok(page) = &res
                    && page.messages.iter().any(|m| m.id == message_id)
                {
                    log.loaded = true;
                    log.pins = false;
                    log.remote_search = None;
                    log.has_more = page.has_more;
                    log.messages.clone_from(&page.messages);
                    log.context = log.messages.last().map(|m| m.id);
                }
            }
            if app.conversation().chat.selected != Some(channel_id) {
                return;
            }
            app.store().set_loading_history(false);
            match res {
                Ok(_) => {
                    if app.conversation().chat.selected == Some(channel_id) {
                        render(app);
                        if !scroll_to_message_id(app, message_id) {
                            app.notice("That message is no longer in this channel.");
                        }
                    }
                }
                Err(e) => app.error(format!("Could not load chat history: {e}")),
            }
        },
    );
}

fn scroll_to_message_id(app: &Rc<ChatPresenter>, message_id: i64) -> bool {
    let row = app
        .conversation()
        .chat
        .row_ids
        .iter()
        .position(|id| *id == message_id);
    if let Some(row) = row {
        request_row(app, i32::try_from(row).unwrap_or(0));
        true
    } else {
        false
    }
}
