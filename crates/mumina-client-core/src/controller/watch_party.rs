//! Watch parties: start/control a channel's synchronized attachment playback and keep a local
//! native player (`MediaPlayerHub`) locked to the party clock.

use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_protocol::{ChannelId, WatchPartyAction};
use mumina_video::DecodedPixelFormat;
use serde::{Deserialize, Serialize};
use tokio::task::JoinHandle;

use super::{ClientController, ControllerEvent, ControllerState};
use crate::ClientError;
use crate::media_player::{MediaPlayerHub, MediaPlayerInfo};
use crate::session::ClientSession;
use crate::watch_party::{WATCH_PARTY_SEEK_COOLDOWN, plan_watch_party_sync};

/// How often the local party player is compared against the party clock.
const SYNC_INTERVAL: Duration = Duration::from_millis(200);

/// Default playback volume for Watch Together players (20%) so videos don't drown out voice chat.
pub const DEFAULT_WATCH_PARTY_VOLUME: f32 = 0.20;

/// The local player following the party of the current channel.
pub(super) struct PartyPlayer {
    channel_id: ChannelId,
    media_id: String,
    info: MediaPlayerInfo,
    hub: Arc<MediaPlayerHub>,
    sync_task: JoinHandle<()>,
}

impl PartyPlayer {
    fn shutdown(self) {
        self.sync_task.abort();
        self.hub.close(self.info.player_id);
    }

    pub(super) const fn channel_id(&self) -> ChannelId {
        self.channel_id
    }

    pub(super) fn view(&self) -> WatchPartyPlayerView {
        WatchPartyPlayerView {
            channel_id: self.channel_id,
            media_id: self.media_id.clone(),
            player: self.info.clone(),
        }
    }
}

/// The local watch-party player, as shown to the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchPartyPlayerView {
    pub channel_id: ChannelId,
    pub media_id: String,
    pub player: MediaPlayerInfo,
}

impl ControllerState {
    /// Close the local party player (party ended, channel left, disconnected). Returns whether
    /// one was open.
    pub(super) fn leave_watch_party(&mut self) -> bool {
        self.party_player
            .take()
            .map(PartyPlayer::shutdown)
            .is_some()
    }

    /// Close the local party player if it no longer belongs to the channel we are in.
    pub(super) fn drop_party_player_outside(&mut self, channel_id: Option<ChannelId>) {
        if self
            .party_player
            .as_ref()
            .is_some_and(|p| Some(p.channel_id) != channel_id)
        {
            self.leave_watch_party();
        }
    }
}

impl ClientController {
    async fn party_session(&self) -> Result<(Arc<ClientSession>, ChannelId), ClientError> {
        let guard = self.state.read().await;
        let session = guard.session.clone().ok_or(ClientError::NotConnected)?;
        let channel_id = guard.current_channel_id.ok_or_else(|| {
            ClientError::InvalidInput("join a voice channel to use watch parties".into())
        })?;
        Ok((session, channel_id))
    }

    /// Start (or replace) the watch party of the current voice channel with an uploaded
    /// audio/video attachment. Everyone in the channel plays it in step.
    pub async fn start_watch_party(&self, media_id: String) -> Result<(), ClientError> {
        let (session, _) = self.party_session().await?;
        session.start_watch_party(media_id, None).await
    }

    /// Play / pause / seek the current channel's watch party for everyone.
    pub async fn watch_party_control(&self, action: WatchPartyAction) -> Result<(), ClientError> {
        let (session, _) = self.party_session().await?;
        session.control_watch_party(action).await
    }

    /// End the current channel's watch party for everyone.
    pub async fn stop_watch_party(&self) -> Result<(), ClientError> {
        let (session, _) = self.party_session().await?;
        session.stop_watch_party().await
    }

    /// Open (download + decrypt + probe) a local player for the current channel's party and keep
    /// it in step with the party clock. Re-joining the same media returns the open player.
    pub async fn join_watch_party(
        &self,
        max_width: u16,
        max_height: u16,
        format: DecodedPixelFormat,
    ) -> Result<MediaPlayerInfo, ClientError> {
        let (session, channel_id) = self.party_session().await?;
        let party = session.watch_party(channel_id).await.ok_or_else(|| {
            ClientError::InvalidInput("there is no watch party in this channel".into())
        })?;
        let media_id = party.state.media.media_id.clone();
        {
            let guard = self.state.read().await;
            if let Some(open) = &guard.party_player
                && open.channel_id == channel_id
                && open.media_id == media_id
                && self.media_players.status(open.info.player_id).is_ok()
            {
                return Ok(open.info.clone());
            }
        }

        let info = self
            .open_media_player_with_volume(
                &media_id,
                max_width,
                max_height,
                format,
                false,
                DEFAULT_WATCH_PARTY_VOLUME,
            )
            .await?;

        let sync_task = tokio::spawn(run_party_sync(
            Arc::clone(&session),
            Arc::clone(&self.media_players),
            channel_id,
            media_id.clone(),
            info.player_id,
        ));
        let player = PartyPlayer {
            channel_id,
            media_id,
            info: info.clone(),
            hub: Arc::clone(&self.media_players),
            sync_task,
        };
        let snap = {
            let mut guard = self.state.write().await;
            // The channel may have changed (or the session dropped) while we were downloading.
            if guard.current_channel_id != Some(channel_id) || guard.session.is_none() {
                player.shutdown();
                return Err(ClientError::InvalidInput(
                    "left the channel before the watch party opened".into(),
                ));
            }
            guard.leave_watch_party();
            guard.party_player = Some(player);
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
        Ok(info)
    }

    /// Stop watching locally (the party continues for everyone else).
    pub async fn leave_watch_party(&self) {
        let snap = {
            let mut guard = self.state.write().await;
            if !guard.leave_watch_party() {
                return;
            }
            guard.build_snapshot().await
        };
        let _ = self
            .events_tx
            .send(ControllerEvent::StateChanged(Box::new(snap)));
    }
}

/// Follow the party clock until the party ends or switches media (the controller closes or
/// replaces the player in those cases).
async fn run_party_sync(
    session: Arc<ClientSession>,
    hub: Arc<MediaPlayerHub>,
    channel_id: ChannelId,
    media_id: String,
    player_id: u32,
) {
    let mut interval = tokio::time::interval(SYNC_INTERVAL);
    let mut last_seek: Option<Instant> = None;
    let mut last_revision: Option<u32> = None;
    loop {
        interval.tick().await;
        let Some(party) = session.watch_party(channel_id).await else {
            break;
        };
        if party.state.media.media_id != media_id {
            break;
        }
        let Ok(status) = hub.status(player_id) else {
            break;
        };
        // A new party action (someone seeked) always takes effect immediately.
        let revision_changed = last_revision != Some(party.state.revision);
        last_revision = Some(party.state.revision);
        let may_seek =
            revision_changed || last_seek.is_none_or(|t| t.elapsed() >= WATCH_PARTY_SEEK_COOLDOWN);
        for command in
            plan_watch_party_sync(party.position_now(), party.state.playing, &status, may_seek)
        {
            if matches!(
                command,
                crate::media_player::MediaPlayerCommand::Seek { .. }
            ) {
                last_seek = Some(Instant::now());
            }
            if hub.control(player_id, command).is_err() {
                return;
            }
        }
    }
}
