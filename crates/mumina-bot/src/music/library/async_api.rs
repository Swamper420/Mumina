//! The library methods of [`MusicCache`] on `spawn_blocking`.

use mumina_protocol::MusicLibrarySort;

use super::{HistoryRow, LibraryPage, PlaylistItemRow, PlaylistRow, SavedSong};
use crate::BotError;
use crate::music::cache::MusicCache;
use crate::music::downloader::AsyncMusicCache;

impl AsyncMusicCache {
    pub async fn record_history(
        &self,
        song: SavedSong,
        requested_by: String,
    ) -> Result<(), BotError> {
        self.run(move |c| c.record_history(&song, &requested_by))
            .await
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

    pub async fn delete_playlist(&self, id: i64) -> Result<String, BotError> {
        self.run(move |c| c.delete_playlist(id)).await
    }

    pub async fn playlist_items(&self, id: i64) -> Result<Vec<PlaylistItemRow>, BotError> {
        self.run(move |c| c.playlist_items(id)).await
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

    pub async fn remove_playlist_item(
        &self,
        playlist_id: i64,
        item_id: i64,
    ) -> Result<String, BotError> {
        self.run(move |c| c.remove_playlist_item(playlist_id, item_id))
            .await
    }
}
