//! Preserve the original post and attachment ID while awaiting a durable receipt.
use super::*;
use mumina_protocol::{ChatPost, Mention};
use std::collections::VecDeque;

#[derive(Default)]
pub(super) struct Delivery {
    pub tags: Vec<Mention>,
    pending: HashMap<[u8; 16], DraftKey>,
    failed: VecDeque<Outgoing>,
    uploads: HashMap<DraftKey, ([u8; 16], SharedString)>,
}

pub(crate) struct Outgoing {
    pub post: ChatPost,
    pub key: DraftKey,
    pub remaining: VecDeque<crate::staged::Upload>,
}

impl Outgoing {
    pub fn uploaded(&mut self, id: String) {
        self.post.attachment_ids.push(id);
        self.remaining.pop_front();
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
            if post.remaining.is_empty() {
                submit(&a, post);
            } else {
                sync(&a);
                a.send_attached(post);
            }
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

impl Delivery {
    fn take_for(&mut self, key: &DraftKey) -> Option<Outgoing> {
        let index = self.failed.iter().position(|post| &post.key == key)?;
        self.failed.remove(index)
    }
}

fn take_failed(app: &ChatPresenter) -> Option<Outgoing> {
    let mut st = app.conversation_mut();
    let chat = &mut st.chat;
    chat.delivery.take_for(chat.drafts.active.as_ref()?)
}

pub(crate) fn failed(app: &ChatPresenter, msg: Outgoing) {
    app.conversation_mut().chat.delivery.failed.push_back(msg);
    sync(app);
}

pub(crate) fn upload_started(app: &ChatPresenter, msg: &Outgoing, text: SharedString) {
    app.conversation_mut()
        .chat
        .delivery
        .uploads
        .insert(msg.key.clone(), (msg.post.client_id, text));
    sync(app);
}

pub(crate) fn upload_progress(
    app: &ChatPresenter,
    key: &DraftKey,
    id: [u8; 16],
    text: SharedString,
) {
    let mut st = app.conversation_mut();
    let active = st.chat.draft_key() == Some(key);
    if let Some((current, status)) = st.chat.delivery.uploads.get_mut(key)
        && *current == id
    {
        *status = text.clone();
        if active {
            app.store().set_upload_text(text);
        }
    }
}

pub(crate) fn upload_finished(app: &ChatPresenter, msg: &Outgoing) {
    app.conversation_mut()
        .chat
        .delivery
        .uploads
        .remove(&msg.key);
}

pub(super) fn sync(app: &ChatPresenter) {
    let st = app.conversation();
    let delivery = &st.chat.delivery;
    let uploading = st
        .chat
        .draft_key()
        .and_then(|key| delivery.uploads.get(key));
    app.store().set_uploading(uploading.is_some());
    app.store()
        .set_upload_text(uploading.map(|(_, text)| text.clone()).unwrap_or_default());
    let pending = delivery
        .pending
        .values()
        .filter(|key| Some(*key) == st.chat.draft_key())
        .count();
    app.store()
        .set_pending_posts(i32::try_from(pending).unwrap_or(i32::MAX));
    let failed = delivery
        .failed
        .iter()
        .find(|post| Some(&post.key) == st.chat.draft_key());
    app.store().set_delivery_failed(failed.is_some());
    let label = match failed {
        Some(post) if !post.remaining.is_empty() => {
            let done = post.post.attachment_ids.len();
            format!(
                "Upload stopped ({done}/{} files)",
                done + post.remaining.len()
            )
        }
        Some(_) => "Delivery unconfirmed".into(),
        None => String::new(),
    };
    app.store().set_failed_post_label(label.into());
}

pub(super) fn prepare(app: &ChatPresenter, channel_id: u16, body: String) -> Option<Outgoing> {
    let key = app.conversation().chat.draft_key()?.clone();
    let reply_to = social::take_reply(app);
    let mut st = app.conversation_mut();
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
        key,
        remaining: VecDeque::new(),
    })
}

pub(crate) fn submit(app: &Rc<ChatPresenter>, msg: Outgoing) {
    let id = msg.post.client_id;
    app.conversation_mut()
        .chat
        .delivery
        .pending
        .insert(id, msg.key.clone());
    sync(app);
    let ctrl = app.ctrl();
    let post = msg.post.clone();
    let key = msg.key.clone();
    app.spawn(
        async move { ctrl.send_post_to(key.server, &key.identity, post).await },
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::staged::{Source, Upload};

    #[test]
    fn retry_after_second_file_failure_is_scoped_and_keeps_completed_ids() {
        let key = DraftKey {
            channel: 4,
            server: [3; 32],
            identity: "me".into(),
        };
        let post = ChatPost {
            client_id: [5; 16],
            channel_id: key.channel,
            body: "caption".into(),
            attachment_ids: vec![],
            reply_to: Some(9),
            mentions: vec![],
        };
        let remaining = ["a", "b"]
            .into_iter()
            .map(|name| Upload {
                source: Source::Bytes(std::sync::Arc::new(vec![1])),
                name: name.into(),
                mime: "image/png".into(),
                size: 1,
            })
            .collect();
        let mut outgoing = Outgoing {
            post,
            key: key.clone(),
            remaining,
        };
        outgoing.uploaded("first".into());
        let mut delivery = Delivery::default();
        delivery.failed.push_back(outgoing);
        assert!(
            delivery
                .take_for(&DraftKey {
                    channel: 5,
                    ..key.clone()
                })
                .is_none()
        );
        assert!(
            delivery
                .take_for(&DraftKey {
                    server: [7; 32],
                    ..key.clone()
                })
                .is_none()
        );
        let retry = delivery
            .take_for(&key)
            .expect("retry in original conversation");
        assert_eq!(retry.remaining.len(), 1);
        assert_eq!(retry.remaining[0].name, "b");
        assert_eq!(retry.post.attachment_ids, ["first"]);
        assert_eq!(retry.post.client_id, [5; 16]);
        assert_eq!(retry.post.reply_to, Some(9));
    }
}
