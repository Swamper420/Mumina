//! Keeping the queue across bot restarts.

use std::sync::{Arc, Weak};
use std::time::Duration;

use tracing::{info, warn};

use super::panel_publish::{PanelPublisher, entry_from_saved};
use super::{MusicBotCore, PlaybackState};
use crate::music::downloader::AsyncMusicCache;
use crate::music::library::{QueuedSong, SavedSong};
use crate::music::playlist::Playlist;

/// How often the queue is checked for changes. A crash loses at most this much.
const SAVE_EVERY: Duration = Duration::from_secs(1);

/// What identifies a stored queue: its revision, and the current song's position.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Mark {
    revision: u64,
    current: Option<usize>,
}

impl Mark {
    pub(super) fn of(playlist: &Playlist) -> Self {
        Self {
            revision: playlist.revision(),
            current: playlist.current_index(),
        }
    }
}

/// Fill `playlist` with the queue the last run left. Nothing starts playing by itself.
pub(super) async fn restore(cache: &AsyncMusicCache, playlist: &mut Playlist) {
    let stored = match cache.load_queue().await {
        Ok(stored) => stored,
        Err(err) => {
            warn!(error = %err, "could not read the stored queue; starting with an empty one");
            return;
        }
    };
    let entries: Vec<_> = stored
        .songs
        .into_iter()
        .map(|(queued, cached)| {
            let mut entry = entry_from_saved(queued.song, cached.as_ref(), queued.requested_by);
            entry.requested_url = queued.requested_url;
            entry
        })
        .collect();
    if entries.is_empty() {
        return;
    }
    info!(songs = entries.len(), "restored the queue");
    playlist.extend(entries);
    if let Some(current) = stored.current {
        playlist.select_one_based(current + 1);
    }
}

/// Store the queue in the background for as long as `session` lives. The task is never cancelled
/// halfway: a write that was cut off could still land after a newer one.
pub(super) fn spawn_saver(core: Arc<MusicBotCore>, session: Weak<PanelPublisher>) {
    tokio::spawn(async move {
        let mut warned = false;
        while session.strong_count() > 0 {
            tokio::time::sleep(SAVE_EVERY).await;
            match core.save_queue().await {
                Ok(()) => warned = false,
                Err(err) if !warned => {
                    warn!(error = %err, "could not store the queue");
                    warned = true;
                }
                Err(_) => {}
            }
        }
    });
}

impl MusicBotCore {
    /// Store the queue if it changed since it was last stored. Called every second while the bot
    /// is connected; call it once more before exiting.
    pub async fn save_queue(&self) -> Result<(), crate::BotError> {
        // Held while writing, so an older queue never overwrites a newer one.
        let mut stored = self.stored_queue.lock().await;
        let (mark, songs) = {
            let st = self.state.lock().await;
            let mark = Mark::of(&st.playlist);
            if mark == *stored {
                return Ok(());
            }
            let songs = (mark.revision != stored.revision).then(|| queued_songs(&st));
            (mark, songs)
        };
        match songs {
            Some(songs) => self.cache.save_queue(songs, mark.current).await?,
            None => self.cache.save_queue_position(mark.current).await?,
        }
        *stored = mark;
        Ok(())
    }
}

fn queued_songs(st: &PlaybackState) -> Vec<QueuedSong> {
    st.playlist
        .items()
        .iter()
        .map(|entry| QueuedSong {
            song: SavedSong::from_entry(entry),
            requested_url: entry.requested_url.clone(),
            requested_by: entry.requested_by.clone(),
        })
        .collect()
}
