//! Async controller wiring `Bot`, `Playlist`, `AsyncMusicCache`, `TrackDownloader`, and chat
//! command handling.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

use tokio::sync::Mutex;
use tracing::{debug, warn};

use crate::commands::format_timestamp;
use crate::music::cache::CachedTrack;
use crate::music::commands::{MUSIC_HELP_TEXT, MusicCommand, RepeatMode, parse_music_command};
use crate::music::downloader::{AsyncMusicCache, TrackDownloader};
use crate::music::library::SavedSong;
use crate::music::playlist::{PlaybackStatus, Playlist, TrackEntry};
use crate::music::thumb::PreviewThumbCache;
use crate::music::ytdlp::{BoxFuture, MediaResolver, ResolvedTrack, validate_media_url};
use crate::{Bot, BotEvent, ChannelId};

mod panel;
mod song_file;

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
    /// Post a chat message (with cover art) whenever a song starts.
    pub announce_tracks: bool,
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
            announce_tracks: true,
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
    /// Latest notable event (a failed track ...) for the player panel, and when it happened.
    notice: Option<(String, Instant)>,
}

/// Where a command came from, and so where its replies go.
#[derive(Clone)]
enum Origin {
    /// A chat command: replies go to this channel's chat.
    Chat(ChannelId),
    /// A player panel request: replies are collected and become the request's answer.
    Panel(Arc<std::sync::Mutex<Vec<String>>>),
}

/// Persistent core state of a music bot that survives server reconnects.
pub struct MusicBotCore {
    config: MusicEngineConfig,
    cache: AsyncMusicCache,
    resolver: Arc<dyn MediaResolver>,
    downloader: TrackDownloader,
    state: Mutex<PlaybackState>,
    preview_thumbs: Mutex<PreviewThumbCache>,
    http: reqwest::Client,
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
        mumina_client_core::install_tls_crypto_provider();
        let http = reqwest::Client::builder()
            .user_agent(concat!("mumina-music-bot/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default();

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
                notice: None,
            }),
            preview_thumbs: Mutex::new(PreviewThumbCache::default()),
            http,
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
        let panel = Arc::new(panel::PanelPublisher::spawn(
            Arc::clone(self),
            Arc::downgrade(&bot),
        ));
        MusicBotEngine {
            core: Arc::clone(self),
            bot,
            uploaded_thumbs: Arc::new(Mutex::new(HashMap::new())),
            panel,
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
    /// Publishes the player panel; stops when the last engine clone is dropped.
    panel: Arc<panel::PanelPublisher>,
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
                    Some(Ok(cmd)) => {
                        let to = Origin::Chat(msg.channel_id);
                        let requester = msg.sender_nickname;
                        if is_slow(&cmd) {
                            // Resolving can take seconds; keep !skip, !stop ... instant meanwhile.
                            let engine = self.clone();
                            tokio::spawn(async move {
                                engine.run_command(cmd, to, requester).await;
                                engine.poke_panel();
                            });
                        } else {
                            self.run_command(cmd, to, requester).await;
                        }
                        self.poke_panel();
                    }
                    Some(Err(usage)) => self.reply(msg.channel_id, usage).await,
                    None => {}
                }
            }
            BotEvent::PeerLeft { .. } | BotEvent::PeerUpdated(_) => {
                self.check_empty_channel_autostop().await;
            }
            BotEvent::TrackFinished { track_id } => {
                self.on_track_finished(track_id).await;
                self.poke_panel();
            }
            BotEvent::TrackError { track_id, message } => {
                self.on_track_error(track_id, message).await;
                self.poke_panel();
            }
            BotEvent::PanelRequest(request) => self.on_panel_request(request).await,
            BotEvent::Error(message) => {
                warn!(%message, "server refused a music-bot request");
            }
            _ => {}
        }
    }

    /// Publish the player panel now instead of at the next tick.
    fn poke_panel(&self) {
        self.panel.poke();
    }

    async fn reply(&self, channel_id: ChannelId, text: impl Into<String>) {
        if channel_id == 0 {
            return;
        }
        if let Err(err) = self.bot.send_message_to(channel_id, text).await {
            warn!(error = %err, "could not send music-bot reply");
        }
    }

    /// Answer a command where it came from: its chat channel, or the panel request's reply.
    async fn respond(&self, to: &Origin, text: impl Into<String>) {
        match to {
            Origin::Chat(ch) => self.reply(*ch, text).await,
            Origin::Panel(replies) => replies
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push(text.into()),
        }
    }

    /// Chat channel for "Playing ..." announcements of a command from `to`: its own channel for
    /// chat commands; panel requests keep announcing where chat commands last came from.
    async fn announce_channel(&self, to: &Origin) -> ChannelId {
        match to {
            Origin::Chat(ch) => *ch,
            Origin::Panel(_) => self.core.state.lock().await.reply_channel,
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
                st.notice = Some((
                    "Everyone left the channel, so playback stopped.".into(),
                    Instant::now(),
                ));
                true
            } else {
                false
            }
        };
        if stopped {
            self.poke_panel();
            self.bot.stop_speaking();
            self.reply(my_ch, "Everyone left the channel — stopped playback.")
                .await;
        }
    }

    /// Run one command; replies go to `to`. Slow commands (links, searches, playlists) resolve
    /// before returning, so callers that must stay responsive spawn them (see [`is_slow`]).
    async fn run_command(&self, cmd: MusicCommand, to: Origin, requester: String) {
        if let Origin::Chat(ch) = to {
            let mut st = self.core.state.lock().await;
            st.reply_channel = ch;
        }
        let to = &to;
        match cmd {
            MusicCommand::Help => {
                let text = MUSIC_HELP_TEXT.replace("{p}", &self.core.config.prefix);
                self.respond(to, text).await;
            }
            MusicCommand::Ping => self.respond(to, "pong").await,
            MusicCommand::Who => self.handle_who(to).await,
            MusicCommand::Pause => self.handle_pause(to).await,
            MusicCommand::Stop => self.handle_stop(to).await,
            MusicCommand::Play(num) => self.handle_play(to, num).await,
            MusicCommand::Skip => self.handle_skip(to).await,
            MusicCommand::Previous => self.handle_previous(to).await,
            MusicCommand::Volume(vol) => self.handle_volume(to, vol).await,
            MusicCommand::Now => self.handle_now(to).await,
            MusicCommand::Queue { page } => self.handle_queue(to, page).await,
            MusicCommand::Seek(target) => self.handle_seek(to, target).await,
            MusicCommand::Remove(num) => self.handle_remove(to, num).await,
            MusicCommand::Clear => self.handle_clear(to).await,
            MusicCommand::Shuffle => self.handle_shuffle(to).await,
            MusicCommand::Repeat(mode) => self.handle_repeat(to, mode).await,
            MusicCommand::Saved(query) => self.handle_saved(to, query).await,
            MusicCommand::AddLocal(query) => {
                self.handle_add_local(to, query, requester).await;
            }
            MusicCommand::AddUrl(url) => self.handle_add_url(to, url, requester).await,
            MusicCommand::AddPlaylist { url, offset } => {
                self.handle_add_playlist(to, url, offset, requester).await;
            }
            MusicCommand::YoutubePlay(keywords) => {
                self.handle_yplay(to, keywords, requester).await;
            }
        }
    }

    async fn handle_who(&self, to: &Origin) {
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
        self.respond(to, format!("In this channel: {}", names.join(", ")))
            .await;
    }

    async fn handle_pause(&self, to: &Origin) {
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
        self.respond(to, msg).await;
    }

    async fn handle_stop(&self, to: &Origin) {
        {
            let mut st = self.core.state.lock().await;
            st.active_gen = st.active_gen.wrapping_add(1);
            st.status = PlaybackStatus::Stopped;
            st.consecutive_errors = 0;
        }
        self.bot.stop_speaking();
        self.respond(to, "Stopped playback.").await;
    }

    async fn handle_play(&self, to: &Origin, num: Option<usize>) {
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
            Action::Reply(text) => self.respond(to, text).await,
            Action::StartIndex(idx) => {
                self.start_index(idx, self.announce_channel(to).await, true)
                    .await
            }
        }
    }

    async fn handle_skip(&self, to: &Origin) {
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
            Some(idx) => {
                self.start_index(idx, self.announce_channel(to).await, true)
                    .await
            }
            None => {
                self.bot.stop_speaking();
                self.respond(to, "Reached end of playlist.").await;
            }
        }
    }

    async fn handle_previous(&self, to: &Origin) {
        let prev = {
            let mut st = self.core.state.lock().await;
            st.playlist.previous()
        };
        match prev {
            Some(idx) => {
                self.start_index(idx, self.announce_channel(to).await, true)
                    .await
            }
            None => self.respond(to, "Playlist is empty.").await,
        }
    }

    async fn handle_volume(&self, to: &Origin, new_vol: Option<u8>) {
        match new_vol {
            None => {
                let vol = self.core.state.lock().await.volume_pct;
                self.respond(to, format!("Volume: {vol}%")).await;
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
                self.respond(to, format!("Volume set to {clamped}%.")).await;
            }
        }
    }

    async fn handle_now(&self, to: &Origin) {
        let elapsed_ms = self.bot.playback_position().as_millis() as u64;
        let (text, current_entry) = {
            let st = self.core.state.lock().await;
            let text = st
                .playlist
                .format_now_playing(st.status, elapsed_ms, st.volume_pct);
            (text, st.playlist.current_track().cloned())
        };
        match (to, current_entry) {
            (Origin::Chat(ch), Some(entry)) => self.reply_with_track_thumb(*ch, &entry, text).await,
            _ => self.respond(to, text).await,
        }
    }

    async fn handle_queue(&self, to: &Origin, page: Option<usize>) {
        let text = {
            let st = self.core.state.lock().await;
            st.playlist.format_queue(st.status, page, QUEUE_PAGE_SIZE)
        };
        self.respond(to, text).await;
    }

    async fn handle_seek(&self, to: &Origin, target: crate::commands::SeekTarget) {
        let elapsed_ms = self.bot.playback_position().as_millis() as u64;
        let active = {
            let st = self.core.state.lock().await;
            matches!(st.status, PlaybackStatus::Playing | PlaybackStatus::Paused)
        };
        if !active {
            self.respond(to, "Nothing is playing right now.").await;
            return;
        }
        let dest_ms = target.resolve(elapsed_ms);
        self.bot.seek_playback(dest_ms);
        self.respond(to, format!("Seeking to {}.", format_timestamp(dest_ms)))
            .await;
    }

    async fn handle_remove(&self, to: &Origin, num: usize) {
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
            Err(msg) => self.respond(to, msg).await,
            Ok((title, next_to_play, stop_now)) => {
                self.respond(to, format!("Removed #{num}: {title}")).await;
                if let Some(idx) = next_to_play {
                    self.start_index(idx, self.announce_channel(to).await, true)
                        .await;
                } else if stop_now {
                    self.bot.stop_speaking();
                }
            }
        }
    }

    async fn handle_clear(&self, to: &Origin) {
        {
            let mut st = self.core.state.lock().await;
            st.active_gen = st.active_gen.wrapping_add(1);
            st.status = PlaybackStatus::Stopped;
            st.playlist.clear();
            st.consecutive_errors = 0;
        }
        self.bot.stop_speaking();
        self.respond(to, "Cleared playlist and stopped playback.")
            .await;
    }

    async fn handle_shuffle(&self, to: &Origin) {
        let count = {
            let mut st = self.core.state.lock().await;
            st.playlist.shuffle_upcoming()
        };
        if count == 0 {
            self.respond(to, "No upcoming tracks to shuffle.").await;
        } else {
            self.respond(to, format!("Shuffled {count} upcoming tracks."))
                .await;
            self.maybe_prefetch_next().await;
        }
    }

    async fn handle_repeat(&self, to: &Origin, mode: Option<RepeatMode>) {
        match mode {
            None => {
                let current = self.core.state.lock().await.playlist.repeat();
                self.respond(to, format!("Repeat mode: {}", current.as_str()))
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
                self.respond(to, format!("Repeat mode set to {}.", new_mode.as_str()))
                    .await;
            }
        }
    }

    async fn handle_saved(&self, to: &Origin, query: Option<String>) {
        let stats = match self.core.cache.stats().await {
            Ok(s) => s,
            Err(err) => {
                self.respond(to, format!("Cache error: {err}")).await;
                return;
            }
        };
        let items = match self.core.cache.search(query.clone(), 12).await {
            Ok(list) => list,
            Err(err) => {
                self.respond(to, format!("Cache search failed: {err}"))
                    .await;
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
            self.respond(to, msg).await;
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
        self.respond(to, lines.join("\n")).await;
    }

    async fn handle_add_local(&self, to: &Origin, query: String, requester: String) {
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
            self.respond(to, format!("No locally saved song matches '{query}'."))
                .await;
            return;
        };
        self.enqueue_one(to, entry_from_cached(&cached, requester))
            .await;
    }

    async fn handle_add_url(&self, to: &Origin, url: String, requester: String) {
        match self.resolve_link(&url, requester).await {
            Ok(entry) => self.enqueue_one(to, entry).await,
            Err(msg) => self.respond(to, msg).await,
        }
    }

    async fn handle_yplay(&self, to: &Origin, keywords: String, requester: String) {
        match self.resolve_search(&keywords, requester).await {
            Ok(entry) => self.enqueue_one(to, entry).await,
            Err(msg) => self.respond(to, msg).await,
        }
    }

    async fn handle_add_playlist(
        &self,
        to: &Origin,
        url: String,
        offset: usize,
        requester: String,
    ) {
        let resolved = match self.resolve_playlist_link(&url, offset, requester).await {
            Ok(r) => r,
            Err(msg) => {
                self.respond(to, msg).await;
                return;
            }
        };
        let count = resolved.entries.len();
        let (first_idx, auto_start) = {
            let mut st = self.core.state.lock().await;
            let first = st.playlist.extend(resolved.entries);
            let idle = st.status == PlaybackStatus::Stopped;
            if idle && let Some(idx) = first {
                let _ = st.playlist.select_one_based(idx + 1);
            }
            (first, idle)
        };
        let Some(first_idx) = first_idx else {
            self.respond(to, "Playlist had no playable items.").await;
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
        let cache_note = if resolved.cached_hits > 0 {
            format!(" ({} already saved locally)", resolved.cached_hits)
        } else {
            String::new()
        };
        self.respond(
            to,
            format!(
                "Added {count} track{}{pl_title}{offset_note}{cache_note} (queue #{}-#{}).",
                if count == 1 { "" } else { "s" },
                first_idx + 1,
                first_idx + count,
            ),
        )
        .await;

        if auto_start {
            self.start_index(first_idx, self.announce_channel(to).await, true)
                .await;
        } else {
            self.maybe_prefetch_next().await;
        }
    }

    /// One song from a link: offline cache hit first, else `yt-dlp` metadata.
    async fn resolve_link(&self, url: &str, requester: String) -> Result<TrackEntry, String> {
        let clean = validate_media_url(url).map_err(|err| format!("Invalid URL: {err}"))?;

        // Fast path: offline local cache hit without invoking yt-dlp at all!
        if let Ok(Some(cached)) = self.core.cache.lookup_by_url(clean.clone()).await {
            debug!(key = %cached.canonical_key, "local cache hit for a link");
            return Ok(entry_from_cached(&cached, requester));
        }

        let resolved = self
            .core
            .resolver
            .resolve_url(&clean)
            .await
            .map_err(|err| format!("Could not load URL: {err}"))?;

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
            return Ok(entry_from_cached(&cached, requester));
        }
        Ok(entry_from_resolved(resolved, Some(clean), requester))
    }

    /// The best YouTube match for `keywords`.
    async fn resolve_search(
        &self,
        keywords: &str,
        requester: String,
    ) -> Result<TrackEntry, String> {
        let resolved = self
            .core
            .resolver
            .search_youtube(keywords)
            .await
            .map_err(|err| format!("YouTube search failed: {err}"))?;
        if let Ok(Some(cached)) = self
            .core
            .cache
            .lookup_by_key(resolved.canonical_key.clone())
            .await
        {
            debug!(key = %cached.canonical_key, "local cache hit for a search");
            return Ok(entry_from_cached(&cached, requester));
        }
        Ok(entry_from_resolved(resolved, None, requester))
    }

    /// Every song of a playlist link (from 1-based `offset`), using saved copies where possible.
    async fn resolve_playlist_link(
        &self,
        url: &str,
        offset: usize,
        requester: String,
    ) -> Result<ResolvedLinkPlaylist, String> {
        let clean =
            validate_media_url(url).map_err(|err| format!("Invalid playlist URL: {err}"))?;
        let resolved = self
            .core
            .resolver
            .resolve_playlist(&clean, offset, self.core.config.max_playlist_items)
            .await
            .map_err(|err| format!("Could not load playlist: {err}"))?;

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
        let entries = resolved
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
        Ok(ResolvedLinkPlaylist {
            title: resolved.title,
            entries,
            cached_hits,
        })
    }

    async fn enqueue_one(&self, to: &Origin, entry: TrackEntry) {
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
            self.start_index(idx, self.announce_channel(to).await, true)
                .await;
        } else {
            let saved_tag = if is_saved { " [saved]" } else { "" };
            self.respond(
                to,
                format!("Queued #{}: {title} [{dur}]{saved_tag}", idx + 1),
            )
            .await;
            self.maybe_prefetch_next().await;
        }
    }

    /// Start playing `index` (0-based), downloading into the local cache first if needed.
    fn start_index(&self, index: usize, ch: ChannelId, announce: bool) -> BoxFuture<'_, ()> {
        self.start_checked(index, ch, announce, None)
    }
    fn start_checked(
        &self,
        index: usize,
        ch: ChannelId,
        announce: bool,
        entry_id: Option<u64>,
    ) -> BoxFuture<'_, ()> {
        Box::pin(async move {
            let (play_gen, entry, protected_keys) = {
                let mut st = self.core.state.lock().await;
                let index = if let Some(id) = entry_id {
                    let Some(idx) = st.playlist.locate(id) else {
                        return;
                    };
                    idx
                } else {
                    index
                };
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
        if let Err(err) = self
            .core
            .cache
            .record_history(SavedSong::from_entry(&entry), entry.requested_by.clone())
            .await
        {
            warn!(error = %err, "could not record the play history");
        }

        let gain_db = if self.core.config.normalize_loudness {
            entry.gain_db.unwrap_or(0.0)
        } else {
            0.0
        };
        self.bot
            .start_track_with_gain(play_gen, local_path, gain_db);

        self.poke_panel();
        if announce && self.core.config.announce_tracks {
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
            st.notice = Some((
                format!("Could not play \"{title}\": {message}"),
                Instant::now(),
            ));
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

/// Songs of a playlist link, ready to queue.
struct ResolvedLinkPlaylist {
    title: Option<String>,
    entries: Vec<TrackEntry>,
    cached_hits: usize,
}

/// Commands that may wait on the network (`yt-dlp`) before answering.
fn is_slow(cmd: &MusicCommand) -> bool {
    matches!(
        cmd,
        MusicCommand::AddUrl(_) | MusicCommand::AddPlaylist { .. } | MusicCommand::YoutubePlay(_)
    )
}

fn entry_from_cached(cached: &CachedTrack, requested_by: String) -> TrackEntry {
    TrackEntry {
        entry_id: 0,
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
        entry_id: 0,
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
