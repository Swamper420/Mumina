//! Library, history, playlist and thumbnail handlers for `MusicPanel`.

use std::path::PathBuf;

use mumina_protocol::{
    BotPanelResponse, MAX_PANEL_PAGE, MusicHistoryEntry, MusicLibraryEntry, MusicLibrarySort,
    MusicPlaylistItem, MusicPlaylistKind, MusicPlaylistSummary, MusicReleaseInfo, MusicResponse,
    MusicSource,
};

use super::MusicBotEngine;
use crate::BotError;
use crate::music::MAX_SONGS;
use crate::music::library::{LibraryRow, SavedSong, cover_key_album, picture_key_artist};
use crate::music::thumb::{
    MAX_THUMBNAIL_PX, album_cover_url, fetch_preview_thumbnail, has_remote_cover, is_album_cover,
    remote_cover_urls, square_cover_jpeg,
};

use super::panel_publish::{cached_track_view, done, failed, plural, saved_track_view};

/// Largest square a saved (512 px wide, 16:9) picture has.
const SAVED_COVER_PX: u16 = 288;

/// How a new playlist is filed.
pub(super) struct Filing {
    pub(super) kind: MusicPlaylistKind,
    pub(super) artist: Option<String>,
    pub(super) release: MusicReleaseInfo,
}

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
                        release: p.release,
                        artist_key: p.artist_key,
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
        filing: Filing,
        nick: &str,
    ) -> Result<i64, BotError> {
        let cache = &self.core.cache;
        let id = cache.create_playlist(name, nick.to_string()).await?;
        if filing.kind != MusicPlaylistKind::Playlist
            && let Err(err) = self.file_playlist(id, filing).await
        {
            cache.delete_playlist(id).await?;
            return Err(err);
        }
        Ok(id)
    }

    /// File a playlist under a kind; returns its name.
    pub(super) async fn file_playlist(&self, id: i64, filing: Filing) -> Result<String, BotError> {
        let cache = &self.core.cache;
        let Filing {
            kind,
            artist,
            release,
        } = filing;
        let name = cache.set_playlist_kind(id, kind, artist.clone()).await?;
        if kind == MusicPlaylistKind::Album {
            cache.set_release_info(id, release).await?;
        }
        if let Some(artist) = artist
            && kind != MusicPlaylistKind::Playlist
            && !release.is_complete()
        {
            cache.check_artist_in(artist, 0).await?;
        }
        Ok(name)
    }

    pub(super) async fn create_playlist(
        &self,
        name: String,
        from_queue: bool,
        filing: Filing,
        nick: &str,
    ) -> BotPanelResponse {
        let id = match self.new_playlist(name.clone(), filing, nick).await {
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

    /// A cover that is not saved with a downloaded song (artist pictures, album covers, search
    /// results, unplayed or high-res song covers), served from the in-memory cache, the on-disk
    /// preview store, or fetched once from the remote URL and persisted to disk.
    async fn preview_thumbnail(&self, key: &str, max_px: u16) -> Option<Vec<u8>> {
        let (ready, known_url) = {
            let thumbs = self.core.preview_thumbs.lock().await;
            (thumbs.get_jpeg(key, max_px), thumbs.get_url(key))
        };
        if ready.is_some() {
            return ready;
        }
        if let Ok(Some(jpeg)) = self
            .core
            .cache
            .load_preview_thumb(key.to_string(), max_px)
            .await
        {
            self.core.preview_thumbs.lock().await.insert_jpeg(
                key.to_string(),
                max_px,
                jpeg.clone(),
            );
            return Some(jpeg);
        }
        let mut urls = remote_cover_urls(key, max_px);
        urls.extend(known_url.map(|url| album_cover_url(&url, max_px)));
        if let Some(artist) = picture_key_artist(key) {
            let saved = self.core.cache.artist_picture(artist.to_string()).await;
            urls.extend(saved.ok().flatten());
        } else if let Some(album) = cover_key_album(key) {
            let (cover, song) = self.core.cache.album_cover(album).await.unwrap_or_default();
            urls.extend(cover.map(|url| album_cover_url(&url, max_px)));
            urls.extend(song.iter().flat_map(|key| remote_cover_urls(key, max_px)));
        }
        for url in urls {
            if let Some(jpeg) = fetch_preview_thumbnail(&self.core.http, &url, max_px).await {
                self.core.preview_thumbs.lock().await.insert_jpeg(
                    key.to_string(),
                    max_px,
                    jpeg.clone(),
                );
                if let Err(err) = self
                    .core
                    .cache
                    .store_preview_thumb(key.to_string(), max_px, jpeg.clone())
                    .await
                {
                    tracing::warn!(error = %err, key, "could not persist preview thumbnail");
                }
                return Some(jpeg);
            }
        }
        None
    }

    /// Resolve a release/playlist link and save it as a new playlist in one atomic step.
    pub(super) async fn create_playlist_from_link(
        &self,
        name: String,
        url: String,
        filing: Filing,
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
            .new_playlist(trimmed_name.to_string(), filing, nick)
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
                let cache = &self.core.cache;
                let cover = self.core.preview_thumbs.lock().await.get_url(&url);
                if let Some(cover) = cover.filter(|url| is_album_cover(url)) {
                    let _ = cache.set_album_cover(playlist_id, cover).await;
                }
                let _ = cache.add_playlist_source(playlist_id, url).await;
                done(format!(
                    "Saved {n} song{} as \"{trimmed_name}\".",
                    plural(n)
                ))
            }
            Err(err) => failed(err),
        }
    }
}
