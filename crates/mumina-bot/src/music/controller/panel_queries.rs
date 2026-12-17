//! Library, history, playlist, thumbnail, and YouTube search handlers for `MusicPanel`.

use mumina_protocol::{
    BotPanelResponse, MAX_ARTIST_RELEASES, MAX_CHANNEL_RESULTS, MAX_PANEL_PAGE, MAX_SEARCH_RESULTS,
    MusicChannel, MusicHistoryEntry, MusicLibraryEntry, MusicLibrarySort, MusicPlaylistItem,
    MusicPlaylistSummary, MusicRelease, MusicResponse, MusicSource, MusicTrack, clip_panel_text,
};

use super::MusicBotEngine;
use crate::music::library::{LibraryRow, MAX_PLAYLIST_ITEMS, SavedSong};
use crate::music::thumb::{MAX_THUMBNAIL_PX, decode_and_scale_to_jpeg, fetch_preview_thumbnail};

use super::panel_publish::{
    artist, cached_track_view, done, failed, plural, saved_track_view, web_link,
};

impl MusicBotEngine {
    pub(super) async fn history(&self, offset: u32, limit: u16) -> BotPanelResponse {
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

    pub(super) async fn library(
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

    pub(super) async fn playlists(&self) -> BotPanelResponse {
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

    pub(super) async fn playlist_items(&self, playlist_id: i64) -> BotPanelResponse {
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

    pub(super) async fn create_playlist(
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

    pub(super) async fn add_to_playlist(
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
    pub(super) async fn thumbnail(&self, key: String, max_px: u16) -> BotPanelResponse {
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
    pub(super) async fn preview_thumbnail(&self, key: String, max_px: u16) -> BotPanelResponse {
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
    pub(super) async fn search_youtube(&self, query: String, limit: u8) -> BotPanelResponse {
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
    pub(super) async fn search_channels(&self, query: String, limit: u8) -> BotPanelResponse {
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
    pub(super) async fn channel_releases(&self, channel_url: String) -> BotPanelResponse {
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
    pub(super) async fn create_playlist_from_link(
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
