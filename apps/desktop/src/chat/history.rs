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
    let (generation, mut before) = {
        let mut st = app.conversation_mut();
        let log = st.chat.logs.entry(ch).or_default();
        if log.loading {
            return;
        }
        log.loading = true;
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
            let mut all = vec![];
            loop {
                let page = ctrl
                    .query_chat_history(
                        ch,
                        HistoryQuery::Search {
                            query: term.clone(),
                            before,
                        },
                        PAGE_ALL,
                    )
                    .await?;
                before = page.messages.first().map(|m| m.id);
                all.extend(page.messages);
                if !page.has_more || all.len() >= LOAD_ALL_CAP {
                    return Ok::<_, mumina_client_core::ClientError>((all, page.has_more));
                }
            }
        },
        move |app, res| {
            app.store().set_loading_history(false);
            {
                let mut st = app.conversation_mut();
                let selected = st.chat.selected;
                let log = st.chat.logs.entry(ch).or_default();
                if log.generation != generation {
                    return;
                }
                log.loading = false;
                if selected != Some(ch) || app.store().get_search_query() != query {
                    return;
                }
                if let Ok((messages, more)) = &res {
                    if log.remote_search.is_none() {
                        log.messages.clear();
                    }
                    log.pins = false;
                    log.remote_search = Some(query);
                    log.context = None;
                    log.loaded = true;
                    log.has_more = *more;
                    merge(&mut log.messages, messages.clone());
                }
            }
            if let Err(e) = res {
                app.error(e.to_string());
                return;
            }
            app.store().set_search_filter(true);
            search_changed(app);
        },
    );
}
