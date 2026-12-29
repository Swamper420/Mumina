//! Library, history, playlist, thumbnail, and YouTube search handlers for `MusicPanel`.

use std::path::PathBuf;

use mumina_protocol::{
    BotPanelResponse, MAX_ARTIST_RELEASES, MAX_CHANNEL_RESULTS, MAX_PANEL_PAGE, MAX_SEARCH_RESULTS,
    MusicChannel, MusicHistoryEntry, MusicLibraryEntry, MusicLibrarySort, MusicPlaylistItem,
    MusicPlaylistKind, MusicPlaylistSummary, MusicRelease, MusicResponse, MusicSource, MusicTrack,
    clip_panel_text,
};

use tracing::debug;

use super::MusicBotEngine;
use crate::BotError;
use crate::music::MAX_SONGS;
use crate::music::library::{LibraryRow, SavedSong, same_artist};
use crate::music::thumb::{
    MAX_THUMBNAIL_PX, fetch_preview_thumbnail, has_remote_cover, remote_cover_urls,
    square_cover_jpeg,
};
use crate::music::youtube_topic::is_album_link;
use crate::music::ytdlp_channels::ResolvedChannelReleases;

use super::panel_publish::{
    artist, cached_track_view, done, failed, plural, saved_track_view, web_link,
};

/// Largest square a saved (512 px wide, 16:9) picture has.
const SAVED_COVER_PX: u16 = 288;
/// Channels of the same name looked at when nobody picked the artist's.
const MAX_CHANNELS_TRIED: usize = 3;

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
                        kind: p.kind,
                        artist: p.artist,
                        cover_keys: p.cover_keys,
                    })
                    .collect(),
            )),
            Err(err) => failed(err),
        }
    }

    pub(super) async fn playlist_items(
        &self,
        playlist_id: i64,
        offset: u32,
        limit: u16,
    ) -> BotPanelResponse {
        let limit = limit.clamp(1, MAX_PANEL_PAGE);
        let page = self.core.cache.playlist_page(playlist_id, offset, limit);
        match page.await {
            Ok((items, total)) => BotPanelResponse::Music(MusicResponse::PlaylistItems {
                playlist_id,
                offset,
                total,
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

    /// Create a playlist filed under a kind; nothing stays behind when the kind is refused.
    async fn new_playlist(
        &self,
        name: String,
        (kind, artist): (MusicPlaylistKind, Option<String>),
        nick: &str,
    ) -> Result<i64, BotError> {
        let cache = &self.core.cache;
        let id = cache.create_playlist(name, nick.to_string()).await?;
        if kind != MusicPlaylistKind::Playlist
            && let Err(err) = cache.set_playlist_kind(id, kind, artist).await
        {
            cache.delete_playlist(id).await?;
            return Err(err);
        }
        Ok(id)
    }

    pub(super) async fn create_playlist(
        &self,
        name: String,
        from_queue: bool,
        filed: (MusicPlaylistKind, Option<String>),
        nick: &str,
    ) -> BotPanelResponse {
        let id = match self.new_playlist(name.clone(), filed, nick).await {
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
                .take(MAX_SONGS)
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

    /// Square cover art of `key`, at most `max_px` a side. Saved songs keep a picture on disk;
    /// for others (and for sizes the saved one is too small for) it is fetched.
    pub(super) async fn thumbnail(&self, key: String, max_px: u16) -> BotPanelResponse {
        let max_px = max_px.clamp(32, MAX_THUMBNAIL_PX);
        let saved = self.saved_cover(&key).await;
        // Saved pictures are 512 px wide, so their middle square has 288 px.
        let enough = max_px <= SAVED_COVER_PX || !has_remote_cover(&key);
        if saved.is_none() || !enough {
            let preview = self.preview_thumbnail(&key, max_px).await;
            if let Some(jpeg) = preview {
                return BotPanelResponse::Music(MusicResponse::Thumbnail { key, jpeg });
            }
        }
        let Some(path) = saved else {
            return failed("no cover art for that song");
        };
        let jpeg = tokio::task::spawn_blocking(move || {
            let bytes = std::fs::read(&path).ok()?;
            Some(square_cover_jpeg(&bytes, max_px).unwrap_or(bytes))
        })
        .await
        .ok()
        .flatten();
        match jpeg {
            Some(jpeg) => BotPanelResponse::Music(MusicResponse::Thumbnail { key, jpeg }),
            None => failed("could not read the cover art"),
        }
    }

    /// The picture stored for a queued or saved song.
    async fn saved_cover(&self, key: &str) -> Option<PathBuf> {
        let queued = {
            let st = self.core.state.lock().await;
            st.playlist
                .items()
                .iter()
                .find(|e| e.canonical_key.as_deref() == Some(key) || e.source_url == key)
                .and_then(|e| e.thumb_path.clone())
        };
        if queued.is_some() {
            return queued;
        }
        let cache = &self.core.cache;
        let by_key = cache.lookup_by_key(key.to_string()).await.ok().flatten();
        let found = match by_key {
            Some(track) => Some(track),
            None if key.starts_with("http") => {
                cache.lookup_by_url(key.to_string()).await.ok().flatten()
            }
            None => None,
        };
        found.and_then(|t| t.thumb_path)
    }

    /// A cover that is not on disk (search results, artist releases, songs never played), from the
    /// bounded in-memory cache or fetched on first request.
    async fn preview_thumbnail(&self, key: &str, max_px: u16) -> Option<Vec<u8>> {
        let (ready, known_url) = {
            let thumbs = self.core.preview_thumbs.lock().await;
            (thumbs.get_jpeg(key, max_px), thumbs.get_url(key))
        };
        if ready.is_some() {
            return ready;
        }
        for url in remote_cover_urls(key, max_px).into_iter().chain(known_url) {
            if let Some(jpeg) = fetch_preview_thumbnail(&self.core.http, &url, max_px).await {
                self.core.preview_thumbs.lock().await.insert_jpeg(
                    key.to_string(),
                    max_px,
                    jpeg.clone(),
                );
                return Some(jpeg);
            }
        }
        None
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
        let resolved = match self.releases_of(&channel_url).await {
            Ok(r) => r,
            Err(err) => return failed(err),
        };
        let remembered = self
            .core
            .cache
            .set_artist_channel(resolved.channel_name.clone(), channel_url);
        if let Err(err) = remembered.await {
            debug!(error = %err, "could not remember an artist's channel");
        }
        self.releases_answer(resolved).await
    }

    /// Releases of `artist` that no saved album or discography of theirs came from.
    pub(super) async fn new_releases(&self, artist: String) -> BotPanelResponse {
        let artist = artist.trim().to_string();
        if artist.is_empty() {
            return failed("say which artist to check");
        }
        let known = match self.core.cache.artist_channel(artist.clone()).await {
            Ok(url) => url,
            Err(err) => return failed(err),
        };
        let found = match known {
            Some(url) => self.releases_of(&url).await,
            None => self.find_artist_releases(&artist).await,
        };
        let mut resolved = match found {
            Ok(r) => r,
            Err(err) => return failed(err),
        };
        let saved = match self.core.cache.saved_releases(artist).await {
            Ok(saved) => saved,
            Err(err) => return failed(err),
        };
        resolved.releases.retain(|r| !saved.has(&r.title, &r.url));
        self.releases_answer(resolved).await
    }

    async fn releases_of(&self, channel_url: &str) -> Result<ResolvedChannelReleases, String> {
        self.core
            .resolver
            .resolve_channel_releases(channel_url, MAX_ARTIST_RELEASES)
            .await
            .map_err(|err| format!("Could not load channel releases: {err}"))
    }

    /// Releases of an artist nobody picked a channel for: from the most followed channel of that
    /// name that has albums (fan channels only have playlists).
    async fn find_artist_releases(&self, artist: &str) -> Result<ResolvedChannelReleases, String> {
        let limit = usize::from(MAX_CHANNEL_RESULTS);
        let found = self.core.resolver.search_channels(artist, limit).await;
        let mut channels = found.map_err(|err| format!("YouTube channel search failed: {err}"))?;
        channels.retain(|c| same_artist(&c.name, artist));
        channels.sort_by_key(|c| std::cmp::Reverse(c.subscribers));
        let mut problem = None;
        for channel in channels.iter().take(MAX_CHANNELS_TRIED) {
            match self.releases_of(&channel.url).await {
                Ok(mut r) => {
                    r.releases.retain(|r| is_album_link(&r.url));
                    if !r.releases.is_empty() {
                        return Ok(r);
                    }
                }
                Err(err) => problem = Some(err),
            }
        }
        Err(problem.unwrap_or_else(|| {
            format!(
                "no YouTube channel with releases by \"{artist}\" was found; import the artist once to pick it"
            )
        }))
    }

    async fn releases_answer(&self, resolved: ResolvedChannelReleases) -> BotPanelResponse {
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
        filed: (MusicPlaylistKind, Option<String>),
        nick: &str,
    ) -> BotPanelResponse {
        let trimmed_name = name.trim();
        if trimmed_name.is_empty() {
            return failed("playlist name cannot be empty");
        }
        let source = MusicSource::Link { url: url.clone() };
        let entries = match self.resolve_source(source, nick).await {
            Ok(e) => e,
            Err(err) => return failed(err),
        };
        if entries.is_empty() {
            return failed("that release has no playable tracks");
        }
        let songs: Vec<SavedSong> = entries.iter().map(SavedSong::from_entry).collect();
        let playlist_id = match self
            .new_playlist(trimmed_name.to_string(), filed, nick)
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
            Ok(n) => {
                let _ = self.core.cache.add_playlist_source(playlist_id, url).await;
                done(format!(
                    "Saved {n} song{} as \"{trimmed_name}\".",
                    plural(n)
                ))
            }
            Err(err) => failed(err),
        }
    }
}
