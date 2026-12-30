//! Editing and sending messages, typing indicators and read receipts.
use super::*;

/// What Send does with the current composer.
#[derive(Debug, PartialEq, Eq)]
enum SendAction {
    Nothing,
    Text,
    Files,
    /// One upload per conversation at a time. Text still goes out meanwhile.
    WaitForUpload,
}

fn send_action(empty: bool, files: bool, uploading: bool) -> SendAction {
    match (files, uploading, empty) {
        (true, true, _) => SendAction::WaitForUpload,
        (true, false, _) => SendAction::Files,
        (false, _, false) => SendAction::Text,
        (false, _, true) => SendAction::Nothing,
    }
}

/// Text copied from Windows programs ends its lines with CR LF; messages use LF alone.
fn message_body(typed: &str) -> String {
    typed
        .replace("\r\n", "\n")
        .replace('\r', "\n")
        .trim()
        .to_string()
}

pub(super) fn send_message(app: &Rc<ChatPresenter>) {
    let store = app.store();
    let body = message_body(&store.get_composer());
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
    match send_action(body.is_empty(), has_attachment, store.get_uploading()) {
        SendAction::Nothing => return,
        SendAction::WaitForUpload => {
            app.notice("Wait for the current upload to finish before sending more files.");
            return;
        }
        // The text stays in the box until then and can still be changed.
        SendAction::Files if app.wait_for_edits() => return,
        SendAction::Text | SendAction::Files => {}
    }
    let Some(msg) = delivery::prepare(app, channel, body) else {
        return;
    };
    if has_attachment {
        app.sound(mumina_client_core::SoundCue::ChatImageSend);
        mentions::clear(app);
        stop_local_typing(app);
        store.set_composer(SharedString::new());
        app.send_attached(msg);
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

impl ChatState {
    fn begin_read(&mut self, channel: u16, id: i64) -> bool {
        if id <= self.last_read_id.get(&channel).copied().unwrap_or_default()
            || self
                .pending_read
                .get(&channel)
                .is_some_and(|pending| *pending >= id)
        {
            return false;
        }
        self.pending_read.insert(channel, id);
        true
    }

    fn finish_read(&mut self, channel: u16, id: i64) {
        if self
            .pending_read
            .get(&channel)
            .is_some_and(|pending| *pending <= id)
        {
            self.pending_read.remove(&channel);
        }
    }

    fn confirm_read(&mut self, state: ChannelReadState) -> bool {
        let ch = state.channel_id;
        let id = state.last_read_message_id;
        if self.last_read_id.get(&ch).is_some_and(|prev| *prev > id) {
            return false;
        }
        self.finish_read(ch, id);
        // Later states can count messages that arrived while an earlier one was being
        // acknowledged. Only the first says where reading stopped last time.
        let first = self.last_read_id.insert(ch, id).is_none();
        self.unread.insert(ch, state.unread_count);
        self.unread_mentions.insert(ch, state.mention_count);
        if first
            && self.selected == Some(ch)
            && state.unread_count > 0
            && self.unread_divider_after.is_none()
        {
            self.unread_divider_after = Some(id);
            return true;
        }
        false
    }

    /// Whether a new message from someone else is news, rather than read as it appears.
    pub(super) fn counts_as_unread(&self, channel: u16, id: i64, tail_visible: bool) -> bool {
        let on_screen =
            tail_visible && self.selected == Some(channel) && self.live_tail(channel).is_some();
        !on_screen
            && self
                .last_read_id
                .get(&channel)
                .is_none_or(|read| *read < id)
    }

    pub(super) fn selected_unread(&self) -> i32 {
        self.selected.map_or(0, |ch| {
            i32::try_from(self.unread_for(ch)).unwrap_or(i32::MAX)
        })
    }

    fn live_tail(&self, channel: u16) -> Option<i64> {
        self.logs
            .get(&channel)
            .filter(|log| log.live() && log.loaded)
            .and_then(|log| log.messages.last())
            .map(|m| m.id)
    }
}

pub(super) fn on_read_state(app: &Rc<ChatPresenter>, states: Vec<ChannelReadState>) {
    let mut need_render = false;
    {
        let mut st = app.conversation_mut();
        for state in states {
            need_render |= st.chat.confirm_read(state);
        }
        app.store().set_new_messages(st.chat.selected_unread());
    }
    app.rebuild_tree();
    if need_render {
        render(app);
    }
}

fn send_mark_read(app: &Rc<ChatPresenter>, channel: u16, id: i64) {
    if !app.conversation_mut().chat.begin_read(channel, id) {
        return;
    }
    let epoch = app.conversation().chat.epoch;
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.mark_channel_read(channel, id).await },
        move |app, result| {
            let mut st = app.conversation_mut();
            // The stream write only queues the request. ReadState confirms the cursor.
            if st.chat.epoch == epoch && result.is_err() {
                st.chat.finish_read(channel, id);
            }
        },
    );
}

/// The reader is done with the "new messages" line.
pub(super) fn clear_unread_divider(app: &Rc<ChatPresenter>) {
    let shown = app
        .conversation_mut()
        .chat
        .unread_divider_after
        .take()
        .is_some();
    if shown {
        render(app);
    }
}

/// Explicit sidebar action, including while viewing pins, search or old messages.
pub(super) fn mark_channel_read(app: &Rc<ChatPresenter>, channel: u16) {
    let selected = app.conversation().chat.selected == Some(channel);
    if selected {
        clear_unread_divider(app);
    }
    let latest = app.conversation().chat.live_tail(channel);
    if let Some(id) = latest {
        send_mark_read(app, channel, id);
        return;
    }
    let epoch = app.conversation().chat.epoch;
    let ctrl = app.ctrl();
    app.spawn(
        async move { ctrl.fetch_chat_history(channel, None, 1).await },
        move |app, result| {
            if app.conversation().chat.epoch == epoch
                && let Ok(page) = result
                && let Some(message) = page.messages.last()
            {
                send_mark_read(app, channel, message.id);
            }
        },
    );
}

/// Slint emits the last displayed ID only while focused, visible and following the tail.
pub(super) fn on_chat_at_bottom(app: &Rc<ChatPresenter>, id: i64) {
    let Some(channel) = app.conversation().chat.selected else {
        return;
    };
    let store = app.store();
    if store.get_focused()
        && store.get_search_query().is_empty()
        && app.conversation().chat.live_tail(channel) == Some(id)
    {
        send_mark_read(app, channel, id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::chat::rows::tests::message;

    #[test]
    fn only_confirmation_advances_the_read_cursor() {
        let mut chat = ChatState::default();
        assert!(chat.begin_read(1, 5));
        assert!(!chat.begin_read(1, 5));
        chat.finish_read(1, 5); // failed stream write
        assert!(chat.begin_read(1, 5));
        assert!(chat.begin_read(1, 9));
        chat.finish_read(1, 5);
        assert_eq!(chat.pending_read.get(&1), Some(&9));
        assert!(chat.last_read_id.is_empty());
        chat.confirm_read(ChannelReadState {
            channel_id: 1,
            last_read_message_id: 10,
            unread_count: 0,
            mention_count: 0,
        });
        assert!(chat.pending_read.is_empty());
        assert!(!chat.begin_read(1, 9));
        assert_eq!(chat.last_read_id.get(&1), Some(&10));
    }

    #[test]
    fn messages_have_plain_line_ends() {
        assert_eq!(message_body(" a\r\nb\rc\n\r\n"), "a\nb\nc");
    }

    #[test]
    fn text_goes_out_during_an_upload_but_more_files_wait() {
        assert_eq!(send_action(false, false, true), SendAction::Text);
        assert_eq!(send_action(true, false, true), SendAction::Nothing);
        assert_eq!(send_action(false, true, true), SendAction::WaitForUpload);
        assert_eq!(send_action(true, true, false), SendAction::Files);
        assert_eq!(send_action(true, false, false), SendAction::Nothing);
    }

    fn read_state(id: i64, unread: u32) -> ChannelReadState {
        ChannelReadState {
            channel_id: 1,
            last_read_message_id: id,
            unread_count: unread,
            mention_count: 0,
        }
    }

    #[test]
    fn only_the_first_read_state_places_the_divider() {
        let mut chat = ChatState {
            selected: Some(1),
            ..Default::default()
        };
        assert!(chat.confirm_read(read_state(4, 2)));
        assert_eq!(chat.unread_divider_after, Some(4));

        // Message 6 was stored before our acknowledgement of 5 reached the server.
        chat.unread_divider_after = None;
        assert!(!chat.confirm_read(read_state(5, 1)));
        assert_eq!(chat.unread_divider_after, None);
        assert_eq!(chat.selected_unread(), 1);
    }

    #[test]
    fn only_messages_shown_at_the_live_tail_skip_the_unread_count() {
        let mut chat = ChatState {
            selected: Some(1),
            ..Default::default()
        };
        // Nothing loaded yet: there is no tail to see.
        assert!(chat.counts_as_unread(1, 9, true));
        let log = chat.logs.entry(1).or_default();
        log.loaded = true;
        log.messages.push(message(8, 1, 0));
        assert!(!chat.counts_as_unread(1, 9, true));
        // Unfocused, scrolled up or covered.
        assert!(chat.counts_as_unread(1, 9, false));
        assert!(chat.counts_as_unread(2, 9, true));
        chat.logs.entry(1).or_default().pins = true;
        assert!(chat.counts_as_unread(1, 9, true));
        // Another device already read it.
        chat.last_read_id.insert(1, 9);
        assert!(!chat.counts_as_unread(1, 9, false));
    }

    #[test]
    fn pinned_and_search_windows_keep_unread_mentions_until_device_acknowledgement() {
        let mut chat = ChatState {
            selected: Some(1),
            ..Default::default()
        };
        let mut log = ChannelLog {
            pins: true,
            loaded: true,
            ..Default::default()
        };
        assert!(!log.live());
        log.pins = false;
        log.context = Some(3);
        assert!(!log.live());
        log.context = None;
        log.remote_search = Some("old".into());
        assert!(!log.live());
        log.remote_search = None;
        assert!(log.live());
        chat.confirm_read(ChannelReadState {
            channel_id: 1,
            last_read_message_id: 4,
            unread_count: 2,
            mention_count: 1,
        });
        assert_eq!(chat.selected_unread(), 2);
        assert_eq!(chat.unread_mentions_for(1), 1);
        chat.confirm_read(ChannelReadState {
            channel_id: 1,
            last_read_message_id: 6,
            unread_count: 0,
            mention_count: 0,
        });
        assert_eq!(chat.selected_unread(), 0);
        assert_eq!(chat.unread_mentions_for(1), 0);
    }
}
