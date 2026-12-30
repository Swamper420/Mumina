//! Chat and panel command handlers for `MusicBotEngine`.

use crate::commands::format_timestamp;
use crate::music::MAX_SONGS;
use crate::music::commands::{MUSIC_HELP_TEXT, MusicCommand, RepeatMode};
use crate::music::playlist::{ClearScope, PlaybackStatus, TrackEntry};

const QUEUE_PAGE_SIZE: usize = 15;

use super::{MusicBotEngine, Origin, entry_from_cached};

impl MusicBotEngine {
    /// Run one command; replies go to `to`. Slow commands (links, searches, playlists) resolve
    /// before returning, so callers that must stay responsive spawn them (see [`is_slow`]).
    pub(super) async fn run_command(&self, cmd: MusicCommand, to: Origin, requester: String) {
        if let Origin::Chat(ch) = to {
            let mut st = self.core.state.lock().await;
            st.reply_channel = ch;
        }
        let to = &to;
        match cmd {
            MusicCommand::Help => {
                let text = MUSIC_HELP_TEXT.replace("{p}", &self.core.config().prefix);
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
            MusicCommand::PlaySong(keywords) => {
                let found = self.resolve_song_search(&keywords, requester).await;
                self.enqueue_found(to, found).await;
            }
            MusicCommand::YoutubePlay(keywords) => {
                let found = self.resolve_video_search(&keywords, requester).await;
                self.enqueue_found(to, found).await;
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
                    format!("{} [bot]", p.display_name)
                } else {
                    p.display_name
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
            st.playlist.clear_scope(ClearScope::All);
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
        let found = self.resolve_link(&url, requester).await;
        self.enqueue_found(to, found).await;
    }

    async fn enqueue_found(&self, to: &Origin, found: Result<TrackEntry, String>) {
        match found {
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
            if st.playlist.len() + count > MAX_SONGS {
                drop(st);
                self.respond(to, format!("The queue is full ({MAX_SONGS} songs)."))
                    .await;
                return;
            }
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
}
