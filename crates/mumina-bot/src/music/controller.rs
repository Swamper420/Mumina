//! Async controller wiring `Bot`, `Playlist`, `AsyncMusicCache`, `TrackDownloader`, and chat
//! command handling.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::Instant;

use tokio::sync::Mutex;
use tracing::warn;

use crate::music::commands::{RepeatMode, parse_music_command};
use crate::music::downloader::{AsyncMusicCache, TrackDownloader};
use crate::music::manager::Manager;
use crate::music::playlist::{PlaybackStatus, Playlist, TrackEntry};
use crate::music::thumb::PreviewThumbCache;
use crate::music::ytdlp::MediaResolver;
use crate::{Bot, BotEvent, ChannelId};

mod additions;
mod artists;
mod commands;
mod manage;
mod panel;
mod panel_publish;
mod panel_queries;
mod panel_search;
mod playback;
use playback::{entry_from_cached, is_slow};
mod queue_store;
mod song_file;
mod tool_check;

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
            max_playlist_items: crate::music::MAX_SONGS,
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
    config: std::sync::RwLock<Arc<MusicEngineConfig>>,
    /// What a SuperUser can change from the app, if anything.
    manager: Option<Arc<Manager>>,
    cache: AsyncMusicCache,
    resolver: Arc<dyn MediaResolver>,
    downloader: TrackDownloader,
    state: Mutex<PlaybackState>,
    preview_thumbs: Mutex<PreviewThumbCache>,
    /// The queue as last written to the database.
    stored_queue: Mutex<queue_store::Mark>,
    /// Whether `yt-dlp` is fit for use.
    tool: Mutex<tool_check::ToolState>,
    /// One update of `yt-dlp` at a time.
    updating_tool: Mutex<()>,
    /// Additions waiting for an answer about duplicates.
    held: Mutex<additions::HeldAdditions>,
    http: reqwest::Client,
}

impl MusicBotCore {
    /// Create a music bot core and restore the volume, repeat mode and queue from `cache`.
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
        queue_store::restore(&cache, &mut playlist).await;
        let stored_queue = Mutex::new(queue_store::Mark::of(&playlist));
        let downloader = TrackDownloader::new(cache.clone(), Arc::clone(&resolver));
        mumina_session::install_tls_crypto_provider();
        let http = reqwest::Client::builder()
            .user_agent(concat!("mumina-music-bot/", env!("CARGO_PKG_VERSION")))
            .build()
            .unwrap_or_default();

        Self {
            config: std::sync::RwLock::new(Arc::new(config)),
            manager: None,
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
            stored_queue,
            tool: Mutex::default(),
            updating_tool: Mutex::default(),
            held: Mutex::default(),
            http,
        }
    }

    /// Let SuperUsers change this bot from the app, and follow what they saved before.
    #[must_use]
    pub fn with_manager(mut self, manager: Arc<Manager>) -> Self {
        self.change_config(|config| config.follow(&manager.settings()));
        self.resolver.use_tool(manager.tool());
        self.resolver.use_cookies(manager.cookies());
        self.manager = Some(manager);
        self
    }

    fn config(&self) -> Arc<MusicEngineConfig> {
        let config = self.config.read();
        Arc::clone(&config.unwrap_or_else(std::sync::PoisonError::into_inner))
    }

    fn change_config(&self, change: impl FnOnce(&mut MusicEngineConfig)) {
        let mut config = self
            .config
            .write()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        change(Arc::make_mut(&mut config));
    }

    /// Songs that must stay on the disk because they are in the queue.
    async fn songs_in_queue(&self) -> Vec<String> {
        let state = self.state.lock().await;
        let songs = state.playlist.items().iter();
        songs.filter_map(|t| t.canonical_key.clone()).collect()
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
        queue_store::spawn_saver(Arc::clone(self), Arc::downgrade(&panel));
        tool_check::spawn_watch(Arc::clone(self), Arc::downgrade(&panel));
        artists::spawn_watch(Arc::clone(self), Arc::downgrade(&panel));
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
                if msg.sender_pubkey == self.bot.account_id() {
                    return;
                }
                match parse_music_command(&self.core.config().prefix, &msg.body) {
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
        if !self.core.config().thumbnails {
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
        if !self.core.config().autostop_when_empty {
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
}
