//! Channel chat: per-channel history cache, unread counts, fuzzy search, and the send / edit /
//! delete intents. Row rendering lives in `chat/rows.rs`, attachments in `attach.rs`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::{ChatMessageDeletedEvent, ChatMessageView, ClientSnapshot};
use mumina_protocol::{AccountId, ChannelReadState};
use slint::{ComponentHandle, SharedString, Timer, TimerMode};

use crate::app::App;

pub(crate) mod delivery;
mod emoji;
mod history;
mod mentions;
pub use emoji::social_event;
mod social;
pub use social::{avatar_changed, pin_changed};
mod rows;
mod search;
#[cfg(feature = "games")]
pub use rows::invite_body;
pub use rows::{attachment_kind, format_bytes, format_time, render, strip_invite};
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
    pins: bool,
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
    pub avatars: HashMap<String, slint::Image>,
    delivery: delivery::Delivery,
    emoji: emoji::Catalog,
    /// Identities behind the `@name` suggestions shown, in order.
    mention_choices: Vec<mumina_protocol::Mention>,
    /// Handles of everyone seen online, for mentions and tooltips of their messages.
    usernames: HashMap<AccountId, String>,
    reply_to: Option<i64>,
    pub selected: Option<u16>,
    logs: HashMap<u16, ChannelLog>,
    unread: HashMap<u16, u32>,
    unread_mentions: HashMap<u16, u32>,
    last_read_id: HashMap<u16, i64>,
    pub unread_divider_after: Option<i64>,
    typing: HashMap<u16, Vec<(AccountId, String, Instant)>>,
    typing_expiry_timer: Option<Timer>,
    local_typing: Option<(u16, Instant)>,
    local_typing_timer: Option<Timer>,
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
    /// Open Draw & Guess rooms. Always empty without the `games` feature.
    games: HashSet<u32>,
}

impl ChatState {
    pub fn has_game(&self, room_id: u32) -> bool {
        self.games.contains(&room_id)
    }

    pub fn unread_for(&self, channel: u16) -> u32 {
        self.unread.get(&channel).copied().unwrap_or(0)
    }

    pub fn unread_mentions_for(&self, channel: u16) -> u32 {
        self.unread_mentions.get(&channel).copied().unwrap_or(0)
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

    pub fn attachment_by_id(
        &self,
        media_id: &str,
    ) -> Option<mumina_client_core::AttachmentMetaDto> {
        self.selected
            .and_then(|ch| self.logs.get(&ch))
            .and_then(|log| {
                log.messages
                    .iter()
                    .flat_map(|m| m.attachments.iter())
                    .find(|a| a.media_id == media_id)
                    .cloned()
            })
    }

    fn clear(&mut self) {
        self.emoji.stop_timer();
        self.emoji = Default::default();
        self.delivery.tags.clear();
        self.mention_choices.clear();
        self.usernames.clear();
        self.avatars.clear();
        self.reply_to = None;
        self.selected = None;
        self.logs.clear();
        self.unread.clear();
        self.unread_mentions.clear();
        self.last_read_id.clear();
        self.unread_divider_after = None;
        self.typing.clear();
        self.typing_expiry_timer = None;
        self.local_typing = None;
        self.local_typing_timer = None;
        self.row_ids.clear();
        self.editing = None;
        self.highlighted = None;
        self.hits.clear();
        self.hit_index = 0;
    }
}

pub fn install(app: &Rc<App>) {
    social::install(app);
    delivery::install(app);
    emoji::install(app);
    mentions::install(app);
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
    let a = Rc::clone(app);
    store.on_composer_edited(move |text| on_composer_edited(&a, text.as_str()));
    let a = Rc::clone(app);
    store.on_mark_channel_read(move |ch| {
        if let Ok(ch) = u16::try_from(ch) {
            mark_channel_read(&a, ch);
        }
    });
    let a = Rc::clone(app);
    store.on_chat_at_bottom(move || on_chat_at_bottom(&a));
}

/// Keep selection, bot badges and game state in step with the roster.
pub fn on_snapshot(app: &Rc<App>, snap: &ClientSnapshot, was_connected: bool) {
    let connected = crate::view::is_connected(snap);
    let store = app.store();
    if !connected {
        if was_connected {
            app.st.borrow_mut().chat.clear();
            emoji::sync(app);
            store.set_emoji_status("".into());
            store.set_emoji_picker_open(false);
            store.set_emoji_search("".into());
            store.set_reaction_search("".into());
            store.set_emoji_autocomplete(slint::ModelRc::default());
            store.set_mention_autocomplete(slint::ModelRc::default());
            store.set_typing_text("".into());
            store.set_reaction_target("".into());
            store.set_reply_label("".into());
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
    let (selection_valid, rerender) = {
        let mut st = app.st.borrow_mut();
        let chat = &mut st.chat;
        let valid = chat
            .selected
            .is_some_and(|id| snap.channels.iter().any(|c| c.id == id));
        let changed = chat.emoji.update_owner(snap);
        let mut rerender = changed || chat.bots != bots;
        for p in &snap.peers {
            if chat.usernames.get(&p.pubkey) != Some(&p.username) {
                chat.usernames.insert(p.pubkey, p.username.clone());
                rerender = true;
            }
        }
        chat.bots = bots;
        (valid, rerender)
    };
    if rerender || !was_connected {
        emoji::sync(app);
    }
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
}

/// The open Draw & Guess rooms changed: their invite cards follow.
#[cfg(feature = "games")]
pub fn set_games(app: &Rc<App>, games: HashSet<u32>) {
    app.st.borrow_mut().chat.games = games;
    render(app);
    crate::view::rebuild_tree(app);
}

pub fn select_channel(app: &Rc<App>, id: u16) {
    social::take_reply(app);
    stop_local_typing(app);
    let (needs_load, mark_id) = {
        let mut st = app.st.borrow_mut();
        let chat = &mut st.chat;
        let switched = chat.selected != Some(id);
        if switched {
            chat.delivery.tags.clear();
            app.store().set_reaction_target("".into());
            app.store().set_emoji_picker_open(false);
            app.store()
                .set_emoji_autocomplete(slint::ModelRc::default());
            chat.mention_choices.clear();
            app.store()
                .set_mention_autocomplete(slint::ModelRc::default());
            chat.editing = None;
            chat.highlighted = None;
            chat.hits.clear();
            chat.hit_index = 0;
            let had_unread = chat.unread.get(&id).copied().unwrap_or(0) > 0;
            chat.unread_divider_after = if had_unread {
                Some(chat.last_read_id.get(&id).copied().unwrap_or(0))
            } else {
                None
            };
        }
        chat.selected = Some(id);
        chat.unread.remove(&id);
        chat.unread_mentions.remove(&id);
        let log = chat.logs.entry(id).or_default();
        if log.pins || log.remote_search.is_some() || log.context.is_some() {
            *log = ChannelLog {
                generation: log.generation + 1,
                ..Default::default()
            };
        }
        let latest = if log.loaded {
            log.messages.last().map(|m| m.id)
        } else {
            None
        };
        (!log.loaded && !log.loading, latest)
    };
    let store = app.store();
    store.set_editing_index(-1);
    store.set_search_query(SharedString::new());
    store.set_search_count(0);
    sync_typing_text(app);
    render(app);
    crate::view::rebuild_tree(app);
    if let Some(snap) = app.snapshot() {
        update_header(app, &snap);
        #[cfg(feature = "games")]
        crate::draw::on_snapshot(app, &snap);
    }
    if let Some(latest_id) = mark_id {
        send_mark_read(app, id, latest_id);
    }
    request_row(app, -2);
    if needs_load {
        fetch_page(app, id, None, false);
    }
}

fn fetch_page(app: &Rc<App>, channel: u16, before: Option<i64>, older: bool) {
    let generation;
    let pins;
    {
        let mut st = app.st.borrow_mut();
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
                    let latest_id = {
                        let st = app.st.borrow();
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
    if own && app.store().get_showing_pins() && app.st.borrow().chat.selected == Some(channel) {
        history::latest(app);
    }
    let selected = {
        let mut st = app.st.borrow_mut();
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
    crate::notify::on_chat_message(app, &msg, selected);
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
        crate::view::rebuild_tree(app);
    }
}

pub fn on_updated(app: &Rc<App>, msg: ChatMessageView) {
    let selected = {
        let mut st = app.st.borrow_mut();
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

pub fn on_deleted(app: &Rc<App>, ev: &ChatMessageDeletedEvent) {
    let selected = {
        let mut st = app.st.borrow_mut();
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
            crate::staged::has_pending(&st),
        )
    };
    let Some(channel) = channel else { return };
    if let Some(id) = editing {
        if body.is_empty() {
            return;
        }
        app.ctrl
            .play_cue_now(mumina_client_core::SoundCue::ChatSend);
        let tags = std::mem::take(&mut app.st.borrow_mut().chat.delivery.tags);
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
        app.ctrl
            .play_cue_now(mumina_client_core::SoundCue::ChatImageSend);
        mentions::clear(app);
        crate::attach::send_with_attachment(app, channel, body, msg);
        return;
    }
    app.ctrl
        .play_cue_now(mumina_client_core::SoundCue::ChatSend);
    stop_local_typing(app);
    app.st.borrow_mut().chat.unread_divider_after = None;
    store.set_emoji_picker_open(false);
    store.set_emoji_autocomplete(slint::ModelRc::default());
    mentions::clear(app);
    store.set_composer(SharedString::new());
    delivery::submit(app, msg);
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
    social::take_reply(app);
    app.st.borrow_mut().chat.delivery.tags.clear();
    app.st.borrow_mut().chat.editing = Some(id);
    let store = app.store();
    store.set_editing_index(row);
    store.set_composer(body.into());
    app.ui.invoke_focus_composer();
}

fn cancel_edit(app: &Rc<App>) {
    app.st.borrow_mut().chat.delivery.tags.clear();
    app.st.borrow_mut().chat.editing = None;
    let store = app.store();
    store.set_editing_index(-1);
    store.set_composer(SharedString::new());
    mentions::clear(app);
}

/// Handle composer text changes: update `:emoji` autocomplete and send throttled typing state.
pub(super) fn on_composer_edited(app: &Rc<App>, text: &str) {
    emoji::update_autocomplete(app, text);
    mentions::update(app, text);
    let selected = app.st.borrow().chat.selected;
    let Some(channel) = selected else { return };
    if text.trim().is_empty() {
        stop_local_typing(app);
        return;
    }
    let now = Instant::now();
    let should_send = {
        let mut st = app.st.borrow_mut();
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
    app.st.borrow_mut().chat.local_typing_timer = Some(timer);
}

fn stop_local_typing(app: &Rc<App>) {
    let prev = {
        let mut st = app.st.borrow_mut();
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
    app: &Rc<App>,
    channel_id: u16,
    pubkey: AccountId,
    nickname: String,
    typing: bool,
) {
    {
        let mut st = app.st.borrow_mut();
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

fn ensure_typing_expiry_timer(app: &Rc<App>) {
    let has_any = !app.st.borrow().chat.typing.is_empty();
    if !has_any {
        app.st.borrow_mut().chat.typing_expiry_timer = None;
        return;
    }
    if app.st.borrow().chat.typing_expiry_timer.is_some() {
        return;
    }
    let timer = Timer::default();
    let weak = Rc::downgrade(app);
    timer.start(TimerMode::Repeated, Duration::from_secs(1), move || {
        let Some(app) = weak.upgrade() else { return };
        let cutoff = Duration::from_secs(6);
        let empty = {
            let mut st = app.st.borrow_mut();
            let now = Instant::now();
            st.chat.typing.retain(|_, list| {
                list.retain(|(_, _, ts)| now.duration_since(*ts) < cutoff);
                !list.is_empty()
            });
            st.chat.typing.is_empty()
        };
        sync_typing_text(&app);
        if empty {
            app.st.borrow_mut().chat.typing_expiry_timer = None;
        }
    });
    app.st.borrow_mut().chat.typing_expiry_timer = Some(timer);
}

fn sync_typing_text(app: &App) {
    let text = {
        let st = app.st.borrow();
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

pub(super) fn on_read_state(app: &Rc<App>, states: Vec<ChannelReadState>) {
    let mut need_render = false;
    {
        let mut st = app.st.borrow_mut();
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
    crate::view::rebuild_tree(app);
    if need_render {
        render(app);
    }
}

fn send_mark_read(app: &Rc<App>, channel_id: u16, last_read_message_id: i64) {
    let should_send = {
        let mut st = app.st.borrow_mut();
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

fn mark_channel_read(app: &Rc<App>, channel_id: u16) {
    let latest_id = {
        let mut st = app.st.borrow_mut();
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
    crate::view::rebuild_tree(app);
    if app.st.borrow().chat.selected == Some(channel_id) {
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

fn on_chat_at_bottom(app: &Rc<App>) {
    let info = {
        let mut st = app.st.borrow_mut();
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
        crate::view::rebuild_tree(app);
    }
}
