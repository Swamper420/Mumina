//! Watch parties: one synchronized chat attachment per voice channel.
//!
//! The server stays media-blind. It only keeps each party's playback clock: `(playing,
//! anchor_position_ms, anchor: Instant)`. Every `WatchPartyState` it sends carries the position
//! extrapolated to the moment of sending, so clients only anchor it to their own monotonic clock
//! (no wall-clock synchronisation between machines is needed).
//!
//! Rules (small trusted groups):
//! - anyone in a voice channel may start (or replace), play, pause, seek and stop its party;
//! - the media must be an `audio/*` or `video/*` attachment stored on this server;
//! - anyone in the channel may queue more clips or remove queued ones;
//! - when a member's player reaches the end of the clip it sends `Advance`: the next queued clip
//!   starts from the beginning, or the party ends when the queue is empty;
//! - a party ends when stopped, when its last clip finishes, when its channel is deleted, or
//!   when its channel empties.

use std::sync::Arc;
use std::time::Instant;

use mumina_protocol::{
    AttachmentMetaDto, ChannelId, ControlMessage, MAX_WATCH_PARTY_QUEUE, SessionId,
    WatchPartyAction, WatchPartyQueueItem, WatchPartyQueueRequest, WatchPartyState,
    is_watch_party_mime,
};
use tokio::sync::{RwLock, mpsc};
use tracing::info;

use crate::server::broadcast_control;
use crate::state::ServerState;
use crate::store::ServerStore;

/// Server-side clock of one channel's party.
pub struct ActiveWatchParty {
    entry_id: u32,
    viewers: Vec<(SessionId, bool)>,
    channel_id: ChannelId,
    host_session_id: SessionId,
    host_nickname: String,
    media: AttachmentMetaDto,
    duration_ms: Option<u64>,
    playing: bool,
    anchor_position_ms: u64,
    anchor: Instant,
    revision: u32,
    changed_by: SessionId,
    queue: Vec<WatchPartyQueueItem>,
}

impl ActiveWatchParty {
    fn position_ms_at(&self, now: Instant) -> u64 {
        let elapsed = now.saturating_duration_since(self.anchor);
        self.snapshot_raw().position_after(elapsed)
    }

    fn snapshot_raw(&self) -> WatchPartyState {
        WatchPartyState {
            entry_id: self.entry_id,
            viewers: self.viewers.clone(),
            channel_id: self.channel_id,
            host_session_id: self.host_session_id,
            host_nickname: self.host_nickname.clone(),
            media: self.media.clone(),
            duration_ms: self.duration_ms,
            playing: self.playing,
            position_ms: self.anchor_position_ms,
            revision: self.revision,
            changed_by: self.changed_by,
            queue: self.queue.clone(),
        }
    }

    /// Play `item` from the start (the next clip of the queue).
    fn play_next(&mut self, item: WatchPartyQueueItem, revision: u32) {
        self.entry_id = item.entry_id;
        self.viewers.clear();
        self.media = item.media;
        self.duration_ms = self.media.details.duration_ms.filter(|d| *d > 0);
        self.host_session_id = item.added_by;
        self.host_nickname = item.added_by_nickname;
        self.playing = true;
        self.anchor_position_ms = 0;
        self.anchor = Instant::now();
        self.revision = revision;
        self.changed_by = item.added_by;
    }

    /// State with the position valid right now.
    #[must_use]
    pub fn snapshot(&self) -> WatchPartyState {
        let mut state = self.snapshot_raw();
        state.position_ms = self.position_ms_at(Instant::now());
        state
    }

    fn apply(&mut self, action: WatchPartyAction, by: SessionId, revision: u32) {
        let now = Instant::now();
        let current = self.position_ms_at(now);
        match action {
            WatchPartyAction::Play => {
                // Replaying a finished party restarts it from the beginning.
                let at_end = self.duration_ms.is_some_and(|d| current >= d);
                self.anchor_position_ms = if at_end { 0 } else { current };
                self.playing = true;
            }
            WatchPartyAction::Pause => {
                self.anchor_position_ms = current;
                self.playing = false;
            }
            WatchPartyAction::Seek { position_ms } => {
                self.anchor_position_ms = match self.duration_ms {
                    Some(d) => position_ms.min(d),
                    None => position_ms,
                };
            }
        }
        self.anchor = now;
        self.revision = revision;
        self.changed_by = by;
    }
}

/// What an `Advance` did.
pub enum PartyAdvance {
    Next(Box<WatchPartyChange>),
    Ended {
        channel_id: ChannelId,
        control_targets: Vec<mpsc::Sender<ControlMessage>>,
    },
}

/// Outcome of a party change: the state to broadcast and to whom.
pub struct WatchPartyChange {
    pub state: WatchPartyState,
    pub control_targets: Vec<mpsc::Sender<ControlMessage>>,
}

impl ServerState {
    pub(crate) fn rename_presenter(&mut self, id: SessionId, name: &str) -> Vec<WatchPartyState> {
        let mut updates = vec![];
        for party in self.watch_parties.values_mut() {
            let mut changed = false;
            if party.host_session_id == id {
                party.host_nickname = name.to_owned();
                changed = true;
            }
            for item in party.queue.iter_mut().filter(|item| item.added_by == id) {
                item.added_by_nickname = name.to_owned();
                changed = true;
            }
            if changed {
                self.party_revision = self.party_revision.wrapping_add(1).max(1);
                party.revision = self.party_revision;
                party.changed_by = id;
                updates.push(party.snapshot());
            }
        }
        updates
    }
    fn next_party_revision(&mut self) -> u32 {
        self.party_revision = self.party_revision.wrapping_add(1).max(1);
        self.party_revision
    }

    fn party_channel_of(&self, session_id: SessionId) -> Result<ChannelId, String> {
        self.sessions
            .get(&session_id)
            .and_then(|s| s.peer.channel_id)
            .ok_or_else(|| "join a voice channel to use watch parties".to_string())
    }

    /// Start (or replace) the party in `session_id`'s channel with `media`.
    pub fn start_watch_party(
        &mut self,
        session_id: SessionId,
        media: AttachmentMetaDto,
        duration_ms: Option<u64>,
    ) -> Result<WatchPartyChange, String> {
        if !is_watch_party_mime(&media.mime_type) {
            return Err(format!(
                "'{}' is not a video or audio file ({})",
                media.filename, media.mime_type
            ));
        }
        let channel_id = self.party_channel_of(session_id)?;
        let host_nickname = self
            .sessions
            .get(&session_id)
            .map(|s| s.peer.display_name.clone())
            .unwrap_or_default();
        let revision = self.next_party_revision();
        let party = ActiveWatchParty {
            entry_id: revision,
            viewers: vec![],
            channel_id,
            host_session_id: session_id,
            host_nickname,
            duration_ms: duration_ms.or(media.details.duration_ms).filter(|&d| d > 0),
            media,
            playing: true,
            anchor_position_ms: 0,
            anchor: Instant::now(),
            revision,
            changed_by: session_id,
            queue: Vec::new(),
        };
        let state = party.snapshot();
        self.watch_parties.insert(channel_id, party);
        Ok(WatchPartyChange {
            state,
            control_targets: self.all_control_txs(),
        })
    }

    /// Play / pause / seek the party in `session_id`'s channel.
    pub fn control_watch_party(
        &mut self,
        session_id: SessionId,
        entry_id: u32,
        action: WatchPartyAction,
    ) -> Result<WatchPartyChange, String> {
        let channel_id = self.party_channel_of(session_id)?;
        if !self.watch_parties.contains_key(&channel_id) {
            return Err("there is no watch party in this channel".to_string());
        }
        let revision = self.next_party_revision();
        let party = self
            .watch_parties
            .get_mut(&channel_id)
            .ok_or_else(|| "there is no watch party in this channel".to_string())?;
        if party.entry_id != entry_id {
            return Err("Clip changed".into());
        }
        party.apply(action, session_id, revision);
        let state = party.snapshot();
        Ok(WatchPartyChange {
            state,
            control_targets: self.all_control_txs(),
        })
    }

    /// Queue `media` in `session_id`'s channel party, starting the party when none runs.
    pub fn queue_watch_party(
        &mut self,
        session_id: SessionId,
        media: AttachmentMetaDto,
    ) -> Result<WatchPartyChange, String> {
        if !is_watch_party_mime(&media.mime_type) {
            return Err(format!(
                "'{}' is not a video or audio file ({})",
                media.filename, media.mime_type
            ));
        }
        let channel_id = self.party_channel_of(session_id)?;
        if !self.watch_parties.contains_key(&channel_id) {
            return self.start_watch_party(session_id, media, None);
        }
        let added_by_nickname = self
            .sessions
            .get(&session_id)
            .map(|s| s.peer.display_name.clone())
            .unwrap_or_default();
        let revision = self.next_party_revision();
        let party = self
            .watch_parties
            .get_mut(&channel_id)
            .ok_or_else(|| "there is no watch party in this channel".to_string())?;
        if party.queue.len() >= MAX_WATCH_PARTY_QUEUE {
            return Err(format!(
                "the watch party queue is full ({MAX_WATCH_PARTY_QUEUE} clips)"
            ));
        }
        party.queue.push(WatchPartyQueueItem {
            entry_id: revision,
            media,
            added_by: session_id,
            added_by_nickname,
        });
        party.revision = revision;
        party.changed_by = session_id;
        Ok(WatchPartyChange {
            state: party.snapshot(),
            control_targets: self.all_control_txs(),
        })
    }

    fn edit_queue(
        &mut self,
        session_id: SessionId,
        request: &WatchPartyQueueRequest,
    ) -> Result<WatchPartyChange, String> {
        let channel_id = self.party_channel_of(session_id)?;
        let revision = self.next_party_revision();
        let party = self
            .watch_parties
            .get_mut(&channel_id)
            .ok_or("no active party")?;
        use WatchPartyQueueRequest as Q;
        match *request {
            Q::Viewer {
                entry_id,
                ready,
                duration_ms,
            } if party.entry_id == entry_id => {
                party.viewers.retain(|(id, _)| *id != session_id);
                if let Some(ready) = ready {
                    party.viewers.push((session_id, ready));
                    if ready && party.duration_ms.is_none() {
                        party.duration_ms = duration_ms.filter(|d| *d > 0);
                    }
                }
            }
            Q::Clear { entry_id } if party.entry_id == entry_id => party.queue.clear(),
            Q::Remove { entry_id } | Q::Move { entry_id, .. } | Q::PlayNow { entry_id } => {
                let index = party
                    .queue
                    .iter()
                    .position(|i| i.entry_id == entry_id)
                    .ok_or("clip is no longer queued")?;
                let item = party.queue.remove(index);
                match *request {
                    Q::Move { to, .. } => party
                        .queue
                        .insert(usize::from(to).min(party.queue.len()), item),
                    Q::PlayNow { .. } => party.play_next(item, revision),
                    _ => {}
                }
            }
            _ => return Err("clip changed".into()),
        }
        party.revision = revision;
        party.changed_by = session_id;
        Ok(WatchPartyChange {
            state: party.snapshot(),
            control_targets: self.all_control_txs(),
        })
    }

    fn advance_watch_party(
        &mut self,
        channel_id: ChannelId,
        entry_id: u32,
    ) -> Result<Option<PartyAdvance>, String> {
        let Some(party) = self.watch_parties.get(&channel_id) else {
            return Ok(None);
        };
        if party.entry_id != entry_id {
            return Ok(None);
        }
        if party.queue.is_empty() {
            self.watch_parties.remove(&channel_id);
            return Ok(Some(PartyAdvance::Ended {
                channel_id,
                control_targets: self.all_control_txs(),
            }));
        }
        let revision = self.next_party_revision();
        let party = self
            .watch_parties
            .get_mut(&channel_id)
            .ok_or_else(|| "there is no watch party in this channel".to_string())?;
        let next = party.queue.remove(0);
        party.play_next(next, revision);
        Ok(Some(PartyAdvance::Next(Box::new(WatchPartyChange {
            state: party.snapshot(),
            control_targets: self.all_control_txs(),
        }))))
    }

    /// End the party in `session_id`'s channel.
    pub fn stop_watch_party(
        &mut self,
        session_id: SessionId,
        entry_id: u32,
    ) -> Result<(ChannelId, Vec<mpsc::Sender<ControlMessage>>), String> {
        let channel_id = self.party_channel_of(session_id)?;
        if self
            .watch_parties
            .get(&channel_id)
            .is_none_or(|p| p.entry_id != entry_id)
        {
            return Err("Clip changed".into());
        }
        self.watch_parties
            .remove(&channel_id)
            .ok_or_else(|| "there is no watch party in this channel".to_string())?;
        Ok((channel_id, self.all_control_txs()))
    }

    /// All running parties, positions valid now (sent in `AuthOk`).
    #[must_use]
    pub fn active_watch_parties(&self) -> Vec<WatchPartyState> {
        let mut out: Vec<_> = self
            .watch_parties
            .values()
            .map(ActiveWatchParty::snapshot)
            .collect();
        out.sort_by_key(|p| p.channel_id);
        out
    }

    /// End parties whose channel no longer exists or has nobody left in it.
    pub(crate) fn end_abandoned_watch_parties(&mut self) -> Vec<ChannelId> {
        let occupied: Vec<ChannelId> = self
            .sessions
            .values()
            .filter_map(|s| s.peer.channel_id)
            .collect();
        let channels = &self.channels;
        let mut ended = Vec::new();
        self.watch_parties.retain(|&cid, party| {
            party.viewers.retain(|(id, _)| {
                self.sessions
                    .get(id)
                    .is_some_and(|s| s.peer.channel_id == Some(cid))
            });
            let keep = occupied.contains(&cid) && channels.iter().any(|c| c.id == cid);
            if !keep {
                ended.push(cid);
            }
            keep
        });
        ended.sort_unstable();
        ended
    }
}

/// Advance clips with known durations even when nobody has a player open.
pub(crate) async fn tick_parties(state: Arc<RwLock<ServerState>>) {
    let mut tick = tokio::time::interval(std::time::Duration::from_millis(200));
    loop {
        tick.tick().await;
        let changes = {
            let mut s = state.write().await;
            let due: Vec<_> = s
                .watch_parties
                .iter()
                .filter(|(_, p)| {
                    p.playing
                        && p.duration_ms
                            .is_some_and(|d| p.position_ms_at(Instant::now()) >= d)
                })
                .map(|(&id, p)| (id, p.entry_id))
                .collect();
            due.into_iter()
                .filter_map(|(id, entry)| s.advance_watch_party(id, entry).ok().flatten())
                .collect::<Vec<_>>()
        };
        for change in changes {
            match change {
                PartyAdvance::Next(change) => {
                    broadcast_control(
                        &change.control_targets,
                        ControlMessage::WatchPartyUpdated(change.state),
                    )
                    .await
                }
                PartyAdvance::Ended {
                    channel_id,
                    control_targets,
                } => {
                    broadcast_control(
                        &control_targets,
                        ControlMessage::WatchPartyEnded { channel_id },
                    )
                    .await
                }
            }
        }
    }
}
/// Handle one watch-party control message from `session_id` (other messages are ignored).
pub(crate) async fn handle_watch_party_message(
    msg: &ControlMessage,
    session_id: SessionId,
    state: &Arc<RwLock<ServerState>>,
    store: &ServerStore,
    reply_tx: &mpsc::Sender<ControlMessage>,
) {
    let result = match msg {
        ControlMessage::StartWatchParty {
            media_id,
            duration_ms,
        } => match store.attachment_meta(media_id.clone()).await {
            Ok(media) => {
                let res = state
                    .write()
                    .await
                    .start_watch_party(session_id, media, *duration_ms);
                if let Ok(change) = &res {
                    info!(
                        session_id,
                        channel_id = change.state.channel_id,
                        "watch party started"
                    );
                }
                res.map(Some)
            }
            Err(err) => Err(format!("cannot start watch party: {err}")),
        },
        ControlMessage::WatchPartyControl { entry_id, action } => state
            .write()
            .await
            .control_watch_party(session_id, *entry_id, *action)
            .map(Some),
        ControlMessage::WatchPartyQueue(WatchPartyQueueRequest::Add { media_id }) => {
            match store.attachment_meta(media_id.clone()).await {
                Ok(media) => state
                    .write()
                    .await
                    .queue_watch_party(session_id, media)
                    .map(Some),
                Err(err) => Err(format!("cannot queue that clip: {err}")),
            }
        }
        ControlMessage::WatchPartyQueue(WatchPartyQueueRequest::Advance { entry_id }) => {
            let advanced = {
                let mut s = state.write().await;
                s.party_channel_of(session_id)
                    .and_then(|id| s.advance_watch_party(id, *entry_id))
            };
            match advanced {
                Ok(Some(PartyAdvance::Next(change))) => Ok(Some(*change)),
                Ok(Some(PartyAdvance::Ended {
                    channel_id,
                    control_targets,
                })) => {
                    info!(session_id, channel_id, "watch party finished its queue");
                    broadcast_control(
                        &control_targets,
                        ControlMessage::WatchPartyEnded { channel_id },
                    )
                    .await;
                    Ok(None)
                }
                Ok(None) => Ok(None),
                Err(message) => Err(message),
            }
        }
        ControlMessage::WatchPartyQueue(req) => {
            state.write().await.edit_queue(session_id, req).map(Some)
        }
        ControlMessage::StopWatchParty { entry_id } => {
            let stopped = state.write().await.stop_watch_party(session_id, *entry_id);
            match stopped {
                Ok((channel_id, targets)) => {
                    info!(session_id, channel_id, "watch party stopped");
                    broadcast_control(&targets, ControlMessage::WatchPartyEnded { channel_id })
                        .await;
                    Ok(None)
                }
                Err(message) => Err(message),
            }
        }
        _ => return,
    };
    match result {
        Ok(Some(change)) => {
            broadcast_control(
                &change.control_targets,
                ControlMessage::WatchPartyUpdated(change.state),
            )
            .await;
        }
        Ok(None) => {}
        Err(message) => {
            let _ = reply_tx
                .send(ControlMessage::ControlError { message })
                .await;
        }
    }
}

/// Tell everyone that the parties in `channels` ended.
pub(crate) async fn broadcast_parties_ended(
    targets: &[mpsc::Sender<ControlMessage>],
    channels: &[ChannelId],
) {
    for &channel_id in channels {
        broadcast_control(targets, ControlMessage::WatchPartyEnded { channel_id }).await;
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn party(duration_ms: Option<u64>) -> ActiveWatchParty {
        ActiveWatchParty {
            entry_id: 1,
            viewers: vec![],
            channel_id: 1,
            host_session_id: 1,
            host_nickname: "Host".into(),
            media: AttachmentMetaDto {
                details: Default::default(),
                media_id: "ab".repeat(16),
                filename: "clip.webm".into(),
                mime_type: "video/webm".into(),
                byte_len: 10,
            },
            duration_ms,
            playing: true,
            anchor_position_ms: 0,
            anchor: Instant::now() - Duration::from_millis(1_500),
            revision: 1,
            changed_by: 1,
            queue: Vec::new(),
        }
    }

    #[test]
    fn pause_freezes_and_seek_moves_the_clock() {
        let mut p = party(None);
        assert!(p.snapshot().position_ms >= 1_500);
        p.apply(WatchPartyAction::Pause, 2, 2);
        let frozen = p.snapshot().position_ms;
        assert!(frozen >= 1_500 && !p.playing);
        std::thread::sleep(Duration::from_millis(20));
        assert_eq!(p.snapshot().position_ms, frozen);
        p.apply(
            WatchPartyAction::Seek {
                position_ms: 60_000,
            },
            3,
            3,
        );
        assert_eq!(p.snapshot().position_ms, 60_000);
        assert_eq!((p.revision, p.changed_by), (3, 3));
    }

    #[test]
    fn seek_clamps_and_play_after_end_restarts() {
        let mut p = party(Some(1_000));
        assert_eq!(p.snapshot().position_ms, 1_000);
        p.apply(WatchPartyAction::Pause, 1, 2);
        p.apply(
            WatchPartyAction::Seek {
                position_ms: 99_000,
            },
            1,
            3,
        );
        assert_eq!(p.snapshot().position_ms, 1_000);
        p.apply(WatchPartyAction::Play, 1, 4);
        assert!(p.playing);
        assert!(p.snapshot().position_ms < 1_000);
    }
}
