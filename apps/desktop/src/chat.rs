//! Channel chat: per-channel history cache, unread counts, fuzzy search, and the send / edit /
//! delete intents. Row rendering lives in `chat/rows.rs`, attachments in `attach.rs`.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;
use std::time::{Duration, Instant};

use mumina_client_core::{ChatMessageDeletedEvent, ChatMessageView, ClientSnapshot};
use mumina_protocol::{AccountId, ChannelReadState};
use slint::{ComponentHandle, SharedString, Timer, TimerMode};

use crate::app::ChatPresenter;

mod composer;
pub(crate) mod delivery;
mod drafts;
pub(crate) use drafts::Key as DraftKey;
mod emoji;
mod timeline;
use composer::{
    cancel_edit, clear_unread_divider, mark_channel_read, on_chat_at_bottom, on_composer_edited,
    on_read_state, on_typing, send_message, start_edit, stop_local_typing, sync_typing_text,
};
use timeline::{fetch_page, load_older, merge};
pub use timeline::{on_deleted, on_message, on_updated};
mod history;
mod mentions;
pub use emoji::social_event;
mod social;
pub use social::{avatar_changed, pin_changed};
mod rows;
mod search;
#[cfg(feature = "games")]
pub use rows::invite_body;
pub(crate) use rows::update_thumb;
pub use rows::{attachment_kind, format_bytes, format_time, refresh_days, render, strip_invite};
pub use search::jump_to_message;

#[derive(Default)]
pub struct ChatModel {
    state: std::cell::RefCell<Conversation>,
    pub rows: Rc<slint::VecModel<crate::ChatRow>>,
}

#[derive(Default)]
pub struct Conversation {
    pub snap: Option<Rc<ClientSnapshot>>,
    pub chat: ChatState,
}

impl ChatPresenter {
    pub fn conversation(&self) -> std::cell::Ref<'_, Conversation> {
        self.model.state.borrow()
    }

    pub fn conversation_mut(&self) -> std::cell::RefMut<'_, Conversation> {
        self.model.state.borrow_mut()
    }
}

/// History page size.
const PAGE: u16 = 50;
/// Consecutive messages of one sender within this window share a header.
const GROUP_MS: i64 = 5 * 60 * 1000;

#[derive(Default)]
struct ChannelLog {
    pins: bool,
    context: Option<i64>,
    remote_search: Option<String>,
    pending_search: Option<String>,
    generation: u64,
    messages: Vec<ChatMessageView>,
    has_more: bool,
    loaded: bool,
    loading: bool,
}

impl ChannelLog {
    fn live(&self) -> bool {
        !self.pins && self.context.is_none() && self.remote_search.is_none()
    }
}

#[derive(Default)]
pub struct ChatState {
    pub avatars: HashMap<String, slint::Image>,
    delivery: delivery::Delivery,
    drafts: drafts::Drafts,
    pub epoch: u64,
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
    pending_read: HashMap<u16, i64>,
    pub unread_divider_after: Option<i64>,
    typing: HashMap<u16, Vec<(AccountId, String, Instant)>>,
    typing_expiry_timer: Option<Timer>,
    local_typing: Option<(u16, Instant)>,
    local_typing_timer: Option<Timer>,
    pub thumbs: crate::thumbs::Thumbs,
    thumb_rows: HashMap<String, Vec<usize>>,
    /// Image previews the user collapsed (kept for the app session).
    pub collapsed: HashSet<String>,
    /// Rendered row index -> message id.
    pub row_ids: Vec<i64>,
    /// The day the rows' "Today" and "Yesterday" were written.
    rendered_on: Option<jiff::civil::Date>,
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
            .and_then(|log| {
                log.messages
                    .binary_search_by_key(&id, |m| m.id)
                    .ok()
                    .map(|idx| &log.messages[idx])
            })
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

    /// The kind of an attachment, and whether the original makes the better preview: FFmpeg on
    /// the server shows AVIF pictures lying on their side, and cannot join their tiles.
    pub(crate) fn thumb_kind(&self, id: &str) -> Option<(i32, bool)> {
        let index = *self.thumb_rows.get(id)?.first()?;
        let att = self
            .message(*self.row_ids.get(index)?)?
            .attachments
            .first()?;
        let kind = attachment_kind(&att.mime_type, att.byte_len);
        let avif = att.mime_type.eq_ignore_ascii_case("image/avif");
        Some((kind, kind == 1 && avif))
    }

    pub(crate) fn draft_key(&self) -> Option<&DraftKey> {
        self.drafts.active.as_ref()
    }

    fn clear(&mut self) {
        self.epoch = self.epoch.wrapping_add(1);
        self.thumbs = Default::default();
        self.thumb_rows.clear();
        self.collapsed.clear();
        self.pending_read.clear();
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

pub fn install(app: &Rc<ChatPresenter>) {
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
        let id = a.conversation().chat.message_at(row).map(|m| m.id);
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
    store.on_clear_unread_divider(move || clear_unread_divider(&a));
    let a = Rc::clone(app);
    store.on_chat_at_bottom(move |id| {
        if let Ok(id) = id.parse() {
            on_chat_at_bottom(&a, id);
        }
    });
}

/// Keep selection, bot badges and game state in step with the roster.
pub fn on_snapshot(app: &Rc<ChatPresenter>, snap: &ClientSnapshot, was_connected: bool) {
    let connected = crate::view::is_connected(snap);
    let store = app.store();
    let changed = app.conversation().chat.draft_key().is_some_and(|key| {
        Some(key.server) != snap.server_fingerprint || key.identity != snap.identity_fingerprint
    });
    if !connected || changed {
        if was_connected || changed {
            drafts::select(app, None);
            app.conversation_mut().chat.clear();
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
        if !connected {
            return;
        }
    }
    let bots: HashSet<String> = snap
        .peers
        .iter()
        .filter(|p| p.is_bot)
        .map(|p| p.pubkey_fingerprint.clone())
        .collect();
    let (selection_valid, rerender) = {
        let mut st = app.conversation_mut();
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

fn update_header(app: &ChatPresenter, snap: &ClientSnapshot) {
    let selected = app.conversation().chat.selected;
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
pub fn set_games(app: &Rc<ChatPresenter>, games: HashSet<u32>) {
    app.conversation_mut().chat.games = games;
    render(app);
    app.rebuild_tree();
}

pub fn select_channel(app: &Rc<ChatPresenter>, id: u16) {
    stop_local_typing(app);
    let key = app
        .conversation()
        .snap
        .as_deref()
        .and_then(|s| DraftKey::new(s, id));
    drafts::select(app, key);
    let needs_load = {
        let mut st = app.conversation_mut();
        let chat = &mut st.chat;
        let switched = chat.selected != Some(id);
        if switched {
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

        let log = chat.logs.entry(id).or_default();
        if log.pins || log.remote_search.is_some() || log.context.is_some() {
            *log = ChannelLog {
                generation: log.generation + 1,
                ..Default::default()
            };
        }
        !log.loaded && !log.loading
    };
    let store = app.store();
    store.set_search_query(SharedString::new());
    store.set_search_count(0);
    sync_typing_text(app);
    render(app);
    app.rebuild_tree();
    if let Some(snap) = app.snapshot() {
        update_header(app, &snap);
        #[cfg(feature = "games")]
        app.channel_changed(&snap);
    }
    request_row(app, -2);
    if needs_load {
        fetch_page(app, id, None, false);
    }
}

/// Ask the list to jump: `-2` = bottom, `>= 0` = row index.
pub fn request_row(app: &Rc<ChatPresenter>, row: i32) {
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
