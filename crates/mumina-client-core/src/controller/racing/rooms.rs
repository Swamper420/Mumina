//! Hears about race rooms as they open, over one stream that lasts as long as the session.
use std::collections::BTreeSet;
use std::sync::Arc;
use std::time::Duration;

use mumina_audio::SoundCue;
use mumina_net::{read_cbor_frame, write_cbor_frame, write_stream_kind};
use mumina_protocol::{SessionId, StreamKind, racing::*};
use tokio::sync::{RwLock, broadcast};

use crate::controller::{ControllerEvent, ControllerState};
use crate::session::ClientSession;

/// Before asking again when the server ended a stream that had worked.
const RETRY: Duration = Duration::from_secs(10);

/// Tells new rooms from known ones.
struct Rooms {
    me: SessionId,
    /// None until the first list: rooms that were there before me are no news.
    known: Option<BTreeSet<u32>>,
}

impl Rooms {
    /// Rooms somebody else opened since the last list.
    fn opened(&mut self, rooms: &[LobbySummary]) -> Vec<LobbySummary> {
        let ids = rooms.iter().map(|r| r.id).collect();
        let Some(known) = self.known.replace(ids) else {
            return Vec::new();
        };
        rooms
            .iter()
            .filter(|r| !known.contains(&r.id) && r.host_id != self.me)
            .cloned()
            .collect()
    }
}

/// Runs with the session's other tasks. A server from before 8.5 closes the stream at once;
/// then there is nothing to hear, and nothing more is asked of it.
pub(in crate::controller) async fn watch_lobbies(
    session: Arc<ClientSession>,
    state: Arc<RwLock<ControllerState>>,
    events_tx: broadcast::Sender<ControllerEvent>,
) {
    let mut rooms = Rooms {
        me: session.session_id(),
        known: None,
    };
    loop {
        let mut heard = false;
        if let Some((send, mut recv)) = open(&session).await {
            while let Ok(Some(Event::Lobbies(list))) = read_cbor_frame(&mut recv).await {
                heard = true;
                let opened = rooms.opened(&list);
                if !opened.is_empty() {
                    state.read().await.announce(SoundCue::RaceRoomOpened);
                }
                let _ = events_tx.send(ControllerEvent::RaceRooms {
                    rooms: list,
                    opened,
                });
            }
            drop(send);
        }
        if !heard {
            return;
        }
        tokio::time::sleep(RETRY).await;
    }
}

async fn open(
    session: &ClientSession,
) -> Option<(mumina_net::quinn::SendStream, mumina_net::quinn::RecvStream)> {
    let (mut send, recv) = session.racing_connection().open_bi().await.ok()?;
    write_stream_kind(&mut send, StreamKind::Racing)
        .await
        .ok()?;
    write_cbor_frame(&mut send, &Request::WatchLobbies)
        .await
        .ok()?;
    Some((send, recv))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn room(id: u32, host_id: SessionId) -> LobbySummary {
        LobbySummary {
            id,
            name: format!("Room {id}"),
            host: String::new(),
            host_id,
            track: String::new(),
            drivers: 1,
            phase: Phase::Lobby,
        }
    }

    #[test]
    fn only_rooms_others_open_later_are_news() {
        let mut rooms = Rooms { me: 7, known: None };
        let news = |rooms: &mut Rooms, list: &[LobbySummary]| {
            rooms.opened(list).iter().map(|r| r.id).collect::<Vec<_>>()
        };
        assert!(news(&mut rooms, &[room(1, 3)]).is_empty(), "already there");
        assert_eq!(news(&mut rooms, &[room(1, 3), room(2, 4)]), [2]);
        assert!(news(&mut rooms, &[room(1, 3), room(2, 4)]).is_empty());
        assert!(news(&mut rooms, &[room(2, 4), room(3, 7)]).is_empty());
        assert!(
            news(&mut rooms, &[room(3, 4)]).is_empty(),
            "I left my room to somebody"
        );
    }
}
