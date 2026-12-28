//! Preserve the original post and attachment ID while awaiting a durable receipt.
use super::*;
use mumina_protocol::{ChatPost, Mention};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Delivery {
    pub tags: Vec<Mention>,
    pending: HashMap<[u8; 16], u16>,
    failed: VecDeque<Outgoing>,
}

#[derive(Clone)]
pub(crate) struct Outgoing {
    post: ChatPost,
    server: [u8; 32],
    identity: String,
}

impl Outgoing {
    pub fn with_attachments(mut self, ids: Vec<String>) -> Self {
        self.post.attachment_ids = ids;
        self
    }
    fn matches(&self, app: &ChatPresenter) -> bool {
        let st = app.conversation();
        st.chat.selected == Some(self.post.channel_id)
            && st.snap.as_ref().is_some_and(|s| {
                s.server_fingerprint == Some(self.server) && s.identity_fingerprint == self.identity
            })
    }
}

pub(super) fn install(app: &Rc<ChatPresenter>) {
    let store = app.store();
    let a = app.clone();
    store.on_tag_message(move |row| {
        let tag = {
            let chat = &a.conversation().chat;
            chat.message_at(row).map(|m| Mention {
                nickname: chat
                    .usernames
                    .get(&m.sender_pubkey)
                    .unwrap_or(&m.sender_nickname)
                    .clone(),
                pubkey: m.sender_pubkey,
            })
        };
        if let Some(tag) = tag {
            remember(&a, tag)
        }
    });
    let a = app.clone();
    store.on_tag_peer(move |sid| {
        let tag = a
            .conversation()
            .snap
            .as_ref()
            .and_then(|s| s.peers.iter().find(|p| i32::from(p.session_id) == sid))
            .map(|p| Mention {
                nickname: p.username.clone(),
                pubkey: p.pubkey,
            });
        if let Some(tag) = tag {
            remember(&a, tag)
        }
    });
    let a = app.clone();
    store.on_retry_post(move || {
        if let Some(post) = take_failed(&a) {
            submit(&a, post)
        }
    });
    let a = app.clone();
    store.on_discard_post(move || {
        take_failed(&a);
        sync(&a);
    });
}

pub(super) fn remember(app: &ChatPresenter, tag: Mention) {
    let mut st = app.conversation_mut();
    let tags = &mut st.chat.delivery.tags;
    tags.retain(|m| m.nickname.to_lowercase() != tag.nickname.to_lowercase());
    tags.insert(0, tag);
    tags.truncate(10);
}

fn take_failed(app: &ChatPresenter) -> Option<Outgoing> {
    let i = app
        .conversation()
        .chat
        .delivery
        .failed
        .iter()
        .position(|post| post.matches(app))?;
    app.conversation_mut().chat.delivery.failed.remove(i)
}

pub(super) fn sync(app: &ChatPresenter) {
    let st = app.conversation();
    let delivery = &st.chat.delivery;
    let pending = delivery
        .pending
        .values()
        .filter(|ch| Some(**ch) == st.chat.selected)
        .count();
    app.store()
        .set_pending_posts(i32::try_from(pending).unwrap_or(i32::MAX));
    app.store()
        .set_delivery_failed(delivery.failed.iter().any(|post| post.matches(app)));
}

pub(super) fn prepare(app: &ChatPresenter, channel_id: u16, body: String) -> Option<Outgoing> {
    let reply_to = social::take_reply(app);
    let mut st = app.conversation_mut();
    let snap = st.snap.as_ref()?;
    let server = snap.server_fingerprint?;
    let identity = snap.identity_fingerprint.clone();
    let mentions = std::mem::take(&mut st.chat.delivery.tags);
    let post = ChatPost {
        client_id: mumina_client_core::new_message_id(),
        channel_id,
        body,
        attachment_ids: vec![],
        reply_to,
        mentions,
    };
    Some(Outgoing {
        post,
        server,
        identity,
    })
}

pub(crate) fn submit(app: &Rc<ChatPresenter>, msg: Outgoing) {
    let id = msg.post.client_id;
    app.conversation_mut()
        .chat
        .delivery
        .pending
        .insert(id, msg.post.channel_id);
    sync(app);
    let ctrl = app.ctrl();
    let copy = msg.clone();
    app.spawn(
        async move {
            ctrl.send_post_to(copy.server, &copy.identity, copy.post)
                .await
        },
        move |app, res| {
            app.conversation_mut().chat.delivery.pending.remove(&id);
            if let Err(e) = res {
                app.conversation_mut().chat.delivery.failed.push_back(msg);
                app.error(format!("Message delivery failed: {e}"));
            }
            sync(app);
        },
    );
}
