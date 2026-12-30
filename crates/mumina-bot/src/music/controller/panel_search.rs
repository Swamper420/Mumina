//! Searches on YouTube Music and YouTube, and artists' releases, for `MusicPanel`.

use mumina_protocol::{
    BotPanelResponse, MAX_CHANNEL_RESULTS, MAX_SEARCH_RESULTS, MusicChannel, MusicRelease,
    MusicResponse, MusicTrack, clip_panel_text,
};
use tracing::debug;

use super::MusicBotEngine;
use super::panel_publish::{artist, cached_track_view, failed, web_link};
use crate::BotError;
use crate::music::youtube_music::{ResolvedChannel, ResolvedChannelReleases, ResolvedRelease};
use crate::music::ytdlp::ResolvedTrack;

impl MusicBotEngine {
    /// Videos on YouTube.
    pub(super) async fn search_youtube(&self, query: String, limit: u8) -> BotPanelResponse {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return failed("type something to search for");
        }
        let limit = usize::from(limit.clamp(1, MAX_SEARCH_RESULTS));
        let found = match self.core.resolver.search_youtube_many(trimmed, limit).await {
            Ok(tracks) => tracks,
            Err(err) => return failed(format!("YouTube search failed: {err}")),
        };
        BotPanelResponse::Music(MusicResponse::SearchResults {
            query: clip_panel_text(trimmed),
            tracks: self.track_views(found).await,
            artists: Vec::new(),
            albums: Vec::new(),
        })
    }

    /// Songs, albums and artists on YouTube Music.
    pub(super) async fn search_music(&self, query: String, limit: u8) -> BotPanelResponse {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return failed("type something to search for");
        }
        let limit = usize::from(limit.clamp(1, MAX_SEARCH_RESULTS));
        let resolver = &self.core.resolver;
        let (songs, albums, artists) = tokio::join!(
            resolver.search_songs(trimmed, limit),
            resolver.search_albums(trimmed, limit),
            resolver.search_channels(trimmed, limit),
        );
        // Two kinds of results are better than none.
        if let (Err(err), Err(_), Err(_)) = (&songs, &albums, &artists) {
            return failed(format!("YouTube Music search failed: {err}"));
        }
        let problems = [
            songs.as_ref().err(),
            albums.as_ref().err(),
            artists.as_ref().err(),
        ];
        for err in problems.into_iter().flatten() {
            debug!(error = %err, "part of a YouTube Music search failed");
        }
        BotPanelResponse::Music(MusicResponse::SearchResults {
            query: clip_panel_text(trimmed),
            tracks: self.track_views(songs.unwrap_or_default()).await,
            artists: self.artist_views(artists.unwrap_or_default()).await,
            albums: self.release_views(albums.unwrap_or_default()).await,
        })
    }

    /// Artists on YouTube Music with a name like this.
    pub(super) async fn search_channels(&self, query: String, limit: u8) -> BotPanelResponse {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return failed("type an artist name to search for");
        }
        let limit = usize::from(limit.clamp(1, MAX_CHANNEL_RESULTS));
        match self.core.resolver.search_channels(trimmed, limit).await {
            Ok(found) => BotPanelResponse::Music(MusicResponse::Channels {
                query: clip_panel_text(trimmed),
                channels: self.artist_views(found).await,
            }),
            Err(err) => failed(format!("YouTube Music search failed: {err}")),
        }
    }

    /// Releases (albums, EPs, singles) of the artist with this channel.
    pub(super) async fn channel_releases(&self, channel_url: String) -> BotPanelResponse {
        let resolved = match self.core.releases_of(&channel_url).await {
            Ok(r) => r,
            Err(err) => return failed(err),
        };
        if let Err(err) = self.remember_channel(&resolved, channel_url).await {
            debug!(error = %err, "could not remember an artist's channel");
        }
        self.releases_answer(resolved).await
    }

    async fn remember_channel(
        &self,
        found: &ResolvedChannelReleases,
        channel_url: String,
    ) -> Result<(), BotError> {
        let cache = &self.core.cache;
        let artist = &found.channel_name;
        cache
            .set_artist_channel(artist.clone(), channel_url)
            .await?;
        if let Some(url) = &found.picture_url {
            cache
                .set_artist_picture(artist.clone(), url.clone())
                .await?;
        }
        self.core.learn_releases(artist, found).await?;
        Ok(())
    }

    /// Releases of `artist` that no saved album or discography of theirs came from.
    pub(super) async fn new_releases(&self, artist: String) -> BotPanelResponse {
        let artist = artist.trim().to_string();
        if artist.is_empty() {
            return failed("say which artist to check");
        }
        let mut resolved = match self.core.artist_releases(&artist).await {
            Ok((found, _)) => found,
            Err(err) => return failed(err),
        };
        if let Err(err) = self.core.learn_releases(&artist, &resolved).await {
            debug!(error = %err, "could not update an artist's albums");
        }
        let saved = match self.core.cache.saved_releases(artist).await {
            Ok(saved) => saved,
            Err(err) => return failed(err),
        };
        resolved.releases.retain(|r| !saved.has(&r.title, &r.url));
        self.releases_answer(resolved).await
    }

    async fn releases_answer(&self, found: ResolvedChannelReleases) -> BotPanelResponse {
        BotPanelResponse::Music(MusicResponse::ChannelReleases {
            channel_name: clip_panel_text(&found.channel_name),
            releases: self.release_views(found.releases).await,
        })
    }

    /// Found songs as clients see them; saved ones are marked.
    async fn track_views(&self, found: Vec<ResolvedTrack>) -> Vec<MusicTrack> {
        let keys: Vec<String> = found.iter().map(|t| t.canonical_key.clone()).collect();
        let cached = self.core.cache.lookup_many_keys(keys).await;
        let cached = cached.unwrap_or_default();
        let mut thumbs = self.core.preview_thumbs.lock().await;
        found
            .into_iter()
            .map(|r| {
                if let Some(cached) = cached.get(&r.canonical_key) {
                    return cached_track_view(cached);
                }
                let has_thumbnail = r.thumbnail_url.is_some();
                if let Some(url) = r.thumbnail_url {
                    thumbs.register_url(r.canonical_key.clone(), url);
                }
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
            })
            .collect()
    }

    async fn artist_views(&self, found: Vec<ResolvedChannel>) -> Vec<MusicChannel> {
        let mut thumbs = self.core.preview_thumbs.lock().await;
        found
            .into_iter()
            .map(|c| {
                let has_thumbnail = c.thumbnail_url.is_some();
                if let Some(picture) = c.thumbnail_url {
                    thumbs.register_url(c.url.clone(), picture);
                }
                MusicChannel {
                    id: clip_panel_text(&c.id),
                    name: clip_panel_text(&c.name),
                    url: c.url,
                    subscribers: None,
                    description: c.description.map(|d| clip_panel_text(&d)),
                    has_thumbnail,
                }
            })
            .collect()
    }

    async fn release_views(&self, found: Vec<ResolvedRelease>) -> Vec<MusicRelease> {
        let mut thumbs = self.core.preview_thumbs.lock().await;
        found
            .into_iter()
            .map(|r| {
                let has_thumbnail = r.thumbnail_url.is_some();
                if let Some(cover) = r.thumbnail_url {
                    thumbs.register_url(r.url.clone(), cover);
                }
                MusicRelease {
                    title: clip_panel_text(&r.title),
                    url: r.url,
                    track_count: None,
                    has_thumbnail,
                    release: r.info,
                    artist: r.artist.map(|a| clip_panel_text(&a)),
                }
            })
            .collect()
    }
}
