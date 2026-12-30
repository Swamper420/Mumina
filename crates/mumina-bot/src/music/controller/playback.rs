//! Track resolution, queue playback, streaming, and next-track pre-fetching.

use std::path::PathBuf;
use std::time::Instant;

use tracing::{debug, warn};

use crate::ChannelId;
use crate::music::cache::CachedTrack;
use crate::music::commands::MusicCommand;
use crate::music::library::SavedSong;
use crate::music::playlist::{PlaybackStatus, TrackEntry};
use crate::music::ytdlp::{BoxFuture, ResolvedTrack, validate_media_url};

const MAX_CONSECUTIVE_ERRORS: usize = 5;

use super::{MusicBotEngine, Origin};

impl MusicBotEngine {
    /// One song from a link: offline cache hit first, else `yt-dlp` metadata.
    pub(super) async fn resolve_link(
        &self,
        url: &str,
        requester: String,
    ) -> Result<TrackEntry, String> {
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

    /// The best song for `keywords` on YouTube Music.
    pub(super) async fn resolve_song_search(
        &self,
        keywords: &str,
        requester: String,
    ) -> Result<TrackEntry, String> {
        let found = self.core.resolver.search_songs(keywords, 1).await;
        let song = found
            .map_err(|err| format!("YouTube Music search failed: {err}"))?
            .into_iter()
            .next()
            .ok_or_else(|| format!("No song found for '{keywords}'."))?;
        Ok(self.entry_for_match(song, requester).await)
    }

    /// The best YouTube match for `keywords`.
    pub(super) async fn resolve_video_search(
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
        Ok(self.entry_for_match(resolved, requester).await)
    }

    async fn entry_for_match(&self, resolved: ResolvedTrack, requester: String) -> TrackEntry {
        if let Ok(Some(cached)) = self
            .core
            .cache
            .lookup_by_key(resolved.canonical_key.clone())
            .await
        {
            debug!(key = %cached.canonical_key, "local cache hit for a search");
            return entry_from_cached(&cached, requester);
        }
        entry_from_resolved(resolved, None, requester)
    }

    /// Every song of a playlist link (from 1-based `offset`), using saved copies where possible.
    pub(super) async fn resolve_playlist_link(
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
            .resolve_playlist(&clean, offset, self.core.config().max_playlist_items)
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

    pub(super) async fn enqueue_one(&self, to: &Origin, entry: TrackEntry) {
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
    pub(super) fn start_index(
        &self,
        index: usize,
        ch: ChannelId,
        announce: bool,
    ) -> BoxFuture<'_, ()> {
        self.start_checked(index, ch, announce, None)
    }
    pub(super) fn start_checked(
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
                let need_gain = self.core.config().normalize_loudness && entry.gain_db.is_none();
                let need_thumb = self.core.config().thumbnails && entry.thumb_path.is_none();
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
    pub(super) async fn begin_streaming(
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

        let gain_db = if self.core.config().normalize_loudness {
            entry.gain_db.unwrap_or(0.0)
        } else {
            0.0
        };
        self.bot
            .start_track_with_gain(play_gen, local_path, gain_db);

        self.poke_panel();
        if announce && self.core.config().announce_tracks {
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

    pub(super) async fn on_track_finished(&self, track_id: u64) {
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

    pub(super) async fn on_track_error(&self, track_id: u64, message: String) {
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
    pub(super) async fn maybe_prefetch_next(&self) {
        if !self.core.config().prefetch_next {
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
pub(super) struct ResolvedLinkPlaylist {
    pub(super) title: Option<String>,
    pub(super) entries: Vec<TrackEntry>,
    pub(super) cached_hits: usize,
}

/// Commands that may wait on the network (`yt-dlp`) before answering.
pub(super) fn is_slow(cmd: &MusicCommand) -> bool {
    matches!(
        cmd,
        MusicCommand::AddUrl(_)
            | MusicCommand::AddPlaylist { .. }
            | MusicCommand::PlaySong(_)
            | MusicCommand::YoutubePlay(_)
    )
}

pub(super) fn entry_from_cached(cached: &CachedTrack, requested_by: String) -> TrackEntry {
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

pub(super) fn entry_from_resolved(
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
