//! Bot panels: open the session's BotPanel stream on first use, expose every bot's published
//! panel (with its bot's nickname and channel), forward requests to bots, and tell the UI about
//! changes with `ControllerEvent::BotPanelsChanged`.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};
use std::time::Duration;

use mumina_protocol::{
    BotPanel, BotPanelRequest, BotPanelResponse, ChannelId, MusicRequest, MusicSource, SessionId,
};
use tokio::task::JoinHandle;

use super::{ClientController, ControllerEvent};
use crate::bot_panel::{
    BotPanels, BotPanelsStatus, PANEL_REQUEST_TIMEOUT, PANEL_SLOW_REQUEST_TIMEOUT,
};
use crate::bot_song::SavedBotSong;
use crate::chat::unique_destination_path;
use crate::session::ClientSession;
use crate::{ClientError, TransferObserver};

/// The BotPanel stream of one session, plus the task that reports its changes.
pub(super) struct BotPanelsHandle {
    session: Weak<ClientSession>,
    panels: Arc<BotPanels>,
    pump: JoinHandle<()>,
}

impl Drop for BotPanelsHandle {
    fn drop(&mut self) {
        self.pump.abort();
    }
}

/// One bot's panel as the UI shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotPanelView {
    pub bot_session_id: SessionId,
    pub bot_nickname: String,
    /// The bot's voice channel.
    pub channel_id: Option<ChannelId>,
    pub panel: BotPanel,
    /// Time since the bot produced `panel` (advance time-based fields by this much).
    pub age: Duration,
}

/// Every published bot panel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BotPanelsView {
    pub status: BotPanelsStatus,
    pub panels: Vec<BotPanelView>,
}

/// How long to wait for a bot's answer to `request`.
#[must_use]
pub fn panel_request_timeout(request: &BotPanelRequest) -> Duration {
    let slow_source = |s: &MusicSource| {
        matches!(
            s,
            MusicSource::Link { .. } | MusicSource::Search { .. } | MusicSource::Playlist { .. }
        )
    };
    match request {
        BotPanelRequest::Music(
            MusicRequest::Enqueue { source, .. } | MusicRequest::AddToPlaylist { source, .. },
        ) if slow_source(source) => PANEL_SLOW_REQUEST_TIMEOUT,
        BotPanelRequest::Music(
            MusicRequest::Search { .. }
            | MusicRequest::SearchChannels { .. }
            | MusicRequest::ChannelReleases { .. }
            | MusicRequest::CreatePlaylistFromLink { .. },
        ) => PANEL_SLOW_REQUEST_TIMEOUT,
        BotPanelRequest::Music(_) => PANEL_REQUEST_TIMEOUT,
    }
}

impl ClientController {
    /// Every bot panel published on the server (opens the BotPanel stream on first use).
    pub async fn bot_panels(&self) -> Result<BotPanelsView, ClientError> {
        let session = self.active_session_and_pubkey().await?.0;
        let panels = self.bot_panels_handle(&session).await?;
        let peers = session.peers().await;
        let views = panels
            .panels()
            .into_iter()
            .map(|live| {
                let peer = peers.iter().find(|p| p.session_id == live.bot_session_id);
                BotPanelView {
                    bot_session_id: live.bot_session_id,
                    bot_nickname: peer.map_or_else(
                        || format!("Bot #{}", live.bot_session_id),
                        |p| p.nickname.clone(),
                    ),
                    channel_id: peer.and_then(|p| p.channel_id),
                    age: live.age(),
                    panel: live.panel,
                }
            })
            .collect();
        Ok(BotPanelsView {
            status: panels.status(),
            panels: views,
        })
    }

    /// Send `request` to bot `bot_session_id` and wait for its answer.
    pub async fn bot_panel_request(
        &self,
        bot_session_id: SessionId,
        request: BotPanelRequest,
    ) -> Result<BotPanelResponse, ClientError> {
        let session = self.active_session_and_pubkey().await?.0;
        let panels = self.bot_panels_handle(&session).await?;
        let timeout = panel_request_timeout(&request);
        panels.request(bot_session_id, request, timeout).await
    }

    /// Save the audio file of song `key` (as in `MusicTrack::key`) from music bot
    /// `bot_session_id` into the downloads folder, under a name that does not clash.
    pub async fn save_bot_song_to_downloads(
        &self,
        bot_session_id: SessionId,
        key: &str,
        observer: &TransferObserver,
    ) -> Result<SavedBotSong, ClientError> {
        static NEXT_TMP: AtomicU64 = AtomicU64::new(0);
        let session = self.active_session_and_pubkey().await?.0;
        let panels = self.bot_panels_handle(&session).await?;
        let downloads_dir = self.state.read().await.downloads_dir.clone();
        tokio::fs::create_dir_all(&downloads_dir).await?;
        let tmp = downloads_dir.join(format!(
            ".mumina-song.{}.{}.download",
            std::process::id(),
            NEXT_TMP.fetch_add(1, Ordering::Relaxed)
        ));
        let obs = observer.with_default_limit(Arc::clone(&self.download_limit_bps));
        let info = match panels
            .download_song_file(bot_session_id, key, &tmp, &obs)
            .await
        {
            Ok(info) => info,
            Err(err) => {
                let _ = tokio::fs::remove_file(&tmp).await;
                return Err(err);
            }
        };
        let dest = unique_destination_path(&downloads_dir, &info.file_name);
        if let Err(err) = tokio::fs::rename(&tmp, &dest).await {
            let _ = tokio::fs::remove_file(&tmp).await;
            return Err(ClientError::Io(err));
        }
        Ok(SavedBotSong {
            file_name: dest.file_name().map_or_else(
                || info.file_name.clone(),
                |n| n.to_string_lossy().into_owned(),
            ),
            path: dest,
            byte_len: info.byte_len,
        })
    }

    async fn bot_panels_handle(
        &self,
        session: &Arc<ClientSession>,
    ) -> Result<Arc<BotPanels>, ClientError> {
        let mut guard = self.state.write().await;
        if let Some(handle) = &guard.bot_panels {
            let same_session = handle
                .session
                .upgrade()
                .is_some_and(|s| Arc::ptr_eq(&s, session));
            if same_session && handle.panels.is_open() {
                return Ok(Arc::clone(&handle.panels));
            }
        }
        let panels = Arc::new(session.open_bot_panels().await?);
        let mut revision = panels.revision();
        let events_tx = self.events_tx.clone();
        let pump = tokio::spawn(async move {
            while revision.changed().await.is_ok() {
                let _ = events_tx.send(ControllerEvent::BotPanelsChanged);
            }
        });
        guard.bot_panels = Some(BotPanelsHandle {
            session: Arc::downgrade(session),
            panels: Arc::clone(&panels),
            pump,
        });
        Ok(panels)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use mumina_protocol::MusicPlacement;

    #[test]
    fn link_and_search_requests_wait_longer() {
        let slow = BotPanelRequest::Music(MusicRequest::Enqueue {
            source: MusicSource::Search {
                query: "lofi".into(),
            },
            placement: MusicPlacement::End,
        });
        let quick = BotPanelRequest::Music(MusicRequest::Enqueue {
            source: MusicSource::Library { track_id: 1 },
            placement: MusicPlacement::Now,
        });
        assert_eq!(panel_request_timeout(&slow), PANEL_SLOW_REQUEST_TIMEOUT);
        assert_eq!(
            panel_request_timeout(&BotPanelRequest::Music(MusicRequest::Search {
                query: "lofi".into(),
                limit: 5,
            })),
            PANEL_SLOW_REQUEST_TIMEOUT
        );
        assert_eq!(
            panel_request_timeout(&BotPanelRequest::Music(MusicRequest::SearchChannels {
                query: "daft punk".into(),
                limit: 5,
            })),
            PANEL_SLOW_REQUEST_TIMEOUT
        );
        assert_eq!(
            panel_request_timeout(&BotPanelRequest::Music(MusicRequest::ChannelReleases {
                channel_url: "https://www.youtube.com/@DaftPunk".into(),
            })),
            PANEL_SLOW_REQUEST_TIMEOUT
        );
        assert_eq!(
            panel_request_timeout(&BotPanelRequest::Music(
                MusicRequest::CreatePlaylistFromLink {
                    name: "Discovery".into(),
                    url: "https://www.youtube.com/playlist?list=PL1".into(),
                }
            )),
            PANEL_SLOW_REQUEST_TIMEOUT
        );
        assert_eq!(panel_request_timeout(&quick), PANEL_REQUEST_TIMEOUT);
        assert_eq!(
            panel_request_timeout(&BotPanelRequest::Music(MusicRequest::Pause)),
            PANEL_REQUEST_TIMEOUT
        );
    }
}
