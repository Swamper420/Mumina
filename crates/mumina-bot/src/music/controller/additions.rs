//! Adding songs to the queue and to playlists, and asking first when some are already there.

use std::collections::HashSet;
use std::time::{Duration, Instant};

use mumina_protocol::{
    BotPanelResponse, MAX_MUSIC_BATCH, MusicDuplicates, MusicPlacement, MusicResponse, MusicSource,
    clip_panel_text,
};
use rand::seq::SliceRandom;

use super::MusicBotEngine;
use super::panel_publish::{done, failed, is_playlist_link, plural};
use crate::BotError;
use crate::music::MAX_SONGS;
use crate::music::library::SavedSong;
use crate::music::playlist::{PlaybackStatus, TrackEntry};

/// How long an addition waits for an answer about its duplicates.
const HOLD_FOR: Duration = Duration::from_secs(600);
/// Additions held at once (the oldest gives way).
const MAX_HELD: usize = 16;
/// Duplicate titles named in the question.
const NAMED_DUPLICATES: usize = 5;

/// Where songs are being added.
#[derive(Debug, Clone, Copy)]
enum Target {
    Queue(MusicPlacement),
    Playlist(i64),
}

/// An addition waiting for `MusicRequest::ResolveDuplicates`.
#[derive(Debug)]
struct Held {
    ticket: u64,
    since: Instant,
    target: Target,
    songs: Vec<TrackEntry>,
    skipped: usize,
}

#[derive(Debug, Default)]
pub(super) struct HeldAdditions {
    last_ticket: u64,
    held: Vec<Held>,
}

impl HeldAdditions {
    fn hold(&mut self, target: Target, songs: Vec<TrackEntry>, skipped: usize) -> u64 {
        self.held.retain(|h| h.since.elapsed() < HOLD_FOR);
        if self.held.len() >= MAX_HELD {
            self.held.remove(0);
        }
        self.last_ticket += 1;
        self.held.push(Held {
            ticket: self.last_ticket,
            since: Instant::now(),
            target,
            songs,
            skipped,
        });
        self.last_ticket
    }

    fn take(&mut self, ticket: u64) -> Option<Held> {
        self.held.retain(|h| h.since.elapsed() < HOLD_FOR);
        let at = self.held.iter().position(|h| h.ticket == ticket)?;
        Some(self.held.remove(at))
    }
}

/// Stable identity of a song, the same for the queue and playlists.
fn key(song: &TrackEntry) -> &str {
    song.canonical_key.as_deref().unwrap_or(&song.source_url)
}

impl MusicBotEngine {
    pub(super) async fn enqueue(
        &self,
        sources: Vec<MusicSource>,
        placement: MusicPlacement,
        shuffle: bool,
        ask_duplicates: bool,
        nick: &str,
    ) -> BotPanelResponse {
        let (mut songs, skipped) = match self.resolve_sources(sources, nick).await {
            Ok(resolved) => resolved,
            Err(err) => return failed(err),
        };
        if shuffle {
            songs.shuffle(&mut rand::rng());
        }
        // "Play now" on a song that is coming up anyway is deliberate.
        let ask = ask_duplicates && placement != MusicPlacement::Now;
        self.add(Target::Queue(placement), songs, skipped, ask, nick)
            .await
    }

    pub(super) async fn add_to_playlist(
        &self,
        playlist_id: i64,
        sources: Vec<MusicSource>,
        ask_duplicates: bool,
        nick: &str,
    ) -> BotPanelResponse {
        let links: Vec<String> = sources
            .iter()
            .filter_map(|s| match s {
                MusicSource::Link { url } if is_playlist_link(url) => Some(url.clone()),
                _ => None,
            })
            .collect();
        let (songs, skipped) = match self.resolve_sources(sources, nick).await {
            Ok(resolved) => resolved,
            Err(err) => return failed(err),
        };
        let target = Target::Playlist(playlist_id);
        let response = self.add(target, songs, skipped, ask_duplicates, nick).await;
        if skipped == 0 && matches!(response, BotPanelResponse::Done { .. }) {
            // Remembered so "new releases" knows what a discography was made from.
            for link in links {
                let _ = self.core.cache.add_playlist_source(playlist_id, link).await;
            }
        }
        response
    }

    /// Finish an addition that was held back because of duplicates.
    pub(super) async fn resolve_duplicates(
        &self,
        ticket: u64,
        choice: MusicDuplicates,
        nick: &str,
    ) -> BotPanelResponse {
        let held = self.core.held.lock().await.take(ticket);
        let Some(mut held) = held else {
            return failed("that took too long; add the songs again");
        };
        if choice == MusicDuplicates::Skip {
            // Compared again: the queue may have moved on since the question.
            let there = match self.keys_at(held.target).await {
                Ok(keys) => keys,
                Err(err) => return failed(err),
            };
            held.songs.retain(|s| !there.contains(key(s)));
            if held.songs.is_empty() {
                return done("Nothing added: every song was already there.");
            }
        }
        self.add(held.target, held.songs, held.skipped, false, nick)
            .await
    }

    async fn add(
        &self,
        target: Target,
        songs: Vec<TrackEntry>,
        skipped: usize,
        ask: bool,
        nick: &str,
    ) -> BotPanelResponse {
        if ask {
            let there = match self.keys_at(target).await {
                Ok(keys) => keys,
                Err(err) => return failed(err),
            };
            let duplicates: Vec<&TrackEntry> =
                songs.iter().filter(|s| there.contains(key(s))).collect();
            if !duplicates.is_empty() {
                let count = u32::try_from(duplicates.len()).unwrap_or(u32::MAX);
                let titles = duplicates
                    .iter()
                    .take(NAMED_DUPLICATES)
                    .map(|s| clip_panel_text(&s.title))
                    .collect();
                let total = u32::try_from(songs.len()).unwrap_or(u32::MAX);
                let ticket = self.core.held.lock().await.hold(target, songs, skipped);
                return BotPanelResponse::Music(MusicResponse::Duplicates {
                    ticket,
                    duplicates: count,
                    total,
                    titles,
                });
            }
        }
        let response = match target {
            Target::Queue(placement) => self.place_in_queue(songs, placement).await,
            Target::Playlist(id) => self.append_to_playlist(id, &songs, nick).await,
        };
        match response {
            BotPanelResponse::Done { message: Some(m) } if skipped > 0 => {
                done(format!("{m} {skipped} could not be loaded."))
            }
            other => other,
        }
    }

    /// Keys of the songs already playing or coming up, or in the playlist. Songs that have been
    /// played do not count: queueing them again is normal.
    async fn keys_at(&self, target: Target) -> Result<HashSet<String>, BotError> {
        match target {
            Target::Queue(_) => {
                let st = self.core.state.lock().await;
                let items = st.playlist.items();
                let from = st.playlist.current_index().unwrap_or(items.len());
                Ok(items[from..].iter().map(|s| key(s).to_string()).collect())
            }
            Target::Playlist(id) => self.core.cache.playlist_keys(id).await,
        }
    }

    /// The songs of every source in order, and how many sources were skipped because they failed.
    /// An error only when nothing at all could be read.
    async fn resolve_sources(
        &self,
        sources: Vec<MusicSource>,
        nick: &str,
    ) -> Result<(Vec<TrackEntry>, usize), BotError> {
        if sources.len() > MAX_MUSIC_BATCH {
            return Err(BotError::Rejected(format!(
                "pick at most {MAX_MUSIC_BATCH} songs at once"
            )));
        }
        let mut entries = Vec::new();
        let (mut skipped, mut last_error) = (0, None);
        for source in sources {
            match self.resolve_source(source, nick).await {
                Ok(songs) => entries.extend(songs),
                Err(err) => {
                    skipped += 1;
                    last_error = Some(err);
                }
            }
        }
        match last_error {
            Some(err) if entries.is_empty() => Err(err),
            _ => Ok((entries, skipped)),
        }
    }

    async fn append_to_playlist(
        &self,
        id: i64,
        entries: &[TrackEntry],
        nick: &str,
    ) -> BotPanelResponse {
        let cache = &self.core.cache;
        let name = match cache.playlist(id).await {
            Ok(Some(p)) => p.name,
            Ok(None) => return failed("that playlist no longer exists"),
            Err(err) => return failed(err),
        };
        let songs: Vec<SavedSong> = entries.iter().map(SavedSong::from_entry).collect();
        match cache.add_playlist_items(id, songs, nick.to_string()).await {
            Ok(n) => done(format!("Added {n} song{} to \"{name}\".", plural(n))),
            Err(err) => failed(err),
        }
    }

    /// Put `entries` in the queue at `placement`, starting playback when idle or asked to.
    async fn place_in_queue(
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
            if len + count > MAX_SONGS {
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
            return failed(format!("the queue is full ({MAX_SONGS} songs)"));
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn held_additions_are_taken_once_and_bounded() {
        let mut held = HeldAdditions::default();
        let first = held.hold(Target::Playlist(1), Vec::new(), 0);
        let second = held.hold(Target::Queue(MusicPlacement::Next), Vec::new(), 2);
        assert_ne!(first, second);
        assert_eq!(held.take(second).map(|h| h.skipped), Some(2));
        assert!(held.take(second).is_none());
        for _ in 0..MAX_HELD {
            held.hold(Target::Playlist(1), Vec::new(), 0);
        }
        assert_eq!(held.held.len(), MAX_HELD);
        assert!(held.take(first).is_none(), "the oldest gave way");
    }
}
