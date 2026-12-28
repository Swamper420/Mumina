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

use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use mumina_protocol::{
    AttachmentMetaDto, ChannelId, ControlMessage, MAX_WATCH_PARTY_QUEUE, PeerInfo, SessionId,
    WatchPartyAction, WatchPartyQueueItem, WatchPartyQueueRequest, WatchPartyState,
    is_watch_party_mime,
};
use tokio::sync::{RwLock, mpsc};

use crate::server::broadcast_control;
use crate::state::ServerState;
use crate::store::ServerStore;

mod parties;
use parties::Parties;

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
        state.position_ms = state.position_after(self.anchor.elapsed());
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

// Serialize delivery in the same order as mutations, including unversioned Ended
// events. Reserve queue space before taking either lock. No send awaits a peer
// while holding a lock, and slow receivers cannot cause an unbounded backlog.
pub(crate) struct Batch {
    targets: Vec<mpsc::Sender<ControlMessage>>,
    events: Vec<ControlMessage>,
}

pub(crate) async fn deliver(mut rx: mpsc::Receiver<Batch>) {
    while let Some(batch) = rx.recv().await {
        for event in batch.events {
            broadcast_control(&batch.targets, event).await;
        }
    }
}

pub(crate) struct WatchPartyHub {
    parties: Mutex<Parties>,
    changes: mpsc::Sender<Batch>,
}

impl WatchPartyHub {
    pub(crate) fn new() -> (Arc<Self>, mpsc::Receiver<Batch>) {
        let (changes, rx) = mpsc::channel(64);
        (
            Arc::new(Self {
                parties: Mutex::default(),
                changes,
            }),
            rx,
        )
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Parties> {
        self.parties
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    // Always take the roster before parties. Registration holds its write guard
    // through this snapshot, so a change either appears here or targets the new
    // session's control queue. It cannot fall between those two steps.
    pub(crate) fn snapshot(&self) -> Vec<WatchPartyState> {
        self.lock().active_watch_parties()
    }

    pub(crate) async fn membership<T>(
        &self,
        state: &RwLock<ServerState>,
        update: impl FnOnce(&mut ServerState) -> T,
    ) -> T {
        self.update_roster(state, update, |_| &[]).await
    }

    /// Keep a move, eviction, disconnect or rename atomic with party cleanup.
    pub(crate) async fn update_roster<T>(
        &self,
        state: &RwLock<ServerState>,
        update: impl FnOnce(&mut ServerState) -> T,
        renames: impl FnOnce(&T) -> &[(SessionId, String)],
    ) -> T {
        let slot = self.changes.reserve().await.ok();
        let mut roster = state.write().await;
        let result = update(&mut roster);
        let mut parties = self.lock();
        let mut events = parties.reconcile(&roster);
        for (id, name) in renames(&result) {
            events.extend(
                parties
                    .rename_presenter(*id, name)
                    .into_iter()
                    .map(ControlMessage::WatchPartyUpdated),
            );
        }
        if !events.is_empty()
            && let Some(slot) = slot
        {
            slot.send(Batch {
                targets: roster.all_control_txs(),
                events,
            });
        }
        result
    }

    async fn publish(
        &self,
        state: &RwLock<ServerState>,
        change: impl FnOnce(&mut Parties, &ServerState) -> Result<Vec<ControlMessage>, String>,
    ) -> Result<(), String> {
        let Ok(slot) = self.changes.reserve().await else {
            return Ok(());
        };
        let roster = state.read().await;
        let mut parties = self.lock();
        let events = change(&mut parties, &roster)?;
        if !events.is_empty() {
            slot.send(Batch {
                targets: roster.all_control_txs(),
                events,
            });
        }
        Ok(())
    }

    pub(crate) async fn tick(self: Arc<Self>, state: Arc<RwLock<ServerState>>) {
        let mut tick = tokio::time::interval(std::time::Duration::from_millis(200));
        loop {
            tick.tick().await;
            // Idle ticks need no access to the SFU. Recheck under both locks so a
            // pause, replacement or seek between the two checks wins.
            if !self
                .lock()
                .watch_parties
                .values()
                .any(ActiveWatchParty::due)
            {
                continue;
            }
            let _ = self
                .publish(&state, |parties, _| {
                    let due: Vec<_> = parties
                        .watch_parties
                        .values()
                        .filter(|p| p.due())
                        .map(|p| (p.channel_id, p.entry_id))
                        .collect();
                    Ok(due
                        .into_iter()
                        .filter_map(|(id, entry)| parties.advance_watch_party(id, entry))
                        .collect())
                })
                .await;
        }
    }

    pub(crate) async fn handle(
        &self,
        msg: &ControlMessage,
        session_id: SessionId,
        state: &RwLock<ServerState>,
        store: &ServerStore,
        reply_tx: &mpsc::Sender<ControlMessage>,
    ) {
        use ControlMessage as M;
        use WatchPartyQueueRequest as Q;
        // Look up media before locking. Resolve the sender's current channel only
        // after that await, under the same read guard as the target list.
        let media = match msg {
            M::StartWatchParty { media_id, .. } | M::WatchPartyQueue(Q::Add { media_id }) => {
                Some(store.attachment_meta(media_id.clone()).await)
            }
            _ => None,
        };
        let result = self
            .publish(state, |parties, roster| {
                let peer = &roster
                    .sessions
                    .get(&session_id)
                    .ok_or("session ended")?
                    .peer;
                let event = match (msg, media) {
                    (M::StartWatchParty { duration_ms, .. }, Some(media)) => parties
                        .start_watch_party(
                            peer,
                            media.map_err(|e| format!("cannot start watch party: {e}"))?,
                            *duration_ms,
                        )?,
                    (M::WatchPartyControl { entry_id, action }, _) => {
                        parties.control_watch_party(peer, *entry_id, *action)?
                    }
                    (M::WatchPartyQueue(Q::Add { .. }), Some(media)) => parties.queue_watch_party(
                        peer,
                        media.map_err(|e| format!("cannot queue that clip: {e}"))?,
                    )?,
                    (M::WatchPartyQueue(Q::Advance { entry_id }), _) => {
                        let channel = Parties::party_channel_of(peer)?;
                        return Ok(parties
                            .advance_watch_party(channel, *entry_id)
                            .into_iter()
                            .collect());
                    }
                    (M::WatchPartyQueue(req), _) => parties.edit_queue(peer, req)?,
                    (M::StopWatchParty { entry_id }, _) => {
                        parties.stop_watch_party(peer, *entry_id)?
                    }
                    _ => return Ok(Vec::new()),
                };
                Ok(vec![event])
            })
            .await;
        if let Err(message) = result {
            let _ = reply_tx.send(M::ControlError { message }).await;
        }
    }
}

impl ActiveWatchParty {
    fn due(&self) -> bool {
        // The idle poll must not clone metadata and the queue to read the clock.
        self.playing
            && self.duration_ms.is_some_and(|duration| {
                self.anchor.elapsed()
                    >= Duration::from_millis(duration.saturating_sub(self.anchor_position_ms))
            })
    }
}

#[cfg(test)]
mod tests {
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
    fn due_respects_seek_pause_and_unknown_duration() {
        let mut p = party(Some(10_000));
        p.anchor_position_ms = 9_900;
        p.anchor = Instant::now() - Duration::from_millis(150);
        assert!(p.due());
        p.apply(WatchPartyAction::Pause, 1, 2);
        assert!(!p.due());
        p.apply(WatchPartyAction::Play, 1, 3);
        assert!(!p.due());
        p.duration_ms = None;
        p.anchor = Instant::now() - Duration::from_secs(30);
        assert!(!p.due());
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
