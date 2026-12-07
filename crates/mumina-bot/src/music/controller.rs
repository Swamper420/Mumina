//! Async controller wiring `Bot`, `Playlist`, `AsyncMusicCache`, `TrackDownloader`, and chat
//! command handling.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use tokio::sync::Mutex;
use tracing::{debug, warn};

use crate::commands::format_timestamp;
use crate::music::cache::CachedTrack;
use crate::music::commands::{MUSIC_HELP_TEXT, MusicCommand, RepeatMode, parse_music_command};
use crate::music::downloader::{AsyncMusicCache, TrackDownloader};
use crate::music::playlist::{PlaybackStatus, Playlist, TrackEntry};
use crate::music::ytdlp::{BoxFuture, MediaResolver, ResolvedTrack, validate_media_url};
use crate::{Bot, BotEvent, ChannelId, ChatMessageDto};

const QUEUE_PAGE_SIZE: usize = 15;
const MAX_CONSECUTIVE_ERRORS: usize = 5;

/// Runtime options for [`MusicBotEngine`].
#[derive(Debug, Clone)]
pub struct MusicEngineConfig {
    pub prefix: String,
    pub default_volume_pct: u8,
    pub max_playlist_items: usize,
    pub prefetch_next: bool,
    /// Upload and attach 512px `yt-dlp` thumbnails to Playing / `!now` chat messages.
    pub thumbnails: bool,
    /// Automatically level track loudness toward -14 dBFS (peak-protected).
    pub normalize_loudness: bool,
    /// Automatically stop playback when no human listeners remain in the bot's voice channel.
    pub autostop_when_empty: bool,
}

impl Default for MusicEngineConfig {
    fn default() -> Self {
        Self {
            prefix: "!".to_string(),
            default_volume_pct: 50,
            max_playlist_items: 100,
            prefetch_next: true,
            thumbnails: true,
            normalize_loudness: true,
            autostop_when_empty: true,
        }
    }
}

struct PlaybackState {
    playlist: Playlist,
    status: PlaybackStatus,
    volume_pct: u8,
    active_gen: u64,
    reply_channel: ChannelId,
    consecutive_errors: usize,
}

/// Persistent core state of a music bot that survives server reconnects.
pub struct MusicBotCore {
    config: MusicEngineConfig,
    cache: AsyncMusicCache,
    resolver: Arc<dyn MediaResolver>,
    downloader: TrackDownloader,
    state: Mutex<PlaybackState>,
}

impl MusicBotCore {
    /// Create a music bot core and restore persisted volume & repeat mode from `cache`.
    pub async fn new(
        config: MusicEngineConfig,
        cache: AsyncMusicCache,
        resolver: Arc<dyn MediaResolver>,
    ) -> Self {
        let saved_vol = cache
            .get_state("volume_pct".into())
            .await
            .ok()
            .flatten()
            .and_then(|s| s.parse::<u8>().ok())
            .map(|v| v.min(100))
            .unwrap_or_else(|| config.default_volume_pct.min(100));

        let saved_repeat = cache
            .get_state("repeat_mode".into())
            .await
            .ok()
            .flatten()
            .and_then(|s| RepeatMode::parse(&s))
            .unwrap_or(RepeatMode::Off);

        let mut playlist = Playlist::new();
        playlist.set_repeat(saved_repeat);
        let downloader = TrackDownloader::new(cache.clone(), Arc::clone(&resolver));

        Self {
            config,
            cache,
            resolver,
            downloader,
            state: Mutex::new(PlaybackState {
                playlist,
                status: PlaybackStatus::Stopped,
                volume_pct: saved_vol,
                active_gen: 0,
                reply_channel: 0,
                consecutive_errors: 0,
            }),
        }
    }

    #[must_use]
    pub fn cache(&self) -> &AsyncMusicCache {
        &self.cache
    }

    /// Attach a connected [`Bot`] to this core, applying saved volume and setting the default reply
    /// channel.
    pub async fn attach(self: &Arc<Self>, bot: Arc<Bot>, channel_id: ChannelId) -> MusicBotEngine {
        let vol = {
            let mut st = self.state.lock().await;
            st.reply_channel = channel_id;
            // After a reconnect, any previously running stream stopped with the old session.
            if matches!(
                st.status,
                PlaybackStatus::Playing | PlaybackStatus::Loading | PlaybackStatus::Paused
            ) {
                st.status = PlaybackStatus::Stopped;
            }
            st.volume_pct
        };
        bot.set_volume_pct(vol);
        MusicBotEngine {
            core: Arc::clone(self),
            bot,
            uploaded_thumbs: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

/// Active music bot session bound to one connected [`Bot`].
#[derive(Clone)]
pub struct MusicBotEngine {
    core: Arc<MusicBotCore>,
    bot: Arc<Bot>,
    /// Reuse uploaded thumbnail `media_id`s per `(channel_id, canonical_key)` so `!now` and
    /// replays never re-upload duplicate JPEGs to the server.
    uploaded_thumbs: Arc<Mutex<HashMap<(ChannelId, String), String>>>,
}

impl MusicBotEngine {
    /// Handle one [`BotEvent`] from the connected [`Bot`].
    pub async fn handle_event(&self, event: BotEvent) {
        match event {
            BotEvent::Chat(msg) => {
                if msg.sender_pubkey == self.bot.public_key() {
                    return;
                }
                match parse_music_command(&self.core.config.prefix, &msg.body) {
                    Some(Ok(cmd)) => self.run_command(cmd, msg).await,
                    Some(Err(usage)) => self.reply(msg.channel_id, usage).await,
                    None => {}
                }
            }
            BotEvent::PeerLeft { .. } | BotEvent::PeerUpdated(_) => {
                self.check_empty_channel_autostop().await;
            }
            BotEvent::TrackFinished { track_id } => {
                self.on_track_finished(track_id).await;
            }
            BotEvent::TrackError { track_id, message } => {
                self.on_track_error(track_id, message).await;
            }
            BotEvent::Error(message) => {
                warn!(%message, "server refused a music-bot request");
            }
            _ => {}
        }
    }

    async fn reply(&self, channel_id: ChannelId, text: impl Into<String>) {
        if let Err(err) = self.bot.send_message_to(channel_id, text).await {
            warn!(error = %err, "could not send music-bot reply");
        }
    }

    /// Post `text` to `channel_id`, attaching the track's 512px `yt-dlp` thumbnail if enabled and
    /// cached locally (reusing the server `media_id` when already uploaded to this channel).
    async fn reply_with_track_thumb(
        &self,
        channel_id: ChannelId,
        entry: &TrackEntry,
        text: String,
    ) {
        if !self.core.config.thumbnails {
            self.reply(channel_id, text).await;
            return;
        }
        let Some(thumb_path) = entry.thumb_path.as_ref().filter(|p| p.is_file()) else {
            self.reply(channel_id, text).await;
            return;
        };
        let key = entry
            .canonical_key
            .clone()
            .unwrap_or_else(|| entry.source_url.clone());
        let cached_media_id = self
            .uploaded_thumbs
            .lock()
            .await
            .get(&(channel_id, key.clone()))
            .cloned();

        if let Some(media_id) = cached_media_id {
            if self
                .bot
                .send_message_with_attachment(channel_id, text.clone(), Some(media_id))
                .await
                .is_ok()
            {
                return;
            }
            self.uploaded_thumbs
                .lock()
                .await
                .remove(&(channel_id, key.clone()));
        }

        match self
            .bot
            .send_file(channel_id, thumb_path, text.clone())
            .await
        {
            Ok(meta) => {
                self.uploaded_thumbs
                    .lock()
                    .await
                    .insert((channel_id, key), meta.media_id);
            }
            Err(err) => {
                warn!(error = %err, "could not attach song thumbnail; sending text only");
                self.reply(channel_id, text).await;
            }
        }
    }

    async fn check_empty_channel_autostop(&self) {
        if !self.core.config.autostop_when_empty {
            return;
        }
        let active = {
            let st = self.core.state.lock().await;
            matches!(
                st.status,
                PlaybackStatus::Playing | PlaybackStatus::Paused | PlaybackStatus::Loading
            )
        };
        if !active {
            return;
        }
        let Some(my_ch) = self.bot.current_channel().await else {
            return;
        };
        let my_id = self.bot.session_id();
        let human_listeners = self
            .bot
            .peers()
            .await
            .into_iter()
            .filter(|p| p.channel_id == Some(my_ch) && !p.is_bot && p.session_id != my_id)
            .count();
        if human_listeners > 0 {
            return;
        }
        let stopped = {
            let mut st = self.core.state.lock().await;
            if matches!(
                st.status,
                PlaybackStatus::Playing | PlaybackStatus::Paused | PlaybackStatus::Loading
            ) {
                st.active_gen = st.active_gen.wrapping_add(1);
                st.status = PlaybackStatus::Stopped;
                st.consecutive_errors = 0;
                true
            } else {
                false
            }
        };
        if stopped {
            self.bot.stop_speaking();
            self.reply(my_ch, "Everyone left the channel — stopped playback.")
                .await;
        }
    }

    async fn run_command(&self, cmd: MusicCommand, msg: ChatMessageDto) {
        let ch = msg.channel_id;
        {
            let mut st = self.core.state.lock().await;
            st.reply_channel = ch;
        }

        match cmd {
            MusicCommand::Help => {
                let text = MUSIC_HELP_TEXT.replace("{p}", &self.core.config.prefix);
                self.reply(ch, text).await;
            }
            MusicCommand::Ping => self.reply(ch, "pong").await,
            MusicCommand::Who => self.handle_who(ch).await,
            MusicCommand::Pause => self.handle_pause(ch).await,
            MusicCommand::Stop => self.handle_stop(ch).await,
            MusicCommand::Play(num) => self.handle_play(ch, num).await,
            MusicCommand::Skip => self.handle_skip(ch).await,
            MusicCommand::Previous => self.handle_previous(ch).await,
            MusicCommand::Volume(vol) => self.handle_volume(ch, vol).await,
            MusicCommand::Now => self.handle_now(ch).await,
            MusicCommand::Queue { page } => self.handle_queue(ch, page).await,
            MusicCommand::Seek(target) => self.handle_seek(ch, target).await,
            MusicCommand::Remove(num) => self.handle_remove(ch, num).await,
            MusicCommand::Clear => self.handle_clear(ch).await,
            MusicCommand::Shuffle => self.handle_shuffle(ch).await,
            MusicCommand::Repeat(mode) => self.handle_repeat(ch, mode).await,
            MusicCommand::Saved(query) => self.handle_saved(ch, query).await,
            MusicCommand::AddLocal(query) => {
                self.handle_add_local(ch, query, msg.sender_nickname).await;
            }
            MusicCommand::AddUrl(url) => {
                let engine = self.clone();
                let requester = msg.sender_nickname;
                tokio::spawn(async move {
                    engine.handle_add_url(ch, url, requester).await;
                });
            }
            MusicCommand::AddPlaylist { url, offset } => {
                let engine = self.clone();
                let requester = msg.sender_nickname;
                tokio::spawn(async move {
                    engine.handle_add_playlist(ch, url, offset, requester).await;
                });
            }
            MusicCommand::YoutubePlay(keywords) => {
                let engine = self.clone();
                let requester = msg.sender_nickname;
                tokio::spawn(async move {
                    engine.handle_yplay(ch, keywords, requester).await;
                });
            }
        }
    }

    async fn handle_who(&self, ch: ChannelId) {
        let here = self.bot.current_channel().await;
        let names: Vec<String> = self
            .bot
            .peers()
            .await
            .into_iter()
            .filter(|p| p.channel_id.is_some() && p.channel_id == here)
            .map(|p| {
                if p.is_bot {
                    format!("{} [bot]", p.nickname)
                } else {
                    p.nickname
                }
            })
            .collect();
        self.reply(ch, format!("In this channel: {}", names.join(", ")))
            .await;
    }

    async fn handle_pause(&self, ch: ChannelId) {
        let msg = {
            let mut st = self.core.state.lock().await;
            match st.status {
                PlaybackStatus::Playing => {
                    self.bot.pause_playback();
                    st.status = PlaybackStatus::Paused;
                    let title = st
                        .playlist
                        .current_track()
                        .map_or("track", |t| t.title.as_str());
                    let pos = format_timestamp(self.bot.playback_position().as_millis() as u64);
                    format!("Paused: {title} ({pos})")
                }
                PlaybackStatus::Paused => "Already paused. Use !play to resume.".to_string(),
                PlaybackStatus::Loading => {
                    st.active_gen = st.active_gen.wrapping_add(1);
                    st.status = PlaybackStatus::Stopped;
                    "Cancelled loading.".to_string()
                }
                PlaybackStatus::Stopped => "Nothing is playing right now.".to_string(),
            }
        };
        self.reply(ch, msg).await;
    }

    async fn handle_stop(&self, ch: ChannelId) {
        {
            let mut st = self.core.state.lock().await;
            st.active_gen = st.active_gen.wrapping_add(1);
            st.status = PlaybackStatus::Stopped;
            st.consecutive_errors = 0;
        }
        self.bot.stop_speaking();
        self.reply(ch, "Stopped playback.").await;
    }

    async fn handle_play(&self, ch: ChannelId, num: Option<usize>) {
        enum Action {
            Reply(String),
            StartIndex(usize),
        }
        let action = {
            let mut st = self.core.state.lock().await;
            if let Some(num) = num {
                match st.playlist.select_one_based(num) {
                    Some(idx) => Action::StartIndex(idx),
                    None => Action::Reply(if st.playlist.is_empty() {
                        "Playlist is empty.".to_string()
                    } else {
                        format!(
                            "Invalid song number {num} (playlist has {} track{}).",
                            st.playlist.len(),
                            if st.playlist.len() == 1 { "" } else { "s" }
                        )
                    }),
                }
            } else {
                match st.status {
                    PlaybackStatus::Paused => {
                        self.bot.resume_playback();
                        st.status = PlaybackStatus::Playing;
                        let title = st
                            .playlist
                            .current_track()
                            .map_or("track", |t| t.title.as_str());
                        Action::Reply(format!("Resumed: {title}"))
                    }
                    PlaybackStatus::Playing | PlaybackStatus::Loading => {
                        let title = st
                            .playlist
                            .current_track()
                            .map_or("track", |t| t.title.as_str());
                        Action::Reply(format!("Already playing: {title}"))
                    }
                    PlaybackStatus::Stopped => match st.playlist.select_for_start() {
                        Some(idx) => Action::StartIndex(idx),
                        None => Action::Reply("Playlist is empty.".to_string()),
                    },
                }
            }
        };

        match action {
            Action::Reply(text) => self.reply(ch, text).await,
            Action::StartIndex(idx) => self.start_index(idx, ch, true).await,
        }
    }

    async fn handle_skip(&self, ch: ChannelId) {
        let next = {
            let mut st = self.core.state.lock().await;
            let next = st.playlist.skip();
            if next.is_none() {
                st.active_gen = st.active_gen.wrapping_add(1);
                st.status = PlaybackStatus::Stopped;
            }
            next
        };
        match next {
            Some(idx) => self.start_index(idx, ch, true).await,
            None => {
                self.bot.stop_speaking();
                self.reply(ch, "Reached end of playlist.").await;
            }
        }
    }

    async fn handle_previous(&self, ch: ChannelId) {
        let prev = {
            let mut st = self.core.state.lock().await;
            st.playlist.previous()
        };
        match prev {
            Some(idx) => self.start_index(idx, ch, true).await,
            None => self.reply(ch, "Playlist is empty.").await,
        }
    }

    async fn handle_volume(&self, ch: ChannelId, new_vol: Option<u8>) {
        match new_vol {
            None => {
                let vol = self.core.state.lock().await.volume_pct;
                self.reply(ch, format!("Volume: {vol}%")).await;
            }
            Some(vol) => {
                let clamped = vol.min(100);
                {
                    let mut st = self.core.state.lock().await;
                    st.volume_pct = clamped;
                }
                self.bot.set_volume_pct(clamped);
                let _ = self
                    .core
                    .cache
                    .set_state("volume_pct".into(), clamped.to_string())
                    .await;
                self.reply(ch, format!("Volume set to {clamped}%.")).await;
            }
        }
    }

    async fn handle_now(&self, ch: ChannelId) {
        let elapsed_ms = self.bot.playback_position().as_millis() as u64;
        let (text, current_entry) = {
            let st = self.core.state.lock().await;
            let text = st
                .playlist
                .format_now_playing(st.status, elapsed_ms, st.volume_pct);
            (text, st.playlist.current_track().cloned())
        };
        if let Some(entry) = current_entry {
            self.reply_with_track_thumb(ch, &entry, text).await;
        } else {
            self.reply(ch, text).await;
        }
    }

    async fn handle_queue(&self, ch: ChannelId, page: Option<usize>) {
        let text = {
            let st = self.core.state.lock().await;
            st.playlist.format_queue(st.status, page, QUEUE_PAGE_SIZE)
        };
        self.reply(ch, text).await;
    }

    async fn handle_seek(&self, ch: ChannelId, target: crate::commands::SeekTarget) {
        let elapsed_ms = self.bot.playback_position().as_millis() as u64;
        let active = {
            let st = self.core.state.lock().await;
            matches!(st.status, PlaybackStatus::Playing | PlaybackStatus::Paused)
        };
        if !active {
            self.reply(ch, "Nothing is playing right now.").await;
            return;
        }
        let dest_ms = target.resolve(elapsed_ms);
        self.bot.seek_playback(dest_ms);
        self.reply(ch, format!("Seeking to {}.", format_timestamp(dest_ms)))
            .await;
    }

    async fn handle_remove(&self, ch: ChannelId, num: usize) {
        let outcome = {
            let mut st = self.core.state.lock().await;
            let res = st.playlist.remove_one_based(num);
            match res {
                None => Err(format!(
                    "Invalid song number {num} (playlist has {} items).",
                    st.playlist.len()
                )),
                Some((removed, was_current)) => {
                    let next_to_play = if was_current
                        && matches!(
                            st.status,
                            PlaybackStatus::Playing
                                | PlaybackStatus::Paused
                                | PlaybackStatus::Loading
                        ) {
                        st.playlist.current_index()
                    } else {
                        None
                    };
                    let stop_now = was_current && next_to_play.is_none();
                    if stop_now {
                        st.active_gen = st.active_gen.wrapping_add(1);
                        st.status = PlaybackStatus::Stopped;
                    }
                    Ok((removed.title, next_to_play, stop_now))
                }
            }
        };

        match outcome {
            Err(msg) => self.reply(ch, msg).await,
            Ok((title, next_to_play, stop_now)) => {
                self.reply(ch, format!("Removed #{num}: {title}")).await;
                if let Some(idx) = next_to_play {
                    self.start_index(idx, ch, true).await;
                } else if stop_now {
                    self.bot.stop_speaking();
                }
            }
        }
    }

    async fn handle_clear(&self, ch: ChannelId) {
        {
            let mut st = self.core.state.lock().await;
            st.active_gen = st.active_gen.wrapping_add(1);
            st.status = PlaybackStatus::Stopped;
            st.playlist.clear();
            st.consecutive_errors = 0;
        }
        self.bot.stop_speaking();
        self.reply(ch, "Cleared playlist and stopped playback.")
            .await;
    }

    async fn handle_shuffle(&self, ch: ChannelId) {
        let count = {
            let mut st = self.core.state.lock().await;
            st.playlist.shuffle_upcoming()
        };
        if count == 0 {
            self.reply(ch, "No upcoming tracks to shuffle.").await;
        } else {
            self.reply(ch, format!("Shuffled {count} upcoming tracks."))
                .await;
            self.maybe_prefetch_next().await;
        }
    }

    async fn handle_repeat(&self, ch: ChannelId, mode: Option<RepeatMode>) {
        match mode {
            None => {
                let current = self.core.state.lock().await.playlist.repeat();
                self.reply(ch, format!("Repeat mode: {}", current.as_str()))
                    .await;
            }
            Some(new_mode) => {
                {
                    let mut st = self.core.state.lock().await;
                    st.playlist.set_repeat(new_mode);
                }
                let _ = self
                    .core
                    .cache
                    .set_state("repeat_mode".into(), new_mode.as_str().to_string())
                    .await;
                self.reply(ch, format!("Repeat mode set to {}.", new_mode.as_str()))
                    .await;
            }
        }
    }

    async fn handle_saved(&self, ch: ChannelId, query: Option<String>) {
        let stats = match self.core.cache.stats().await {
            Ok(s) => s,
            Err(err) => {
                self.reply(ch, format!("Cache error: {err}")).await;
                return;
            }
        };
        let items = match self.core.cache.search(query.clone(), 12).await {
            Ok(list) => list,
            Err(err) => {
                self.reply(ch, format!("Cache search failed: {err}")).await;
                return;
            }
        };
        let mb = stats.total_bytes as f64 / (1024.0 * 1024.0);
        if items.is_empty() {
            let msg = match query {
                Some(q) => format!(
                    "No saved songs match '{q}' ({} songs cached, {mb:.1} MiB total).",
                    stats.track_count
                ),
                None => "Local song cache is empty.".to_string(),
            };
            self.reply(ch, msg).await;
            return;
        }
        let mut lines = Vec::with_capacity(items.len() + 2);
        lines.push(format!(
            "Saved songs ({} total, {mb:.1} MiB):",
            stats.track_count
        ));
        for t in items {
            let dur = t
                .duration_ms
                .map_or_else(|| "?:??".to_string(), format_timestamp);
            lines.push(format!("  [id:{}] {} [{dur}]", t.id, t.title));
        }
        lines.push("Queue any saved song with !local <id or keywords>.".to_string());
        self.reply(ch, lines.join("\n")).await;
    }

    async fn handle_add_local(&self, ch: ChannelId, query: String, requester: String) {
        let found = if let Ok(id) = query.trim().parse::<i64>() {
            self.core.cache.lookup_by_id(id).await.ok().flatten()
        } else {
            self.core
                .cache
                .search(Some(query.clone()), 1)
                .await
                .ok()
                .and_then(|mut v| v.pop())
        };
        let Some(cached) = found else {
            self.reply(ch, format!("No locally saved song matches '{query}'."))
                .await;
            return;
        };
        self.enqueue_one(ch, entry_from_cached(&cached, requester))
            .await;
    }

    async fn handle_add_url(&self, ch: ChannelId, url: String, requester: String) {
        let clean = match validate_media_url(&url) {
            Ok(u) => u,
            Err(err) => {
                self.reply(ch, format!("Invalid URL: {err}")).await;
                return;
            }
        };

        // Fast path: offline local cache hit without invoking yt-dlp at all!
        if let Ok(Some(cached)) = self.core.cache.lookup_by_url(clean.clone()).await {
            debug!(key = %cached.canonical_key, "local cache hit for !url");
            self.enqueue_one(ch, entry_from_cached(&cached, requester))
                .await;
            return;
        }

        // Resolve metadata via yt-dlp.
        let resolved = match self.core.resolver.resolve_url(&clean).await {
            Ok(r) => r,
            Err(err) => {
                self.reply(ch, format!("Could not load URL: {err}")).await;
                return;
            }
        };

        // Secondary cache hit (e.g. SoundCloud redirect or alias resolving to an already-saved ID).
        if let Ok(Some(cached)) = self
            .core
            .cache
            .lookup_by_key(resolved.canonical_key.clone())
            .await
        {
            let _ = self
                .core
                .cache
                .record_url_alias(clean, cached.canonical_key.clone())
                .await;
            self.enqueue_one(ch, entry_from_cached(&cached, requester))
                .await;
            return;
        }

        self.enqueue_one(ch, entry_from_resolved(resolved, Some(clean), requester))
            .await;
    }

    async fn handle_yplay(&self, ch: ChannelId, keywords: String, requester: String) {
        let resolved = match self.core.resolver.search_youtube(&keywords).await {
            Ok(r) => r,
            Err(err) => {
                self.reply(ch, format!("YouTube search failed: {err}"))
                    .await;
                return;
            }
        };

        if let Ok(Some(cached)) = self
            .core
            .cache
            .lookup_by_key(resolved.canonical_key.clone())
            .await
        {
            debug!(key = %cached.canonical_key, "local cache hit for !yplay");
            self.enqueue_one(ch, entry_from_cached(&cached, requester))
                .await;
            return;
        }

        self.enqueue_one(ch, entry_from_resolved(resolved, None, requester))
            .await;
    }

    async fn handle_add_playlist(
        &self,
        ch: ChannelId,
        url: String,
        offset: usize,
        requester: String,
    ) {
        let clean = match validate_media_url(&url) {
            Ok(u) => u,
            Err(err) => {
                self.reply(ch, format!("Invalid playlist URL: {err}")).await;
                return;
            }
        };

        let resolved = match self
            .core
            .resolver
            .resolve_playlist(&clean, offset, self.core.config.max_playlist_items)
            .await
        {
            Ok(p) => p,
            Err(err) => {
                self.reply(ch, format!("Could not load playlist: {err}"))
                    .await;
                return;
            }
        };

        let keys: Vec<String> = resolved
            .entries
            .iter()
            .map(|e| e.canonical_key.clone())
            .collect();
        let cached_map = self
            .core
            .cache
            .lookup_many_keys(keys)
            .await
            .unwrap_or_default();

        let mut cached_hits = 0usize;
        let entries: Vec<TrackEntry> = resolved
            .entries
            .into_iter()
            .map(|r| {
                if let Some(c) = cached_map.get(&r.canonical_key) {
                    cached_hits += 1;
                    entry_from_cached(c, requester.clone())
                } else {
                    entry_from_resolved(r, None, requester.clone())
                }
            })
            .collect();
        let count = entries.len();

        let (first_idx, auto_start) = {
            let mut st = self.core.state.lock().await;
            let first = st.playlist.extend(entries);
            let idle = st.status == PlaybackStatus::Stopped;
            if idle && let Some(idx) = first {
                let _ = st.playlist.select_one_based(idx + 1);
            }
            (first, idle)
        };

        let Some(first_idx) = first_idx else {
            self.reply(ch, "Playlist had no playable items.").await;
            return;
        };

        let pl_title = resolved
            .title
            .map(|t| format!(" from \"{t}\""))
            .unwrap_or_default();
        let offset_note = if offset > 1 {
            format!(" starting at #{offset}")
        } else {
            String::new()
        };
        let cache_note = if cached_hits > 0 {
            format!(" ({cached_hits} already saved locally)")
        } else {
            String::new()
        };
        self.reply(
            ch,
            format!(
                "Added {count} track{}{pl_title}{offset_note}{cache_note} (queue #{}-#{}).",
                if count == 1 { "" } else { "s" },
                first_idx + 1,
                first_idx + count,
            ),
        )
        .await;

        if auto_start {
            self.start_index(first_idx, ch, true).await;
        } else {
            self.maybe_prefetch_next().await;
        }
    }

    async fn enqueue_one(&self, ch: ChannelId, entry: TrackEntry) {
        let title = entry.title.clone();
        let dur = entry.display_duration();
        let is_saved = entry.is_cached();
        let (idx, auto_start) = {
            let mut st = self.core.state.lock().await;
            let idx = st.playlist.push(entry);
            let idle = st.status == PlaybackStatus::Stopped;
            if idle {
                let _ = st.playlist.select_one_based(idx + 1);
            }
            (idx, idle)
        };

        if auto_start {
            self.start_index(idx, ch, true).await;
        } else {
            let saved_tag = if is_saved { " [saved]" } else { "" };
            self.reply(
                ch,
                format!("Queued #{}: {title} [{dur}]{saved_tag}", idx + 1),
            )
            .await;
            self.maybe_prefetch_next().await;
        }
    }

    /// Start playing `index` (0-based), downloading into the local cache first if needed.
    fn start_index(&self, index: usize, ch: ChannelId, announce: bool) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            let (play_gen, entry, protected_keys) = {
                let mut st = self.core.state.lock().await;
                let Some(entry) = st.playlist.get(index).cloned() else {
                    st.status = PlaybackStatus::Stopped;
                    return;
                };
                let _ = st.playlist.select_one_based(index + 1);
                st.active_gen = st.active_gen.wrapping_add(1).max(1);
                st.status = PlaybackStatus::Loading;
                st.reply_channel = ch;
                let protected = st
                    .playlist
                    .items()
                    .iter()
                    .filter_map(|t| t.canonical_key.clone())
                    .collect::<Vec<_>>();
                (st.active_gen, entry, protected)
            };

            // Fast path: already saved locally!
            if let Some(local_path) = entry.local_path.clone().filter(|p| p.is_file()) {
                let need_gain = self.core.config.normalize_loudness && entry.gain_db.is_none();
                let need_thumb = self.core.config.thumbnails && entry.thumb_path.is_none();
                if need_gain || need_thumb {
                    let engine = self.clone();
                    tokio::spawn(async move {
                        let enriched = engine
                            .core
                            .downloader
                            .backfill_enrichment(&entry, need_gain, need_thumb)
                            .await;
                        let mut updated = entry;
                        if let Some(c) = enriched {
                            updated.gain_db = c.gain_db.or(updated.gain_db);
                            updated.thumb_path = c.thumb_path.or(updated.thumb_path);
                            let mut st = engine.core.state.lock().await;
                            if let Some(slot) = st.playlist.get_mut(index)
                                && slot.source_url == updated.source_url
                            {
                                slot.gain_db = updated.gain_db;
                                slot.thumb_path = updated.thumb_path.clone();
                            }
                        }
                        engine
                            .begin_streaming(
                                play_gen, index, updated, local_path, ch, announce, true,
                            )
                            .await;
                    });
                } else {
                    self.begin_streaming(play_gen, index, entry, local_path, ch, announce, true)
                        .await;
                }
                return;
            }

            // Download in a spawned task so chat commands (!skip, !stop, !volume, !queue) stay instant!
            let engine = self.clone();
            tokio::spawn(async move {
                match engine
                    .core
                    .downloader
                    .ensure_cached(&entry, protected_keys)
                    .await
                {
                    Ok(cached) => {
                        {
                            let mut st = engine.core.state.lock().await;
                            if let Some(slot) = st.playlist.get_mut(index)
                                && slot.source_url == entry.source_url
                            {
                                slot.local_path = Some(cached.file_path.clone());
                                slot.canonical_key = Some(cached.canonical_key.clone());
                                slot.thumb_path = cached.thumb_path.clone();
                                slot.gain_db = cached.gain_db;
                                if slot.duration_ms.is_none() {
                                    slot.duration_ms = cached.duration_ms;
                                }
                            }
                        }
                        let updated_entry = {
                            let st = engine.core.state.lock().await;
                            st.playlist.get(index).cloned().unwrap_or(entry)
                        };
                        engine
                            .begin_streaming(
                                play_gen,
                                index,
                                updated_entry,
                                cached.file_path,
                                ch,
                                announce,
                                false,
                            )
                            .await;
                    }
                    Err(err) => {
                        engine.on_track_error(play_gen, err).await;
                    }
                }
            });
        })
    }

    #[allow(clippy::too_many_arguments)]
    async fn begin_streaming(
        &self,
        play_gen: u64,
        index: usize,
        entry: TrackEntry,
        local_path: PathBuf,
        ch: ChannelId,
        announce: bool,
        from_cache: bool,
    ) {
        let still_current = {
            let mut st = self.core.state.lock().await;
            if st.active_gen != play_gen {
                false
            } else {
                st.status = PlaybackStatus::Playing;
                st.consecutive_errors = 0;
                true
            }
        };
        if !still_current {
            return;
        }

        if let Some(key) = entry.canonical_key.clone() {
            let _ = self.core.cache.record_play(key).await;
        }

        let gain_db = if self.core.config.normalize_loudness {
            entry.gain_db.unwrap_or(0.0)
        } else {
            0.0
        };
        self.bot
            .start_track_with_gain(play_gen, local_path, gain_db);

        if announce {
            let total = self.core.state.lock().await.playlist.len();
            let dur = entry.display_duration();
            let tag = if from_cache { " [saved]" } else { "" };
            let text = format!(
                "Playing (#{}/{total}): {} [{dur}]{tag}",
                index + 1,
                entry.title
            );
            self.reply_with_track_thumb(ch, &entry, text).await;
        }

        self.maybe_prefetch_next().await;
    }

    async fn on_track_finished(&self, track_id: u64) {
        let (next, ch) = {
            let mut st = self.core.state.lock().await;
            if st.active_gen != track_id {
                return;
            }
            st.consecutive_errors = 0;
            let next = st.playlist.advance_on_finish();
            if next.is_none() {
                st.status = PlaybackStatus::Stopped;
            }
            (next, st.reply_channel)
        };
        if let Some(idx) = next {
            self.start_index(idx, ch, true).await;
        }
    }

    async fn on_track_error(&self, track_id: u64, message: String) {
        let (ch, title, next_to_try, stop_due_to_limit) = {
            let mut st = self.core.state.lock().await;
            if st.active_gen != track_id {
                return;
            }
            let title = st
                .playlist
                .current_track()
                .map_or_else(|| "track".to_string(), |t| t.title.clone());
            st.consecutive_errors += 1;
            let ch = st.reply_channel;
            if st.consecutive_errors >= MAX_CONSECUTIVE_ERRORS {
                st.status = PlaybackStatus::Stopped;
                (ch, title, None, true)
            } else {
                let next = st.playlist.skip();
                if next.is_none() {
                    st.status = PlaybackStatus::Stopped;
                }
                (ch, title, next, false)
            }
        };

        warn!(error = %message, %title, "music track playback failed");
        if ch != 0 {
            if stop_due_to_limit {
                self.reply(
                    ch,
                    format!(
                        "Failed to play '{title}': {message}. Stopping after {MAX_CONSECUTIVE_ERRORS} errors."
                    ),
                )
                .await;
            } else {
                self.reply(ch, format!("Skipped '{title}' (error: {message})."))
                    .await;
            }
        }
        if let Some(idx) = next_to_try {
            self.start_index(idx, ch, true).await;
        }
    }

    /// Silently pre-download the next track in the playlist so transitions have zero buffering gap.
    async fn maybe_prefetch_next(&self) {
        if !self.core.config.prefetch_next {
            return;
        }
        let next = {
            let st = self.core.state.lock().await;
            let Some(idx) = st.playlist.peek_next_index() else {
                return;
            };
            let Some(entry) = st.playlist.get(idx).cloned() else {
                return;
            };
            if entry.is_cached() {
                return;
            }
            let protected = st
                .playlist
                .items()
                .iter()
                .filter_map(|t| t.canonical_key.clone())
                .collect::<Vec<_>>();
            (idx, entry, protected)
        };
        let engine = self.clone();
        tokio::spawn(async move {
            let (idx, entry, protected) = next;
            if let Ok(cached) = engine
                .core
                .downloader
                .ensure_cached(&entry, protected)
                .await
            {
                let mut st = engine.core.state.lock().await;
                if let Some(slot) = st.playlist.get_mut(idx)
                    && slot.source_url == entry.source_url
                {
                    slot.local_path = Some(cached.file_path);
                    slot.canonical_key = Some(cached.canonical_key);
                    slot.thumb_path = cached.thumb_path;
                    slot.gain_db = cached.gain_db;
                    if slot.duration_ms.is_none() {
                        slot.duration_ms = cached.duration_ms;
                    }
                }
            }
        });
    }
}

fn entry_from_cached(cached: &CachedTrack, requested_by: String) -> TrackEntry {
    TrackEntry {
        canonical_key: Some(cached.canonical_key.clone()),
        source_url: cached.source_url.clone(),
        requested_url: None,
        title: cached.title.clone(),
        uploader: cached.uploader.clone(),
        duration_ms: cached.duration_ms,
        local_path: Some(cached.file_path.clone()),
        thumb_path: cached.thumb_path.clone(),
        gain_db: cached.gain_db,
        requested_by,
    }
}

fn entry_from_resolved(
    resolved: ResolvedTrack,
    requested_url: Option<String>,
    requested_by: String,
) -> TrackEntry {
    TrackEntry {
        canonical_key: Some(resolved.canonical_key),
        source_url: resolved.source_url,
        requested_url,
        title: resolved.title,
        uploader: resolved.uploader,
        duration_ms: resolved.duration_ms,
        local_path: None,
        thumb_path: None,
        gain_db: None,
        requested_by,
    }
}
