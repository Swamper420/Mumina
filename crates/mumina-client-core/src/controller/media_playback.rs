//! Native playback of chat video/audio attachments (see `crate::media_player`).

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use mumina_video::DecodedPixelFormat;

use super::ClientController;
use crate::ClientError;
use crate::media_player::{
    MediaFramePull, MediaPlayerCommand, MediaPlayerHub, MediaPlayerInfo, MediaPlayerOptions,
    MediaPlayerStatus,
};
use crate::media_transfer::RemoteReaderInit;

impl ClientController {
    /// Fetch the server-generated JPEG thumbnail without downloading the original video.
    pub async fn download_video_thumbnail(
        &self,
        media_id: &str,
    ) -> Result<Option<Vec<u8>>, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        session.download_video_thumbnail(media_id).await
    }

    /// Download + decrypt an attachment into memory and open a native player for it, playing
    /// on the configured output device at the configured output volume.
    pub async fn open_media_player(
        &self,
        media_id: &str,
        max_width: u16,
        max_height: u16,
        format: DecodedPixelFormat,
        autoplay: bool,
    ) -> Result<MediaPlayerInfo, ClientError> {
        let settings = self.settings().await;
        let volume = f32::from(settings.output_volume_pct.min(200)) / 100.0;
        self.open_media_player_with_volume(
            media_id, max_width, max_height, format, autoplay, volume,
        )
        .await
    }

    pub(super) async fn open_media_player_with_volume(
        &self,
        media_id: &str,
        max_width: u16,
        max_height: u16,
        format: DecodedPixelFormat,
        autoplay: bool,
        volume: f32,
    ) -> Result<MediaPlayerInfo, ClientError> {
        let (session, _) = self.active_session_and_pubkey().await?;
        let options = self
            .player_options(max_width, max_height, format, autoplay, volume)
            .await;
        let hub = Arc::clone(&self.media_players);
        let RemoteReaderInit {
            reader,
            size,
            cancel,
        } = session.open_remote_media_reader(media_id).await?;
        tokio::task::spawn_blocking(move || hub.open_reader(reader, size, Some(cancel), &options))
            .await
            .map_err(|e| ClientError::MediaError(format!("media player task failed: {e}")))?
    }

    async fn player_options(
        &self,
        max_width: u16,
        max_height: u16,
        format: DecodedPixelFormat,
        autoplay: bool,
        volume: f32,
    ) -> MediaPlayerOptions {
        let settings = self.settings().await;
        MediaPlayerOptions {
            max_width,
            max_height,
            format,
            prefer_hardware: settings.video_hardware_decode,
            audio: true,
            output_device: settings.output_device.clone(),
            audio_buffer_ms: settings.audio_buffer_ms,
            volume: volume.clamp(0.0, 2.0),
            autoplay,
        }
    }

    /// The same player for a file on this device, before it is sent.
    pub async fn open_local_media_player(
        &self,
        path: PathBuf,
        max_width: u16,
        max_height: u16,
        format: DecodedPixelFormat,
        autoplay: bool,
    ) -> Result<MediaPlayerInfo, ClientError> {
        let volume = f32::from(self.settings().await.output_volume_pct.min(200)) / 100.0;
        let options = self
            .player_options(max_width, max_height, format, autoplay, volume)
            .await;
        let hub = Arc::clone(&self.media_players);
        tokio::task::spawn_blocking(move || {
            let file = std::fs::File::open(path)?;
            let size = file.metadata()?.len();
            hub.open_reader(file, size, None, &options)
        })
        .await
        .map_err(|e| ClientError::MediaError(format!("media player task failed: {e}")))?
    }

    pub fn media_player_control(
        &self,
        player_id: u32,
        command: MediaPlayerCommand,
    ) -> Result<MediaPlayerStatus, ClientError> {
        self.media_players.control(player_id, command)
    }

    pub fn media_player_status(&self, player_id: u32) -> Result<MediaPlayerStatus, ClientError> {
        self.media_players.status(player_id)
    }

    pub fn close_media_player(&self, player_id: u32) {
        self.media_players.close(player_id);
    }

    /// Long-poll the next due picture (blocking; call from `spawn_blocking`).
    #[must_use]
    pub fn pull_media_frame(
        &self,
        player_id: u32,
        after: u64,
        timeout: Duration,
    ) -> MediaFramePull {
        self.media_players.pull(player_id, after, timeout)
    }

    #[must_use]
    pub fn media_player_hub(&self) -> Arc<MediaPlayerHub> {
        Arc::clone(&self.media_players)
    }
}
