//! Shared 64×64 server emoji (static + server-converted animated video emojis),
//! emoji search, composer autocomplete, and on-demand animation playback.
use super::*;
use crate::{EmojiItem, SettingsState};
use mumina_client_core::guess_mime_from_filename;
use mumina_protocol::{EMOJI_SIDE, PublicKeyBytes, Reaction, SocialEvent};
use slint::{Image, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::collections::{BTreeMap, HashMap};
use std::io::Cursor;
use std::time::Duration;

struct EmojiEntry {
    owner: PublicKeyBytes,
    hash: [u8; 8],
    frame_delay_ms: u16,
    frames: Vec<Image>,
}

impl EmojiEntry {
    fn frame_at(&self, tick_ms: u64) -> Image {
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

    fn is_animated(&self) -> bool {
        self.frames.len() > 1 && self.frame_delay_ms > 0
    }
}

#[derive(Default)]
pub(super) struct Catalog {
    own: Option<PublicKeyBytes>,
    admin: bool,
    icons: BTreeMap<String, EmojiEntry>,
    /// Nicknames of everyone online, fresher than the names stored with a reaction.
    online: HashMap<PublicKeyBytes, String>,
    tick_ms: u64,
    anim_timer: Option<Timer>,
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
    fn who(&self, reaction: &Reaction) -> String {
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

fn sync_emoji_model(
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

fn tick_emoji_model(model: &ModelRc<EmojiItem>, anim_frames: &BTreeMap<String, Image>) {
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

pub(super) fn sync(app: &ChatPresenter) {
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

pub(super) fn update_autocomplete(app: &ChatPresenter, text: &str) {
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

fn insert_emoji(app: &Rc<ChatPresenter>, key: &str) {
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
    super::on_composer_edited(app, &next);
}

/// Start or stop the 100 ms animation timer based on whether any animated emoji exists.
pub(super) fn ensure_anim_timer(app: &Rc<ChatPresenter>) {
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

fn decode_frame(bytes: &[u8]) -> Option<Image> {
    let img = image::load_from_memory(bytes).ok()?;
    let rgba = if img.width() == EMOJI_SIDE && img.height() == EMOJI_SIDE {
        img.into_rgba8()
    } else {
        scale_rgba(img)
    };
    let buf = crate::pixels::rgba_from_bytes(rgba.as_raw(), EMOJI_SIDE, EMOJI_SIDE)?;
    Some(Image::from_rgba8(buf))
}

fn emoji_cache_dir(server_fp: [u8; 32]) -> Option<std::path::PathBuf> {
    let dirs = directories::ProjectDirs::from("org", "mumina", "Mumina")?;
    let mut prefix = String::with_capacity(16);
    for b in &server_fp[..8] {
        use std::fmt::Write;
        let _ = write!(&mut prefix, "{b:02x}");
    }
    Some(dirs.cache_dir().join("emoji_cache").join(prefix))
}

fn emoji_cache_path(server_fp: [u8; 32], name: &str, hash: [u8; 8]) -> Option<std::path::PathBuf> {
    let mut h = String::with_capacity(16);
    for b in &hash {
        use std::fmt::Write;
        let _ = write!(&mut h, "{b:02x}");
    }
    Some(emoji_cache_dir(server_fp)?.join(format!("{name}-{h}.bin")))
}

fn save_cached_emoji(
    server_fp: [u8; 32],
    name: &str,
    hash: [u8; 8],
    frame_delay_ms: u16,
    frames: &[Vec<u8>],
) {
    let Some(path) = emoji_cache_path(server_fp, name, hash) else {
        return;
    };
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let mut buf = Vec::with_capacity(4 + frames.iter().map(|f| 4 + f.len()).sum::<usize>());
    buf.extend_from_slice(&frame_delay_ms.to_be_bytes());
    buf.extend_from_slice(&(frames.len() as u16).to_be_bytes());
    for f in frames {
        buf.extend_from_slice(&(f.len() as u32).to_be_bytes());
        buf.extend_from_slice(f);
    }
    let _ = std::fs::write(path, buf);
}

fn load_cached_emoji(
    server_fp: [u8; 32],
    name: &str,
    hash: [u8; 8],
) -> Option<(u16, Vec<Vec<u8>>)> {
    let path = emoji_cache_path(server_fp, name, hash)?;
    let raw = std::fs::read(path).ok()?;
    if raw.len() < 4 {
        return None;
    }
    let delay = u16::from_be_bytes([raw[0], raw[1]]);
    let count = usize::from(u16::from_be_bytes([raw[2], raw[3]]));
    let mut pos = 4;
    let mut frames = Vec::with_capacity(count);
    for _ in 0..count {
        if pos + 4 > raw.len() {
            return None;
        }
        let len = u32::from_be_bytes([raw[pos], raw[pos + 1], raw[pos + 2], raw[pos + 3]]) as usize;
        pos += 4;
        if pos + len > raw.len() {
            return None;
        }
        frames.push(raw[pos..pos + len].to_vec());
        pos += len;
    }
    Some((delay, frames))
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

pub(super) fn install(app: &Rc<ChatPresenter>) {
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
    store.on_insert_emoji(move |key| insert_emoji(&a, key.as_str()));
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

fn scale_rgba(img: image::DynamicImage) -> image::RgbaImage {
    let scaled = img
        .resize(
            EMOJI_SIDE,
            EMOJI_SIDE,
            image::imageops::FilterType::Lanczos3,
        )
        .into_rgba8();
    let mut icon = image::RgbaImage::new(EMOJI_SIDE, EMOJI_SIDE);
    image::imageops::overlay(
        &mut icon,
        &scaled,
        i64::from((EMOJI_SIDE - scaled.width()) / 2),
        i64::from((EMOJI_SIDE - scaled.height()) / 2),
    );
    icon
}

fn encode_png(rgba: &image::RgbaImage) -> Result<Vec<u8>, String> {
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgba8(rgba.clone())
        .write_to(&mut out, image::ImageFormat::Png)
        .map_err(|e| e.to_string())?;
    Ok(out.into_inner())
}

#[test]
fn wide_images_have_transparent_margins_at_64x64() {
    let img = image::RgbaImage::from_pixel(120, 60, image::Rgba([255, 0, 0, 255]));
    let rgba = scale_rgba(image::DynamicImage::ImageRgba8(img));
    assert_eq!(rgba.width(), EMOJI_SIDE);
    assert_eq!(rgba.height(), EMOJI_SIDE);
    let data = rgba.into_raw();
    assert_eq!(data.len(), (EMOJI_SIDE * EMOJI_SIDE * 4) as usize);
    assert_eq!(data[3], 0);
    assert_eq!(data[(32 * EMOJI_SIDE * 4 + 3) as usize], 255);
}

#[test]
fn sync_and_tick_preserve_vec_model_identity() {
    let mut current: ModelRc<EmojiItem> = ModelRc::default();
    let mut set_calls = 0;
    let first_rows = vec![
        EmojiItem {
            key: ":party:".into(),
            picture: Image::default(),
            count: 0,
            mine: true,
            ..Default::default()
        },
        EmojiItem {
            key: ":smile:".into(),
            picture: Image::default(),
            count: 1,
            mine: false,
            ..Default::default()
        },
    ];
    sync_emoji_model(
        current.clone(),
        |m| {
            set_calls += 1;
            current = m;
        },
        first_rows,
    );
    assert_eq!(set_calls, 1);
    let initial = current.clone();

    // Subsequent sync updates the existing VecModel in place instead of replacing it.
    sync_emoji_model(
        current.clone(),
        |m| {
            set_calls += 1;
            current = m;
        },
        vec![EmojiItem {
            key: ":party:".into(),
            picture: Image::default(),
            count: 2,
            mine: true,
            ..Default::default()
        }],
    );
    assert_eq!(set_calls, 1);
    assert_eq!(current, initial);
    assert_eq!(current.row_count(), 1);
    assert_eq!(current.row_data(0).unwrap().count, 2);

    // Ticking animated frames updates picture in place without replacing the model.
    let buf = crate::pixels::rgba_from_bytes(&[255, 0, 0, 255], 1, 1).unwrap();
    let frame = Image::from_rgba8(buf);
    let mut anim_frames = BTreeMap::new();
    anim_frames.insert(":party:".to_string(), frame.clone());
    tick_emoji_model(&current, &anim_frames);
    assert_eq!(current, initial);
    assert_eq!(current.row_data(0).unwrap().picture, frame);
}

#[test]
fn reactions_say_who_used_them() {
    let (me, kalle, gone, stranger) = ([1; 32], [2; 32], [3; 32], [4; 32]);
    let mut catalog = Catalog {
        own: Some(me),
        ..Catalog::default()
    };
    catalog.online.insert(kalle, "Kalle".into());
    let reaction = |users: &[PublicKeyBytes], names: &[&str]| Reaction {
        emoji: ":wave:".into(),
        users: users.to_vec(),
        names: names.iter().map(ToString::to_string).collect(),
    };
    // The current nickname wins over the stored one; offline people keep the stored one.
    let all = reaction(&[kalle, me, gone], &["Old name", "Me", "Tappi"]);
    assert_eq!(
        catalog.who(&all),
        "Kalle, Tappi and you reacted with :wave:"
    );
    assert_eq!(
        catalog.who(&reaction(&[me], &["Me"])),
        "You reacted with :wave:"
    );
    // An older server sends no names.
    assert_eq!(
        catalog.who(&reaction(&[kalle, gone, stranger], &[])),
        "Kalle and 2 others reacted with :wave:"
    );
    assert_eq!(
        catalog.who(&reaction(&[stranger], &[""])),
        "Someone reacted with :wave:"
    );
}
