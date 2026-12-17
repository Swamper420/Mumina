//! Interactive `MusicPanel` request routing and queue mutations.

use std::sync::Arc;

use mumina_client_core::IncomingPanelRequest;
use mumina_protocol::{
    BotPanelRequest, BotPanelResponse, MAX_PANEL_PAGE, MusicPlacement, MusicRequest, MusicResponse,
    MusicSource,
};
use tracing::debug;

use super::{MusicBotEngine, Origin, entry_from_cached};
use crate::BotError;
use crate::commands::SeekTarget;
use crate::music::commands::MusicCommand;
use crate::music::playlist::{PlaybackStatus, TrackEntry};

/// Songs the queue may hold.
const MAX_QUEUE: usize = 2_000;

pub(super) use super::panel_publish::{PanelPublisher, failed};
use super::panel_publish::{
    done, entry_from_saved, index, is_playlist_link, is_quick, repeat_mode, track_view,
};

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
    pub(super) async fn resolve_source(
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
}

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use mumina_protocol::{MusicPanel, MusicStatus, MusicTrack};

    use crate::music::SavedSong;

    use super::super::panel_publish::{needs_publish, saved_track_view};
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
