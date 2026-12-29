//! Drafts live on the UI thread so staged files can keep their Slint previews.
use super::*;
use crate::staged::Pending;
use mumina_protocol::Mention;

#[derive(Clone, Debug, Eq, Hash, PartialEq)]
pub(crate) struct Key {
    pub server: [u8; 32],
    pub identity: String,
    pub channel: u16,
}

impl Key {
    pub fn new(snap: &ClientSnapshot, channel: u16) -> Option<Self> {
        Some(Self {
            server: snap.server_fingerprint?,
            identity: snap.identity_fingerprint.clone(),
            channel,
        })
    }
}

#[derive(Default)]
struct Draft {
    text: SharedString,
    reply: Option<i64>,
    label: SharedString,
    tags: Vec<Mention>,
    files: Vec<Pending>,
}

#[derive(Default)]
pub(super) struct Drafts {
    pub active: Option<Key>,
    saved: HashMap<Key, Draft>,
}

impl Drafts {
    fn switch(&mut self, next: Option<Key>, draft: Draft) -> Draft {
        if let Some(key) = self.active.take()
            && (!draft.text.is_empty() || draft.reply.is_some() || !draft.files.is_empty())
        {
            self.saved.insert(key, draft);
        }
        self.active = next;
        self.active
            .as_ref()
            .and_then(|k| self.saved.remove(k))
            .unwrap_or_default()
    }
}

pub(super) fn select(app: &ChatPresenter, next: Option<Key>) {
    if app.conversation().chat.drafts.active == next {
        return;
    }
    let store = app.store();
    let files = app.replace_pending(Vec::new());
    let restored = {
        let mut st = app.conversation_mut();
        let chat = &mut st.chat;
        let editing = chat.editing.take().is_some();
        let draft = Draft {
            // An edit belongs to the original message and must never become a new post.
            text: if editing {
                SharedString::new()
            } else {
                store.get_composer()
            },
            reply: chat.reply_to.take(),
            label: store.get_reply_label(),
            tags: std::mem::take(&mut chat.delivery.tags),
            files,
        };
        let mut restored = chat.drafts.switch(next, draft);
        chat.reply_to = restored.reply;
        chat.delivery.tags = std::mem::take(&mut restored.tags);
        restored
    };
    store.set_editing_index(-1);
    store.set_composer(restored.text);
    store.set_reply_label(restored.label);
    app.replace_pending(restored.files);
    mentions::clear(app);
    store.set_emoji_autocomplete(slint::ModelRc::default());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drafts_follow_server_identity_and_channel() {
        let a = Key {
            server: [0; 32],
            identity: "me".into(),
            channel: 1,
        };
        let mut drafts = Drafts {
            active: Some(a.clone()),
            ..Default::default()
        };
        let mut draft = Draft {
            text: "private".into(),
            reply: Some(5),
            files: vec![Pending::bytes("a.png".into(), "image/png".into(), vec![1])],
            ..Draft::default()
        };
        for key in [
            Key {
                channel: 2,
                ..a.clone()
            },
            Key {
                server: [1; 32],
                ..a.clone()
            },
            Key {
                identity: "other".into(),
                ..a.clone()
            },
        ] {
            let other = drafts.switch(Some(key), std::mem::take(&mut draft));
            assert!(other.text.is_empty() && other.files.is_empty() && other.reply.is_none());
        }
        let restored = drafts.switch(Some(a), Draft::default());
        assert_eq!(restored.text, "private");
        assert_eq!(restored.reply, Some(5));
        assert_eq!(restored.files.len(), 1);
    }
}
