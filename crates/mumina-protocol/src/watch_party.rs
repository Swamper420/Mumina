//! Watch-party wire types: one synchronized media attachment per voice channel.
//!
//! The server owns the authoritative playback clock of every party. It never decodes the media;
//! it only tracks `(playing, position, when)` and rewrites `position_ms` to "now" every time it
//! sends a `WatchPartyState`. Receivers therefore need no wall-clock synchronisation: they anchor
//! the received position to their local monotonic clock (plus half the round-trip time) and
//! extrapolate from there.

use std::time::Duration;

use serde::{Deserialize, Serialize};

use crate::{AttachmentMetaDto, ChannelId, SessionId};

/// Authoritative playback state of the watch party in one voice channel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchPartyState {
    /// Unique occurrence, retained when the queue is edited.
    pub entry_id: u32,
    /// Joined sessions and whether their player is ready.
    pub viewers: Vec<(SessionId, bool)>,
    pub channel_id: ChannelId,
    /// Session that started the party (may have left since; the party lives on).
    pub host_session_id: SessionId,
    pub host_nickname: String,
    /// The chat attachment everyone plays.
    pub media: AttachmentMetaDto,
    /// Media duration announced by the host, when known (used to clamp positions).
    pub duration_ms: Option<u64>,
    pub playing: bool,
    /// Playback position at the instant the server wrote this message.
    pub position_ms: u64,
    /// Increases on every start/play/pause/seek so receivers can ignore stale states.
    pub revision: u32,
    /// Session whose action produced this revision.
    pub changed_by: SessionId,
    /// Clips that play after `media`, in order.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub queue: Vec<WatchPartyQueueItem>,
}

/// Most clips waiting in one party's queue.
pub const MAX_WATCH_PARTY_QUEUE: usize = 50;

/// A clip waiting in a party's queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WatchPartyQueueItem {
    pub entry_id: u32,
    pub media: AttachmentMetaDto,
    pub added_by: SessionId,
    pub added_by_nickname: String,
}

/// Edit the clip queue of the sender's channel party.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "snake_case")]
pub enum WatchPartyQueueRequest {
    /// Queue a chat attachment (starts the party with it when none is running).
    Add {
        media_id: String,
    },
    Remove {
        entry_id: u32,
    },
    Move {
        entry_id: u32,
        to: u16,
    },
    PlayNow {
        entry_id: u32,
    },
    Clear {
        entry_id: u32,
    },
    Viewer {
        entry_id: u32,
        ready: Option<bool>,
        duration_ms: Option<u64>,
    },
    Advance {
        entry_id: u32,
    },
}

impl WatchPartyState {
    /// Position `elapsed` after this state was produced (frozen while paused, clamped to the
    /// duration when one is known).
    #[must_use]
    pub fn position_after(&self, elapsed: Duration) -> u64 {
        let advanced = if self.playing {
            self.position_ms
                .saturating_add(u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX))
        } else {
            self.position_ms
        };
        match self.duration_ms {
            Some(duration) => advanced.min(duration),
            None => advanced,
        }
    }

    /// Whether a playing party has run past the end of a known-duration media.
    #[must_use]
    pub fn finished_after(&self, elapsed: Duration) -> bool {
        self.duration_ms
            .is_some_and(|d| self.playing && self.position_after(elapsed) >= d)
    }
}

/// Transport action any member of the party's channel may take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
pub enum WatchPartyAction {
    Play,
    Pause,
    Seek { position_ms: u64 },
}

/// MIME prefixes a watch party may play (the server rejects anything else).
#[must_use]
pub fn is_watch_party_mime(mime: &str) -> bool {
    let lower = mime.to_ascii_lowercase();
    lower.starts_with("video/") || lower.starts_with("audio/")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn state(playing: bool, duration_ms: Option<u64>) -> WatchPartyState {
        WatchPartyState {
            entry_id: 1,
            viewers: vec![],
            channel_id: 2,
            host_session_id: 3,
            host_nickname: "PartyBot".into(),
            media: AttachmentMetaDto {
                details: Default::default(),
                media_id: "00".repeat(16),
                filename: "movie.mp4".into(),
                mime_type: "video/mp4".into(),
                byte_len: 1,
            },
            duration_ms,
            playing,
            position_ms: 10_000,
            revision: 1,
            changed_by: 3,
            queue: Vec::new(),
        }
    }

    #[test]
    fn position_extrapolates_only_while_playing_and_clamps_to_duration() {
        let elapsed = Duration::from_millis(2_500);
        assert_eq!(state(true, None).position_after(elapsed), 12_500);
        assert_eq!(state(false, None).position_after(elapsed), 10_000);
        assert_eq!(state(true, Some(11_000)).position_after(elapsed), 11_000);
        assert!(state(true, Some(11_000)).finished_after(elapsed));
        assert!(!state(false, Some(11_000)).finished_after(elapsed));
        assert!(!state(true, None).finished_after(Duration::from_secs(9_999)));
    }

    #[test]
    fn mime_filter_accepts_only_audio_and_video() {
        assert!(is_watch_party_mime("video/mp4"));
        assert!(is_watch_party_mime("Audio/Ogg"));
        assert!(!is_watch_party_mime("image/png"));
        assert!(!is_watch_party_mime("application/octet-stream"));
    }
}
