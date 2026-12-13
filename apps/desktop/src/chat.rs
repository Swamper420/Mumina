//! Channel chat: per-channel history cache, unread counts, fuzzy search, and the send / edit /
//! delete intents. Row rendering lives in `chat/rows.rs`, attachments in `attach.rs`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use mumina_client_core::{ChatMessageDeletedEvent, ChatMessageView, ClientSnapshot};
use slint::winit_030::WinitWindowAccessor;
use slint::{ComponentHandle, SharedString};

use crate::app::App;

mod history;
mod rows;
mod search;
pub use rows::{attachment_kind, format_bytes, format_time, invite_body, render, strip_invite};
pub use search::jump_to_message;
use search::search_changed;

/// History page size.
const PAGE: u16 = 50;
/// Page size while loading the full history for search.
const PAGE_ALL: u16 = 100;
/// Stop "load all" after this many messages.
const LOAD_ALL_CAP: usize = 20_000;
/// Consecutive messages of one sender within this window share a header.
const GROUP_MS: i64 = 5 * 60 * 1000;

#[derive(Default)]
struct ChannelLog {
    context: Option<i64>,
    remote_search: Option<String>,
    generation: u64,
    messages: Vec<ChatMessageView>,
    has_more: bool,
    loaded: bool,
    loading: bool,
}

/// Inline image preview state, keyed by media id.
pub enum Thumb {
    Loading,
    Ready {
        image: slint::Image,
        width: u32,
        height: u32,
    },
    Failed,
}

#[derive(Default)]
pub struct ChatState {
    pub selected: Option<u16>,
    logs: HashMap<u16, ChannelLog>,
    unread: HashMap<u16, u32>,
    pub thumbs: HashMap<String, Thumb>,
    pub video_thumbs: crate::thumbs::Thumbs,
    /// Image previews the user collapsed (kept for the app session).
    pub collapsed: HashSet<String>,
    /// Rendered row index -> message id.
    pub row_ids: Vec<i64>,
    pub editing: Option<i64>,
    /// Message highlighted briefly after jumping from the Files browser.
    pub highlighted: Option<i64>,
    hits: Vec<i64>,
    hit_index: usize,
    bots: HashSet<String>,
    /// Channels with a listed Draw & Guess game.
    games: HashSet<u16>,
}

impl ChatState {
    pub fn unread_for(&self, channel: u16) -> u32 {
        self.unread.get(&channel).copied().unwrap_or(0)
    }

    /// The message rendered at `row`, if any.
    pub fn message_at(&self, row: i32) -> Option<&ChatMessageView> {
        let id = *self.row_ids.get(usize::try_from(row).ok()?)?;
        self.message(id)
    }

    pub fn message(&self, id: i64) -> Option<&ChatMessageView> {
        self.selected
            .and_then(|ch| self.logs.get(&ch))
            .and_then(|log| log.messages.iter().find(|m| m.id == id))
    }

    fn clear(&mut self) {
        self.selected = None;
        self.logs.clear();
        self.unread.clear();
        self.row_ids.clear();
        self.editing = None;
        self.highlighted = None;
        self.hits.clear();
        self.hit_index = 0;
    }
}

pub fn install(app: &Rc<App>) {
    let store = app.store();
    let a = Rc::clone(app);
    store.on_select_channel(move |id| {
        if let Ok(id) = u16::try_from(id) {
            select_channel(&a, id);
        }
    });
    let a = Rc::clone(app);
    store.on_load_older(move || load_older(&a));
    let a = Rc::clone(app);
    store.on_load_all(move || history::search_all(&a));
    let a = Rc::clone(app);
    store.on_newer(move || history::newer(&a));
    let a = Rc::clone(app);
    store.on_latest(move || history::latest(&a));
    let a = Rc::clone(app);
    store.on_send_message(move || send_message(&a));
    let a = Rc::clone(app);
    store.on_start_edit(move |row| start_edit(&a, row));
    let a = Rc::clone(app);
    store.on_cancel_edit(move || cancel_edit(&a));
    let a = Rc::clone(app);
    store.on_delete_message(move |row| {
        let id = a.st.borrow().chat.message_at(row).map(|m| m.id);
        if let Some(id) = id {
            let ctrl = a.ctrl();
            a.spawn_try(async move { ctrl.delete_chat_message(id).await });
        }
    });
    let a = Rc::clone(app);
    store.on_search_changed(move || search::search_changed(&a));
    let a = Rc::clone(app);
    store.on_search_step(move |delta| search::search_step(&a, delta));
}

/// Keep selection, bot badges and game state in step with the roster.
pub fn on_snapshot(app: &Rc<App>, snap: &ClientSnapshot, was_connected: bool) {
    let connected = crate::view::is_connected(snap);
    let store = app.store();
    if !connected {
        if was_connected {
            app.st.borrow_mut().chat.clear();
            store.set_composer(SharedString::new());
            store.set_editing_index(-1);
            render(app);
        }
        store.set_can_watch_together(false);
        return;
    }
    let bots: HashSet<String> = snap
        .peers
        .iter()
        .filter(|p| p.is_bot)
        .map(|p| p.pubkey_fingerprint.clone())
        .collect();
    let games: HashSet<u16> = snap.draw_games.iter().map(|g| g.channel_id).collect();
    let (selection_valid, rerender) = {
        let mut st = app.st.borrow_mut();
        let chat = &mut st.chat;
        let valid = chat
            .selected
            .is_some_and(|id| snap.channels.iter().any(|c| c.id == id));
        let rerender = chat.bots != bots || chat.games != games;
        chat.bots = bots;
        chat.games = games;
        (valid, rerender)
    };
    if !selection_valid {
        let target = snap
            .current_channel_id
            .or_else(|| snap.channels.iter().find(|c| c.is_default).map(|c| c.id))
            .or_else(|| snap.channels.first().map(|c| c.id));
        if let Some(id) = target {
            select_channel(app, id);
        }
    } else if rerender {
        render(app);
    }
    update_header(app, snap);
    store.set_can_watch_together(snap.current_channel_id.is_some());
}

fn update_header(app: &App, snap: &ClientSnapshot) {
    let selected = app.st.borrow().chat.selected;
    let store = app.store();
    let channel = selected.and_then(|id| snap.channels.iter().find(|c| c.id == id));
    store.set_selected_channel_name(channel.map(|c| c.name.clone()).unwrap_or_default().into());
    store.set_selected_channel_desc(
        channel
            .map(|c| c.description.clone())
            .unwrap_or_default()
            .into(),
    );
    let game_here = selected.is_some_and(|id| snap.draw_games.iter().any(|g| g.channel_id == id));
    let in_game = selected.is_some() && snap.draw_game_channel_id == selected;
    store.set_game_here(game_here);
    store.set_in_game(in_game);
    store.set_game_label(
        if in_game {
            "Open game"
        } else if game_here {
            "Join game"
        } else {
            "Draw & Guess"
        }
        .into(),
    );
}

pub fn select_channel(app: &Rc<App>, id: u16) {
    let needs_load = {
        let mut st = app.st.borrow_mut();
        let chat = &mut st.chat;
        if chat.selected != Some(id) {
            chat.editing = None;
            chat.highlighted = None;
            chat.hits.clear();
            chat.hit_index = 0;
        }
        chat.selected = Some(id);
        chat.unread.remove(&id);
        let log = chat.logs.entry(id).or_default();
        if log.remote_search.is_some() || log.context.is_some() {
            *log = ChannelLog {
                generation: log.generation + 1,
                ..Default::default()
            };
        }
        !log.loaded && !log.loading
    };
    let store = app.store();
    store.set_editing_index(-1);
    store.set_search_query(SharedString::new());
    store.set_search_count(0);
    render(app);
    crate::view::rebuild_tree(app);
    if let Some(snap) = app.snapshot() {
        update_header(app, &snap);
    }
    request_row(app, -2);
    if needs_load {
        fetch_page(app, id, None, false);
    }
}

fn fetch_page(app: &Rc<App>, channel: u16, before: Option<i64>, older: bool) {
    let generation;
    {
        let mut st = app.st.borrow_mut();
        let log = st.chat.logs.entry(channel).or_default();
        log.loading = true;
        log.generation += 1;
        generation = log.generation;
    }
    app.store().set_loading_history(true);
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.fetch_chat_history(channel, before, PAGE).await },
        move |app, res| {
            let added = {
                let mut st = app.st.borrow_mut();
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
                    if app.st.borrow().chat.selected == Some(channel) {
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
fn merge(messages: &mut Vec<ChatMessageView>, incoming: Vec<ChatMessageView>) -> usize {
    let before = messages.len();
    let known: HashSet<i64> = messages.iter().map(|m| m.id).collect();
    messages.extend(incoming.into_iter().filter(|m| !known.contains(&m.id)));
    messages.sort_by_key(|m| m.id);
    messages.len() - before
}

fn load_older(app: &Rc<App>) {
    let (channel, oldest) = {
        let st = app.st.borrow();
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

pub fn on_message(app: &Rc<App>, msg: ChatMessageView) {
    let channel = msg.channel_id;
    let own = msg.is_own;
    let selected = {
        let mut st = app.st.borrow_mut();
        let selected = st.chat.selected == Some(channel);
        if let Some(log) = st.chat.logs.get_mut(&channel)
            && log.loaded
            && log.context.is_none()
            && log.remote_search.is_none()
        {
            merge(&mut log.messages, vec![msg.clone()]);
        }
        if !selected && !own {
            *st.chat.unread.entry(channel).or_insert(0) += 1;
        }
        selected
    };
    crate::notify::on_chat_message(app, &msg, selected);
    if selected {
        render(app);
        if own {
            request_row(app, -2);
        } else {
            let store = app.store();
            store.set_scroll_request(store.get_scroll_request().wrapping_add(1));
        }
    } else {
        crate::view::rebuild_tree(app);
    }
}

pub fn on_updated(app: &Rc<App>, msg: ChatMessageView) {
    let selected = {
        let mut st = app.st.borrow_mut();
        let selected = st.chat.selected == Some(msg.channel_id);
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

pub fn on_deleted(app: &Rc<App>, ev: &ChatMessageDeletedEvent) {
    let selected = {
        let mut st = app.st.borrow_mut();
        let selected = st.chat.selected == Some(ev.channel_id);
        if let Some(log) = st.chat.logs.get_mut(&ev.channel_id)
            && let Some(slot) = log.messages.iter_mut().find(|m| m.id == ev.message_id)
        {
            slot.deleted_at_unix_ms = Some(ev.deleted_at_unix_ms);
            slot.body.clear();
            slot.attachment = None;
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

/// Ask the list to jump: `-2` = bottom, `>= 0` = row index.
pub fn request_row(app: &Rc<App>, row: i32) {
    let store = app.store();
    store.set_scroll_to_row(row);
    // Reset so the same request can fire again; a short delay lets the layout settle first.
    let a = Rc::clone(app);
    slint::Timer::single_shot(std::time::Duration::from_millis(60), move || {
        let store = a.store();
        if store.get_scroll_to_row() == row {
            // A second soft request covers rows whose heights arrived after the first jump.
            if row == -2 {
                store.set_scroll_request(store.get_scroll_request().wrapping_add(1));
            }
            store.set_scroll_to_row(-1);
        }
    });
}

fn send_message(app: &Rc<App>) {
    let store = app.store();
    let body = store.get_composer().trim().to_string();
    let (channel, editing, has_attachment) = {
        let st = app.st.borrow();
        (
            st.chat.selected,
            st.chat.editing,
            crate::attach::has_pending(&st),
        )
    };
    let Some(channel) = channel else { return };
    if let Some(id) = editing {
        if body.is_empty() {
            return;
        }
        app.ctrl
            .play_cue_now(mumina_client_core::SoundCue::ChatSend);
        cancel_edit(app);
        let ctrl = app.ctrl();
        app.spawn_try(async move { ctrl.edit_chat_message(id, body).await });
        return;
    }
    if has_attachment {
        app.ctrl
            .play_cue_now(mumina_client_core::SoundCue::ChatImageSend);
        crate::attach::send_with_attachment(app, channel, body);
        return;
    }
    if body.is_empty() {
        return;
    }
    app.ctrl
        .play_cue_now(mumina_client_core::SoundCue::ChatSend);
    store.set_composer(SharedString::new());
    let ctrl = app.ctrl();
    let restore = body.clone();
    app.spawn(
        async move { ctrl.send_chat_message(channel, body, None).await },
        move |app, res| {
            if let Err(e) = res {
                let store = app.store();
                if store.get_composer().is_empty() {
                    store.set_composer(restore.into());
                }
                app.error(format!("Message not sent: {e}"));
            }
        },
    );
}

fn start_edit(app: &Rc<App>, row: i32) {
    let found = {
        let st = app.st.borrow();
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
    app.st.borrow_mut().chat.editing = Some(id);
    let store = app.store();
    store.set_editing_index(row);
    store.set_composer(body.into());
    app.ui.invoke_focus_composer();
}

fn cancel_edit(app: &Rc<App>) {
    app.st.borrow_mut().chat.editing = None;
    let store = app.store();
    store.set_editing_index(-1);
    store.set_composer(SharedString::new());
}
