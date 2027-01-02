//! Saving a music bot's song: the file is read from the bot in `MAX_SONG_CHUNK` pieces over the
//! BotPanel stream (`MusicRequest::SongFile`) and written to disk as it arrives.

use std::path::Path;
use std::time::Duration;

use mumina_protocol::{
    BotPanelRequest, BotPanelResponse, MAX_SONG_CHUNK, MusicRequest, MusicResponse, SessionId,
};
use tokio::io::AsyncWriteExt;

use crate::ClientError;
use crate::bot_panel::{BotPanels, PANEL_REQUEST_TIMEOUT};
use crate::media_transfer::{SpeedMeter, TransferObserver, TransferPhase};

/// Message of the error a cancelled song download ends with.
pub const SONG_DOWNLOAD_CANCELLED: &str = "Download cancelled";
/// Hard upper bound on a downloaded song file (256 MiB).
const MAX_SONG_DOWNLOAD_BYTES: u64 = 256 * 1024 * 1024;

/// A song file read from a music bot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SongFileInfo {
    /// The name the bot suggests for it (not yet cleaned for the local file system).
    pub file_name: String,
    pub byte_len: u64,
}

/// A bot's song saved to the downloads folder.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedBotSong {
    pub file_name: String,
    pub path: std::path::PathBuf,
    pub byte_len: u64,
}

impl BotPanels {
    /// Read the saved audio file of song `key` from bot `bot_session_id` into `dest`
    /// (created or truncated). `dest` is left partial on error; the caller removes it.
    pub async fn download_song_file(
        &self,
        bot_session_id: SessionId,
        key: &str,
        dest: &Path,
        observer: &TransferObserver,
    ) -> Result<SongFileInfo, ClientError> {
        let mut file = tokio::fs::File::create(dest).await?;
        let mut meter = SpeedMeter::new();
        let mut offset = 0u64;
        let mut expected: Option<(u64, String)> = None;
        loop {
            if observer.is_cancelled() {
                return Err(ClientError::MediaError(SONG_DOWNLOAD_CANCELLED.into()));
            }
            let total = expected.as_ref().map_or(0, |(t, _)| *t);
            observer
                .wait_if_paused(
                    TransferPhase::Downloading,
                    offset,
                    total,
                    SONG_DOWNLOAD_CANCELLED,
                )
                .await?;
            let request = BotPanelRequest::Music(MusicRequest::SongFile {
                key: key.to_string(),
                offset,
                max_len: MAX_SONG_CHUNK,
            });
            let answer = self
                .request(bot_session_id, request, PANEL_REQUEST_TIMEOUT)
                .await?;
            let BotPanelResponse::Music(MusicResponse::SongFile {
                file_name,
                total_bytes,
                offset: at,
                bytes,
                ..
            }) = answer
            else {
                return Err(ClientError::BotPanel(
                    "the bot gave an unexpected answer".into(),
                ));
            };
            if total_bytes > MAX_SONG_DOWNLOAD_BYTES {
                return Err(ClientError::BotPanel(
                    "the song file exceeds the 256 MiB safety limit".into(),
                ));
            }
            match &expected {
                None => expected = Some((total_bytes, file_name)),
                Some((total, _)) if *total != total_bytes => {
                    return Err(ClientError::BotPanel(
                        "the song's file changed on the bot during the download".into(),
                    ));
                }
                Some(_) => {}
            }
            if at != offset || (bytes.is_empty() && offset < total_bytes) {
                return Err(ClientError::BotPanel(
                    "the bot sent the wrong part of the song".into(),
                ));
            }
            let len = bytes.len() as u64;
            if offset.saturating_add(len) > total_bytes {
                return Err(ClientError::BotPanel(
                    "the bot sent more than the whole song".into(),
                ));
            }
            file.write_all(&bytes).await?;
            offset += len;
            let speed = meter.record(len);
            observer.report(TransferPhase::Downloading, offset, total_bytes, speed);
            if offset >= total_bytes {
                break;
            }
            let limit = observer.limit_bps();
            if limit > 0 {
                tokio::time::sleep(Duration::from_secs_f64(len as f64 / limit as f64)).await;
            }
        }
        file.flush().await?;
        file.sync_all().await?;
        let (byte_len, file_name) = expected.unwrap_or_default();
        Ok(SongFileInfo {
            file_name,
            byte_len,
        })
    }
}
