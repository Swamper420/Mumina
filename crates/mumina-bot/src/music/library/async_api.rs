//! The library methods of [`MusicCache`] on `spawn_blocking`.

use std::collections::HashSet;

use mumina_protocol::{MusicLibrarySort, MusicPlaylistKind, MusicReleaseInfo};

use super::{
    HistoryRow, LibraryPage, PlaylistItemRow, PlaylistRow, QueuedSong, SavedReleases, SavedSong,
    StoredQueue,
};
use crate::BotError;
use crate::music::cache::MusicCache;
use crate::music::downloader::AsyncMusicCache;
use crate::music::youtube_music::ResolvedRelease;

impl AsyncMusicCache {
    pub async fn record_history(
        &self,
        song: SavedSong,
        requested_by: String,
    ) -> Result<(), BotError> {
        self.run(move |c| c.record_history(&song, &requested_by))
            .await
    }

    pub async fn save_queue(
        &self,
        songs: Vec<QueuedSong>,
        current: Option<usize>,
    ) -> Result<(), BotError> {
        self.run(move |c| c.save_queue(&songs, current)).await
    }

    pub async fn save_queue_position(&self, current: Option<usize>) -> Result<(), BotError> {
        self.run(move |c| c.save_queue_position(current)).await
    }

    pub async fn load_queue(&self) -> Result<StoredQueue, BotError> {
        self.run(MusicCache::load_queue).await
    }

    pub async fn history_page(
        &self,
        offset: u32,
        limit: u16,
    ) -> Result<(Vec<HistoryRow>, u32), BotError> {
        self.run(move |c| c.history_page(offset, limit)).await
    }

    pub async fn history_entry(&self, id: i64) -> Result<Option<HistoryRow>, BotError> {
        self.run(move |c| c.history_entry(id)).await
    }

    pub async fn library_page(
        &self,
        query: String,
        sort: MusicLibrarySort,
        offset: u32,
        limit: u16,
    ) -> Result<LibraryPage, BotError> {
        self.run(move |c| c.library_page(&query, sort, offset, limit))
            .await
    }

    pub async fn list_playlists(&self) -> Result<Vec<PlaylistRow>, BotError> {
        self.run(MusicCache::list_playlists).await
    }

    pub async fn playlist(&self, id: i64) -> Result<Option<PlaylistRow>, BotError> {
        self.run(move |c| c.playlist(id)).await
    }

    pub async fn create_playlist(&self, name: String, created_by: String) -> Result<i64, BotError> {
        self.run(move |c| c.create_playlist(&name, &created_by))
            .await
    }

    pub async fn rename_playlist(&self, id: i64, name: String) -> Result<(), BotError> {
        self.run(move |c| c.rename_playlist(id, &name)).await
    }

    pub async fn set_playlist_kind(
        &self,
        id: i64,
        kind: MusicPlaylistKind,
        artist: Option<String>,
    ) -> Result<String, BotError> {
        self.run(move |c| c.set_playlist_kind(id, kind, artist.as_deref()))
            .await
    }

    pub async fn delete_playlist(&self, id: i64) -> Result<String, BotError> {
        self.run(move |c| c.delete_playlist(id)).await
    }

    pub async fn playlist_items(&self, id: i64) -> Result<Vec<PlaylistItemRow>, BotError> {
        self.run(move |c| c.playlist_items(id)).await
    }

    pub async fn playlist_page(
        &self,
        id: i64,
        offset: u32,
        limit: u16,
    ) -> Result<(Vec<PlaylistItemRow>, u32), BotError> {
        self.run(move |c| c.playlist_page(id, offset, limit)).await
    }

    pub async fn playlist_keys(&self, id: i64) -> Result<HashSet<String>, BotError> {
        self.run(move |c| c.playlist_keys(id)).await
    }

    pub async fn add_playlist_source(&self, id: i64, url: String) -> Result<(), BotError> {
        self.run(move |c| c.add_playlist_source(id, &url)).await
    }

    pub async fn set_artist_channel(&self, artist: String, url: String) -> Result<(), BotError> {
        self.run(move |c| c.set_artist_channel(&artist, &url)).await
    }

    pub async fn artist_channel(&self, artist: String) -> Result<Option<String>, BotError> {
        self.run(move |c| c.artist_channel(&artist)).await
    }

    pub async fn saved_releases(&self, artist: String) -> Result<SavedReleases, BotError> {
        self.run(move |c| c.saved_releases(&artist)).await
    }

    pub async fn set_release_info(&self, id: i64, info: MusicReleaseInfo) -> Result<(), BotError> {
        self.run(move |c| c.set_release_info(id, info)).await
    }

    pub async fn learn_releases(
        &self,
        artist: String,
        releases: Vec<ResolvedRelease>,
    ) -> Result<usize, BotError> {
        self.run(move |c| c.learn_releases(&artist, &releases))
            .await
    }

    pub async fn set_artist_picture(&self, artist: String, url: String) -> Result<(), BotError> {
        self.run(move |c| c.set_artist_picture(&artist, &url)).await
    }

    pub async fn artist_picture(&self, artist: String) -> Result<Option<String>, BotError> {
        self.run(move |c| c.artist_picture(&artist)).await
    }

    pub async fn set_album_cover(&self, id: i64, url: String) -> Result<(), BotError> {
        self.run(move |c| c.set_album_cover(id, &url)).await
    }

    /// Where the cover of album `id` is, and a song whose picture does without it.
    pub async fn album_cover(&self, id: i64) -> Result<(Option<String>, Option<String>), BotError> {
        self.run(move |c| {
            let songs = c.playlist_covers(id, MusicPlaylistKind::Album)?;
            Ok((c.album_cover(id)?, songs.into_iter().next()))
        })
        .await
    }

    pub async fn check_artist_in(&self, artist: String, secs: i64) -> Result<(), BotError> {
        self.run(move |c| c.check_artist_in(&artist, secs)).await
    }

    pub async fn artist_to_check(&self) -> Result<Option<String>, BotError> {
        self.run(MusicCache::artist_to_check).await
    }

    pub async fn playlist_item(
        &self,
        playlist_id: i64,
        item_id: i64,
    ) -> Result<Option<PlaylistItemRow>, BotError> {
        self.run(move |c| c.playlist_item(playlist_id, item_id))
            .await
    }

    pub async fn playlist_item_by_id(
        &self,
        item_id: i64,
    ) -> Result<Option<PlaylistItemRow>, BotError> {
        self.run(move |c| c.playlist_item_by_id(item_id)).await
    }

    pub async fn add_playlist_items(
        &self,
        id: i64,
        songs: Vec<SavedSong>,
        added_by: String,
    ) -> Result<usize, BotError> {
        self.run(move |c| c.add_playlist_items(id, &songs, &added_by))
            .await
    }

    pub async fn remove_playlist_items(
        &self,
        playlist_id: i64,
        item_ids: Vec<i64>,
    ) -> Result<usize, BotError> {
        self.run(move |c| c.remove_playlist_items(playlist_id, &item_ids))
            .await
    }

    pub async fn move_playlist_items(
        &self,
        playlist_id: i64,
        item_ids: Vec<i64>,
        before: Option<i64>,
    ) -> Result<usize, BotError> {
        self.run(move |c| c.move_playlist_items(playlist_id, &item_ids, before))
            .await
    }
}
