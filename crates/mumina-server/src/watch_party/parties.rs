//! Queue and playback transitions. Callers supply the authenticated roster entry.
use super::*;

#[derive(Default)]
pub(super) struct Parties {
    pub(super) watch_parties: std::collections::HashMap<ChannelId, ActiveWatchParty>,
    party_revision: u32,
}

impl Parties {
    pub(super) fn rename_presenter(&mut self, id: SessionId, name: &str) -> Vec<WatchPartyState> {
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

    pub(super) fn party_channel_of(peer: &PeerInfo) -> Result<ChannelId, String> {
        peer.channel_id
            .ok_or_else(|| "join a voice channel to use watch parties".to_string())
    }

    /// Start (or replace) the party in `session_id`'s channel with `media`.
    pub(super) fn start_watch_party(
        &mut self,
        peer: &PeerInfo,
        media: AttachmentMetaDto,
        duration_ms: Option<u64>,
    ) -> Result<ControlMessage, String> {
        if !is_watch_party_mime(&media.mime_type) {
            return Err(format!(
                "'{}' is not a video or audio file ({})",
                media.filename, media.mime_type
            ));
        }
        let channel_id = Self::party_channel_of(peer)?;
        let session_id = peer.session_id;
        let host_nickname = peer.display_name.clone();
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
        Ok(ControlMessage::WatchPartyUpdated(state))
    }

    /// Play / pause / seek the party in `session_id`'s channel.
    pub(super) fn control_watch_party(
        &mut self,
        peer: &PeerInfo,
        entry_id: u32,
        action: WatchPartyAction,
    ) -> Result<ControlMessage, String> {
        let channel_id = Self::party_channel_of(peer)?;
        let session_id = peer.session_id;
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
        Ok(ControlMessage::WatchPartyUpdated(state))
    }

    /// Queue `media` in `session_id`'s channel party, starting the party when none runs.
    pub(super) fn queue_watch_party(
        &mut self,
        peer: &PeerInfo,
        media: AttachmentMetaDto,
    ) -> Result<ControlMessage, String> {
        if !is_watch_party_mime(&media.mime_type) {
            return Err(format!(
                "'{}' is not a video or audio file ({})",
                media.filename, media.mime_type
            ));
        }
        let channel_id = Self::party_channel_of(peer)?;
        let session_id = peer.session_id;
        if !self.watch_parties.contains_key(&channel_id) {
            return self.start_watch_party(peer, media, None);
        }
        let added_by_nickname = peer.display_name.clone();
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
        Ok(ControlMessage::WatchPartyUpdated(party.snapshot()))
    }

    pub(super) fn edit_queue(
        &mut self,
        peer: &PeerInfo,
        request: &WatchPartyQueueRequest,
    ) -> Result<ControlMessage, String> {
        let channel_id = Self::party_channel_of(peer)?;
        let session_id = peer.session_id;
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
        Ok(ControlMessage::WatchPartyUpdated(party.snapshot()))
    }

    pub(super) fn advance_watch_party(
        &mut self,
        channel_id: ChannelId,
        entry_id: u32,
    ) -> Option<ControlMessage> {
        let party = self.watch_parties.get(&channel_id)?;
        if party.entry_id != entry_id {
            return None;
        }
        if party.queue.is_empty() {
            self.watch_parties.remove(&channel_id);
            return Some(ControlMessage::WatchPartyEnded { channel_id });
        }
        let revision = self.next_party_revision();
        let party = self.watch_parties.get_mut(&channel_id)?;
        let next = party.queue.remove(0);
        party.play_next(next, revision);
        Some(ControlMessage::WatchPartyUpdated(party.snapshot()))
    }

    /// End the party in `session_id`'s channel.
    pub(super) fn stop_watch_party(
        &mut self,
        peer: &PeerInfo,
        entry_id: u32,
    ) -> Result<ControlMessage, String> {
        let channel_id = Self::party_channel_of(peer)?;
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
        Ok(ControlMessage::WatchPartyEnded { channel_id })
    }

    /// All running parties, positions valid now (sent in `AuthOk`).
    #[must_use]
    pub(super) fn active_watch_parties(&self) -> Vec<WatchPartyState> {
        let mut out: Vec<_> = self
            .watch_parties
            .values()
            .map(ActiveWatchParty::snapshot)
            .collect();
        out.sort_by_key(|p| p.channel_id);
        out
    }

    /// End parties whose channel no longer exists or has nobody left in it.
    pub(super) fn reconcile(&mut self, roster: &ServerState) -> Vec<ControlMessage> {
        if self.watch_parties.is_empty() {
            return Vec::new();
        }
        let occupied: Vec<ChannelId> = roster
            .sessions
            .values()
            .filter_map(|s| s.peer.channel_id)
            .collect();
        let channels = &roster.channels;
        let mut ended = Vec::new();
        self.watch_parties.retain(|&cid, party| {
            party.viewers.retain(|(id, _)| {
                roster
                    .sessions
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
            .into_iter()
            .map(|channel_id| ControlMessage::WatchPartyEnded { channel_id })
            .collect()
    }
}
