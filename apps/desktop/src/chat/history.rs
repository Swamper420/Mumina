//! Independent windows for old messages and remote search. Returning to the live tail
//! replaces a window so pagination never treats a gap as a continuous transcript.
use super::*;
use mumina_protocol::HistoryQuery;

pub(super) fn latest(app: &Rc<ChatPresenter>) {
    let Some(ch) = app.conversation().chat.selected else {
        return;
    };
    {
        let mut st = app.conversation_mut();
        let log = st.chat.logs.entry(ch).or_default();
        *log = ChannelLog {
            generation: log.generation + 1,
            ..Default::default()
        };
    }
    render(app);
    fetch_page(app, ch, None, false);
}
pub(super) fn newer(app: &Rc<ChatPresenter>) {
    let Some(ch) = app.conversation().chat.selected else {
        return;
    };
    let epoch = app.conversation().chat.epoch;
    let (after, generation) = {
        let mut st = app.conversation_mut();
        let log = st.chat.logs.entry(ch).or_default();
        let Some(after) = log.context else { return };
        if log.loading {
            return;
        }
        log.loading = true;
        (after, log.generation)
    };
    app.store().set_loading_history(true);
    let ctrl = app.ctrl();
    app.spawn(
        async move {
            ctrl.query_chat_history(ch, HistoryQuery::After(after), PAGE)
                .await
        },
        move |app, res| {
            {
                let mut st = app.conversation_mut();
                if st.chat.epoch != epoch {
                    return;
                }
                let log = st.chat.logs.entry(ch).or_default();
                if log.generation != generation {
                    return;
                }
                log.loading = false;
                if let Ok(page) = &res {
                    log.context = page.messages.last().filter(|_| page.has_more).map(|m| m.id);
                    merge(&mut log.messages, page.messages.clone());
                }
            }
            if app.conversation().chat.selected != Some(ch) {
                return;
            }
            app.store().set_loading_history(false);
            if let Err(e) = res {
                app.error(e.to_string())
            }
            render(app);
        },
    );
}
pub(super) fn search_all(app: &Rc<ChatPresenter>) {
    let query = app.store().get_search_query().to_string();
    if query.trim().is_empty() {
        return;
    }
    let Some(ch) = app.conversation().chat.selected else {
        return;
    };
    let epoch = app.conversation().chat.epoch;
    let (generation, before) = {
        let mut st = app.conversation_mut();
        let log = st.chat.logs.entry(ch).or_default();
        if log.loading {
            return;
        }
        log.loading = true;
        log.pending_search = Some(query.clone());
        log.generation += 1;
        (
            log.generation,
            log.remote_search
                .as_ref()
                .filter(|q| **q == query)
                .and_then(|_| log.messages.first().map(|m| m.id)),
        )
    };
    app.store().set_loading_history(true);
    let ctrl = app.ctrl();
    let term = query.clone();
    app.spawn(
        async move {
            // One page per click. A superseded search cannot start a second request.
            ctrl.query_chat_history(
                ch,
                HistoryQuery::Search {
                    query: term,
                    before,
                },
                32,
            )
            .await
        },
        move |app, res| {
            let count = {
                let mut st = app.conversation_mut();
                let chat = &mut st.chat;
                if chat.epoch != epoch {
                    return;
                }
                let log = chat.logs.entry(ch).or_default();
                if log.generation != generation {
                    return;
                }
                log.loading = false;
                log.pending_search = None;
                if chat.selected != Some(ch) {
                    return;
                }
                app.store().set_loading_history(false);
                if app.store().get_search_query() != query {
                    return;
                }
                let page = match res {
                    Ok(page) => page,
                    Err(e) => {
                        drop(st);
                        app.error(e.to_string());
                        return;
                    }
                };
                let added = log.search_page(query, page.messages, page.has_more);
                // The server already matched each row. Highlight the newest hit on this page.
                chat.hits = log.messages.iter().map(|m| m.id).collect();
                chat.hit_index = added.saturating_sub(1);
                chat.hits.len()
            };
            app.store().set_search_filter(true);
            app.store()
                .set_search_count(i32::try_from(count).unwrap_or(i32::MAX));
            render(app);
            search::jump_to_hit(app);
        },
    );
}

impl ChannelLog {
    /// The first remote page replaces the local window. Only subsequent requests
    /// for the same query are allowed to extend that window.
    fn search_page(&mut self, query: String, messages: Vec<ChatMessageView>, more: bool) -> usize {
        if self.remote_search.as_ref() != Some(&query) {
            self.messages.clear();
        }
        self.pins = false;
        self.remote_search = Some(query);
        self.context = None;
        self.loaded = true;
        let added = merge(&mut self.messages, messages);
        self.has_more = more && added > 0;
        added
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn message(id: i64) -> ChatMessageView {
        ChatMessageView {
            id,
            sender_pubkey: [0; 32],
            mentioned: false,
            mentions: vec![],
            reactions: vec![],
            reply: None,
            pinned: false,
            channel_id: 1,
            sender_pubkey_fingerprint: String::new(),
            sender_nickname: String::new(),
            is_own: false,
            created_at_unix_ms: 0,
            edited_at_unix_ms: None,
            deleted_at_unix_ms: None,
            body: format!("message {id}"),
            attachments: vec![],
        }
    }

    #[test]
    fn search_pages_replace_local_window_then_prepend_only_matching_queries() {
        let mut log = ChannelLog {
            messages: vec![message(9)],
            ..Default::default()
        };
        assert_eq!(
            log.search_page("a".into(), vec![message(5), message(7)], true),
            2
        );
        assert!(log.has_more && !log.live());
        assert_eq!(log.messages.first().unwrap().id, 5);
        assert_eq!(log.search_page("a".into(), vec![message(3)], false), 1);
        assert!(!log.has_more);
        assert_eq!(
            log.messages.iter().map(|m| m.id).collect::<Vec<_>>(),
            [3, 5, 7]
        );
        assert_eq!(log.search_page("b".into(), vec![], false), 0);
        assert!(log.messages.is_empty());
    }
}
