//! Shared 64×64 server emoji (static + server-converted animated video emojis),
//! emoji search, composer autocomplete, and on-demand animation playback.

use std::collections::{BTreeMap, HashMap};
use std::rc::Rc;

use mumina_client_core::guess_mime_from_filename;
use mumina_protocol::{PublicKeyBytes, Reaction, SocialEvent};
use slint::{Image, ModelRc, SharedString, Timer, VecModel};

use super::*;
use crate::EmojiItem;

mod decode;
mod picker;
#[cfg(test)]
mod tests;

use decode::{decode_frame, encode_png, load_cached_emoji, save_cached_emoji, scale_rgba};
pub(in crate::chat) use picker::{ensure_anim_timer, sync, update_autocomplete};

pub(super) struct EmojiEntry {
    pub(super) owner: PublicKeyBytes,
    pub(super) hash: [u8; 8],
    pub(super) frame_delay_ms: u16,
    pub(super) frames: Vec<Image>,
}

impl EmojiEntry {
    pub(super) fn frame_at(&self, tick_ms: u64) -> Image {
        if self.frames.is_empty() {
            return Image::default();
        }
        if self.frames.len() == 1 || self.frame_delay_ms == 0 {
            return self.frames[0].clone();
        }
        let step = u64::from(self.frame_delay_ms.max(40));
        let idx = ((tick_ms / step) as usize) % self.frames.len();
        self.frames[idx].clone()
    }

    pub(super) fn is_animated(&self) -> bool {
        self.frames.len() > 1 && self.frame_delay_ms > 0
    }
}

#[derive(Default)]
pub(in crate::chat) struct Catalog {
    pub(super) own: Option<PublicKeyBytes>,
    pub(super) admin: bool,
    pub(super) icons: BTreeMap<String, EmojiEntry>,
    /// Nicknames of everyone online, fresher than the names stored with a reaction.
    pub(super) online: HashMap<PublicKeyBytes, String>,
    pub(super) tick_ms: u64,
    pub(super) anim_timer: Option<Timer>,
}

impl Catalog {
    pub fn update_owner(&mut self, snap: &ClientSnapshot) -> bool {
        let peer = snap
            .peers
            .iter()
            .find(|p| Some(p.session_id) == snap.session_id);
        let before = (self.own, self.admin);
        self.online = snap
            .peers
            .iter()
            .map(|p| (p.pubkey, p.nickname.clone()))
            .collect();
        self.own = peer.map(|p| p.pubkey);
        self.admin = peer.is_some_and(|p| p.is_admin);
        (self.own, self.admin) != before
    }

    pub fn has_animated(&self) -> bool {
        self.icons.values().any(EmojiEntry::is_animated)
    }

    pub fn stop_timer(&mut self) {
        self.anim_timer = None;
    }

    fn selected(&self, reaction: &Reaction) -> bool {
        self.own.is_some_and(|pk| reaction.users.contains(&pk))
    }

    /// "Kalle, Tappi and you reacted with :wave:".
    pub(super) fn who(&self, reaction: &Reaction) -> String {
        let mut names = Vec::new();
        let mut unknown = 0;
        for (i, user) in reaction.users.iter().enumerate() {
            if Some(*user) == self.own {
                continue;
            }
            let stored = reaction.names.get(i).filter(|n| !n.is_empty());
            match self.online.get(user).or(stored) {
                Some(name) => names.push(name.clone()),
                None => unknown += 1,
            }
        }
        match unknown {
            0 => {}
            1 => names.push("someone".into()),
            n => names.push(format!("{n} others")),
        }
        if self.selected(reaction) {
            names.push("you".into());
        }
        let last = names.pop().unwrap_or_default();
        let list = if names.is_empty() {
            last
        } else {
            format!("{} and {last}", names.join(", "))
        };
        let mut chars = list.chars();
        let list: String = chars
            .next()
            .map(|c| c.to_uppercase().chain(chars).collect())
            .unwrap_or_default();
        format!("{list} reacted with {}", reaction.emoji)
    }

    fn image_for(&self, key: &str) -> Image {
        self.icons
            .get(key)
            .map(|entry| entry.frame_at(self.tick_ms))
            .unwrap_or_default()
    }

    pub fn rows(&self, items: &[Reaction]) -> ModelRc<EmojiItem> {
        if items.is_empty() {
            return ModelRc::default();
        }
        ModelRc::new(VecModel::from(
            items
                .iter()
                .map(|r| EmojiItem {
                    key: r.emoji.clone().into(),
                    picture: self.image_for(&r.emoji),
                    count: i32::try_from(r.users.len()).unwrap_or_default(),
                    mine: self.selected(r),
                    who: self.who(r).into(),
                })
                .collect::<Vec<_>>(),
        ))
    }

    /// Extract server `:name:` emojis referenced in a message body.
    /// Returns `(items, emoji_only)` where `emoji_only` is true when the message consists solely
    /// of 1–6 valid server emojis (so the UI can scale them up to jumbo size).
    pub fn body_emojis(&self, body: &str) -> (ModelRc<EmojiItem>, bool) {
        if self.icons.is_empty() || !body.contains(':') {
            return (ModelRc::default(), false);
        }
        let mut found = Vec::new();
        let mut rest = String::with_capacity(body.len());
        let bytes = body.as_bytes();
        let mut i = 0;
        while i < bytes.len() {
            if bytes[i] == b':'
                && let Some(rel_end) = body[i + 1..].find(':')
            {
                let candidate = &body[i..=i + 1 + rel_end];
                let inner = &body[i + 1..i + 1 + rel_end];
                let valid_name = (1..=24).contains(&inner.len())
                    && inner
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_');
                if valid_name {
                    let lower = candidate.to_ascii_lowercase();
                    if let Some(entry) = self.icons.get(&lower) {
                        if found.len() < 12 {
                            found.push(EmojiItem {
                                key: lower.into(),
                                picture: entry.frame_at(self.tick_ms),
                                count: 0,
                                mine: false,
                                who: SharedString::new(),
                            });
                        }
                        i += 2 + rel_end;
                        continue;
                    }
                }
            }
            let ch = body[i..].chars().next().unwrap_or(' ');
            rest.push(ch);
            i += ch.len_utf8();
        }
        if found.is_empty() {
            return (ModelRc::default(), false);
        }
        let emoji_only = rest.trim().is_empty() && found.len() <= 6;
        (ModelRc::new(VecModel::from(found)), emoji_only)
    }
}

pub fn social_event(app: &Rc<ChatPresenter>, event: SocialEvent) {
    match event {
        SocialEvent::EmojiCatalog(list) => {
            let server_fp = app
                .conversation()
                .snap
                .as_ref()
                .and_then(|s| s.server_fingerprint);
            let mut missing = Vec::new();
            {
                let mut st = app.conversation_mut();
                let valid_keys: std::collections::HashSet<String> =
                    list.iter().map(|e| format!(":{}:", e.name)).collect();
                st.chat.emoji.icons.retain(|k, _| valid_keys.contains(k));
                for summary in list {
                    let key = format!(":{}:", summary.name);
                    if st
                        .chat
                        .emoji
                        .icons
                        .get(&key)
                        .is_some_and(|e| e.hash == summary.hash)
                    {
                        continue;
                    }
                    if let Some(fp) = server_fp
                        && let Some((delay, frames)) =
                            load_cached_emoji(fp, &summary.name, summary.hash)
                    {
                        let decoded: Vec<Image> =
                            frames.iter().filter_map(|f| decode_frame(f)).collect();
                        if !decoded.is_empty() {
                            st.chat.emoji.icons.insert(
                                key,
                                EmojiEntry {
                                    owner: summary.owner,
                                    hash: summary.hash,
                                    frame_delay_ms: delay,
                                    frames: decoded,
                                },
                            );
                            continue;
                        }
                    }
                    missing.push(summary.name);
                }
            }
            sync(app);
            ensure_anim_timer(app);
            render(app);
            if !missing.is_empty() {
                let ctrl = app.ctrl();
                app.spawn(
                    async move {
                        for chunk in missing.chunks(64) {
                            let _ = ctrl.fetch_emojis(chunk.to_vec()).await;
                        }
                    },
                    |_, _| {},
                );
            }
        }
        SocialEvent::Emoji(emoji) => {
            let key = format!(":{}:", emoji.name);
            let server_fp = app
                .conversation()
                .snap
                .as_ref()
                .and_then(|s| s.server_fingerprint);
            let mut st = app.conversation_mut();
            if emoji.frames.is_empty() {
                st.chat.emoji.icons.remove(&key);
                for log in st.chat.logs.values_mut() {
                    for msg in &mut log.messages {
                        msg.reactions.retain(|r| r.emoji != key);
                    }
                }
            } else {
                if let Some(fp) = server_fp {
                    save_cached_emoji(
                        fp,
                        &emoji.name,
                        emoji.hash,
                        emoji.frame_delay_ms,
                        &emoji.frames,
                    );
                }
                let decoded: Vec<Image> = emoji
                    .frames
                    .iter()
                    .filter_map(|f| decode_frame(f))
                    .collect();
                if !decoded.is_empty() {
                    st.chat.emoji.icons.insert(
                        key,
                        EmojiEntry {
                            owner: emoji.owner,
                            hash: emoji.hash,
                            frame_delay_ms: emoji.frame_delay_ms,
                            frames: decoded,
                        },
                    );
                }
            }
            drop(st);
            sync(app);
            ensure_anim_timer(app);
            render(app);
        }
        SocialEvent::Reactions {
            channel_id,
            message_id,
            reactions,
        } => {
            let mut st = app.conversation_mut();
            let Some(msg) = st.chat.logs.get_mut(&channel_id).and_then(|l| {
                l.messages
                    .iter_mut()
                    .find(|m| m.id == message_id && m.deleted_at_unix_ms.is_none())
            }) else {
                return;
            };
            msg.reactions = reactions;
            if st.chat.selected != Some(channel_id) {
                return;
            }
            drop(st);
            rows::refresh(app, &[message_id]);
        }
        SocialEvent::Typing {
            channel_id,
            pubkey,
            nickname,
            typing,
        } => {
            super::on_typing(app, channel_id, pubkey, nickname, typing);
        }
        SocialEvent::ReadState(states) => {
            super::on_read_state(app, states);
        }
    }
}

pub(in crate::chat) fn install(app: &Rc<ChatPresenter>) {
    let store = app.store();
    let a = app.clone();
    store.on_react(move |id, key| {
        let Ok(id) = id.parse::<i64>() else { return };
        let (channel, selected) = {
            let st = a.conversation();
            let Some(msg) = st.chat.message(id) else {
                return;
            };
            let selected = msg
                .reactions
                .iter()
                .any(|r| r.emoji == key.as_str() && st.chat.emoji.selected(r));
            (msg.channel_id, !selected)
        };
        let ctrl = a.ctrl();
        a.spawn_try(async move {
            ctrl.set_reaction(channel, id, key.to_string(), selected)
                .await
        });
    });
    let a = app.clone();
    store.on_choose_emoji(move |name| change(&a, name.as_str(), false));
    let a = app.clone();
    store.on_remove_emoji(move |name| change(&a, name.as_str(), true));
    let a = app.clone();
    store.on_emoji_search_changed(move || sync(&a));
    let a = app.clone();
    store.on_reaction_search_changed(move || sync(&a));
    let a = app.clone();
    store.on_insert_emoji(move |key| picker::insert_emoji(&a, key.as_str()));
    sync(app);
}

fn change(app: &Rc<ChatPresenter>, name: &str, remove: bool) {
    let name = name.trim().trim_matches(':').to_ascii_lowercase();
    if !(1..=24).contains(&name.len())
        || !name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
    {
        app.store()
            .set_emoji_status("Use 1–24 letters (a–z), digits or underscores.".into());
        return;
    }
    app.store().set_emoji_status("".into());
    let ctrl = app.ctrl();
    let (server, upload_channel) = {
        let st = app.conversation();
        let fp = st.snap.as_ref().and_then(|s| s.server_fingerprint);
        let ch = st.chat.selected.or_else(|| {
            st.snap
                .as_ref()
                .and_then(|s| s.channels.first().map(|c| c.id))
        });
        (fp, ch)
    };
    let Some(server) = server else {
        return;
    };
    app.spawn(
        async move {
            if remove {
                if ctrl.snapshot().await.server_fingerprint != Some(server) {
                    return Err("The connected server changed".into());
                }
                return ctrl
                    .set_server_emoji(name, 0, vec![])
                    .await
                    .map_err(|e| e.to_string());
            }
            let Some(path) =
                crate::dialogs::pick_file("Choose an image, GIF, or video emoji").await
            else {
                return Ok::<_, String>(());
            };
            let filename = path
                .file_name()
                .and_then(|s| s.to_str())
                .unwrap_or("emoji")
                .to_string();
            let mime = guess_mime_from_filename(&filename);
            let is_video_or_gif = mime.starts_with("video/") || mime == "image/gif";
            if is_video_or_gif {
                let channel = upload_channel.unwrap_or(1);
                if ctrl.snapshot().await.server_fingerprint != Some(server) {
                    return Err("The connected server changed".into());
                }
                // Upload to server; server converts to 64×64 (<= 5s, skipping frames up to 2 min)
                // and deletes the original uploaded video.
                let meta = ctrl
                    .upload_media_file(channel, &path, Some(mime))
                    .await
                    .map_err(|e| e.to_string())?;
                ctrl.create_video_emoji(name, meta.media_id)
                    .await
                    .map_err(|e| e.to_string())
            } else {
                let png = tokio::task::spawn_blocking(move || {
                    encode_png(&scale_rgba(super::social::read_image(path)?))
                })
                .await
                .map_err(|e| e.to_string())??;
                if ctrl.snapshot().await.server_fingerprint != Some(server) {
                    return Err("The connected server changed".into());
                }
                ctrl.set_server_emoji(name, 0, vec![png])
                    .await
                    .map_err(|e| e.to_string())
            }
        },
        |app, res| match res {
            Ok(()) => app.store().set_emoji_status("".into()),
            Err(e) => app.store().set_emoji_status(e.into()),
        },
    );
}
