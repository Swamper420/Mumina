//! Channel-synced roaming rooms inside the coop [`Hub`].

use std::collections::HashSet;
use std::time::{Duration, Instant};

use mumina_chicken::RoamWorld;
use mumina_chicken::wire::{CoopEvent, RoamAction, RoamSnapshot};
use mumina_crypto::random_bytes;
use mumina_protocol::{PublicKeyBytes, SessionId};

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

    /// Roster of chickens present in `channel`: one entry per account, under the id other players
    /// know it by.
    fn channel_roster(&self, channel: Option<u16>) -> Vec<(SessionId, bool)> {
        let mut seen = HashSet::new();
        let mut out = Vec::new();
        for (&id, stream) in &self.streams {
            if self.channel_of(id) != channel {
                continue;
            }
            if seen.insert(stream.pubkey)
                && let Some(session_id) = self.face(&stream.pubkey)
            {
                let is_egg = self
                    .chickens
                    .get(&stream.pubkey)
                    .is_none_or(|c| c.level().is_none());
                out.push((session_id, is_egg));
            }
        }
        out
    }

    /// Send `channel`'s room to every roamer inside it, if it changed since the last time.
    fn broadcast_changes(&mut self, channel: Option<u16>) {
        let update = self
            .rooms
            .get_mut(&channel)
            .and_then(RoamWorld::take_update);
        if let Some(update) = update {
            self.broadcast_roam(channel, &update);
        }
    }

    fn broadcast_roam(&self, channel: Option<u16>, snapshot: &RoamSnapshot) {
        for (&id, stream) in &self.streams {
            if !stream.roaming || self.channel_of(id) != channel {
                continue;
            }
            let mut snapshot = snapshot.clone();
            // A device knows its own chicken by its own id.
            let face = self.face(&stream.pubkey);
            for chicken in &mut snapshot.chickens {
                if Some(chicken.session_id) == face {
                    chicken.session_id = id;
                }
            }
            stream.link.send(CoopEvent::Roam(snapshot));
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
            // Someone may have just come in, so everyone gets the current state.
            let _ = world.take_update();
            let snapshot = world.snapshot();
            self.broadcast_roam(channel, &snapshot);
        }
    }

    /// Resync the rooms of `channel` and of every channel the devices of `pubkey` are in: with a
    /// device that came or went, the id others know its chicken by may have changed.
    pub(super) fn sync_rooms_of(&mut self, pubkey: &PublicKeyBytes, channel: Option<u16>) {
        let channels: HashSet<Option<u16>> = self
            .streams
            .iter()
            .filter(|(_, s)| s.pubkey == *pubkey)
            .map(|(&id, _)| self.channel_of(id))
            .chain([channel])
            .collect();
        for channel in channels {
            self.sync_room(channel, true);
        }
    }

    /// Update a session's channel and resync both the old and new rooms.
    pub(super) fn set_channel(&mut self, id: SessionId, channel: Option<u16>) {
        let old = self.channels.insert(id, channel).flatten();
        if old == channel {
            return;
        }
        if self.streams.contains_key(&id) {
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
        self.sync_room(channel, true);
    }

    pub(super) fn roam_act(&mut self, id: SessionId, mut action: RoamAction, now: Instant) {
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
        if let RoamAction::Pet { target } = &mut action
            && let Some(face) = self.streams.get(target).and_then(|s| self.face(&s.pubkey))
        {
            *target = face;
        }
        let channel = self.channel_of(id);
        if !self.rooms.contains_key(&channel) {
            self.sync_room(channel, false);
        }
        if let Some(world) = self.rooms.get_mut(&channel) {
            world.apply_action(action);
        }
        self.broadcast_changes(channel);
    }

    /// Advance every active room by one roaming tick and broadcast the ones that changed.
    pub(super) fn step_rooms(&mut self) {
        let channels: Vec<Option<u16>> = self.rooms.keys().copied().collect();
        for channel in channels {
            if let Some(world) = self.rooms.get_mut(&channel) {
                world.step(ROAM_DT_SECS);
            }
            self.broadcast_changes(channel);
        }
    }
}
