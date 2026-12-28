//! Client side of watch parties: the per-channel party registry fed by the control stream, and
//! the pure drift-correction policy that keeps a local `MediaPlayerHub` player in step with it.
//!
//! The server sends each `WatchPartyState` with its position valid at send time. On receipt we
//! anchor it to the local monotonic clock, backdated by half the QUIC round-trip time (the
//! one-way delay estimate), and extrapolate from there. No wall clocks are compared, so machines
//! with skewed system clocks still play in step.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use mumina_protocol::{
    AttachmentMetaDto, ChannelId, SessionId, WatchPartyQueueItem, WatchPartyState,
};
use serde::{Deserialize, Serialize};
use tokio::sync::RwLock;

/// Live playback state polled by the UI.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MediaPlayerStatus {
    pub player_id: u32,
    pub position_ms: u64,
    pub duration_ms: Option<u64>,
    pub playing: bool,
    pub ended: bool,
    pub volume: f32,
    pub error: Option<String>,
    pub audio_error: Option<String>,
}

/// Transport controls.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum MediaPlayerCommand {
    Play,
    Pause,
    Seek { position_ms: u64 },
    SetVolume { volume: f32 },
}

/// Drift (local player vs party clock) tolerated before the player is re-seeked.
pub const WATCH_PARTY_DRIFT_TOLERANCE_MS: u64 = 400;

/// After a corrective seek, give the decoder this long to settle before measuring drift again.
pub const WATCH_PARTY_SEEK_COOLDOWN: Duration = Duration::from_millis(2_000);

/// A party state anchored to this machine's monotonic clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LiveWatchParty {
    pub state: WatchPartyState,
    /// Local instant at which `state.position_ms` was the true position.
    pub anchor: Instant,
}

impl LiveWatchParty {
    #[must_use]
    pub fn new(state: WatchPartyState, received_at: Instant, rtt: Duration) -> Self {
        let anchor = received_at.checked_sub(rtt / 2).unwrap_or(received_at);
        Self { state, anchor }
    }

    /// Where the party is right now.
    #[must_use]
    pub fn position_now(&self) -> u64 {
        self.position_at(Instant::now())
    }

    #[must_use]
    pub fn position_at(&self, now: Instant) -> u64 {
        self.state
            .position_after(now.saturating_duration_since(self.anchor))
    }

    #[must_use]
    pub fn to_view(&self) -> WatchPartyView {
        WatchPartyView {
            entry_id: self.state.entry_id,
            viewers: self.state.viewers.clone(),
            channel_id: self.state.channel_id,
            host_session_id: self.state.host_session_id,
            host_nickname: self.state.host_nickname.clone(),
            media: self.state.media.clone(),
            duration_ms: self.state.duration_ms,
            playing: self.state.playing,
            position_ms: self.position_now(),
            revision: self.state.revision,
            changed_by: self.state.changed_by,
            queue: self.state.queue.clone(),
        }
    }
}

/// Watch party DTO for the UI (position valid when the snapshot was built).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchPartyView {
    pub entry_id: u32,
    pub viewers: Vec<(SessionId, bool)>,
    pub channel_id: ChannelId,
    pub host_session_id: SessionId,
    pub host_nickname: String,
    pub media: AttachmentMetaDto,
    pub duration_ms: Option<u64>,
    pub playing: bool,
    pub position_ms: u64,
    pub revision: u32,
    pub changed_by: SessionId,
    /// Clips that play next, in order.
    pub queue: Vec<WatchPartyQueueItem>,
}

/// Running parties by channel, shared between the session reader and its consumers.
#[derive(Debug, Clone, Default)]
pub struct WatchPartyRegistry {
    inner: Arc<RwLock<HashMap<ChannelId, LiveWatchParty>>>,
}

impl WatchPartyRegistry {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record a state; ignores one older than what we already hold for its channel.
    /// Returns whether it was applied.
    pub async fn apply(&self, state: WatchPartyState, received_at: Instant, rtt: Duration) -> bool {
        let mut guard = self.inner.write().await;
        if let Some(existing) = guard.get(&state.channel_id)
            && existing.state.revision >= state.revision
        {
            return false;
        }
        guard.insert(
            state.channel_id,
            LiveWatchParty::new(state, received_at, rtt),
        );
        true
    }

    pub async fn remove(&self, channel_id: ChannelId) -> bool {
        self.inner.write().await.remove(&channel_id).is_some()
    }

    pub async fn get(&self, channel_id: ChannelId) -> Option<LiveWatchParty> {
        self.inner.read().await.get(&channel_id).cloned()
    }

    pub async fn views(&self) -> Vec<WatchPartyView> {
        let mut out: Vec<_> = self
            .inner
            .read()
            .await
            .values()
            .map(LiveWatchParty::to_view)
            .collect();
        out.sort_by_key(|v| v.channel_id);
        out
    }
}

/// Whether the party's current clip has played to its end on this player (time to ask the
/// server for the next queued clip).
#[must_use]
pub fn watch_party_clip_finished(
    expected_ms: u64,
    party_playing: bool,
    status: &MediaPlayerStatus,
) -> bool {
    if !party_playing || status.error.is_some() {
        return false;
    }
    match status.duration_ms {
        Some(d) => d > 0 && expected_ms >= d,
        None => {
            status.ended
                && expected_ms.saturating_add(WATCH_PARTY_DRIFT_TOLERANCE_MS) >= status.position_ms
        }
    }
}

/// Commands that bring a local player in line with the party.
///
/// `expected_ms` / `party_playing` describe the party now; `status` is the local player;
/// `may_seek` is false during the post-seek cooldown.
#[must_use]
pub fn plan_watch_party_sync(
    expected_ms: u64,
    party_playing: bool,
    status: &MediaPlayerStatus,
    may_seek: bool,
) -> Vec<MediaPlayerCommand> {
    let mut out = Vec::new();
    let duration = status.duration_ms;
    let party_done = duration.is_some_and(|d| expected_ms >= d);
    let target = duration.map_or(expected_ms, |d| expected_ms.min(d));
    let drift = status.position_ms.abs_diff(target);

    if party_playing && !party_done {
        if may_seek && (drift > WATCH_PARTY_DRIFT_TOLERANCE_MS || status.ended) {
            out.push(MediaPlayerCommand::Seek {
                position_ms: target,
            });
        }
        if !status.playing || status.ended {
            out.push(MediaPlayerCommand::Play);
        }
    } else {
        if status.playing {
            out.push(MediaPlayerCommand::Pause);
        }
        // Park paused players on the party's frame (and finished ones on the end).
        if may_seek && drift > WATCH_PARTY_DRIFT_TOLERANCE_MS && !(party_done && status.ended) {
            out.push(MediaPlayerCommand::Seek {
                position_ms: target,
            });
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn status(position_ms: u64, playing: bool, ended: bool) -> MediaPlayerStatus {
        MediaPlayerStatus {
            player_id: 1,
            position_ms,
            duration_ms: Some(60_000),
            playing,
            ended,
            volume: 1.0,
            error: None,
            audio_error: None,
        }
    }

    fn party(revision: u32, playing: bool, position_ms: u64) -> WatchPartyState {
        WatchPartyState {
            entry_id: 1,
            viewers: vec![],
            channel_id: 1,
            host_session_id: 1,
            host_nickname: "Host".into(),
            media: AttachmentMetaDto {
                details: Default::default(),
                media_id: "cd".repeat(16),
                filename: "a.mp4".into(),
                mime_type: "video/mp4".into(),
                byte_len: 1,
            },
            duration_ms: None,
            playing,
            position_ms,
            revision,
            changed_by: 1,
            queue: Vec::new(),
        }
    }

    #[test]
    fn clip_finishes_when_the_party_clock_passes_the_end() {
        assert!(!watch_party_clip_finished(
            59_000,
            true,
            &status(59_000, true, false)
        ));
        assert!(watch_party_clip_finished(
            60_000,
            true,
            &status(59_900, true, false)
        ));
        assert!(
            !watch_party_clip_finished(60_000, false, &status(60_000, false, true)),
            "a paused party never advances"
        );
        let mut unknown = status(42_000, false, true);
        unknown.duration_ms = None;
        assert!(watch_party_clip_finished(42_100, true, &unknown));
        assert!(!watch_party_clip_finished(10_000, true, &unknown));
    }

    #[test]
    fn in_sync_playing_player_is_left_alone() {
        assert!(plan_watch_party_sync(10_000, true, &status(10_200, true, false), true).is_empty());
    }

    #[test]
    fn drifted_or_stopped_player_is_seeked_and_started() {
        let cmds = plan_watch_party_sync(10_000, true, &status(0, false, false), true);
        assert_eq!(
            cmds,
            vec![
                MediaPlayerCommand::Seek {
                    position_ms: 10_000
                },
                MediaPlayerCommand::Play
            ]
        );
        // During the cooldown only the play state is corrected.
        let cmds = plan_watch_party_sync(10_000, true, &status(0, false, false), false);
        assert_eq!(cmds, vec![MediaPlayerCommand::Play]);
    }

    #[test]
    fn paused_party_pauses_and_parks_the_player() {
        let cmds = plan_watch_party_sync(5_000, false, &status(9_000, true, false), true);
        assert_eq!(
            cmds,
            vec![
                MediaPlayerCommand::Pause,
                MediaPlayerCommand::Seek { position_ms: 5_000 }
            ]
        );
    }

    #[test]
    fn finished_party_does_not_restart_a_finished_player() {
        assert!(plan_watch_party_sync(70_000, true, &status(60_000, false, true), true).is_empty());
    }

    #[tokio::test]
    async fn registry_ignores_stale_revisions_and_backdates_by_half_rtt() {
        let reg = WatchPartyRegistry::new();
        let now = Instant::now();
        assert!(
            reg.apply(party(5, true, 1_000), now, Duration::from_millis(200))
                .await
        );
        assert!(!reg.apply(party(4, false, 0), now, Duration::ZERO).await);
        let live = reg.get(1).await.expect("party");
        assert_eq!(live.state.revision, 5);
        assert_eq!(live.position_at(now), 1_100);
        assert!(reg.remove(1).await);
        assert!(reg.views().await.is_empty());
    }
}
