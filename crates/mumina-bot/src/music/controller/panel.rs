//! The music player panel: publish the player state for clients (a now-playing bar, queue,
//! history, library and saved playlists in the desktop app) and answer their requests.
//!
//! Transport requests reuse the chat command handlers, so `!skip` and the Skip button behave
//! the same; their text replies become the request's answer instead of chat messages.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use mumina_client_core::IncomingPanelRequest;
use mumina_protocol::{
    BotPanel, BotPanelRequest, BotPanelResponse, MAX_ARTIST_RELEASES, MAX_CHANNEL_RESULTS,
    MAX_PANEL_PAGE, MAX_PANEL_QUEUE, MAX_SEARCH_RESULTS, MusicChannel, MusicHistoryEntry,
    MusicLibraryEntry, MusicLibrarySort, MusicPanel, MusicPlacement, MusicPlaylistItem,
    MusicPlaylistSummary, MusicRelease, MusicRepeat, MusicRequest, MusicResponse, MusicSource,
    MusicStatus, MusicTrack, clip_chars, clip_panel_text,
};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tracing::{debug, warn};

use super::{MusicBotCore, MusicBotEngine, Origin, entry_from_cached};
use crate::commands::SeekTarget;
use crate::music::cache::{CacheStats, CachedTrack};
use crate::music::commands::{MusicCommand, RepeatMode};
use crate::music::library::{LibraryRow, MAX_PLAYLIST_ITEMS, SavedSong};
use crate::music::playlist::{PlaybackStatus, TrackEntry};
use crate::music::thumb::{MAX_THUMBNAIL_PX, decode_and_scale_to_jpeg, fetch_preview_thumbnail};
use crate::{Bot, BotError};

/// How often the publisher looks for changes it was not told about.
const PUBLISH_TICK: Duration = Duration::from_millis(500);
/// Republish an unchanged panel this often anyway (corrects slow position drift).
const REFRESH_EVERY: Duration = Duration::from_secs(30);
/// Republish when the real position differs this much from the published one (a seek ...).
const DRIFT_MS: u64 = 1_500;
/// How long a notice stays on the panel.
const NOTICE_TTL: Duration = Duration::from_secs(60);
/// How often the library size is counted again.
const LIBRARY_COUNT_EVERY: Duration = Duration::from_secs(15);
/// Wait after a failed publish.
const PUBLISH_RETRY: Duration = Duration::from_secs(30);
/// Songs the queue may hold.
const MAX_QUEUE: usize = 2_000;

/// Background task that keeps the bot's published panel current.
pub(super) struct PanelPublisher {
    poke: Arc<Notify>,
    task: JoinHandle<()>,
}

impl Drop for PanelPublisher {
    fn drop(&mut self) {
        self.task.abort();
    }
}

impl PanelPublisher {
    /// Holds the bot weakly, so dropping the bot (on shutdown or reconnect) ends the task.
    pub(super) fn spawn(core: Arc<MusicBotCore>, bot: Weak<Bot>) -> Self {
        let poke = Arc::new(Notify::new());
        let task = tokio::spawn(run_publisher(core, bot, Arc::clone(&poke)));
        Self { poke, task }
    }

    pub(super) fn poke(&self) {
        self.poke.notify_one();
    }
}

async fn run_publisher(core: Arc<MusicBotCore>, bot: Weak<Bot>, poke: Arc<Notify>) {
    let mut last: Option<(MusicPanel, Instant)> = None;
    let mut library: Option<(CacheStats, Instant)> = None;
    let mut retry_at: Option<Instant> = None;
    let mut warned = false;
    loop {
        tokio::select! {
            () = poke.notified() => {}
            () = tokio::time::sleep(PUBLISH_TICK) => {}
        }
        let Some(bot) = bot.upgrade() else {
            break;
        };
        if retry_at.is_some_and(|t| Instant::now() < t) {
            continue;
        }
        let stats = match library {
            Some((stats, at)) if at.elapsed() < LIBRARY_COUNT_EVERY => stats,
            _ => {
                let stats = core.cache.stats().await.unwrap_or_default();
                library = Some((stats, Instant::now()));
                stats
            }
        };
        let panel = build_panel(&core, &bot, stats).await;
        if !needs_publish(last.as_ref(), &panel) {
            continue;
        }
        match bot.publish_panel(BotPanel::Music(panel.clone())).await {
            Ok(()) => {
                last = Some((panel, Instant::now()));
                retry_at = None;
                warned = false;
            }
            Err(err) => {
                if !warned {
                    warn!(error = %err, "could not publish the music player panel");
                    warned = true;
                }
                last = None;
                retry_at = Some(Instant::now() + PUBLISH_RETRY);
            }
        }
    }
    debug!("music panel publisher stopped");
}

/// Whether `panel` differs from what was last published in more than the natural advance of
/// the playback position.
fn needs_publish(last: Option<&(MusicPanel, Instant)>, panel: &MusicPanel) -> bool {
    let Some((prev, at)) = last else {
        return true;
    };
    if at.elapsed() >= REFRESH_EVERY {
        return true;
    }
    let same = prev.status == panel.status
        && prev.current_index == panel.current_index
        && prev.current == panel.current
        && prev.volume_pct == panel.volume_pct
        && prev.repeat == panel.repeat
        && prev.queue_revision == panel.queue_revision
        && prev.queue_total == panel.queue_total
        && prev.library_count == panel.library_count
        && prev.library_bytes == panel.library_bytes
        && prev.library_limit_bytes == panel.library_limit_bytes
        && prev.notice == panel.notice
        && prev.queue == panel.queue;
    if !same {
        return true;
    }
    prev.position_after(at.elapsed())
        .abs_diff(panel.position_ms)
        > DRIFT_MS
}

async fn build_panel(core: &MusicBotCore, bot: &Bot, stats: CacheStats) -> MusicPanel {
    let st = core.state.lock().await;
    let position_ms = match st.status {
        PlaybackStatus::Playing | PlaybackStatus::Paused => {
            u64::try_from(bot.playback_position().as_millis()).unwrap_or(u64::MAX)
        }
        PlaybackStatus::Loading | PlaybackStatus::Stopped => 0,
    };
    MusicPanel {
        status: status_view(st.status),
        current_index: st
            .playlist
            .current_index()
            .and_then(|i| u32::try_from(i).ok()),
        current: st.playlist.current_track().map(track_view),
        position_ms,
        volume_pct: st.volume_pct,
        repeat: repeat_view(st.playlist.repeat()),
        queue: st
            .playlist
            .items()
            .iter()
            .take(MAX_PANEL_QUEUE)
            .map(track_view)
            .collect(),
        queue_revision: st.playlist.revision(),
        queue_ids: st.playlist.items().iter().map(|t| t.entry_id).collect(),
        remaining_ms: st
            .playlist
            .items()
            .iter()
            .skip(st.playlist.current_index().unwrap_or(0))
            .try_fold(0u64, |sum, t| sum.checked_add(t.duration_ms?))
            .map(|d| d.saturating_sub(position_ms)),
        queue_total: u32::try_from(st.playlist.len()).unwrap_or(u32::MAX),
        library_count: u32::try_from(stats.track_count).unwrap_or(u32::MAX),
        library_bytes: stats.total_bytes,
        library_limit_bytes: stats.limit_bytes,
        notice: st
            .notice
            .as_ref()
            .filter(|(_, at)| at.elapsed() < NOTICE_TTL)
            .map(|(text, _)| clip_panel_text(text)),
        command_prefix: core.config.prefix.clone(),
    }
}

const fn status_view(status: PlaybackStatus) -> MusicStatus {
    match status {
        PlaybackStatus::Stopped => MusicStatus::Stopped,
        PlaybackStatus::Loading => MusicStatus::Loading,
        PlaybackStatus::Playing => MusicStatus::Playing,
        PlaybackStatus::Paused => MusicStatus::Paused,
    }
}

const fn repeat_view(mode: RepeatMode) -> MusicRepeat {
    match mode {
        RepeatMode::Off => MusicRepeat::Off,
        RepeatMode::One => MusicRepeat::One,
        RepeatMode::All => MusicRepeat::All,
    }
}

const fn repeat_mode(repeat: MusicRepeat) -> RepeatMode {
    match repeat {
        MusicRepeat::Off => RepeatMode::Off,
        MusicRepeat::One => RepeatMode::One,
        MusicRepeat::All => RepeatMode::All,
    }
}

fn web_link(url: &str) -> Option<String> {
    (url.starts_with("https://") || url.starts_with("http://")).then(|| url.to_string())
}

fn artist(uploader: Option<&str>) -> Option<String> {
    uploader
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(clip_panel_text)
}

fn track_view(entry: &TrackEntry) -> MusicTrack {
    MusicTrack {
        key: entry
            .canonical_key
            .clone()
            .unwrap_or_else(|| entry.source_url.clone()),
        title: clip_panel_text(&entry.title),
        artist: artist(entry.uploader.as_deref()),
        duration_ms: entry.duration_ms,
        url: web_link(&entry.source_url),
        requested_by: clip_chars(&entry.requested_by, 64),
        // Avoid a filesystem check per queued song on every tick.
        cached: entry.local_path.is_some(),
        has_thumbnail: entry.thumb_path.is_some(),
    }
}

fn cached_track_view(track: &CachedTrack) -> MusicTrack {
    MusicTrack {
        key: track.canonical_key.clone(),
        title: clip_panel_text(&track.title),
        artist: artist(track.uploader.as_deref()),
        duration_ms: track.duration_ms,
        url: web_link(&track.source_url),
        requested_by: String::new(),
        cached: true,
        has_thumbnail: track.thumb_path.is_some(),
    }
}

fn saved_track_view(
    song: &SavedSong,
    cached: Option<&CachedTrack>,
    requested_by: &str,
) -> MusicTrack {
    match cached {
        Some(track) => MusicTrack {
            requested_by: clip_chars(requested_by, 64),
            ..cached_track_view(track)
        },
        None => MusicTrack {
            key: song.key(),
            title: clip_panel_text(&song.title),
            artist: artist(song.uploader.as_deref()),
            duration_ms: song.duration_ms,
            url: web_link(&song.source_url),
            requested_by: clip_chars(requested_by, 64),
            cached: false,
            has_thumbnail: false,
        },
    }
}

/// A saved song as a queue entry (from the cache when it is still saved there).
fn entry_from_saved(
    song: SavedSong,
    cached: Option<&CachedTrack>,
    requested_by: String,
) -> TrackEntry {
    match cached {
        Some(track) => entry_from_cached(track, requested_by),
        None => TrackEntry {
            entry_id: 0,
            canonical_key: song.canonical_key,
            source_url: song.source_url,
            requested_url: None,
            title: song.title,
            uploader: song.uploader,
            duration_ms: song.duration_ms,
            local_path: None,
            thumb_path: None,
            gain_db: None,
            requested_by,
        },
    }
}

/// Whether a link points at a whole playlist rather than one song in it.
fn is_playlist_link(url: &str) -> bool {
    let lower = url.to_ascii_lowercase();
    if lower.contains("/playlist") || lower.contains("/sets/") {
        return true;
    }
    let has_list = lower.contains("?list=") || lower.contains("&list=");
    let one_video =
        lower.contains("v=") || lower.contains("youtu.be/") || lower.contains("/shorts/");
    has_list && !one_video
}

/// Requests that only touch the in-memory player (answered in order on the event loop).
const fn is_quick(request: &MusicRequest) -> bool {
    matches!(
        request,
        MusicRequest::Pause
            | MusicRequest::Resume
            | MusicRequest::Stop
            | MusicRequest::Next
            | MusicRequest::Previous
            | MusicRequest::Seek { .. }
            | MusicRequest::SetVolume { .. }
            | MusicRequest::SetRepeat(_)
            | MusicRequest::Shuffle
            | MusicRequest::PlayQueued { .. }
            | MusicRequest::RemoveQueued { .. }
            | MusicRequest::MoveQueued { .. }
            | MusicRequest::ClearQueue { .. }
    )
}

pub(super) fn failed(err: impl std::fmt::Display) -> BotPanelResponse {
    BotPanelResponse::Failed {
        message: err.to_string(),
    }
}

fn done(message: impl Into<String>) -> BotPanelResponse {
    BotPanelResponse::Done {
        message: Some(message.into()),
    }
}

fn index(i: u32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}

impl MusicBotEngine {
    /// Answer one request sent to the player panel.
    pub(super) async fn on_panel_request(&self, request: IncomingPanelRequest) {
        let BotPanelRequest::Music(music) = request.request.clone();
        if is_quick(&music) {
            let response = self.answer(music, &request.from_nickname).await;
            self.send_answer(&request, response).await;
        } else {
            // Listings read the database and links may wait on yt-dlp: keep the loop free.
            let engine = self.clone();
            tokio::spawn(async move {
                let response = engine.answer(music, &request.from_nickname).await;
                engine.send_answer(&request, response).await;
            });
        }
    }

    async fn send_answer(&self, request: &IncomingPanelRequest, response: BotPanelResponse) {
        self.poke_panel();
        if let Err(err) = self.bot.respond_panel(request, response).await {
            debug!(error = %err, "could not answer a panel request");
        }
    }

    async fn answer(&self, request: MusicRequest, nick: &str) -> BotPanelResponse {
        let command = |cmd: MusicCommand| self.command(cmd, nick);
        match request {
            MusicRequest::Pause => command(MusicCommand::Pause).await,
            MusicRequest::Resume => command(MusicCommand::Play(None)).await,
            MusicRequest::Stop => command(MusicCommand::Stop).await,
            MusicRequest::Next => command(MusicCommand::Skip).await,
            MusicRequest::Previous => command(MusicCommand::Previous).await,
            MusicRequest::Seek { position_ms } => {
                command(MusicCommand::Seek(SeekTarget::Absolute(position_ms))).await
            }
            MusicRequest::SetVolume { pct } => {
                command(MusicCommand::Volume(Some(pct.min(100)))).await
            }
            MusicRequest::SetRepeat(repeat) => {
                command(MusicCommand::Repeat(Some(repeat_mode(repeat)))).await
            }
            MusicRequest::Shuffle => command(MusicCommand::Shuffle).await,
            MusicRequest::QueuePage {
                revision,
                offset,
                limit,
            } => {
                let st = self.core.state.lock().await;
                if st.playlist.revision() != revision {
                    return failed("Queue changed");
                }
                let tracks = st
                    .playlist
                    .items()
                    .iter()
                    .skip(index(offset))
                    .take(usize::from(limit.clamp(1, MAX_PANEL_PAGE)))
                    .map(track_view)
                    .collect();
                BotPanelResponse::Music(MusicResponse::QueuePage {
                    revision,
                    offset,
                    tracks,
                })
            }
            MusicRequest::PlayQueued { entry_id } => {
                let (ch, idx) = {
                    let st = self.core.state.lock().await;
                    (st.reply_channel, st.playlist.locate(entry_id))
                };
                if let Some(idx) = idx {
                    self.start_checked(idx, ch, true, Some(entry_id)).await;
                    done("Playing queued song")
                } else {
                    failed("Song is no longer queued")
                }
            }
            MusicRequest::RemoveQueued {
                entry_ids,
                revision,
            } => self.remove_entries(entry_ids, revision).await,
            MusicRequest::ClearQueue { revision } => {
                let mut st = self.core.state.lock().await;
                if st.playlist.revision() != revision {
                    return failed("Queue changed");
                }
                st.active_gen = st.active_gen.wrapping_add(1);
                st.status = PlaybackStatus::Stopped;
                st.playlist.clear();
                st.consecutive_errors = 0;
                self.bot.stop_speaking();
                done("Cleared queue")
            }
            MusicRequest::MoveQueued {
                entry_id,
                to,
                revision,
            } => self.move_queued(entry_id, index(to), revision).await,
            MusicRequest::Enqueue { source, placement } => {
                match self.resolve_source(source, nick).await {
                    Ok(entries) => self.enqueue_entries(entries, placement).await,
                    Err(err) => failed(err),
                }
            }
            MusicRequest::History { offset, limit } => self.history(offset, limit).await,
            MusicRequest::Library {
                query,
                sort,
                offset,
                limit,
            } => self.library(query, sort, offset, limit).await,
            MusicRequest::Playlists => self.playlists().await,
            MusicRequest::PlaylistItems { playlist_id } => self.playlist_items(playlist_id).await,
            MusicRequest::CreatePlaylist { name, from_queue } => {
                self.create_playlist(name, from_queue, nick).await
            }
            MusicRequest::RenamePlaylist { playlist_id, name } => {
                match self.core.cache.rename_playlist(playlist_id, name).await {
                    Ok(()) => done("Renamed the playlist."),
                    Err(err) => failed(err),
                }
            }
            MusicRequest::DeletePlaylist { playlist_id } => {
                match self.core.cache.delete_playlist(playlist_id).await {
                    Ok(name) => done(format!("Deleted \"{name}\".")),
                    Err(err) => failed(err),
                }
            }
            MusicRequest::AddToPlaylist {
                playlist_id,
                source,
            } => self.add_to_playlist(playlist_id, source, nick).await,
            MusicRequest::RemoveFromPlaylist {
                playlist_id,
                item_id,
            } => match self
                .core
                .cache
                .remove_playlist_item(playlist_id, item_id)
                .await
            {
                Ok(title) => done(format!("Removed \"{title}\".")),
                Err(err) => failed(err),
            },
            MusicRequest::Thumbnail { key, max_px } => self.thumbnail(key, max_px).await,
            MusicRequest::SongFile {
                key,
                offset,
                max_len,
            } => self.song_file(key, offset, max_len).await,
            MusicRequest::Search { query, limit } => self.search_youtube(query, limit).await,
            MusicRequest::SearchChannels { query, limit } => {
                self.search_channels(query, limit).await
            }
            MusicRequest::ChannelReleases { channel_url } => {
                self.channel_releases(channel_url).await
            }
            MusicRequest::CreatePlaylistFromLink { name, url } => {
                self.create_playlist_from_link(name, url, nick).await
            }
        }
    }

    /// Run a chat command on behalf of `nick`; its last reply becomes the answer.
    async fn command(&self, cmd: MusicCommand, nick: &str) -> BotPanelResponse {
        let replies = Arc::new(std::sync::Mutex::new(Vec::new()));
        self.run_command(cmd, Origin::Panel(Arc::clone(&replies)), nick.to_string())
            .await;
        let message = replies
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .pop();
        BotPanelResponse::Done { message }
    }

    async fn remove_entries(&self, ids: Vec<u64>, revision: u64) -> BotPanelResponse {
        let mut st = self.core.state.lock().await;
        if st.playlist.revision() != revision || ids.is_empty() || ids.len() > MAX_QUEUE {
            return failed("Queue changed or invalid selection");
        }
        let Some(mut positions) = ids
            .iter()
            .map(|id| st.playlist.locate(*id))
            .collect::<Option<Vec<_>>>()
        else {
            return failed("Song no longer queued");
        };
        positions.sort_unstable();
        positions.dedup();
        let mut removed_current = false;
        for idx in positions.into_iter().rev() {
            removed_current |= st
                .playlist
                .remove_one_based(idx + 1)
                .is_some_and(|(_, current)| current);
        }
        if removed_current {
            st.active_gen = st.active_gen.wrapping_add(1);
            self.bot.stop_speaking();
            let ch = st.reply_channel;
            if st.status != PlaybackStatus::Stopped
                && let Some(idx) = st.playlist.current_index()
                && let Some(next) = st.playlist.current_track()
            {
                let id = next.entry_id;
                drop(st);
                self.start_checked(idx, ch, true, Some(id)).await;
            } else {
                st.status = PlaybackStatus::Stopped;
            }
        }
        done("Removed selected songs")
    }
    async fn move_queued(&self, entry_id: u64, to: usize, revision: u64) -> BotPanelResponse {
        let moved = {
            let mut st = self.core.state.lock().await;
            if st.playlist.revision() != revision {
                return failed("Queue changed");
            }
            let Some(from) = st.playlist.locate(entry_id) else {
                return failed("Song no longer queued");
            };
            let title = st.playlist.get(from).map(|t| t.title.clone());
            st.playlist.move_item(from, to).then_some(title).flatten()
        };
        match moved {
            Some(title) => {
                self.maybe_prefetch_next().await;
                done(format!("Moved \"{title}\"."))
            }
            None => failed("that song is no longer in the queue"),
        }
    }

    /// The songs a source points at, ready to queue (`nick` becomes their requester).
    async fn resolve_source(
        &self,
        source: MusicSource,
        nick: &str,
    ) -> Result<Vec<TrackEntry>, BotError> {
        let nick = nick.to_string();
        let cache = &self.core.cache;
        let gone = |what: &str| BotError::Rejected(format!("that {what} is no longer available"));
        Ok(match source {
            MusicSource::Link { url } => {
                if is_playlist_link(&url) {
                    self.resolve_playlist_link(&url, 1, nick)
                        .await
                        .map_err(BotError::Rejected)?
                        .entries
                } else {
                    vec![
                        self.resolve_link(&url, nick)
                            .await
                            .map_err(BotError::Rejected)?,
                    ]
                }
            }
            MusicSource::Search { query } => {
                if query.trim().is_empty() {
                    return Err(BotError::Rejected("type something to search for".into()));
                }
                vec![
                    self.resolve_search(&query, nick)
                        .await
                        .map_err(BotError::Rejected)?,
                ]
            }
            MusicSource::Library { track_id } => {
                if track_id < 0 {
                    let item = cache
                        .playlist_item_by_id(-track_id)
                        .await?
                        .ok_or_else(|| gone("song"))?;
                    vec![entry_from_saved(item.song, item.cached.as_ref(), nick)]
                } else {
                    let track = cache
                        .lookup_by_id(track_id)
                        .await?
                        .ok_or_else(|| gone("song"))?;
                    vec![entry_from_cached(&track, nick)]
                }
            }
            MusicSource::History { entry_id } => {
                let row = cache
                    .history_entry(entry_id)
                    .await?
                    .ok_or_else(|| gone("song"))?;
                vec![entry_from_saved(row.song, row.cached.as_ref(), nick)]
            }
            MusicSource::Queue { entry_id } => {
                let st = self.core.state.lock().await;
                let mut entry = st
                    .playlist
                    .get(st.playlist.locate(entry_id).ok_or_else(|| gone("song"))?)
                    .cloned()
                    .ok_or_else(|| gone("song"))?;
                entry.requested_by = nick;
                vec![entry]
            }
            MusicSource::Playlist { playlist_id } => cache
                .playlist_items(playlist_id)
                .await?
                .into_iter()
                .map(|item| entry_from_saved(item.song, item.cached.as_ref(), nick.clone()))
                .collect(),
            MusicSource::PlaylistItem {
                playlist_id,
                item_id,
            } => {
                let item = cache
                    .playlist_item(playlist_id, item_id)
                    .await?
                    .ok_or_else(|| gone("song"))?;
                vec![entry_from_saved(item.song, item.cached.as_ref(), nick)]
            }
        })
    }

    /// Put `entries` in the queue at `placement`, starting playback when idle or asked to.
    async fn enqueue_entries(
        &self,
        entries: Vec<TrackEntry>,
        placement: MusicPlacement,
    ) -> BotPanelResponse {
        let count = entries.len();
        let Some(first_title) = entries.first().map(|e| e.title.clone()) else {
            return failed("there was nothing to add");
        };
        let placed = {
            let mut st = self.core.state.lock().await;
            let len = st.playlist.len();
            if len + count > MAX_QUEUE {
                None
            } else {
                let at = match placement {
                    MusicPlacement::End => len,
                    MusicPlacement::Next | MusicPlacement::Now => st
                        .playlist
                        .current_index()
                        .map_or(len, |c| (c + 1).min(len)),
                };
                let start =
                    placement == MusicPlacement::Now || st.status == PlaybackStatus::Stopped;
                st.playlist
                    .insert_at(at, entries)
                    .map(|first| (first, start, st.reply_channel))
            }
        };
        let Some((first, start, announce)) = placed else {
            return failed(format!("the queue is full ({MAX_QUEUE} songs)"));
        };
        let what = if count == 1 {
            format!("\"{first_title}\"")
        } else {
            format!("{count} songs")
        };
        if start {
            self.start_index(first, announce, true).await;
            done(format!("Playing {what}."))
        } else {
            self.maybe_prefetch_next().await;
            let where_ = match placement {
                MusicPlacement::End => "to the queue",
                MusicPlacement::Next | MusicPlacement::Now => "to play next",
            };
            done(format!("Added {what} {where_}."))
        }
    }

    async fn history(&self, offset: u32, limit: u16) -> BotPanelResponse {
        match self
            .core
            .cache
            .history_page(offset, limit.clamp(1, MAX_PANEL_PAGE))
            .await
        {
            Ok((rows, total)) => BotPanelResponse::Music(MusicResponse::History {
                entries: rows
                    .iter()
                    .map(|row| MusicHistoryEntry {
                        id: row.id,
                        track: saved_track_view(&row.song, row.cached.as_ref(), &row.requested_by),
                        played_at_unix_ms: row.played_at_unix_ms,
                    })
                    .collect(),
                total,
            }),
            Err(err) => failed(err),
        }
    }

    async fn library(
        &self,
        query: String,
        sort: MusicLibrarySort,
        offset: u32,
        limit: u16,
    ) -> BotPanelResponse {
        match self
            .core
            .cache
            .library_page(query, sort, offset, limit.clamp(1, MAX_PANEL_PAGE))
            .await
        {
            Ok(page) => BotPanelResponse::Music(MusicResponse::Library {
                entries: page
                    .rows
                    .iter()
                    .map(|row| match row {
                        LibraryRow::Cached {
                            track,
                            last_played_unix_ms,
                        } => MusicLibraryEntry {
                            id: track.id,
                            track: cached_track_view(track),
                            play_count: track.play_count,
                            size_bytes: track.file_size_bytes,
                            last_played_unix_ms: *last_played_unix_ms,
                        },
                        LibraryRow::PlaylistItem { item_id, song } => MusicLibraryEntry {
                            id: -(*item_id),
                            track: saved_track_view(song, None, ""),
                            play_count: 0,
                            size_bytes: 0,
                            last_played_unix_ms: 0,
                        },
                    })
                    .collect(),
                total: page.total,
                total_bytes: page.total_bytes,
            }),
            Err(err) => failed(err),
        }
    }

    async fn playlists(&self) -> BotPanelResponse {
        match self.core.cache.list_playlists().await {
            Ok(rows) => BotPanelResponse::Music(MusicResponse::Playlists(
                rows.into_iter()
                    .map(|p| MusicPlaylistSummary {
                        id: p.id,
                        name: p.name,
                        created_by: p.created_by,
                        track_count: p.track_count,
                        total_duration_ms: p.total_duration_ms,
                        updated_at_unix_ms: p.updated_at_unix_ms,
                    })
                    .collect(),
            )),
            Err(err) => failed(err),
        }
    }

    async fn playlist_items(&self, playlist_id: i64) -> BotPanelResponse {
        match self.core.cache.playlist_items(playlist_id).await {
            Ok(items) => BotPanelResponse::Music(MusicResponse::PlaylistItems {
                playlist_id,
                items: items
                    .iter()
                    .map(|item| MusicPlaylistItem {
                        id: item.id,
                        track: saved_track_view(&item.song, item.cached.as_ref(), ""),
                    })
                    .collect(),
            }),
            Err(err) => failed(err),
        }
    }

    async fn create_playlist(
        &self,
        name: String,
        from_queue: bool,
        nick: &str,
    ) -> BotPanelResponse {
        let id = match self
            .core
            .cache
            .create_playlist(name.clone(), nick.to_string())
            .await
        {
            Ok(id) => id,
            Err(err) => return failed(err),
        };
        if !from_queue {
            return done(format!("Created \"{}\".", name.trim()));
        }
        let songs: Vec<SavedSong> = {
            let st = self.core.state.lock().await;
            st.playlist
                .items()
                .iter()
                .take(MAX_PLAYLIST_ITEMS)
                .map(SavedSong::from_entry)
                .collect()
        };
        match self
            .core
            .cache
            .add_playlist_items(id, songs, nick.to_string())
            .await
        {
            Ok(n) => done(format!(
                "Saved {n} song{} as \"{}\".",
                plural(n),
                name.trim()
            )),
            Err(err) => failed(err),
        }
    }

    async fn add_to_playlist(
        &self,
        playlist_id: i64,
        source: MusicSource,
        nick: &str,
    ) -> BotPanelResponse {
        let entries = match self.resolve_source(source, nick).await {
            Ok(e) => e,
            Err(err) => return failed(err),
        };
        let songs: Vec<SavedSong> = entries.iter().map(SavedSong::from_entry).collect();
        let name = match self.core.cache.playlist(playlist_id).await {
            Ok(Some(p)) => p.name,
            Ok(None) => return failed("that playlist no longer exists"),
            Err(err) => return failed(err),
        };
        match self
            .core
            .cache
            .add_playlist_items(playlist_id, songs, nick.to_string())
            .await
        {
            Ok(n) => done(format!("Added {n} song{} to \"{name}\".", plural(n))),
            Err(err) => failed(err),
        }
    }

    /// Cover art of `key`, scaled down to `max_px` when smaller than the stored 512 px.
    async fn thumbnail(&self, key: String, max_px: u16) -> BotPanelResponse {
        let queued = {
            let st = self.core.state.lock().await;
            st.playlist
                .items()
                .iter()
                .find(|e| e.canonical_key.as_deref() == Some(key.as_str()) || e.source_url == key)
                .and_then(|e| e.thumb_path.clone())
        };
        let path = match queued {
            Some(path) => Some(path),
            None => {
                let by_key = self
                    .core
                    .cache
                    .lookup_by_key(key.clone())
                    .await
                    .ok()
                    .flatten();
                let found = match by_key {
                    Some(track) => Some(track),
                    None if key.starts_with("http") => self
                        .core
                        .cache
                        .lookup_by_url(key.clone())
                        .await
                        .ok()
                        .flatten(),
                    None => None,
                };
                found.and_then(|t| t.thumb_path)
            }
        };
        let max_px = max_px.clamp(32, MAX_THUMBNAIL_PX);
        let Some(path) = path else {
            return self.preview_thumbnail(key, max_px).await;
        };
        let jpeg = tokio::task::spawn_blocking(move || {
            let bytes = std::fs::read(&path).ok()?;
            if max_px >= MAX_THUMBNAIL_PX {
                return Some(bytes);
            }
            Some(decode_and_scale_to_jpeg(&bytes, max_px).unwrap_or(bytes))
        })
        .await
        .ok()
        .flatten();
        match jpeg {
            Some(jpeg) => BotPanelResponse::Music(MusicResponse::Thumbnail { key, jpeg }),
            None => failed("could not read the cover art"),
        }
    }

    /// Serve a preview thumbnail (from YouTube search results or artist releases) from the
    /// bounded in-memory cache, fetching and normalizing it on first request.
    async fn preview_thumbnail(&self, key: String, max_px: u16) -> BotPanelResponse {
        let (cached_jpeg, url) = {
            let thumbs = self.core.preview_thumbs.lock().await;
            (thumbs.get_jpeg(&key), thumbs.get_url(&key))
        };
        if let Some(jpeg) = cached_jpeg {
            return BotPanelResponse::Music(MusicResponse::Thumbnail { key, jpeg });
        }
        let Some(url) = url else {
            return failed("no cover art for that song");
        };
        let fetch_px = max_px.max(128);
        let Some(jpeg) = fetch_preview_thumbnail(&self.core.http, &url, fetch_px).await else {
            return failed("could not load preview cover art");
        };
        self.core
            .preview_thumbs
            .lock()
            .await
            .insert_jpeg(key.clone(), jpeg.clone());
        BotPanelResponse::Music(MusicResponse::Thumbnail { key, jpeg })
    }

    /// Search YouTube for up to `limit` tracks so the listener can pick the right one.
    async fn search_youtube(&self, query: String, limit: u8) -> BotPanelResponse {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return failed("type something to search for");
        }
        let limit = usize::from(limit.clamp(1, MAX_SEARCH_RESULTS));
        let resolved = match self.core.resolver.search_youtube_many(trimmed, limit).await {
            Ok(tracks) => tracks,
            Err(err) => return failed(format!("YouTube search failed: {err}")),
        };
        let keys: Vec<String> = resolved.iter().map(|t| t.canonical_key.clone()).collect();
        let cached_map = self
            .core
            .cache
            .lookup_many_keys(keys)
            .await
            .unwrap_or_default();
        let mut preview_urls = Vec::new();
        let tracks = resolved
            .into_iter()
            .map(|r| {
                if let Some(cached) = cached_map.get(&r.canonical_key) {
                    cached_track_view(cached)
                } else {
                    let has_thumbnail = if let Some(url) = r.thumbnail_url {
                        preview_urls.push((r.canonical_key.clone(), url));
                        true
                    } else {
                        false
                    };
                    MusicTrack {
                        key: r.canonical_key,
                        title: clip_panel_text(&r.title),
                        artist: artist(r.uploader.as_deref()),
                        duration_ms: r.duration_ms,
                        url: web_link(&r.source_url),
                        requested_by: String::new(),
                        cached: false,
                        has_thumbnail,
                    }
                }
            })
            .collect();
        if !preview_urls.is_empty() {
            let mut thumbs = self.core.preview_thumbs.lock().await;
            for (k, url) in preview_urls {
                thumbs.register_url(k, url);
            }
        }
        BotPanelResponse::Music(MusicResponse::SearchResults {
            query: clip_panel_text(trimmed),
            tracks,
        })
    }

    /// Search YouTube channels matching an artist name.
    async fn search_channels(&self, query: String, limit: u8) -> BotPanelResponse {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return failed("type an artist name to search for");
        }
        let limit = usize::from(limit.clamp(1, MAX_CHANNEL_RESULTS));
        let resolved = match self.core.resolver.search_channels(trimmed, limit).await {
            Ok(channels) => channels,
            Err(err) => return failed(format!("YouTube channel search failed: {err}")),
        };
        let channels = resolved
            .into_iter()
            .map(|c| MusicChannel {
                id: clip_panel_text(&c.id),
                name: clip_panel_text(&c.name),
                url: c.url,
                subscribers: c.subscribers,
                description: c.description.map(|d| clip_panel_text(&d)),
            })
            .collect();
        BotPanelResponse::Music(MusicResponse::Channels {
            query: clip_panel_text(trimmed),
            channels,
        })
    }

    /// List releases (albums, EPs, singles) on a YouTube artist channel.
    async fn channel_releases(&self, channel_url: String) -> BotPanelResponse {
        let resolved = match self
            .core
            .resolver
            .resolve_channel_releases(&channel_url, MAX_ARTIST_RELEASES)
            .await
        {
            Ok(r) => r,
            Err(err) => return failed(format!("Could not load channel releases: {err}")),
        };
        let mut preview_urls = Vec::new();
        let releases = resolved
            .releases
            .into_iter()
            .map(|r| {
                let has_thumbnail = if let Some(thumb_url) = r.thumbnail_url {
                    preview_urls.push((r.url.clone(), thumb_url));
                    true
                } else {
                    false
                };
                MusicRelease {
                    title: clip_panel_text(&r.title),
                    url: r.url,
                    track_count: r.track_count,
                    has_thumbnail,
                }
            })
            .collect();
        if !preview_urls.is_empty() {
            let mut thumbs = self.core.preview_thumbs.lock().await;
            for (k, url) in preview_urls {
                thumbs.register_url(k, url);
            }
        }
        BotPanelResponse::Music(MusicResponse::ChannelReleases {
            channel_name: clip_panel_text(&resolved.channel_name),
            releases,
        })
    }

    /// Resolve a release/playlist link and save it as a new playlist in one atomic step.
    async fn create_playlist_from_link(
        &self,
        name: String,
        url: String,
        nick: &str,
    ) -> BotPanelResponse {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return failed("playlist name cannot be empty");
        }
        let entries = match self.resolve_source(MusicSource::Link { url }, nick).await {
            Ok(e) => e,
            Err(err) => return failed(err),
        };
        if entries.is_empty() {
            return failed("that release has no playable tracks");
        }
        let songs: Vec<SavedSong> = entries.iter().map(SavedSong::from_entry).collect();
        let playlist_id = match self
            .core
            .cache
            .create_playlist(trimmed_name.to_string(), nick.to_string())
            .await
        {
            Ok(id) => id,
            Err(err) => return failed(err),
        };
        match self
            .core
            .cache
            .add_playlist_items(playlist_id, songs, nick.to_string())
            .await
        {
            Ok(n) => done(format!(
                "Saved {n} song{} as \"{trimmed_name}\".",
                plural(n)
            )),
            Err(err) => failed(err),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn playlist_links_are_told_apart_from_songs_in_a_playlist() {
        assert!(is_playlist_link(
            "https://www.youtube.com/playlist?list=PL1234"
        ));
        assert!(is_playlist_link(
            "https://music.youtube.com/browse?list=PL1"
        ));
        assert!(is_playlist_link("https://soundcloud.com/artist/sets/mix"));
        assert!(!is_playlist_link(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&list=PL1234"
        ));
        assert!(!is_playlist_link("https://youtu.be/dQw4w9WgXcQ?list=PL1"));
        assert!(!is_playlist_link(
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ"
        ));
    }

    fn panel(position_ms: u64, status: MusicStatus) -> MusicPanel {
        MusicPanel {
            status,
            current: Some(MusicTrack {
                key: "k".into(),
                duration_ms: Some(600_000),
                ..MusicTrack::default()
            }),
            position_ms,
            ..MusicPanel::default()
        }
    }

    #[test]
    fn only_real_changes_and_seeks_republish() {
        assert!(needs_publish(None, &panel(0, MusicStatus::Playing)));
        let last = (panel(10_000, MusicStatus::Playing), Instant::now());
        // The position advancing on its own is not a change.
        assert!(!needs_publish(
            Some(&last),
            &panel(10_400, MusicStatus::Playing)
        ));
        // A seek is.
        assert!(needs_publish(
            Some(&last),
            &panel(90_000, MusicStatus::Playing)
        ));
        // So is pausing.
        assert!(needs_publish(
            Some(&last),
            &panel(10_000, MusicStatus::Paused)
        ));
        let mut louder = panel(10_000, MusicStatus::Playing);
        louder.volume_pct = 80;
        assert!(needs_publish(Some(&last), &louder));
    }

    #[test]
    fn saved_songs_without_a_cache_copy_queue_by_link() {
        let song = SavedSong {
            canonical_key: Some("youtube:abc".into()),
            source_url: "https://youtu.be/abc".into(),
            title: "Song".into(),
            uploader: Some("  ".into()),
            duration_ms: Some(1_000),
        };
        let entry = entry_from_saved(song.clone(), None, "Alice".into());
        assert_eq!(entry.source_url, "https://youtu.be/abc");
        assert!(entry.local_path.is_none());
        assert_eq!(entry.requested_by, "Alice");
        let view = saved_track_view(&song, None, "Alice");
        assert_eq!(view.key, "youtube:abc");
        assert_eq!(view.artist, None, "blank uploaders are dropped");
        assert_eq!(view.url.as_deref(), Some("https://youtu.be/abc"));
        assert!(!view.cached);
    }
}
