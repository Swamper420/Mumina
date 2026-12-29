//! Emoji picker filtering, composer autocomplete, in-place model syncing, and animation timer.

use std::collections::BTreeMap;
use std::rc::Rc;
use std::time::Duration;

use slint::{Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};

use super::super::*;
use super::Catalog;
use crate::{EmojiItem, SettingsState};

fn filter_items(catalog: &Catalog, query: &str) -> Vec<EmojiItem> {
    let q = query.trim().trim_matches(':').to_ascii_lowercase();
    catalog
        .icons
        .iter()
        .filter(|(key, _)| q.is_empty() || key.contains(&q))
        .map(|(key, entry)| EmojiItem {
            key: key.clone().into(),
            picture: entry.frame_at(catalog.tick_ms),
            mine: catalog.admin || Some(entry.owner) == catalog.own,
            count: 0,
            who: SharedString::new(),
        })
        .collect()
}

pub(super) fn sync_emoji_model(
    current: ModelRc<EmojiItem>,
    set: impl FnOnce(ModelRc<EmojiItem>),
    rows: Vec<EmojiItem>,
) {
    if let Some(vec) = current.as_any().downcast_ref::<VecModel<EmojiItem>>() {
        crate::ui_util::sync_model(vec, rows);
    } else {
        set(ModelRc::new(VecModel::from(rows)));
    }
}

pub(super) fn tick_emoji_model(model: &ModelRc<EmojiItem>, anim_frames: &BTreeMap<String, Image>) {
    let Some(vec) = model.as_any().downcast_ref::<VecModel<EmojiItem>>() else {
        return;
    };
    for i in 0..vec.row_count() {
        let Some(mut item) = vec.row_data(i) else {
            continue;
        };
        let Some(frame) = anim_frames.get(item.key.as_str()) else {
            continue;
        };
        if item.picture != *frame {
            item.picture = frame.clone();
            vec.set_row_data(i, item);
        }
    }
}

fn tick_chat_rows(chat_rows: &VecModel<crate::ChatRow>, anim_frames: &BTreeMap<String, Image>) {
    for i in 0..chat_rows.row_count() {
        let Some(row) = chat_rows.row_data(i) else {
            continue;
        };
        if row.deleted {
            continue;
        }
        if row.reactions.row_count() > 0 {
            tick_emoji_model(&row.reactions, anim_frames);
        }
        if row.body_emojis.row_count() > 0 {
            tick_emoji_model(&row.body_emojis, anim_frames);
        }
    }
}

pub(in crate::chat) fn sync(app: &ChatPresenter) {
    let store = app.store();
    let emoji_query = store.get_emoji_search().to_string();
    let reaction_query = store.get_reaction_search().to_string();
    let st = app.conversation();
    let catalog = &st.chat.emoji;
    let custom = filter_items(catalog, "");
    let choices = filter_items(catalog, &reaction_query);
    let search_results = filter_items(catalog, &emoji_query);
    drop(st);
    sync_emoji_model(
        store.get_custom_emoji(),
        |m| store.set_custom_emoji(m),
        custom,
    );
    sync_emoji_model(
        store.get_emoji_choices(),
        |m| store.set_emoji_choices(m),
        choices,
    );
    sync_emoji_model(
        store.get_emoji_search_results(),
        |m| store.set_emoji_search_results(m),
        search_results,
    );
}

pub(in crate::chat) fn update_autocomplete(app: &ChatPresenter, text: &str) {
    let suggestions = {
        let st = app.conversation();
        let catalog = &st.chat.emoji;
        if let Some(prefix) = trailing_emoji_query(text) {
            let mut list: Vec<EmojiItem> = catalog
                .icons
                .iter()
                .filter(|(key, _)| key.trim_matches(':').contains(prefix))
                .take(6)
                .map(|(key, entry)| EmojiItem {
                    key: key.clone().into(),
                    picture: entry.frame_at(catalog.tick_ms),
                    count: 0,
                    mine: false,
                    who: SharedString::new(),
                })
                .collect();
            // Sort prefix matches before substring matches.
            list.sort_by_key(|item| !item.key.trim_matches(':').starts_with(prefix));
            list
        } else {
            Vec::new()
        }
    };
    let store = app.store();
    sync_emoji_model(
        store.get_emoji_autocomplete(),
        |m| store.set_emoji_autocomplete(m),
        suggestions,
    );
}

fn trailing_emoji_query(text: &str) -> Option<&str> {
    let colon = text.rfind(':')?;
    // Require start-of-string or whitespace before `:`.
    if colon > 0 && !text[..colon].chars().next_back()?.is_whitespace() {
        return None;
    }
    let query = &text[colon + 1..];
    if query.is_empty()
        || query.len() > 24
        || !query
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        return None;
    }
    Some(query)
}

pub(super) fn insert_emoji(app: &Rc<ChatPresenter>, key: &str) {
    let store = app.store();
    let current = store.get_composer().to_string();
    let next = if let Some(prefix) = trailing_emoji_query(&current) {
        let cut = current.len() - prefix.len() - 1;
        format!("{}{key} ", &current[..cut])
    } else if current.is_empty() || current.ends_with(char::is_whitespace) {
        format!("{current}{key} ")
    } else {
        format!("{current} {key} ")
    };
    store.set_composer(next.clone().into());
    store.set_emoji_autocomplete(ModelRc::default());
    store.set_composer_focus(store.get_composer_focus().wrapping_add(1));
    super::super::on_composer_edited(app, &next);
}

/// Start or stop the 100 ms animation timer based on whether any animated emoji exists.
pub(in crate::chat) fn ensure_anim_timer(app: &Rc<ChatPresenter>) {
    let should_run = {
        let st = app.conversation();
        st.chat.emoji.has_animated()
    };
    if !should_run {
        app.conversation_mut().chat.emoji.stop_timer();
        return;
    }
    if app.conversation().chat.emoji.anim_timer.is_some() {
        return;
    }
    let timer = Timer::default();
    let weak = Rc::downgrade(app);
    timer.start(TimerMode::Repeated, Duration::from_millis(100), move || {
        let Some(app) = weak.upgrade() else { return };
        let store = app.store();
        let emoji_picker_open = store.get_emoji_picker_open();
        let reaction_picker_open = !store.get_reaction_target().is_empty();
        let autocomplete_open = store.get_emoji_autocomplete().row_count() > 0;
        let settings_emoji = {
            let ss = app.ui.global::<SettingsState>();
            ss.get_open() && ss.get_tab() == "emoji"
        };
        let anim_frames: BTreeMap<String, Image> = {
            let mut st = app.conversation_mut();
            if !st.chat.emoji.has_animated() {
                st.chat.emoji.stop_timer();
                return;
            }
            st.chat.emoji.tick_ms = st.chat.emoji.tick_ms.wrapping_add(100);
            let tick_ms = st.chat.emoji.tick_ms;
            st.chat
                .emoji
                .icons
                .iter()
                .filter(|(_, entry)| entry.is_animated())
                .map(|(k, entry)| (k.clone(), entry.frame_at(tick_ms)))
                .collect()
        };
        if settings_emoji {
            tick_emoji_model(&store.get_custom_emoji(), &anim_frames);
        }
        if reaction_picker_open {
            tick_emoji_model(&store.get_emoji_choices(), &anim_frames);
        }
        if emoji_picker_open {
            tick_emoji_model(&store.get_emoji_search_results(), &anim_frames);
        }
        if autocomplete_open {
            tick_emoji_model(&store.get_emoji_autocomplete(), &anim_frames);
        }
        tick_chat_rows(&app.model.rows, &anim_frames);
    });
    app.conversation_mut().chat.emoji.anim_timer = Some(timer);
}
