//! Channel-synced roaming rooms inside the coop [`Hub`].

use std::collections::HashSet;
use std::time::{Duration, Instant};

use mumina_chicken::RoamWorld;
use mumina_crypto::random_bytes;
use mumina_protocol::SessionId;
use mumina_protocol::coop::{CoopEvent, RoamAction};

use super::Hub;

pub(super) const ROAM_TICK: Duration = Duration::from_millis(200);
pub(super) const ROAM_DT_SECS: f32 = 0.2;
const ROAM_ACT_COOLDOWN: Duration = Duration::from_millis(200);

impl Hub {
    /// Channel id a session currently occupies (`None` = lobby).
    pub(super) fn channel_of(&self, id: SessionId) -> Option<u16> {
        self.channels.get(&id).copied().flatten()
    }

    /// Whether any open coop stream in `channel` currently has roaming enabled.
    fn has_roamers(&self, channel: Option<u16>) -> bool {
        self.streams
            .iter()
            .any(|(&id, s)| s.roaming && self.channel_of(id) == channel)
    }

    /// Roster of chickens present in `channel` (one entry per identity, matching `broadcast_players`).
    fn channel_roster(&self, channel: Option<u16>) -> Vec<(SessionId, bool)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (&session_id, stream) in &self.streams {
            if self.channel_of(session_id) != channel {
                continue;
            }
            if seen.insert(stream.pubkey) {
                let is_egg = self
                    .chickens
                    .get(&stream.pubkey)
                    .is_none_or(|c| c.level().is_none());
                out.push((session_id, is_egg));
            }
        }
        out
    }

    /// Send the latest snapshot of `channel`'s room to every roamer inside it.
    pub(super) fn broadcast_roam(&self, channel: Option<u16>) {
        let Some(world) = self.rooms.get(&channel) else {
            return;
        };
        let event = CoopEvent::Roam(world.snapshot());
        for (&id, stream) in &self.streams {
            if stream.roaming && self.channel_of(id) == channel {
                stream.link.send(event.clone());
            }
        }
    }

    /// Ensure `channel`'s room exists iff it has active roamers, sync its roster, and broadcast
    /// when `broadcast` is true.
    pub(super) fn sync_room(&mut self, channel: Option<u16>, broadcast: bool) {
        if !self.has_roamers(channel) {
            self.rooms.remove(&channel);
            return;
        }
        let roster = self.channel_roster(channel);
        let world = self
            .rooms
            .entry(channel)
            .or_insert_with(|| RoamWorld::new(u64::from_ne_bytes(random_bytes())));
        world.sync_chickens(&roster);
        if broadcast {
            self.broadcast_roam(channel);
        }
    }

    /// Remove `id`'s cursor from `channel`'s room, if present.
    pub(super) fn clear_roam_cursor(&mut self, id: SessionId, channel: Option<u16>) {
        if let Some(world) = self.rooms.get_mut(&channel) {
            world.set_cursor(id, None);
        }
    }

    /// Update a session's channel and resync both the old and new rooms.
    pub(super) fn set_channel(&mut self, id: SessionId, channel: Option<u16>) {
        let old = self.channels.insert(id, channel).flatten();
        if old == channel {
            return;
        }
        if self.streams.contains_key(&id) {
            self.clear_roam_cursor(id, old);
            self.sync_room(old, true);
            self.sync_room(channel, true);
        }
    }

    pub(super) fn set_roaming(&mut self, id: SessionId, enabled: bool) {
        let Some(stream) = self.streams.get_mut(&id) else {
            return;
        };
        if stream.roaming == enabled {
            return;
        }
        stream.roaming = enabled;
        let channel = self.channel_of(id);
        if !enabled {
            self.clear_roam_cursor(id, channel);
        }
        self.sync_room(channel, true);
    }

    pub(super) fn roam_cursor(&mut self, id: SessionId, pos: Option<(u16, u16)>) {
        let is_roaming = self.streams.get(&id).is_some_and(|s| s.roaming);
        if !is_roaming {
            return;
        }
        let channel = self.channel_of(id);
        if let Some(world) = self.rooms.get_mut(&channel) {
            world.set_cursor(id, pos);
        }
    }

    pub(super) fn roam_act(&mut self, id: SessionId, action: RoamAction, now: Instant) {
        let Some(stream) = self.streams.get_mut(&id) else {
            return;
        };
        if !stream.roaming {
            return;
        }
        if let Some(prev) = stream.last_roam_act
            && now.saturating_duration_since(prev) < ROAM_ACT_COOLDOWN
        {
            return;
        }
        stream.last_roam_act = Some(now);
        let channel = self.channel_of(id);
        if !self.rooms.contains_key(&channel) {
            self.sync_room(channel, false);
        }
        if let Some(world) = self.rooms.get_mut(&channel) {
            world.apply_action(id, action);
        }
        self.broadcast_roam(channel);
    }

    /// Advance every active room by one roaming tick and broadcast snapshots.
    pub(super) fn step_rooms(&mut self) {
        let channels: Vec<Option<u16>> = self.rooms.keys().copied().collect();
        for channel in channels {
            if let Some(world) = self.rooms.get_mut(&channel) {
                world.step(ROAM_DT_SECS);
            }
            self.broadcast_roam(channel);
        }
    }
}
