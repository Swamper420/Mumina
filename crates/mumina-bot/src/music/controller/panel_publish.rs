//! Periodic/on-demand `MusicPanel` publishing and DTO view builders.

use std::sync::{Arc, Weak};
use std::time::{Duration, Instant};

use mumina_protocol::{
    BotPanel, BotPanelResponse, MAX_PANEL_QUEUE, MusicPanel, MusicRepeat, MusicRequest,
    MusicStatus, MusicTrack, clip_chars, clip_panel_text,
};
use tokio::sync::Notify;
use tokio::task::JoinHandle;
use tracing::{debug, warn};

use super::{MusicBotCore, MusicEngineConfig, entry_from_cached};
use crate::Bot;
use crate::music::cache::{CacheStats, CachedTrack};
use crate::music::commands::RepeatMode;
use crate::music::library::SavedSong;
use crate::music::playlist::{PlaybackStatus, TrackEntry};
use crate::music::thumb::has_remote_cover;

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
    let mut library: Option<(CacheStats, Instant, Arc<MusicEngineConfig>)> = None;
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
        let config = core.config();
        let stats = match &library {
            // New settings may have made the library smaller.
            Some((stats, at, seen))
                if at.elapsed() < LIBRARY_COUNT_EVERY && Arc::ptr_eq(seen, &config) =>
            {
                *stats
            }
            _ => {
                let stats = core.cache.stats().await.unwrap_or_default();
                library = Some((stats, Instant::now(), config));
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
pub(super) fn needs_publish(last: Option<&(MusicPanel, Instant)>, panel: &MusicPanel) -> bool {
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
        && prev.warning == panel.warning
        && prev.command_prefix == panel.command_prefix
        && prev.queue == panel.queue;
    if !same {
        return true;
    }
    prev.position_after(at.elapsed())
        .abs_diff(panel.position_ms)
        > DRIFT_MS
}

pub(super) async fn build_panel(core: &MusicBotCore, bot: &Bot, stats: CacheStats) -> MusicPanel {
    let warning = core.tool_warning().await;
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
        undo: match st.playlist.undo_len() {
            0 => None,
            n => Some(format!("{n} song{}", plural(n))),
        },
        notice: st
            .notice
            .as_ref()
            .filter(|(_, at)| at.elapsed() < NOTICE_TTL)
            .map(|(text, _)| clip_panel_text(text)),
        warning,
        command_prefix: core.config().prefix.clone(),
        settings: core.manager.is_some(),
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

pub(super) const fn repeat_mode(repeat: MusicRepeat) -> RepeatMode {
    match repeat {
        MusicRepeat::Off => RepeatMode::Off,
        MusicRepeat::One => RepeatMode::One,
        MusicRepeat::All => RepeatMode::All,
    }
}

pub(super) fn web_link(url: &str) -> Option<String> {
    (url.starts_with("https://") || url.starts_with("http://")).then(|| url.to_string())
}

pub(super) fn artist(uploader: Option<&str>) -> Option<String> {
    uploader
        .map(str::trim)
        .filter(|u| !u.is_empty())
        .map(clip_panel_text)
}

pub(super) fn track_view(entry: &TrackEntry) -> MusicTrack {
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
        has_thumbnail: entry.thumb_path.is_some()
            || entry.canonical_key.as_deref().is_some_and(has_remote_cover),
    }
}

pub(super) fn cached_track_view(track: &CachedTrack) -> MusicTrack {
    MusicTrack {
        key: track.canonical_key.clone(),
        title: clip_panel_text(&track.title),
        artist: artist(track.uploader.as_deref()),
        duration_ms: track.duration_ms,
        url: web_link(&track.source_url),
        requested_by: String::new(),
        cached: true,
        has_thumbnail: track.thumb_path.is_some() || has_remote_cover(&track.canonical_key),
    }
}

pub(super) fn saved_track_view(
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
            has_thumbnail: song.canonical_key.as_deref().is_some_and(has_remote_cover),
        },
    }
}

/// A saved song as a queue entry (from the cache when it is still saved there).
pub(super) fn entry_from_saved(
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
pub(super) fn is_playlist_link(url: &str) -> bool {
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
pub(super) const fn is_quick(request: &MusicRequest) -> bool {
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
            | MusicRequest::UndoQueue
    )
}

pub(super) fn failed(err: impl std::fmt::Display) -> BotPanelResponse {
    BotPanelResponse::Failed {
        message: err.to_string(),
    }
}

pub(super) fn done(message: impl Into<String>) -> BotPanelResponse {
    BotPanelResponse::Done {
        message: Some(message.into()),
    }
}

pub(super) fn index(i: u32) -> usize {
    usize::try_from(i).unwrap_or(usize::MAX)
}

pub(super) fn plural(n: usize) -> &'static str {
    if n == 1 { "" } else { "s" }
}
